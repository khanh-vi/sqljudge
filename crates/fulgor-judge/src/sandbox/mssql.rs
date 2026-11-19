//! Azure SQL / SQL Server execution for verified MSSQL submissions.

use crate::diff::FastRowBuffer;
use crate::sandbox::script::CollectedResult;
use fulgor_ast::VerifiedSql;
use fulgor_core::{
    canonical_numeric, canonical_numeric_i128, canonicalize_str, format_canonical_time,
    DatasetSpec, Dialect, FulgorError, ProblemMode, ProblemSpec, VerificationOutput,
};
use futures_util::TryStreamExt;
use std::borrow::Cow;
use std::time::{Duration, Instant};
use tiberius::{Client, ColumnData, Config, EncryptionLevel, QueryItem};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};

const CONNECTION_TIMEOUT: Duration = Duration::from_secs(10);
const SESSION_PROLOGUE: &str = "SET LANGUAGE us_english; SET DATEFORMAT dmy; SET XACT_ABORT ON; SET NOCOUNT ON; SET LOCK_TIMEOUT 2000;";

type MssqlClient = Client<Compat<TcpStream>>;

/// Splits a T-SQL script into discrete execution batches separated by standalone `GO` lines.
///
/// Matches lines starting with `GO` (case-insensitive) optionally followed by a repeat count (1..=100)
/// and optional comments (`-- comment`).
pub fn split_go_batches<'a>(script: &'a str) -> Result<Vec<Cow<'a, str>>, FulgorError> {
    let mut batches = Vec::new();
    let mut current_batch = String::new();

    for line in script.lines() {
        if let Some(repeat_count) = parse_go_line(line) {
            let trimmed = current_batch.trim();
            if !trimmed.is_empty() {
                for _ in 0..repeat_count {
                    batches.push(Cow::Owned(trimmed.to_string()));
                }
            }
            current_batch.clear();
        } else {
            if !current_batch.is_empty() {
                current_batch.push('\n');
            }
            current_batch.push_str(line);
        }
    }

    let trimmed = current_batch.trim();
    if !trimmed.is_empty() {
        batches.push(Cow::Owned(trimmed.to_string()));
    }

    Ok(batches)
}

fn parse_go_line(line: &str) -> Option<usize> {
    let trimmed = line.trim();
    if trimmed.len() < 2 {
        return None;
    }

    let (prefix, rest) = trimmed.split_at(2);
    if !prefix.eq_ignore_ascii_case("GO") {
        return None;
    }

    let rest = rest.trim_start();
    if rest.is_empty() || rest.starts_with("--") {
        return Some(1);
    }

    // Try parsing repeat count
    let count_token = if let Some(idx) = rest.find("--") {
        &rest[..idx]
    } else {
        rest
    }
    .trim();

    if count_token.is_empty() {
        return Some(1);
    }

    if let Ok(count) = count_token.parse::<usize>() {
        if count >= 1 {
            return Some(count.min(100));
        }
    }

    None
}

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

/// Executes one verified statement using an isolated, dedicated Azure SQL session, returning raw results.
pub async fn run_mssql_sandbox_collected(
    verified_sql: VerifiedSql,
    problem: ProblemSpec,
    dataset: DatasetSpec,
    connection_string: &str,
) -> Result<CollectedResult, FulgorError> {
    validate_schema_namespace(&dataset.schema_namespace)?;
    let start = Instant::now();
    let mut client = timeout(CONNECTION_TIMEOUT, connect(connection_string))
        .await
        .map_err(|_| FulgorError::Timeout(CONNECTION_TIMEOUT.as_millis() as u64))??;

    // 1. Session prologue and isolated schema creation (outside transaction)
    timeout(CONNECTION_TIMEOUT, async {
        execute_batch(&mut client, SESSION_PROLOGUE).await?;
        let create_schema_sql = format!(
            "IF NOT EXISTS (SELECT 1 FROM sys.schemas WHERE name = N'{ns}') EXEC('CREATE SCHEMA [{ns}]');",
            ns = dataset.schema_namespace
        );
        execute_batch(&mut client, &create_schema_sql).await
    })
    .await
    .map_err(|_| FulgorError::Timeout(CONNECTION_TIMEOUT.as_millis() as u64))??;

    // 2. Setup DDL & Seed scripts inside Transaction
    timeout(CONNECTION_TIMEOUT, async {
        execute_batch(&mut client, "BEGIN TRANSACTION").await?;
        execute_script(&mut client, &dataset.ddl_script).await?;
        execute_script(&mut client, &dataset.seed_script).await
    })
    .await
    .map_err(|_| FulgorError::Timeout(CONNECTION_TIMEOUT.as_millis() as u64))??;

    // 3. Determine query to execute and run within bounded timeout
    let query_to_run = match problem.mode {
        ProblemMode::DmlMutation => {
            execute_batch(&mut client, verified_sql.as_str()).await?;
            problem
                .verification_query_for(Dialect::Mssql)
                .ok_or_else(|| {
                    FulgorError::ConfigurationError(
                        "DML problem missing verification query for MSSQL".to_string(),
                    )
                })?
        }
        ProblemMode::QueryOnly => verified_sql.as_str(),
    };

    let (columns, hashes, preview) = timeout(Duration::from_millis(problem.time_limit_ms), async {
        let mut stream = client
            .simple_query(query_to_run)
            .await
            .map_err(|e| map_mssql_error(&e))?;

        collect_query(&mut stream, &problem, &dataset).await
    })
    .await
    .map_err(|_| FulgorError::Timeout(problem.time_limit_ms))??;

    // 4. Rollback transaction and drop isolated schema
    let _ = execute_batch(&mut client, "ROLLBACK TRANSACTION").await;
    let drop_schema_sql = format!(
        "IF EXISTS (SELECT 1 FROM sys.schemas WHERE name = N'{ns}') EXEC('DROP SCHEMA [{ns}]');",
        ns = dataset.schema_namespace
    );
    let _ = execute_batch(&mut client, &drop_schema_sql).await;

    let row_count = hashes.len();
    let elapsed = start.elapsed().as_millis() as u64;

    Ok(CollectedResult {
        columns,
        row_count,
        hashes,
        preview,
        execution_time_ms: elapsed,
    })
}

/// Executes one verified statement using an isolated, dedicated Azure SQL session.
pub async fn run_mssql_sandbox(
    verified_sql: VerifiedSql,
    problem: ProblemSpec,
    dataset: DatasetSpec,
    connection_string: &str,
) -> Result<VerificationOutput, FulgorError> {
    let collected = run_mssql_sandbox_collected(
        verified_sql,
        problem.clone(),
        dataset.clone(),
        connection_string,
    )
    .await?;
    Ok(collected.into_verification_output(&problem, &dataset))
}

async fn collect_query(
    stream: &mut tiberius::QueryStream<'_>,
    problem: &ProblemSpec,
    dataset: &DatasetSpec,
) -> Result<(Vec<String>, Vec<u64>, Option<Vec<Vec<String>>>), FulgorError> {
    let mut columns = Vec::new();
    let mut hashes = Vec::new();
    let mut preview = dataset.is_public.then(Vec::new);

    while let Some(item) = stream.try_next().await.map_err(|e| map_mssql_error(&e))? {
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
    let batches = split_go_batches(script)?;
    for batch in batches {
        execute_batch(client, batch.as_ref()).await?;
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
        .map_err(|e| map_mssql_error(&e))?
        .into_first_result()
        .await
        .map(|_| ())
        .map_err(|e| map_mssql_error(&e))
}

fn push_value<'a>(
    row: &mut FastRowBuffer,
    value: &'a ColumnData<'a>,
    float_epsilon: f64,
    trim_trailing_space: bool,
) -> Result<(), FulgorError> {
    use chrono::Timelike;

    match value {
        ColumnData::U8(Some(value)) => {
            let n = canonical_numeric_i128(i128::from(*value), float_epsilon)?;
            row.push_num(n);
        }
        ColumnData::I16(Some(value)) => {
            let n = canonical_numeric_i128(i128::from(*value), float_epsilon)?;
            row.push_num(n);
        }
        ColumnData::I32(Some(value)) => {
            let n = canonical_numeric_i128(i128::from(*value), float_epsilon)?;
            row.push_num(n);
        }
        ColumnData::I64(Some(value)) => {
            let n = canonical_numeric_i128(i128::from(*value), float_epsilon)?;
            row.push_num(n);
        }
        ColumnData::Bit(Some(value)) => {
            let n = canonical_numeric_i128(if *value { 1 } else { 0 }, float_epsilon)?;
            row.push_num(n);
        }
        ColumnData::F32(Some(value)) => {
            let n = canonical_numeric(f64::from(*value), float_epsilon)?;
            row.push_num(n);
        }
        ColumnData::F64(Some(value)) => {
            let n = canonical_numeric(*value, float_epsilon)?;
            row.push_num(n);
        }
        ColumnData::String(Some(value)) => {
            let s_canon = canonicalize_str(value, trim_trailing_space);
            row.push_bytes(s_canon);
        }
        ColumnData::Numeric(Some(value)) => {
            let parsed = value.to_string().parse::<f64>().map_err(|_| {
                FulgorError::RuntimeError("Unsupported MSSQL numeric result".into())
            })?;
            let n = canonical_numeric(parsed, float_epsilon)?;
            row.push_num(n);
        }
        ColumnData::Date(Some(d)) => {
            let date = decode_date(d)
                .ok_or_else(|| FulgorError::RuntimeError("Invalid MSSQL Date".into()))?;
            let s = date.format("%Y-%m-%d").to_string();
            row.push_text(&s)?;
        }
        ColumnData::Time(Some(t)) => {
            let time = decode_time(t)
                .ok_or_else(|| FulgorError::RuntimeError("Invalid MSSQL Time".into()))?;
            let s = format_canonical_time(time.hour(), time.minute(), time.second());
            row.push_text(&s)?;
        }
        ColumnData::DateTime(Some(dt)) => {
            let datetime = decode_datetime(dt)
                .ok_or_else(|| FulgorError::RuntimeError("Invalid MSSQL DateTime".into()))?;
            let s = datetime.format("%Y-%m-%d %H:%M:%S").to_string();
            row.push_text(&s)?;
        }
        ColumnData::SmallDateTime(Some(sdt)) => {
            let datetime = decode_smalldatetime(sdt)
                .ok_or_else(|| FulgorError::RuntimeError("Invalid MSSQL SmallDateTime".into()))?;
            let s = datetime.format("%Y-%m-%d %H:%M:%S").to_string();
            row.push_text(&s)?;
        }
        ColumnData::DateTime2(Some(dt2)) => {
            let datetime = decode_datetime2(dt2)
                .ok_or_else(|| FulgorError::RuntimeError("Invalid MSSQL DateTime2".into()))?;
            let s = datetime.format("%Y-%m-%d %H:%M:%S").to_string();
            row.push_text(&s)?;
        }
        ColumnData::DateTimeOffset(Some(dto)) => {
            let datetime = decode_datetime_offset(dto)
                .ok_or_else(|| FulgorError::RuntimeError("Invalid MSSQL DateTimeOffset".into()))?;
            let s = datetime.format("%Y-%m-%d %H:%M:%S").to_string();
            row.push_text(&s)?;
        }
        ColumnData::Date(None)
        | ColumnData::Time(None)
        | ColumnData::DateTime(None)
        | ColumnData::SmallDateTime(None)
        | ColumnData::DateTime2(None)
        | ColumnData::DateTimeOffset(None) => {
            row.push_null();
        }
        ColumnData::Guid(Some(g)) => {
            row.push_text(&g.to_string())?;
        }
        ColumnData::Binary(Some(b)) => {
            let hex_str = encode_hex(b);
            row.push_text(&hex_str)?;
        }
        ColumnData::U8(None)
        | ColumnData::I16(None)
        | ColumnData::I32(None)
        | ColumnData::I64(None)
        | ColumnData::Bit(None)
        | ColumnData::F32(None)
        | ColumnData::F64(None)
        | ColumnData::String(None)
        | ColumnData::Numeric(None)
        | ColumnData::Guid(None)
        | ColumnData::Binary(None) => {
            row.push_null();
        }
        _ => {
            return Err(FulgorError::RuntimeError(
                "Unsupported MSSQL result type".into(),
            ))
        }
    }
    Ok(())
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(s, "{:02x}", b);
    }
    s
}

fn from_days(days: i64, start_year: i32) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::from_ymd_opt(start_year, 1, 1)?
        .checked_add_signed(chrono::Duration::days(days))
}

fn from_sec_fragments(sec_fragments: i64) -> Option<chrono::NaiveTime> {
    let nanos = sec_fragments.checked_mul(1_000_000_000)? / 300;
    let secs = (nanos / 1_000_000_000) as u32;
    let sub_nanos = (nanos % 1_000_000_000) as u32;
    chrono::NaiveTime::from_hms_nano_opt(secs / 3600, (secs % 3600) / 60, secs % 60, sub_nanos)
}

fn from_mins(mins: u32) -> Option<chrono::NaiveTime> {
    chrono::NaiveTime::from_num_seconds_from_midnight_opt(mins.saturating_mul(60), 0)
}

fn decode_date(date: &tiberius::time::Date) -> Option<chrono::NaiveDate> {
    from_days(date.days() as i64, 1)
}

fn decode_time(time: &tiberius::time::Time) -> Option<chrono::NaiveTime> {
    let factor = 10i64.checked_pow(9_u32.saturating_sub(time.scale() as u32))?;
    let nanos = (time.increments() as i64).checked_mul(factor)?;
    let secs = (nanos / 1_000_000_000) as u32;
    let sub_nanos = (nanos % 1_000_000_000) as u32;
    chrono::NaiveTime::from_hms_nano_opt(secs / 3600, (secs % 3600) / 60, secs % 60, sub_nanos)
}

fn decode_datetime(dt: &tiberius::time::DateTime) -> Option<chrono::NaiveDateTime> {
    let d = from_days(dt.days() as i64, 1900)?;
    let t = from_sec_fragments(dt.seconds_fragments() as i64)?;
    Some(chrono::NaiveDateTime::new(d, t))
}

fn decode_smalldatetime(sdt: &tiberius::time::SmallDateTime) -> Option<chrono::NaiveDateTime> {
    let d = from_days(sdt.days() as i64, 1900)?;
    let t = from_mins(sdt.seconds_fragments() as u32)?;
    Some(chrono::NaiveDateTime::new(d, t))
}

fn decode_datetime2(dt2: &tiberius::time::DateTime2) -> Option<chrono::NaiveDateTime> {
    let d = from_days(dt2.date().days() as i64, 1)?;
    let t = decode_time(&dt2.time())?;
    Some(chrono::NaiveDateTime::new(d, t))
}

fn decode_datetime_offset(dto: &tiberius::time::DateTimeOffset) -> Option<chrono::NaiveDateTime> {
    let dt = decode_datetime2(&dto.datetime2())?;
    let offset = chrono::Duration::minutes(dto.offset() as i64);
    dt.checked_sub_signed(offset)
}

fn value_preview<'a>(value: &'a ColumnData<'a>) -> String {
    use chrono::Timelike;

    match value {
        ColumnData::U8(Some(value)) => value.to_string(),
        ColumnData::I16(Some(value)) => value.to_string(),
        ColumnData::I32(Some(value)) => value.to_string(),
        ColumnData::I64(Some(value)) => value.to_string(),
        ColumnData::Bit(Some(value)) => (if *value { 1 } else { 0 }).to_string(),
        ColumnData::F32(Some(value)) => format!("{value:.4}"),
        ColumnData::F64(Some(value)) => format!("{value:.4}"),
        ColumnData::String(Some(value)) => value.to_string(),
        ColumnData::Numeric(Some(value)) => value.to_string(),
        ColumnData::Guid(Some(g)) => g.to_string(),
        ColumnData::Binary(Some(b)) => encode_hex(b),
        ColumnData::Date(Some(d)) => decode_date(d)
            .map(|v| v.format("%Y-%m-%d").to_string())
            .unwrap_or_else(|| "NULL".to_string()),
        ColumnData::Time(Some(t)) => decode_time(t)
            .map(|v| format_canonical_time(v.hour(), v.minute(), v.second()))
            .unwrap_or_else(|| "NULL".to_string()),
        ColumnData::DateTime(Some(dt)) => decode_datetime(dt)
            .map(|v| v.format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_else(|| "NULL".to_string()),
        ColumnData::SmallDateTime(Some(sdt)) => decode_smalldatetime(sdt)
            .map(|v| v.format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_else(|| "NULL".to_string()),
        ColumnData::DateTime2(Some(dt2)) => decode_datetime2(dt2)
            .map(|v| v.format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_else(|| "NULL".to_string()),
        ColumnData::DateTimeOffset(Some(dto)) => decode_datetime_offset(dto)
            .map(|v| v.format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_else(|| "NULL".to_string()),
        ColumnData::Date(None)
        | ColumnData::Time(None)
        | ColumnData::DateTime(None)
        | ColumnData::SmallDateTime(None)
        | ColumnData::DateTime2(None)
        | ColumnData::DateTimeOffset(None) => "NULL".to_string(),
        ColumnData::U8(None)
        | ColumnData::I16(None)
        | ColumnData::I32(None)
        | ColumnData::I64(None)
        | ColumnData::Bit(None)
        | ColumnData::F32(None)
        | ColumnData::F64(None)
        | ColumnData::String(None)
        | ColumnData::Numeric(None)
        | ColumnData::Guid(None)
        | ColumnData::Binary(None) => "NULL".to_string(),
        _ => "<unsupported>".to_string(),
    }
}

fn map_mssql_error(e: &tiberius::error::Error) -> FulgorError {
    if let Some(code) = e.code() {
        if code == 1222 {
            return FulgorError::Timeout(2000);
        }
    }
    FulgorError::RuntimeError(e.to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn wide_row_600_bytes_hashes_without_error() {
        let value = "x".repeat(600);
        let data = ColumnData::String(Some(Cow::Borrowed(value.as_str())));
        let mut row = FastRowBuffer::new();

        let result = push_value(&mut row, &data, 1e-6, true);
        assert!(result.is_ok());
        let hash = row.finish();
        assert_ne!(hash, 0);
    }

    #[test]
    fn schema_namespace_rejects_sql_identifier_injection() {
        let result = validate_schema_namespace("safe]; DROP SCHEMA dbo;--");
        assert!(matches!(result, Err(FulgorError::SecurityViolation(_))));
    }

    #[test]
    fn test_split_go_batches_cases() {
        let script = "
        CREATE TABLE t1 (id INT, note NVARCHAR(100));
        GO
        INSERT INTO t1 VALUES (1, N'Hello; World');
        go -- with comment
        INSERT INTO t1 VALUES (2, N'Repeated');
        GO 3
        SELECT * FROM t1;
        ";

        let batches = split_go_batches(script).expect("valid batches");
        assert_eq!(batches.len(), 6);
        assert!(batches[0].contains("CREATE TABLE t1"));
        assert!(batches[1].contains("INSERT INTO t1 VALUES (1, N'Hello; World')"));
        assert!(batches[2].contains("INSERT INTO t1 VALUES (2, N'Repeated')"));
        assert!(batches[3].contains("INSERT INTO t1 VALUES (2, N'Repeated')"));
        assert!(batches[4].contains("INSERT INTO t1 VALUES (2, N'Repeated')"));
        assert!(batches[5].contains("SELECT * FROM t1;"));
    }

    #[test]
    fn test_split_go_preserves_semicolon_inside_single_batch() {
        let script = "INSERT INTO test VALUES (1, N'A;B;C');";
        let batches = split_go_batches(script).expect("valid batch");
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0], "INSERT INTO test VALUES (1, N'A;B;C');");
    }

    #[test]
    fn test_parse_go_line_ignores_non_go() {
        assert_eq!(parse_go_line("SELECT * FROM GOTO_TABLE;"), None);
        assert_eq!(parse_go_line("GO"), Some(1));
        assert_eq!(parse_go_line("go   -- comment"), Some(1));
        assert_eq!(parse_go_line("GO 5"), Some(5));
        assert_eq!(parse_go_line("GO 150"), Some(100));
    }

    #[test]
    fn test_temporal_decoders() {
        let expected_date = chrono::NaiveDate::from_ymd_opt(2006, 7, 23).unwrap();
        let base_date = chrono::NaiveDate::from_ymd_opt(1, 1, 1).unwrap();
        let days = expected_date.signed_duration_since(base_date).num_days() as u32;
        let date_col = tiberius::time::Date::new(days);
        assert_eq!(decode_date(&date_col), Some(expected_date));

        let time_col = tiberius::time::Time::new((14 * 3600 + 30 * 60 + 15) * 100, 2);
        assert_eq!(
            decode_time(&time_col),
            chrono::NaiveTime::from_hms_opt(14, 30, 15)
        );

        let base_1900 = chrono::NaiveDate::from_ymd_opt(1900, 1, 1).unwrap();
        let days_1900 = expected_date.signed_duration_since(base_1900).num_days() as u16;
        let sdt_col = tiberius::time::SmallDateTime::new(days_1900, 14 * 60 + 30);
        assert_eq!(
            decode_smalldatetime(&sdt_col),
            Some(chrono::NaiveDateTime::new(
                expected_date,
                chrono::NaiveTime::from_hms_opt(14, 30, 0).unwrap()
            ))
        );

        let dt2 = tiberius::time::DateTime2::new(date_col, time_col);
        let dto = tiberius::time::DateTimeOffset::new(dt2, 7 * 60);
        assert_eq!(
            decode_datetime_offset(&dto),
            Some(chrono::NaiveDateTime::new(
                expected_date,
                chrono::NaiveTime::from_hms_opt(7, 30, 15).unwrap()
            ))
        );
    }
}
