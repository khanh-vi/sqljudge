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
use futures_util::TryStreamExt;
use rust_decimal::prelude::ToPrimitive;
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::timeout;
use tokio_postgres::types::Type;
use tokio_postgres::{Config, NoTls};

fn encode_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(s, "{:02x}", b);
    }
    s
}

fn setup_timeout() -> Duration {
    let ms = std::env::var("SANDBOX_SETUP_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(10_000)
        .clamp(1_000, 60_000);
    Duration::from_millis(ms)
}

fn build_rustls_connect() -> Result<tokio_postgres_rustls::MakeRustlsConnect, FulgorError> {
    let mut root_store = rustls::RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let client_config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| FulgorError::ConfigurationError(format!("Failed to build TLS config: {e}")))?
        .with_root_certificates(root_store)
        .with_no_client_auth();

    Ok(tokio_postgres_rustls::MakeRustlsConnect::new(client_config))
}

fn canonicalize_pg_decimal(
    dec: rust_decimal::Decimal,
    float_epsilon: f64,
) -> Result<i128, FulgorError> {
    let f = dec.to_f64().ok_or_else(|| {
        FulgorError::RuntimeError("PostgreSQL NUMERIC value out of range".to_string())
    })?;
    canonical_numeric(f, float_epsilon)
}

/// Native PostgreSQL sandbox execution runner.
#[derive(Clone)]
pub struct PgSandbox {
    pool: Pool,
    use_tls: bool,
}

impl std::fmt::Debug for PgSandbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PgSandbox")
            .field("use_tls", &self.use_tls)
            .finish()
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
            let tls = build_rustls_connect()?;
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

        Ok(Self {
            pool,
            use_tls: !is_ssl_disabled,
        })
    }

    pub(crate) fn pool(&self) -> &Pool {
        &self.pool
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
        let setup_limit = setup_timeout();

        // Transactional setup bounded by setup_timeout
        let setup_res = timeout(setup_limit, async {
            client.batch_execute("BEGIN;").await.map_err(|e| {
                FulgorError::RuntimeError(format!("Failed to start Postgres transaction: {e}"))
            })?;
            Self::setup_schema(&mut client, ns, problem.time_limit_ms, scripts).await
        })
        .await;

        match setup_res {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                if timeout(Duration::from_secs(2), client.batch_execute("ROLLBACK;"))
                    .await
                    .is_err()
                {
                    let _ = Object::take(client);
                }
                return Err(err);
            }
            Err(_) => {
                let _ = Object::take(client);
                return Err(FulgorError::Timeout(setup_limit.as_millis() as u64));
            }
        }

        let start_time = Instant::now();
        let cancel_token = client.cancel_token();
        let timeout_dur = Duration::from_millis(problem.time_limit_ms);

        let query_res = timeout(
            timeout_dur,
            Self::run_query_streaming(&client, verified_sql, problem, dataset),
        )
        .await;

        match query_res {
            Ok(Ok((columns, actual_hashes, actual_preview))) => {
                if let Err(e) =
                    timeout(Duration::from_secs(2), client.batch_execute("ROLLBACK;")).await
                {
                    tracing::warn!("Postgres ROLLBACK timed out: {e}");
                    let _ = Object::take(client);
                }
                let execution_time_ms = start_time.elapsed().as_millis() as u64;
                Ok(CollectedResult {
                    columns,
                    row_count: actual_hashes.len(),
                    hashes: actual_hashes,
                    preview: actual_preview,
                    execution_time_ms,
                })
            }
            Ok(Err(err)) => {
                if matches!(err, FulgorError::Timeout(_)) {
                    let _ = Object::take(client);
                    return Err(FulgorError::Timeout(problem.time_limit_ms));
                }
                if timeout(Duration::from_secs(2), client.batch_execute("ROLLBACK;"))
                    .await
                    .is_err()
                {
                    let _ = Object::take(client);
                }
                Err(err)
            }
            Err(_) => {
                self.dispatch_cancel(&cancel_token).await;
                // Discard timed-out connection instead of returning mid-stream socket to pool
                let _ = Object::take(client);
                Err(FulgorError::Timeout(problem.time_limit_ms))
            }
        }
    }

    async fn dispatch_cancel(&self, cancel_token: &tokio_postgres::CancelToken) {
        if self.use_tls {
            if let Ok(tls) = build_rustls_connect() {
                let _ = timeout(Duration::from_secs(2), cancel_token.cancel_query(tls)).await;
            }
        } else {
            let _ = timeout(Duration::from_secs(2), cancel_token.cancel_query(NoTls)).await;
        }
    }

    async fn setup_schema(
        client: &mut Object,
        ns: &str,
        time_limit_ms: u64,
        scripts: &DatasetScripts,
    ) -> Result<(), FulgorError> {
        let parsed_ns = Namespace::parse(ns)?;
        let ns_str = parsed_ns.as_str();

        // Enforce per-transaction localized search_path, date format, and timeout backstop
        let prologue = format!(
            "SET LOCAL search_path = \"{ns_str}\";\n\
             SET LOCAL DateStyle = 'ISO, YMD';\n\
             SET LOCAL statement_timeout = {};\n\
             CREATE SCHEMA \"{ns_str}\";",
            time_limit_ms.saturating_add(1500)
        );

        client.batch_execute(&prologue).await.map_err(|e| {
            FulgorError::RuntimeError(format!("Failed to initialize Postgres schema: {e}"))
        })?;

        let rendered_ddl = scripts.ddl.render(&parsed_ns, Dialect::Postgres);
        if !rendered_ddl.trim().is_empty() {
            client.batch_execute(&rendered_ddl).await.map_err(|e| {
                FulgorError::RuntimeError(format!("Postgres DDL execution failed: {e}"))
            })?;
        }

        let rendered_seed = scripts.seed.render(&parsed_ns, Dialect::Postgres);
        if !rendered_seed.trim().is_empty() {
            client.batch_execute(&rendered_seed).await.map_err(|e| {
                FulgorError::RuntimeError(format!("Postgres seed execution failed: {e}"))
            })?;
        }

        Ok(())
    }

    async fn run_query_streaming(
        client: &Object,
        verified_sql: &VerifiedSql,
        problem: &ProblemSpec,
        dataset: &DatasetSpec,
    ) -> Result<(Vec<String>, Vec<u64>, Option<Vec<Vec<String>>>), FulgorError> {
        let query_to_run = match problem.mode {
            ProblemMode::DmlMutation => {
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

        let stmt = client
            .prepare(query_to_run)
            .await
            .map_err(|e| Self::map_pg_error(&e))?;

        let columns: Vec<String> = stmt
            .columns()
            .iter()
            .map(|c| c.name().to_string())
            .collect();
        let col_count = columns.len();

        let params: [&(dyn tokio_postgres::types::ToSql + Sync); 0] = [];
        let row_stream = client
            .query_raw(&stmt, params)
            .await
            .map_err(|e| Self::map_pg_error(&e))?;
        futures_util::pin_mut!(row_stream);

        let mut actual_hashes = Vec::new();
        let mut actual_preview = dataset.is_public.then(Vec::new);
        let mut row_buf = FastRowBuffer::new();

        while let Some(row) = row_stream
            .try_next()
            .await
            .map_err(|e| Self::map_pg_error(&e))?
        {
            if actual_hashes.len() >= problem.max_rows_limit {
                return Err(FulgorError::OutputLimitExceeded(format!(
                    "Output exceeded limit of {} rows",
                    problem.max_rows_limit
                )));
            }

            row_buf.clear();
            let need_preview = actual_preview.as_ref().is_some_and(|p| p.len() < 20);
            let mut preview_row = if need_preview {
                Vec::with_capacity(col_count)
            } else {
                Vec::new()
            };

            for col_idx in 0..col_count {
                Self::decode_cell(
                    &row,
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
                    let num = canonicalize_pg_decimal(dec, float_epsilon)?;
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
    use std::str::FromStr;

    #[test]
    fn test_pg_decimal_canonical_parity() {
        let dec_100 = rust_decimal::Decimal::from_str("100.00").unwrap();
        let int_100 = canonical_numeric_i128(100, 1e-6).unwrap();
        assert_eq!(canonicalize_pg_decimal(dec_100, 1e-6).unwrap(), int_100);

        let dec_half = rust_decimal::Decimal::from_str("0.0500").unwrap();
        let float_half = canonical_numeric(0.05, 1e-6).unwrap();
        assert_eq!(canonicalize_pg_decimal(dec_half, 1e-6).unwrap(), float_half);

        let dec_neg = rust_decimal::Decimal::from_str("-1234.5600").unwrap();
        let float_neg = canonical_numeric(-1234.56, 1e-6).unwrap();
        assert_eq!(canonicalize_pg_decimal(dec_neg, 1e-6).unwrap(), float_neg);
    }

    #[test]
    fn test_pg_tls_provider_builds_cleanly() {
        assert!(build_rustls_connect().is_ok());
    }
}
