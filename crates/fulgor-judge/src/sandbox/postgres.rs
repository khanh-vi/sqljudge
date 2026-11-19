//! Native wire-protocol sandbox runner for PostgreSQL.

use crate::diff::{verify_hashes, FastRowBuffer};
use crate::sandbox::namespace::Namespace;
use crate::sandbox::script::{CollectedResult, DatasetScripts};
use chrono::{Datelike, Timelike};
use deadpool_postgres::{Manager, ManagerConfig, Object, Pool, RecyclingMethod};
use fulgor_ast::VerifiedSql;
use fulgor_core::{
    canonical_numeric, canonical_numeric_i128, format_canonical_date, format_canonical_datetime,
    format_canonical_time, DatasetSpec, Dialect, FulgorError, ProblemMode, ProblemSpec,
    VerificationOutput,
};
use rust_decimal::prelude::ToPrimitive;
use std::fmt::Write as _;
use std::time::{Duration, Instant};
use tokio_postgres::types::Type;
use tokio_postgres::{Config, NoTls};

fn encode_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{:02x}", b);
    }
    s
}

/// Native PostgreSQL sandbox execution runner.
#[derive(Clone)]
pub struct PgSandbox {
    pool: Pool,
}

impl std::fmt::Debug for PgSandbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PgSandbox").finish()
    }
}

impl PgSandbox {
    /// Constructs a connection pool targeting a PostgreSQL sandbox database.
    ///
    /// # Errors
    /// Returns `FulgorError::ConfigurationError` if connection string or TLS setup fails.
    pub fn from_url(url: &str, max_concurrency: usize) -> Result<Self, FulgorError> {
        let config: Config = url.parse().map_err(|e| {
            FulgorError::ConfigurationError(format!("Invalid PostgreSQL connection URL: {e}"))
        })?;

        let is_ssl_disabled = url.contains("sslmode=disable")
            || url.contains("sslmode=allow")
            || url.contains("sslmode=prefer");

        let pool = if is_ssl_disabled {
            let mgr = Manager::from_config(
                config,
                NoTls,
                ManagerConfig {
                    recycling_method: RecyclingMethod::Fast,
                },
            );
            Pool::builder(mgr)
                .max_size(max_concurrency.clamp(1, 64))
                .build()
                .map_err(|e| {
                    FulgorError::ConnectionError(format!("Failed to build Postgres pool: {e}"))
                })?
        } else {
            let mut root_store = rustls::RootCertStore::empty();
            root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

            let client_config = rustls::ClientConfig::builder()
                .with_root_certificates(root_store)
                .with_no_client_auth();

            let tls = tokio_postgres_rustls::MakeRustlsConnect::new(client_config);
            let mgr = Manager::from_config(
                config,
                tls,
                ManagerConfig {
                    recycling_method: RecyclingMethod::Fast,
                },
            );
            Pool::builder(mgr)
                .max_size(max_concurrency.clamp(1, 64))
                .build()
                .map_err(|e| {
                    FulgorError::ConnectionError(format!("Failed to build Postgres TLS pool: {e}"))
                })?
        };

        Ok(Self { pool })
    }

    /// Probes connectivity to the PostgreSQL sandbox by acquiring a connection and executing a ping query.
    pub async fn probe(&self) -> Result<(), FulgorError> {
        let client = self.pool.get().await.map_err(|e| {
            FulgorError::ConnectionError(format!("Postgres probe connection failed: {e}"))
        })?;
        client
            .simple_query("SELECT 1;")
            .await
            .map_err(|e| FulgorError::RuntimeError(format!("Postgres probe query failed: {e}")))?;
        Ok(())
    }

    /// Collects query results from an isolated PostgreSQL schema sandbox.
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
        let mut client = self.pool.get().await.map_err(|e| {
            FulgorError::ConnectionError(format!(
                "Postgres pool connection acquisition failed: {e}"
            ))
        })?;

        let ns = namespace.as_str();

        // Transaction and isolation setup
        client.batch_execute("BEGIN;").await.map_err(|e| {
            FulgorError::RuntimeError(format!("Failed to start Postgres transaction: {e}"))
        })?;

        let setup_res = Self::setup_schema(&mut client, ns, problem.time_limit_ms, scripts).await;
        if let Err(err) = setup_res {
            let _ = client.batch_execute("ROLLBACK;").await;
            return Err(err);
        }

        let start_time = Instant::now();
        let query_res = Self::run_query(&client, verified_sql, problem, dataset).await;

        let rollback_res = client.batch_execute("ROLLBACK;").await;
        if let Err(e) = rollback_res {
            tracing::warn!("Postgres ROLLBACK encountered warning: {e}");
        }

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

    async fn setup_schema(
        client: &mut Object,
        ns: &str,
        time_limit_ms: u64,
        scripts: &DatasetScripts,
    ) -> Result<(), FulgorError> {
        // Enforce per-transaction localized search_path, date format, and timeout backstop
        let prologue = format!(
            "SET LOCAL search_path = \"{ns}\";\n\
             SET LOCAL DateStyle = 'ISO, YMD';\n\
             SET LOCAL statement_timeout = {};\n\
             CREATE SCHEMA \"{ns}\";",
            time_limit_ms.saturating_add(1500)
        );

        client.batch_execute(&prologue).await.map_err(|e| {
            FulgorError::RuntimeError(format!("Failed to initialize Postgres schema: {e}"))
        })?;

        let rendered_ddl = scripts
            .ddl
            .render(&Namespace::parse(ns)?, Dialect::Postgres);
        if !rendered_ddl.trim().is_empty() {
            client.batch_execute(&rendered_ddl).await.map_err(|e| {
                FulgorError::RuntimeError(format!("Postgres DDL execution failed: {e}"))
            })?;
        }

        let rendered_seed = scripts
            .seed
            .render(&Namespace::parse(ns)?, Dialect::Postgres);
        if !rendered_seed.trim().is_empty() {
            client.batch_execute(&rendered_seed).await.map_err(|e| {
                FulgorError::RuntimeError(format!("Postgres seed execution failed: {e}"))
            })?;
        }

        Ok(())
    }

    async fn run_query(
        client: &Object,
        verified_sql: &VerifiedSql,
        problem: &ProblemSpec,
        _dataset: &DatasetSpec,
    ) -> Result<(Vec<String>, Vec<u64>, Option<Vec<Vec<String>>>), FulgorError> {
        let cancel_token = client.cancel_token();
        let timeout_dur = Duration::from_millis(problem.time_limit_ms);

        let query_to_run = match problem.mode {
            ProblemMode::DmlMutation => {
                // Execute student mutation statement first
                client
                    .batch_execute(verified_sql.as_str())
                    .await
                    .map_err(|e| Self::map_pg_error(&e))?;

                problem
                    .verification_query_for(Dialect::Postgres)
                    .ok_or_else(|| {
                        FulgorError::ConfigurationError(
                            "DML problem missing verification query for PostgreSQL".to_string(),
                        )
                    })?
            }
            ProblemMode::QueryOnly => verified_sql.as_str(),
        };

        let query_fut = client.query(query_to_run, &[]);

        let rows = tokio::select! {
            res = query_fut => res.map_err(|e| Self::map_pg_error(&e))?,
            _ = tokio::time::sleep(timeout_dur) => {
                let _ = cancel_token.cancel_query(NoTls).await;
                return Err(FulgorError::Timeout(problem.time_limit_ms));
            }
        };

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
                .columns()
                .iter()
                .map(|c| c.name().to_string())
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
        row: &tokio_postgres::Row,
        col_idx: usize,
        row_buf: &mut FastRowBuffer,
        float_epsilon: f64,
        trim_trailing_space: bool,
        need_preview: bool,
        preview_row: &mut Vec<String>,
    ) -> Result<(), FulgorError> {
        let col = &row.columns()[col_idx];
        let col_type = col.type_();

        match *col_type {
            Type::BOOL => {
                if let Some(v) = row.get::<_, Option<bool>>(col_idx) {
                    let num = canonical_numeric_i128(if v { 1 } else { 0 }, float_epsilon)?;
                    row_buf.push_num(num);
                    if need_preview {
                        preview_row.push(v.to_string());
                    }
                } else {
                    row_buf.push_null();
                    if need_preview {
                        preview_row.push("NULL".to_string());
                    }
                }
            }
            Type::INT2 => {
                if let Some(v) = row.get::<_, Option<i16>>(col_idx) {
                    let num = canonical_numeric_i128(i128::from(v), float_epsilon)?;
                    row_buf.push_num(num);
                    if need_preview {
                        preview_row.push(v.to_string());
                    }
                } else {
                    row_buf.push_null();
                    if need_preview {
                        preview_row.push("NULL".to_string());
                    }
                }
            }
            Type::INT4 => {
                if let Some(v) = row.get::<_, Option<i32>>(col_idx) {
                    let num = canonical_numeric_i128(i128::from(v), float_epsilon)?;
                    row_buf.push_num(num);
                    if need_preview {
                        preview_row.push(v.to_string());
                    }
                } else {
                    row_buf.push_null();
                    if need_preview {
                        preview_row.push("NULL".to_string());
                    }
                }
            }
            Type::INT8 => {
                if let Some(v) = row.get::<_, Option<i64>>(col_idx) {
                    let num = canonical_numeric_i128(i128::from(v), float_epsilon)?;
                    row_buf.push_num(num);
                    if need_preview {
                        preview_row.push(v.to_string());
                    }
                } else {
                    row_buf.push_null();
                    if need_preview {
                        preview_row.push("NULL".to_string());
                    }
                }
            }
            Type::FLOAT4 => {
                if let Some(v) = row.get::<_, Option<f32>>(col_idx) {
                    let num = canonical_numeric(f64::from(v), float_epsilon)?;
                    row_buf.push_num(num);
                    if need_preview {
                        preview_row.push(format!("{v:.4}"));
                    }
                } else {
                    row_buf.push_null();
                    if need_preview {
                        preview_row.push("NULL".to_string());
                    }
                }
            }
            Type::FLOAT8 => {
                if let Some(v) = row.get::<_, Option<f64>>(col_idx) {
                    let num = canonical_numeric(v, float_epsilon)?;
                    row_buf.push_num(num);
                    if need_preview {
                        preview_row.push(format!("{v:.4}"));
                    }
                } else {
                    row_buf.push_null();
                    if need_preview {
                        preview_row.push("NULL".to_string());
                    }
                }
            }
            Type::NUMERIC => {
                if let Some(dec) = row.get::<_, Option<rust_decimal::Decimal>>(col_idx) {
                    let f = dec.to_f64().unwrap_or(0.0);
                    let num = canonical_numeric(f, float_epsilon)?;
                    row_buf.push_num(num);
                    if need_preview {
                        preview_row.push(dec.to_string());
                    }
                } else {
                    row_buf.push_null();
                    if need_preview {
                        preview_row.push("NULL".to_string());
                    }
                }
            }
            Type::VARCHAR | Type::TEXT | Type::BPCHAR | Type::NAME => {
                if let Some(s) = row.get::<_, Option<&str>>(col_idx) {
                    let s_canon = if trim_trailing_space { s.trim_end() } else { s };
                    row_buf.push_text(s_canon)?;
                    if need_preview {
                        preview_row.push(s.to_string());
                    }
                } else {
                    row_buf.push_null();
                    if need_preview {
                        preview_row.push("NULL".to_string());
                    }
                }
            }
            Type::DATE => {
                if let Some(d) = row.get::<_, Option<chrono::NaiveDate>>(col_idx) {
                    let s = format_canonical_date(d.year(), d.month(), d.day());
                    row_buf.push_text(&s)?;
                    if need_preview {
                        preview_row.push(s);
                    }
                } else {
                    row_buf.push_null();
                    if need_preview {
                        preview_row.push("NULL".to_string());
                    }
                }
            }
            Type::TIMESTAMP => {
                if let Some(dt) = row.get::<_, Option<chrono::NaiveDateTime>>(col_idx) {
                    let s = format_canonical_datetime(
                        dt.year(),
                        dt.month(),
                        dt.day(),
                        dt.hour(),
                        dt.minute(),
                        dt.second(),
                    );
                    row_buf.push_text(&s)?;
                    if need_preview {
                        preview_row.push(s);
                    }
                } else {
                    row_buf.push_null();
                    if need_preview {
                        preview_row.push("NULL".to_string());
                    }
                }
            }
            Type::TIMESTAMPTZ => {
                if let Some(dt) = row.get::<_, Option<chrono::DateTime<chrono::Utc>>>(col_idx) {
                    let s = format_canonical_datetime(
                        dt.year(),
                        dt.month(),
                        dt.day(),
                        dt.hour(),
                        dt.minute(),
                        dt.second(),
                    );
                    row_buf.push_text(&s)?;
                    if need_preview {
                        preview_row.push(s);
                    }
                } else {
                    row_buf.push_null();
                    if need_preview {
                        preview_row.push("NULL".to_string());
                    }
                }
            }
            Type::TIME => {
                if let Some(t) = row.get::<_, Option<chrono::NaiveTime>>(col_idx) {
                    let s = format_canonical_time(t.hour(), t.minute(), t.second());
                    row_buf.push_text(&s)?;
                    if need_preview {
                        preview_row.push(s);
                    }
                } else {
                    row_buf.push_null();
                    if need_preview {
                        preview_row.push("NULL".to_string());
                    }
                }
            }
            Type::BYTEA => {
                if let Some(bytes) = row.get::<_, Option<&[u8]>>(col_idx) {
                    let hex_str = encode_hex(bytes);
                    row_buf.push_text(&hex_str)?;
                    if need_preview {
                        preview_row.push(hex_str);
                    }
                } else {
                    row_buf.push_null();
                    if need_preview {
                        preview_row.push("NULL".to_string());
                    }
                }
            }
            _ => {
                return Err(FulgorError::RuntimeError(format!(
                    "Unsupported PostgreSQL column data type: {:?}",
                    col_type
                )));
            }
        }

        Ok(())
    }

    fn map_pg_error(e: &tokio_postgres::Error) -> FulgorError {
        if let Some(db_err) = e.as_db_error() {
            let code = db_err.code().code();
            if code == "57014" {
                return FulgorError::Timeout(0);
            }
            if code == "42601" {
                return FulgorError::SyntaxError(db_err.message().to_string());
            }
            FulgorError::RuntimeError(format!("{}: {}", db_err.severity(), db_err.message()))
        } else {
            FulgorError::RuntimeError(e.to_string())
        }
    }
}

/// Standalone entrypoint for running PostgreSQL sandbox verification.
pub async fn run_postgres_sandbox(
    verified_sql: VerifiedSql,
    problem: ProblemSpec,
    dataset: DatasetSpec,
    connection_string: &str,
) -> Result<VerificationOutput, FulgorError> {
    let sandbox = PgSandbox::from_url(connection_string, 4)?;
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
