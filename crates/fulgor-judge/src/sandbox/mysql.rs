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
use mysql_async::consts::ColumnType;
use mysql_async::prelude::Queryable;
use mysql_async::{Conn, Opts, OptsBuilder, Pool, PoolConstraints, PoolOpts, Value};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

const BINARY_CHARSET_ID: u16 = 63;

fn setup_timeout() -> Duration {
    let ms = std::env::var("SANDBOX_SETUP_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(10_000)
        .clamp(1_000, 60_000);
    Duration::from_millis(ms)
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// Splits a MySQL script into individual SQL statements while ignoring `;` delimiters inside
/// string literals, quoted identifiers, and line/block comments.
pub(crate) fn split_sql_statements(script: &str) -> Vec<&str> {
    let bytes = script.as_bytes();
    let len = bytes.len();
    let mut stmts = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;

    let mut in_single_quote = false;
    let mut in_double_quote = false;
    let mut in_backtick = false;
    let mut in_line_comment = false;
    let mut in_block_comment = false;

    while i < len {
        let b = bytes[i];

        if in_line_comment {
            if b == b'\n' {
                in_line_comment = false;
            }
            i += 1;
            continue;
        }

        if in_block_comment {
            if b == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                in_block_comment = false;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }

        if in_single_quote {
            if b == b'\\' {
                i = (i + 2).min(len);
                continue;
            }
            if b == b'\'' {
                if i + 1 < len && bytes[i + 1] == b'\'' {
                    i += 2;
                    continue;
                }
                in_single_quote = false;
            }
            i += 1;
            continue;
        }

        if in_double_quote {
            if b == b'\\' {
                i = (i + 2).min(len);
                continue;
            }
            if b == b'"' {
                if i + 1 < len && bytes[i + 1] == b'"' {
                    i += 2;
                    continue;
                }
                in_double_quote = false;
            }
            i += 1;
            continue;
        }

        if in_backtick {
            if b == b'`' {
                if i + 1 < len && bytes[i + 1] == b'`' {
                    i += 2;
                    continue;
                }
                in_backtick = false;
            }
            i += 1;
            continue;
        }

        if b == b'-' && i + 1 < len && bytes[i + 1] == b'-' {
            let next_is_ws = i + 2 >= len || bytes[i + 2].is_ascii_whitespace();
            if next_is_ws {
                in_line_comment = true;
                i += 2;
                continue;
            }
        }

        if b == b'#' {
            in_line_comment = true;
            i += 1;
            continue;
        }

        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            in_block_comment = true;
            i += 2;
            continue;
        }

        match b {
            b'\'' => in_single_quote = true,
            b'"' => in_double_quote = true,
            b'`' => in_backtick = true,
            b';' => {
                let slice = script[start..i].trim();
                if !slice.is_empty() {
                    stmts.push(slice);
                }
                start = i + 1;
            }
            _ => {}
        }

        i += 1;
    }

    if start < len {
        let tail = script[start..].trim();
        if !tail.is_empty() {
            stmts.push(tail);
        }
    }

    stmts
}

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

    pub(crate) fn pool(&self) -> &Pool {
        &self.pool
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
        let _: Option<i32> = conn
            .query_first("SELECT 1")
            .await
            .map_err(Self::map_mysql_error)?;
        Ok(())
    }

    async fn supervisor_abort_and_drop(&self, conn_id: u32, ns: &str) {
        if let Ok(Ok(mut sup_conn)) =
            tokio::time::timeout(Duration::from_secs(3), self.supervisor_pool.get_conn()).await
        {
            if conn_id != 0 {
                let _ = tokio::time::timeout(
                    Duration::from_secs(2),
                    sup_conn.query_drop(format!("KILL QUERY {conn_id}")),
                )
                .await;
            }
            let _ = tokio::time::timeout(
                Duration::from_secs(3),
                sup_conn.query_drop(format!("DROP DATABASE IF EXISTS `{ns}`")),
            )
            .await;
        }
    }

    /// Collects query results from an isolated MySQL schema/database sandbox (`sj_<uuid>`).
    ///
    /// # Errors
    /// Returns `FulgorError` upon timeout, syntax error, or database runtime failure.
    pub async fn collect(
        &self,
        verified_sql: &VerifiedSql,
        problem: &ProblemSpec,
        _dataset: &DatasetSpec,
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
        let setup_dur = setup_timeout();

        let setup_res = tokio::time::timeout(setup_dur, async {
            conn.query_drop(format!("CREATE DATABASE `{ns}`;"))
                .await
                .map_err(Self::map_mysql_error)?;
            conn.query_drop(format!("USE `{ns}`;"))
                .await
                .map_err(Self::map_mysql_error)?;

            let max_exec_time = problem.time_limit_ms.saturating_add(1500);
            let _ = conn
                .query_drop(format!("SET SESSION max_execution_time = {max_exec_time};"))
                .await;
            conn.query_drop(
                "SET SESSION sql_mode = 'ANSI,STRICT_TRANS_TABLES,NO_ENGINE_SUBSTITUTION';",
            )
            .await
            .map_err(Self::map_mysql_error)?;

            Self::execute_scripts(&mut conn, namespace, scripts).await
        })
        .await;

        match setup_res {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                self.supervisor_abort_and_drop(0, ns).await;
                let _ = tokio::time::timeout(Duration::from_secs(2), conn.disconnect()).await;
                return Err(err);
            }
            Err(_) => {
                self.supervisor_abort_and_drop(conn_id, ns).await;
                let _ = tokio::time::timeout(Duration::from_secs(2), conn.disconnect()).await;
                return Err(FulgorError::Timeout(setup_dur.as_millis() as u64));
            }
        }

        let start_time = Instant::now();
        let query_res = self
            .run_query_with_supervision(&mut conn, verified_sql, problem)
            .await;

        match query_res {
            Ok((columns, actual_hashes, actual_preview)) => {
                let _ = tokio::time::timeout(
                    Duration::from_secs(3),
                    conn.query_drop(format!("DROP DATABASE IF EXISTS `{ns}`;")),
                )
                .await;
                let execution_time_ms = start_time.elapsed().as_millis() as u64;
                Ok(CollectedResult {
                    columns,
                    row_count: actual_hashes.len(),
                    hashes: actual_hashes,
                    preview: actual_preview,
                    execution_time_ms,
                })
            }
            Err((err, needs_disconnect)) => {
                if needs_disconnect {
                    self.supervisor_abort_and_drop(conn_id, ns).await;
                    let _ = tokio::time::timeout(Duration::from_secs(2), conn.disconnect()).await;
                } else {
                    let _ = tokio::time::timeout(
                        Duration::from_secs(3),
                        conn.query_drop(format!("DROP DATABASE IF EXISTS `{ns}`;")),
                    )
                    .await;
                }
                Err(err)
            }
        }
    }

    async fn execute_scripts(
        conn: &mut Conn,
        namespace: &Namespace,
        scripts: &DatasetScripts,
    ) -> Result<(), FulgorError> {
        let rendered_ddl = scripts.ddl.render(namespace, Dialect::Mysql);
        for stmt in split_sql_statements(&rendered_ddl) {
            conn.query_drop(stmt).await.map_err(Self::map_mysql_error)?;
        }

        let rendered_seed = scripts.seed.render(namespace, Dialect::Mysql);
        for stmt in split_sql_statements(&rendered_seed) {
            conn.query_drop(stmt).await.map_err(Self::map_mysql_error)?;
        }

        Ok(())
    }

    async fn run_query_with_supervision(
        &self,
        conn: &mut Conn,
        verified_sql: &VerifiedSql,
        problem: &ProblemSpec,
    ) -> Result<(Vec<String>, Vec<u64>, Option<Vec<Vec<String>>>), (FulgorError, bool)> {
        let timeout_dur = Duration::from_millis(problem.time_limit_ms);

        let fut = async {
            conn.query_drop("START TRANSACTION;")
                .await
                .map_err(Self::map_mysql_error)?;

            let query_to_run = match problem.mode {
                ProblemMode::DmlMutation => {
                    conn.query_drop(verified_sql.as_str())
                        .await
                        .map_err(Self::map_mysql_error)?;

                    problem
                        .verification_query_for(Dialect::Mysql)
                        .ok_or_else(|| {
                            FulgorError::ConfigurationError(
                                "DML problem missing verification query for MySQL".to_string(),
                            )
                        })?
                }
                ProblemMode::QueryOnly => verified_sql.as_str(),
            };

            let (columns, hashes, preview) = {
                let mut result = conn
                    .query_iter(query_to_run)
                    .await
                    .map_err(Self::map_mysql_error)?;

                let col_metas: Vec<(String, ColumnType, u16)> = result
                    .columns_ref()
                    .iter()
                    .map(|c| (c.name_str().to_string(), c.column_type(), c.character_set()))
                    .collect();
                let columns: Vec<String> = col_metas.iter().map(|(n, _, _)| n.clone()).collect();
                let col_count = col_metas.len();

                let mut actual_hashes = Vec::new();
                let mut actual_preview = Vec::with_capacity(20);
                let mut row_buf = FastRowBuffer::new();

                while let Some(row) = result.next().await.map_err(Self::map_mysql_error)? {
                    if actual_hashes.len() >= problem.max_rows_limit {
                        return Err(FulgorError::OutputLimitExceeded(format!(
                            "Output exceeded limit of {} rows",
                            problem.max_rows_limit
                        )));
                    }

                    row_buf.clear();
                    let need_preview = actual_preview.len() < 20;
                    let mut preview_row = if need_preview {
                        Vec::with_capacity(col_count)
                    } else {
                        Vec::new()
                    };

                    for (col_idx, &(_, col_type, charset)) in col_metas.iter().enumerate() {
                        Self::decode_cell_typed(
                            &row[col_idx],
                            col_type,
                            charset,
                            &mut row_buf,
                            problem.float_epsilon,
                            problem.trim_trailing_space,
                            need_preview,
                            &mut preview_row,
                        )?;
                    }

                    actual_hashes.push(row_buf.finish());
                    if need_preview {
                        actual_preview.push(preview_row);
                    }
                }

                // Drain any remaining metadata packets from multi-set protocol cleanly.
                result.drop_result().await.map_err(Self::map_mysql_error)?;

                (columns, actual_hashes, Some(actual_preview))
            };

            let _ = conn.query_drop("ROLLBACK;").await;
            Ok((columns, hashes, preview))
        };

        match tokio::time::timeout(timeout_dur, fut).await {
            Ok(Ok(ok)) => Ok(ok),
            Ok(Err(err)) => {
                // If an error happened mid-stream (e.g. OutputLimitExceeded or I/O abort),
                // disconnect rather than returning an unsynchronized socket to the pool.
                Err((err, true))
            }
            Err(_) => Err((FulgorError::Timeout(problem.time_limit_ms), true)),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn decode_cell_typed(
        val: &Value,
        col_type: ColumnType,
        charset: u16,
        row_buf: &mut FastRowBuffer,
        float_epsilon: f64,
        trim_trailing_space: bool,
        need_preview: bool,
        preview_row: &mut Vec<String>,
    ) -> Result<(), FulgorError> {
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
            Value::Bytes(b) => match col_type {
                ColumnType::MYSQL_TYPE_TINY
                | ColumnType::MYSQL_TYPE_SHORT
                | ColumnType::MYSQL_TYPE_INT24
                | ColumnType::MYSQL_TYPE_LONG
                | ColumnType::MYSQL_TYPE_LONGLONG
                | ColumnType::MYSQL_TYPE_YEAR => {
                    let s = std::str::from_utf8(b).map_err(|e| {
                        FulgorError::RuntimeError(format!(
                            "Invalid UTF-8 in MySQL integer result: {e}"
                        ))
                    })?;
                    let parsed = s.trim().parse::<i128>().map_err(|e| {
                        FulgorError::RuntimeError(format!(
                            "Failed to parse MySQL integer cell '{s}': {e}"
                        ))
                    })?;
                    let num = canonical_numeric_i128(parsed, float_epsilon)?;
                    row_buf.push_num(num);
                    if need_preview {
                        preview_row.push(s.to_string());
                    }
                }
                ColumnType::MYSQL_TYPE_FLOAT
                | ColumnType::MYSQL_TYPE_DOUBLE
                | ColumnType::MYSQL_TYPE_DECIMAL
                | ColumnType::MYSQL_TYPE_NEWDECIMAL => {
                    let s = std::str::from_utf8(b).map_err(|e| {
                        FulgorError::RuntimeError(format!(
                            "Invalid UTF-8 in MySQL numeric result: {e}"
                        ))
                    })?;
                    let parsed = s.trim().parse::<f64>().map_err(|e| {
                        FulgorError::RuntimeError(format!(
                            "Failed to parse MySQL numeric cell '{s}': {e}"
                        ))
                    })?;
                    let num = canonical_numeric(parsed, float_epsilon)?;
                    row_buf.push_num(num);
                    if need_preview {
                        preview_row.push(s.to_string());
                    }
                }
                ColumnType::MYSQL_TYPE_BIT => {
                    let mut acc: u64 = 0;
                    for &byte in b.iter().take(8) {
                        acc = (acc << 8) | u64::from(byte);
                    }
                    let num = canonical_numeric_i128(i128::from(acc), float_epsilon)?;
                    row_buf.push_num(num);
                    if need_preview {
                        preview_row.push(acc.to_string());
                    }
                }
                ColumnType::MYSQL_TYPE_DATE | ColumnType::MYSQL_TYPE_NEWDATE => {
                    let s = std::str::from_utf8(b).map_err(|e| {
                        FulgorError::RuntimeError(format!(
                            "Invalid UTF-8 in MySQL date result: {e}"
                        ))
                    })?;
                    row_buf.push_text(s)?;
                    if need_preview {
                        preview_row.push(s.to_string());
                    }
                }
                ColumnType::MYSQL_TYPE_DATETIME
                | ColumnType::MYSQL_TYPE_DATETIME2
                | ColumnType::MYSQL_TYPE_TIMESTAMP
                | ColumnType::MYSQL_TYPE_TIMESTAMP2
                | ColumnType::MYSQL_TYPE_TIME
                | ColumnType::MYSQL_TYPE_TIME2 => {
                    let s = std::str::from_utf8(b).map_err(|e| {
                        FulgorError::RuntimeError(format!(
                            "Invalid UTF-8 in MySQL temporal result: {e}"
                        ))
                    })?;
                    let canonical = s.split('.').next().unwrap_or(s);
                    row_buf.push_text(canonical)?;
                    if need_preview {
                        preview_row.push(canonical.to_string());
                    }
                }
                _ if col_type != ColumnType::MYSQL_TYPE_JSON && charset == BINARY_CHARSET_ID => {
                    let hex_str = encode_hex(b);
                    row_buf.push_text(&hex_str)?;
                    if need_preview {
                        preview_row.push(hex_str);
                    }
                }
                _ => {
                    let s = std::str::from_utf8(b).map_err(|e| {
                        FulgorError::RuntimeError(format!(
                            "Invalid UTF-8 in MySQL text result: {e}"
                        ))
                    })?;
                    let s_canon = if trim_trailing_space { s.trim_end() } else { s };
                    row_buf.push_text(s_canon)?;
                    if need_preview {
                        preview_row.push(s_canon.to_string());
                    }
                }
            },
            Value::Date(y, m, d, h, min, s, _) => {
                if matches!(
                    col_type,
                    ColumnType::MYSQL_TYPE_DATE | ColumnType::MYSQL_TYPE_NEWDATE
                ) {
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
    let namespace =
        Namespace::parse(&dataset.schema_namespace).unwrap_or_else(|_| Namespace::new());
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn test_split_sql_statements_respects_quotes_and_comments() {
        let script = r#"
            CREATE TABLE Employees (id INT PRIMARY KEY, bio VARCHAR(100));
            -- semicolon inside line comment ; ignored
            INSERT INTO Employees VALUES (1, 'Alice;Engineering'), (2, 'O''Reilly;Books');
            /* block comment ; also ignored */
            INSERT INTO Employees VALUES (3, "double;quoted");
        "#;
        let stmts = split_sql_statements(script);
        assert_eq!(stmts.len(), 3);
        assert!(stmts[0].starts_with("CREATE TABLE Employees"));
        assert!(stmts[1].contains("'Alice;Engineering'"));
        assert!(stmts[1].contains("'O''Reilly;Books'"));
        assert!(stmts[2].contains("\"double;quoted\""));
    }

    #[test]
    fn test_decode_cell_typed_text_ids_stay_text_and_decimal_is_num() {
        let epsilon = 1e-6;

        for text_val in ["22520001", "001", "NaN"] {
            let mut decoded = FastRowBuffer::new();
            let mut preview = Vec::new();
            MySqlSandbox::decode_cell_typed(
                &Value::Bytes(text_val.as_bytes().to_vec()),
                ColumnType::MYSQL_TYPE_VAR_STRING,
                45, // utf8mb4
                &mut decoded,
                epsilon,
                true,
                true,
                &mut preview,
            )
            .unwrap();

            let mut expected = FastRowBuffer::new();
            expected.push_text(text_val).unwrap();
            assert_eq!(
                decoded.finish(),
                expected.finish(),
                "VARCHAR '{text_val}' must hash identically to TAG_TEXT"
            );
        }

        let mut dec_buf = FastRowBuffer::new();
        let mut dec_preview = Vec::new();
        MySqlSandbox::decode_cell_typed(
            &Value::Bytes(b"100.00".to_vec()),
            ColumnType::MYSQL_TYPE_NEWDECIMAL,
            BINARY_CHARSET_ID,
            &mut dec_buf,
            epsilon,
            true,
            true,
            &mut dec_preview,
        )
        .unwrap();

        let mut expected_dec = FastRowBuffer::new();
        expected_dec.push_num(canonical_numeric(100.0, epsilon).unwrap());
        assert_eq!(dec_buf.finish(), expected_dec.finish());

        let mut dt_buf = FastRowBuffer::new();
        let mut dt_preview = Vec::new();
        MySqlSandbox::decode_cell_typed(
            &Value::Date(2026, 1, 15, 0, 0, 0, 0),
            ColumnType::MYSQL_TYPE_DATETIME,
            BINARY_CHARSET_ID,
            &mut dt_buf,
            epsilon,
            true,
            true,
            &mut dt_preview,
        )
        .unwrap();

        let mut expected_dt = FastRowBuffer::new();
        expected_dt.push_text("2026-01-15 00:00:00").unwrap();
        assert_eq!(dt_buf.finish(), expected_dt.finish());
    }
}
