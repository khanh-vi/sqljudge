//! Azure SQL execution for verified MSSQL submissions.

use crate::diff::{verify_hashes, FastRowBuffer};
use fulgor_ast::VerifiedSql;
use fulgor_core::{
    canonicalize_f64, canonicalize_str, DatasetSpec, FulgorError, ProblemSpec, VerificationOutput,
};
use futures_util::TryStreamExt;
use std::time::{Duration, Instant};
use tiberius::{Client, ColumnData, Config, EncryptionLevel, QueryItem};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};

const CONNECTION_TIMEOUT: Duration = Duration::from_secs(10);

type MssqlClient = Client<Compat<TcpStream>>;

/// Executes one verified statement using an isolated, dedicated Azure SQL session.
///
/// The connection is never pooled. On timeout, dropping this future closes the socket;
/// the server rolls back the session transaction and the connection is discarded.
fn validate_schema_namespace(namespace: &str) -> Result<(), FulgorError> {
    let mut chars = namespace.chars();
    let first_is_valid = chars
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_');
    if !first_is_valid
        || namespace.len() > 64
        || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(FulgorError::SecurityViolation(
            "Invalid MSSQL sandbox schema namespace".to_string(),
        ));
    }
    Ok(())
}

pub async fn run_mssql_sandbox(
    verified_sql: VerifiedSql,
    problem: ProblemSpec,
    dataset: DatasetSpec,
    connection_string: &str,
) -> Result<VerificationOutput, FulgorError> {
    validate_schema_namespace(&dataset.schema_namespace)?;
    let start = Instant::now();
    let mut client = timeout(CONNECTION_TIMEOUT, connect(connection_string))
        .await
        .map_err(|_| FulgorError::Timeout(CONNECTION_TIMEOUT.as_millis() as u64))??;

    timeout(CONNECTION_TIMEOUT, async {
        execute_batch(&mut client, "BEGIN TRANSACTION").await?;
        execute_script(&mut client, &dataset.ddl_script).await?;
        execute_script(&mut client, &dataset.seed_script).await
    })
    .await
    .map_err(|_| FulgorError::Timeout(CONNECTION_TIMEOUT.as_millis() as u64))??;

    let (columns, hashes, preview) = {
        let mut stream = client
            .simple_query(verified_sql.as_str())
            .await
            .map_err(|_| FulgorError::RuntimeError("MSSQL query execution failed".to_string()))?;

        timeout(
            Duration::from_millis(problem.time_limit_ms),
            collect_query(&mut stream, &problem, &dataset),
        )
        .await
        .map_err(|_| FulgorError::Timeout(problem.time_limit_ms))??
    };

    execute_batch(&mut client, "ROLLBACK TRANSACTION").await?;

    Ok(verify_hashes(
        &problem,
        &dataset,
        columns,
        hashes,
        preview,
        start.elapsed().as_millis() as u64,
    ))
}

async fn collect_query(
    stream: &mut tiberius::QueryStream<'_>,
    problem: &ProblemSpec,
    dataset: &DatasetSpec,
) -> Result<(Vec<String>, Vec<u64>, Option<Vec<Vec<String>>>), FulgorError> {
    let mut columns = Vec::new();
    let mut hashes = Vec::new();
    let mut preview = dataset.is_public.then(Vec::new);

    while let Some(item) = stream
        .try_next()
        .await
        .map_err(|_| FulgorError::RuntimeError("MSSQL query result failed".to_string()))?
    {
        match item {
            QueryItem::Metadata(metadata) if metadata.result_index() == 0 => {
                columns = metadata
                    .columns()
                    .iter()
                    .map(|column| column.name().to_string())
                    .collect();
            }
            QueryItem::Row(row) if row.result_index() == 0 => {
                if hashes.len() >= problem.max_rows_limit {
                    return Err(FulgorError::OutputLimitExceeded(format!(
                        "Output exceeded limit of {} rows",
                        problem.max_rows_limit
                    )));
                }

                let need_preview = preview.as_ref().is_some_and(|rows| rows.len() < 20);
                let mut preview_row = need_preview.then(Vec::new);
                let mut buffer = FastRowBuffer::new();
                for (_, value) in row.cells() {
                    push_value(
                        &mut buffer,
                        value,
                        problem.float_epsilon,
                        problem.trim_trailing_space,
                    )?;
                    if let Some(values) = &mut preview_row {
                        values.push(value_preview(value));
                    }
                }
                if let (Some(rows), Some(row)) = (&mut preview, preview_row) {
                    rows.push(row);
                }
                hashes.push(buffer.finish());
            }
            _ => {}
        }
    }

    Ok((columns, hashes, preview))
}

async fn execute_script(client: &mut MssqlClient, script: &str) -> Result<(), FulgorError> {
    for statement in script
        .split(';')
        .map(str::trim)
        .filter(|sql| !sql.is_empty())
    {
        execute_batch(client, statement).await?;
    }
    Ok(())
}

async fn connect(connection_string: &str) -> Result<MssqlClient, FulgorError> {
    let mut config = Config::from_ado_string(connection_string)
        .map_err(|_| FulgorError::ConfigurationError("Invalid MSSQL connection string".into()))?;
    config.encryption(EncryptionLevel::Required);
    let tcp = TcpStream::connect(config.get_addr())
        .await
        .map_err(|_| FulgorError::ConnectionError("MSSQL endpoint is unreachable".into()))?;
    tcp.set_nodelay(true)
        .map_err(|_| FulgorError::ConnectionError("Failed to configure MSSQL socket".into()))?;
    Client::connect(config, tcp.compat_write())
        .await
        .map_err(|_| FulgorError::ConnectionError("MSSQL TLS or authentication failed".into()))
}

async fn execute_batch(client: &mut MssqlClient, sql: &str) -> Result<(), FulgorError> {
    client
        .simple_query(sql)
        .await
        .map_err(|_| FulgorError::RuntimeError("MSSQL sandbox setup failed".into()))?
        .into_first_result()
        .await
        .map(|_| ())
        .map_err(|_| FulgorError::RuntimeError("MSSQL sandbox setup failed".into()))
}

fn push_value(
    row: &mut FastRowBuffer,
    value: &ColumnData<'_>,
    float_epsilon: f64,
    trim_trailing_space: bool,
) -> Result<(), FulgorError> {
    match value {
        ColumnData::U8(Some(value)) => push_integer(row, i128::from(*value))?,
        ColumnData::I16(Some(value)) => push_integer(row, i128::from(*value))?,
        ColumnData::I32(Some(value)) => push_integer(row, i128::from(*value))?,
        ColumnData::I64(Some(value)) => push_integer(row, i128::from(*value))?,
        ColumnData::Bit(Some(value)) => push_integer(row, i128::from(*value))?,
        ColumnData::F32(Some(value)) => {
            push_bytes(row, &canonicalize_f64(f64::from(*value), float_epsilon))?
        }
        ColumnData::F64(Some(value)) => push_bytes(row, &canonicalize_f64(*value, float_epsilon))?,
        ColumnData::String(Some(value)) => {
            push_bytes(row, canonicalize_str(value, trim_trailing_space))?
        }
        ColumnData::Numeric(Some(value)) => {
            let parsed = value.to_string().parse::<f64>().map_err(|_| {
                FulgorError::RuntimeError("Unsupported MSSQL numeric result".into())
            })?;
            push_bytes(row, &canonicalize_f64(parsed, float_epsilon))?;
        }
        ColumnData::U8(None)
        | ColumnData::I16(None)
        | ColumnData::I32(None)
        | ColumnData::I64(None)
        | ColumnData::Bit(None)
        | ColumnData::F32(None)
        | ColumnData::F64(None)
        | ColumnData::String(None)
        | ColumnData::Numeric(None) => {
            push_bytes(row, &[0xFF, 0x00, 0xFF, 0x00, 0xAA, 0x55, 0xAA, 0x55])?
        }
        _ => {
            return Err(FulgorError::RuntimeError(
                "Unsupported MSSQL result type".into(),
            ))
        }
    }
    Ok(())
}

fn push_integer(row: &mut FastRowBuffer, value: i128) -> Result<(), FulgorError> {
    if row.buf.len().saturating_sub(row.len) < 16 {
        return Err(FulgorError::OutputLimitExceeded(
            "MSSQL result row exceeds the 128-byte hash buffer".into(),
        ));
    }
    row.push_i128(value);
    Ok(())
}

fn push_bytes(row: &mut FastRowBuffer, value: &[u8]) -> Result<(), FulgorError> {
    if value.len() > row.buf.len().saturating_sub(row.len) {
        return Err(FulgorError::OutputLimitExceeded(
            "MSSQL result row exceeds the 128-byte hash buffer".into(),
        ));
    }
    row.push_bytes(value);
    Ok(())
}

fn value_preview(value: &ColumnData<'_>) -> String {
    match value {
        ColumnData::U8(Some(value)) => value.to_string(),
        ColumnData::I16(Some(value)) => value.to_string(),
        ColumnData::I32(Some(value)) => value.to_string(),
        ColumnData::I64(Some(value)) => value.to_string(),
        ColumnData::Bit(Some(value)) => value.to_string(),
        ColumnData::F32(Some(value)) => format!("{value:.4}"),
        ColumnData::F64(Some(value)) => format!("{value:.4}"),
        ColumnData::String(Some(value)) => value.to_string(),
        ColumnData::Numeric(Some(value)) => value.to_string(),
        ColumnData::U8(None)
        | ColumnData::I16(None)
        | ColumnData::I32(None)
        | ColumnData::I64(None)
        | ColumnData::Bit(None)
        | ColumnData::F32(None)
        | ColumnData::F64(None)
        | ColumnData::String(None)
        | ColumnData::Numeric(None) => "NULL".to_string(),
        _ => "<unsupported>".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::borrow::Cow;

    #[test]
    fn oversized_string_cell_returns_output_limit_error() {
        let value = "x".repeat(129);
        let data = ColumnData::String(Some(Cow::Borrowed(value.as_str())));
        let mut row = FastRowBuffer::new();

        let result = push_value(&mut row, &data, 1e-6, true);

        assert!(matches!(result, Err(FulgorError::OutputLimitExceeded(_))));
    }

    #[test]
    fn schema_namespace_rejects_sql_identifier_injection() {
        let result = validate_schema_namespace("safe]; DROP SCHEMA dbo;--");

        assert!(matches!(result, Err(FulgorError::SecurityViolation(_))));
    }
}
