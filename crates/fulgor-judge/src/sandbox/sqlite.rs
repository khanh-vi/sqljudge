//! In-process in-memory SQLite sandbox runner.

use fulgor_ast::VerifiedSql;
use fulgor_core::{DatasetSpec, FulgorError, ProblemSpec, VerificationOutput};
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::types::ValueRef;
use rusqlite::Connection;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::diff::FastRowBuffer;
use crate::sandbox::script::CollectedResult;
use fulgor_core::{canonical_numeric, canonical_numeric_i128};

/// Executes a verified query inside an isolated in-memory SQLite sandbox, returning raw results.
pub async fn run_sqlite_sandbox_collected(
    verified_sql: VerifiedSql,
    problem: ProblemSpec,
    dataset: DatasetSpec,
) -> Result<CollectedResult, FulgorError> {
    tokio::task::spawn_blocking(move || {
        execute_sqlite_sync_collected(&verified_sql, &problem, &dataset)
    })
    .await
    .map_err(|e| FulgorError::InternalError(format!("Task spawn failure: {e}")))?
}

/// Executes a verified query inside an isolated in-memory SQLite sandbox.
pub async fn run_sqlite_sandbox(
    verified_sql: VerifiedSql,
    problem: ProblemSpec,
    dataset: DatasetSpec,
) -> Result<VerificationOutput, FulgorError> {
    let collected =
        run_sqlite_sandbox_collected(verified_sql, problem.clone(), dataset.clone()).await?;
    Ok(collected.into_verification_output(&problem, &dataset))
}

fn execute_sqlite_sync_collected(
    verified_sql: &VerifiedSql,
    problem: &ProblemSpec,
    dataset: &DatasetSpec,
) -> Result<CollectedResult, FulgorError> {
    let start_time = Instant::now();
    let conn = Connection::open_in_memory()
        .map_err(|e| FulgorError::RuntimeError(format!("Failed to open SQLite memory DB: {e}")))?;

    // 2. Initialize schema & seed datasets (trusted code, before authorizer)
    conn.execute_batch(&dataset.ddl_script)
        .map_err(|e| FulgorError::RuntimeError(format!("DDL execution error: {e}")))?;
    conn.execute_batch(&dataset.seed_script)
        .map_err(|e| FulgorError::RuntimeError(format!("Seed data execution error: {e}")))?;

    conn.authorizer(Some(|ctx: AuthContext<'_>| match ctx.action {
        AuthAction::Attach { .. } | AuthAction::Pragma { .. } | AuthAction::Detach { .. } => {
            Authorization::Deny
        }
        _ => Authorization::Allow,
    }));

    // 4. Progress Handler for Hard Timeout Cancellation (< 1ms interrupt)
    let timed_out = Arc::new(AtomicBool::new(false));
    let timed_out_clone = Arc::clone(&timed_out);
    let deadline = start_time + Duration::from_millis(problem.time_limit_ms);

    conn.progress_handler(
        1000,
        Some(move || {
            if Instant::now() >= deadline {
                timed_out_clone.store(true, Ordering::Relaxed);
                true // Non-zero returns interrupt to SQLite VDBE
            } else {
                false
            }
        }),
    );

    // 5. Execute verified statement
    let sql_text = verified_sql.as_str();
    let mut stmt = match conn.prepare(sql_text) {
        Ok(s) => s,
        Err(e) => {
            if timed_out.load(Ordering::Relaxed) {
                return Err(FulgorError::Timeout(problem.time_limit_ms));
            }
            return Err(FulgorError::RuntimeError(format!(
                "Query preparation error: {e}"
            )));
        }
    };

    let actual_columns: Vec<String> = stmt.column_names().into_iter().map(String::from).collect();

    let mut actual_hashes = Vec::new();
    let mut actual_preview = if dataset.is_public {
        Some(Vec::new())
    } else {
        None
    };

    let mut rows = match stmt.query([]) {
        Ok(r) => r,
        Err(e) => {
            if timed_out.load(Ordering::Relaxed) {
                return Err(FulgorError::Timeout(problem.time_limit_ms));
            }
            return Err(FulgorError::RuntimeError(format!(
                "Query execution error: {e}"
            )));
        }
    };

    while let Some(row) = rows.next().map_err(|e| {
        if timed_out.load(Ordering::Relaxed) {
            FulgorError::Timeout(problem.time_limit_ms)
        } else {
            FulgorError::RuntimeError(format!("Row fetch error: {e}"))
        }
    })? {
        // Guard against memory exhaustion
        if actual_hashes.len() >= problem.max_rows_limit {
            return Err(FulgorError::OutputLimitExceeded(format!(
                "Output exceeded limit of {} rows",
                problem.max_rows_limit
            )));
        }

        let mut row_buf = FastRowBuffer::new();
        let col_count = actual_columns.len();

        let need_preview = actual_preview.as_ref().is_some_and(|p| p.len() < 20);
        let mut row_preview = if need_preview {
            Vec::with_capacity(col_count)
        } else {
            Vec::new()
        };

        for i in 0..col_count {
            let val = row
                .get_ref(i)
                .map_err(|e| FulgorError::RuntimeError(format!("Column retrieval error: {e}")))?;

            if need_preview {
                let display_val = match val {
                    ValueRef::Null => "NULL".to_string(),
                    ValueRef::Integer(v) => v.to_string(),
                    ValueRef::Real(v) => format!("{:.4}", v),
                    ValueRef::Text(v) => String::from_utf8_lossy(v).to_string(),
                    ValueRef::Blob(b) => hex::encode(b),
                };
                row_preview.push(display_val);
            }

            match val {
                ValueRef::Null => {
                    row_buf.push_null();
                }
                ValueRef::Integer(v) => {
                    let n = canonical_numeric_i128(v as i128, problem.float_epsilon)?;
                    row_buf.push_num(n);
                }
                ValueRef::Real(v) => {
                    let n = canonical_numeric(v, problem.float_epsilon)?;
                    row_buf.push_num(n);
                }
                ValueRef::Text(v) => {
                    let s = std::str::from_utf8(v).map_err(|e| {
                        FulgorError::RuntimeError(format!("Invalid UTF-8 in SQLite text: {e}"))
                    })?;
                    let s_canon = if problem.trim_trailing_space {
                        s.trim_end()
                    } else {
                        s
                    };
                    row_buf.push_text(s_canon)?;
                }
                ValueRef::Blob(b) => {
                    let h = hex::encode(b);
                    row_buf.push_text(&h)?;
                }
            }
        }

        if need_preview {
            if let Some(preview) = &mut actual_preview {
                preview.push(row_preview);
            }
        }
        actual_hashes.push(row_buf.finish());
    }

    let elapsed = start_time.elapsed().as_millis() as u64;
    let row_count = actual_hashes.len();

    Ok(CollectedResult {
        columns: actual_columns,
        row_count,
        hashes: actual_hashes,
        preview: actual_preview,
        execution_time_ms: elapsed,
    })
}

mod hex {
    pub fn encode(data: &[u8]) -> String {
        let mut s = String::with_capacity(data.len() * 2);
        for b in data {
            s.push_str(&format!("{:02x}", b));
        }
        s
    }
}
