//! Native wire-protocol sandbox runner for MySQL 8.4 LTS.

use crate::diff::{verify_hashes, FastRowBuffer};
use crate::sandbox::janitor::Janitor;
use crate::sandbox::namespace::Namespace;
use crate::sandbox::script::{CollectedResult, DatasetScripts};
use fulgor_ast::VerifiedSql;
use fulgor_core::{
    canonical_numeric, canonical_numeric_i128, format_canonical_date, format_canonical_datetime,
    format_canonical_time, DatasetSpec, Dialect, FulgorError, ProblemMode, ProblemSpec,
    VerificationOutput,
};
use mysql_async::prelude::Queryable;
use mysql_async::{Conn, Opts, OptsBuilder, Pool, PoolConstraints, PoolOpts, Row, Value};
use std::time::{Duration, Instant};

/// Native MySQL 8.4 wire sandbox execution runner.
#[derive(Clone)]
pub struct MySqlSandbox {
    pool: Pool,
    supervisor_pool: Pool,
    janitor: Janitor,
}

impl std::fmt::Debug for MySqlSandbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MySqlSandbox").finish()
    }
}

impl MySqlSandbox {
    /// Constructs a connection pool targeting a MySQL sandbox database.
    ///
    /// # Errors
    /// Returns `FulgorError::ConfigurationError` if connection URL is invalid.
    pub fn from_url(url: &str, max_concurrency: usize) -> Result<Self, FulgorError> {
        let opts = Opts::from_url(url).map_err(|e| {
            FulgorError::ConfigurationError(format!("Invalid MySQL connection URL: {e}"))
        })?;

        let constraints =
            PoolConstraints::new(1, max_concurrency.clamp(1, 64)).ok_or_else(|| {
                FulgorError::ConfigurationError("Invalid MySQL pool constraints".to_string())
            })?;

        let pool_opts = PoolOpts::default().with_constraints(constraints);
        let builder = OptsBuilder::from_opts(opts.clone()).pool_opts(pool_opts);
        let pool = Pool::new(builder);

        let supervisor_constraints = PoolConstraints::new(1, 4).ok_or_else(|| {
            FulgorError::ConfigurationError("Invalid MySQL supervisor pool constraints".to_string())
        })?;
        let supervisor_pool_opts = PoolOpts::default().with_constraints(supervisor_constraints);
        let supervisor_builder = OptsBuilder::from_opts(opts).pool_opts(supervisor_pool_opts);
        let supervisor_pool = Pool::new(supervisor_builder);

        Ok(Self {
            pool,
            supervisor_pool,
            janitor: Janitor::default(),
        })
    }

    /// Returns a reference to the sandbox janitor.
    #[must_use]
    pub const fn janitor(&self) -> &Janitor {
        &self.janitor
    }

    /// Probes connectivity to the MySQL sandbox by acquiring a connection and executing a ping query.
    pub async fn probe(&self) -> Result<(), FulgorError> {
        let mut conn = self.pool.get_conn().await.map_err(|e| {
            FulgorError::ConnectionError(format!("MySQL probe connection failed: {e}"))
        })?;
        use mysql_async::prelude::Queryable;
        let _: Option<i32> = conn
            .query_first("SELECT 1")
            .await
            .map_err(Self::map_mysql_error)?;
        Ok(())
    }

    /// Collects query results from an isolated MySQL schema/database sandbox (`sj_<uuid>`).
    ///
    /// # Errors
    /// Returns `FulgorError` upon timeout, syntax error, or database runtime failure.
    pub async fn collect(
        &self,
        verified_sql: &VerifiedSql,
        problem: &ProblemSpec,
        dataset: &DatasetSpec,
        scripts: &DatasetScripts,
        namespace: &Namespace,
    ) -> Result<CollectedResult, FulgorError> {
        let mut conn = self.pool.get_conn().await.map_err(|e| {
            FulgorError::ConnectionError(format!("MySQL connection acquisition failed: {e}"))
        })?;

        let conn_id: u32 = conn
            .query_first("SELECT CONNECTION_ID()")
            .await
            .map_err(Self::map_mysql_error)?
            .unwrap_or(0);

        let ns = namespace.as_str();

        // 1. Create and select isolated database
        conn.query_drop(format!("CREATE DATABASE `{ns}`;"))
            .await
            .map_err(Self::map_mysql_error)?;
        conn.query_drop(format!("USE `{ns}`;"))
            .await
            .map_err(Self::map_mysql_error)?;

        // 2. Set session boundaries
        let max_exec_time = problem.time_limit_ms.saturating_add(1500);
        let _ = conn
            .query_drop(format!("SET SESSION max_execution_time = {max_exec_time};"))
            .await;
        conn.query_drop(
            "SET SESSION sql_mode = 'ANSI,STRICT_TRANS_TABLES,NO_ENGINE_SUBSTITUTION';",
        )
        .await
        .map_err(Self::map_mysql_error)?;

        // 3. Apply DDL & Seed scripts
        let setup_res = Self::execute_scripts(&mut conn, namespace, scripts).await;
        if let Err(err) = setup_res {
            let _ = conn
                .query_drop(format!("DROP DATABASE IF EXISTS `{ns}`;"))
                .await;
            return Err(err);
        }

        // 4. Execute student / verification query with supervisor timeout kill
        let start_time = Instant::now();
        let query_res = self
            .run_query_with_supervision(&mut conn, conn_id, ns, verified_sql, problem, dataset)
            .await;

        // 5. Always drop database to ensure zero orphan schemas
        let _ = conn
            .query_drop(format!("DROP DATABASE IF EXISTS `{ns}`;"))
            .await;

        let (columns, actual_hashes, actual_preview) = query_res?;
        let execution_time_ms = start_time.elapsed().as_millis() as u64;

        Ok(CollectedResult {
            columns,
            row_count: actual_hashes.len(),
            hashes: actual_hashes,
            preview: actual_preview,
            execution_time_ms,
        })
    }

    async fn execute_scripts(
        conn: &mut Conn,
        namespace: &Namespace,
        scripts: &DatasetScripts,
    ) -> Result<(), FulgorError> {
        let rendered_ddl = scripts.ddl.render(namespace, Dialect::Mysql);
        for stmt in rendered_ddl.split(';') {
            let s = stmt.trim();
            if !s.is_empty() {
                conn.query_drop(s).await.map_err(Self::map_mysql_error)?;
            }
        }

        let rendered_seed = scripts.seed.render(namespace, Dialect::Mysql);
        for stmt in rendered_seed.split(';') {
            let s = stmt.trim();
            if !s.is_empty() {
                conn.query_drop(s).await.map_err(Self::map_mysql_error)?;
            }
        }

        Ok(())
    }

    async fn run_query_with_supervision(
        &self,
        conn: &mut Conn,
        conn_id: u32,
        ns: &str,
        verified_sql: &VerifiedSql,
        problem: &ProblemSpec,
        _dataset: &DatasetSpec,
    ) -> Result<(Vec<String>, Vec<u64>, Option<Vec<Vec<String>>>), FulgorError> {
        let timeout_dur = Duration::from_millis(problem.time_limit_ms);

        let (query_to_run, is_dml) = match problem.mode {
            ProblemMode::DmlMutation => {
                conn.query_drop("START TRANSACTION;")
                    .await
                    .map_err(Self::map_mysql_error)?;
                conn.query_drop(verified_sql.as_str())
                    .await
                    .map_err(Self::map_mysql_error)?;

                let v_sql = problem
                    .verification_query_for(Dialect::Mysql)
                    .ok_or_else(|| {
                        FulgorError::ConfigurationError(
                            "DML problem missing verification query for MySQL".to_string(),
                        )
                    })?;
                (v_sql, true)
            }
            ProblemMode::QueryOnly => {
                conn.query_drop("START TRANSACTION;")
                    .await
                    .map_err(Self::map_mysql_error)?;
                (verified_sql.as_str(), false)
            }
        };

        let query_fut = conn.query::<Row, _>(query_to_run);

        let rows_res = tokio::select! {
            res = query_fut => res.map_err(Self::map_mysql_error),
            _ = tokio::time::sleep(timeout_dur) => {
                // Abort runaway query via supervisor connection
                if let Ok(mut sup_conn) = self.supervisor_pool.get_conn().await {
                    let _ = sup_conn.query_drop(format!("KILL QUERY {conn_id}")).await;
                    let _ = sup_conn.query_drop(format!("DROP DATABASE IF EXISTS `{ns}`")).await;
                }
                return Err(FulgorError::Timeout(problem.time_limit_ms));
            }
        };

        if is_dml || problem.mode == ProblemMode::QueryOnly {
            let _ = conn.query_drop("ROLLBACK;").await;
        }

        let rows = rows_res?;

        if rows.len() > problem.max_rows_limit {
            return Err(FulgorError::OutputLimitExceeded(format!(
                "Output exceeded limit of {} rows",
                problem.max_rows_limit
            )));
        }

        let columns: Vec<String> = if rows.is_empty() {
            Vec::new()
        } else {
            rows[0]
                .columns_ref()
                .iter()
                .map(|c| c.name_str().to_string())
                .collect()
        };

        let col_count = columns.len();
        let mut actual_hashes = Vec::with_capacity(rows.len());
        let mut actual_preview = Some(Vec::with_capacity(20.min(rows.len())));
        let mut row_buf = FastRowBuffer::new();

        for (idx, row) in rows.iter().enumerate() {
            row_buf.clear();
            let need_preview = idx < 20;
            let mut preview_row = if need_preview {
                Vec::with_capacity(col_count)
            } else {
                Vec::new()
            };

            for col_idx in 0..col_count {
                Self::decode_cell(
                    row,
                    col_idx,
                    &mut row_buf,
                    problem.float_epsilon,
                    problem.trim_trailing_space,
                    need_preview,
                    &mut preview_row,
                )?;
            }

            actual_hashes.push(row_buf.finish());
            if need_preview {
                if let Some(ref mut prev) = actual_preview {
                    prev.push(preview_row);
                }
            }
        }

        Ok((columns, actual_hashes, actual_preview))
    }

    fn decode_cell(
        row: &Row,
        col_idx: usize,
        row_buf: &mut FastRowBuffer,
        float_epsilon: f64,
        trim_trailing_space: bool,
        need_preview: bool,
        preview_row: &mut Vec<String>,
    ) -> Result<(), FulgorError> {
        let val = &row[col_idx];

        match val {
            Value::NULL => {
                row_buf.push_null();
                if need_preview {
                    preview_row.push("NULL".to_string());
                }
            }
            Value::Int(v) => {
                let num = canonical_numeric_i128(i128::from(*v), float_epsilon)?;
                row_buf.push_num(num);
                if need_preview {
                    preview_row.push(v.to_string());
                }
            }
            Value::UInt(v) => {
                let num = canonical_numeric_i128(i128::from(*v), float_epsilon)?;
                row_buf.push_num(num);
                if need_preview {
                    preview_row.push(v.to_string());
                }
            }
            Value::Float(v) => {
                let num = canonical_numeric(f64::from(*v), float_epsilon)?;
                row_buf.push_num(num);
                if need_preview {
                    preview_row.push(format!("{v:.4}"));
                }
            }
            Value::Double(v) => {
                let num = canonical_numeric(*v, float_epsilon)?;
                row_buf.push_num(num);
                if need_preview {
                    preview_row.push(format!("{v:.4}"));
                }
            }
            Value::Bytes(b) => {
                let s = std::str::from_utf8(b).map_err(|e| {
                    FulgorError::RuntimeError(format!("Invalid UTF-8 in MySQL result: {e}"))
                })?;

                // Check if string represents a DECIMAL value (e.g. "50000.00")
                if let Ok(f) = s.parse::<f64>() {
                    let num = canonical_numeric(f, float_epsilon)?;
                    row_buf.push_num(num);
                    if need_preview {
                        preview_row.push(s.to_string());
                    }
                } else {
                    let s_canon = if trim_trailing_space { s.trim_end() } else { s };
                    row_buf.push_text(s_canon)?;
                    if need_preview {
                        preview_row.push(s.to_string());
                    }
                }
            }
            Value::Date(y, m, d, h, min, s, _) => {
                if *h == 0 && *min == 0 && *s == 0 {
                    let date_str =
                        format_canonical_date(i32::from(*y), u32::from(*m), u32::from(*d));
                    row_buf.push_text(&date_str)?;
                    if need_preview {
                        preview_row.push(date_str);
                    }
                } else {
                    let dt_str = format_canonical_datetime(
                        i32::from(*y),
                        u32::from(*m),
                        u32::from(*d),
                        u32::from(*h),
                        u32::from(*min),
                        u32::from(*s),
                    );
                    row_buf.push_text(&dt_str)?;
                    if need_preview {
                        preview_row.push(dt_str);
                    }
                }
            }
            Value::Time(is_neg, _, h, min, s, _) => {
                let time_str = if *is_neg {
                    format!(
                        "-{}",
                        format_canonical_time(u32::from(*h), u32::from(*min), u32::from(*s))
                    )
                } else {
                    format_canonical_time(u32::from(*h), u32::from(*min), u32::from(*s))
                };
                row_buf.push_text(&time_str)?;
                if need_preview {
                    preview_row.push(time_str);
                }
            }
        }

        Ok(())
    }

    fn map_mysql_error(e: mysql_async::Error) -> FulgorError {
        match e {
            mysql_async::Error::Server(ref server_err) => {
                match server_err.code {
                    // ER_QUERY_INTERRUPTED (1317) or ER_QUERY_TIMEOUT (3024)
                    1317 | 3024 => FulgorError::Timeout(0),
                    // ER_PARSE_ERROR (1064)
                    1064 => FulgorError::SyntaxError(server_err.message.clone()),
                    _ => FulgorError::RuntimeError(format!(
                        "MySQL Error {}: {}",
                        server_err.code, server_err.message
                    )),
                }
            }
            mysql_async::Error::Io(io_err) => {
                FulgorError::ConnectionError(format!("MySQL I/O error: {io_err}"))
            }
            other => FulgorError::RuntimeError(other.to_string()),
        }
    }
}

/// Standalone entrypoint for running MySQL sandbox verification.
pub async fn run_mysql_sandbox(
    verified_sql: VerifiedSql,
    problem: ProblemSpec,
    dataset: DatasetSpec,
    connection_string: &str,
) -> Result<VerificationOutput, FulgorError> {
    let sandbox = MySqlSandbox::from_url(connection_string, 4)?;
    let namespace = Namespace::new();
    let scripts = DatasetScripts::from_dataset(&dataset);
    let collected = sandbox
        .collect(&verified_sql, &problem, &dataset, &scripts, &namespace)
        .await?;

    let output = verify_hashes(
        &problem,
        &dataset,
        collected.columns,
        collected.hashes,
        collected.preview,
        collected.execution_time_ms,
    );
    Ok(output)
}
