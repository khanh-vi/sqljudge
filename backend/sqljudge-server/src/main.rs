//! # SQL Judge Server Binary

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use fulgor_ast::verify_and_rewrite;
use fulgor_core::{Dialect, Verdict};
use fulgor_judge::{execute_sandbox, DatasetScripts, RefKey};
use sqljudge_server::create_app;
use sqljudge_server::state::{AppState, SubmissionEvent, SubmissionJob};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::broadcast;
use tracing::info;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    sqljudge_server::auth::jwt::validate_jwt_secret()
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidInput, error))?;
    let initial_admin_password = std::env::var("INITIAL_ADMIN_PASSWORD").map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "INITIAL_ADMIN_PASSWORD is not configured",
        )
    })?;
    if initial_admin_password.len() < 16 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "INITIAL_ADMIN_PASSWORD must contain at least 16 bytes",
        )
        .into());
    }
    drop(initial_admin_password);
    info!("Initializing SQL Judge Server (Powered by Fulgor Engine v1.0)...");

    let (job_tx, job_rx) = flume::bounded::<SubmissionJob>(10_000);
    let (event_tx, _) = broadcast::channel::<SubmissionEvent>(10_000);

    let state = AppState::new(job_tx, event_tx.clone());

    let worker_count = std::env::var("JUDGE_WORKERS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(4)
        .clamp(1, 64);
    for worker_id in 0..worker_count {
        let rx = job_rx.clone();
        let state_clone = state.clone();
        tokio::spawn(async move {
            run_worker_loop(worker_id, rx, state_clone).await;
        });
    }

    let app = create_app(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    info!("SQL Judge API listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}

async fn run_worker_loop(
    worker_id: usize,
    job_rx: flume::Receiver<SubmissionJob>,
    state: AppState,
) {
    info!("Fulgor Judge Worker #{} started", worker_id);

    while let Ok(job) = job_rx.recv_async().await {
        let _ = state.event_broadcaster.send(SubmissionEvent {
            submission_id: job.id,
            verdict: Verdict::Judging,
            current_dataset: 1,
            total_datasets: 1,
            output: None,
        });

        let namespace = sqljudge_server::fixtures::new_sandbox_namespace();
        let mut dataset = sqljudge_server::fixtures::sample_dataset(
            job.dialect,
            job.problem.id,
            job.problem.mode,
            &namespace,
        );

        let scripts = DatasetScripts::from_dataset(&dataset);
        let ref_key = RefKey::new(job.problem.id, job.dialect, dataset.id, &scripts);

        let cached_ref = {
            let cache = sqljudge_server::state::read_lock(&state.reference_cache);
            cache.get(&ref_key).cloned()
        };

        let ref_output = match cached_ref {
            Some(ro) => Some(ro),
            None => {
                if job
                    .problem
                    .solution_queries
                    .contains_key(job.dialect.as_str())
                    || job.problem.solution_queries.contains_key("default")
                {
                    match fulgor_judge::generate_reference(
                        &job.problem,
                        job.dialect,
                        &scripts,
                        dataset.id,
                        &state.endpoints,
                    )
                    .await
                    {
                        Ok(ro) => {
                            let mut cache =
                                sqljudge_server::state::write_lock(&state.reference_cache);
                            cache.insert(ref_key, ro.clone());
                            Some(ro)
                        }
                        Err(err) => {
                            tracing::warn!(
                                "Failed to generate reference for problem {}: {:?}",
                                job.problem.id,
                                err
                            );
                            None
                        }
                    }
                } else {
                    None
                }
            }
        };

        if let Some(ro) = ref_output {
            dataset.expected_columns = ro.columns;
            dataset.expected_row_count = ro.row_count;
            dataset.expected_hashes = ro.hashes;
            dataset.expected_preview = ro.preview;
        }

        let (final_verdict, final_score, exec_time, output_opt) =
            match verify_and_rewrite(&job.source_code, &job.problem, job.dialect, &namespace) {
                Ok((verified_sql, _)) => {
                    let _permit = if job.dialect == Dialect::Mssql {
                        Some(Arc::clone(&state.mssql_semaphore).acquire_owned().await)
                    } else {
                        None
                    };

                    match execute_sandbox(
                        verified_sql,
                        job.problem.clone(),
                        dataset,
                        &state.endpoints,
                    )
                    .await
                    {
                        Ok(output) => {
                            let verdict = output.verdict;
                            let score = if verdict == Verdict::Accepted { 100 } else { 0 };
                            let time_ms = output.execution_time_ms;
                            (verdict, score, Some(time_ms), Some(output))
                        }
                        Err(err) => {
                            let verdict = fulgor_core::verdict_for(&err);
                            (verdict, 0, None, None)
                        }
                    }
                }
                Err(err) => {
                    let verdict = fulgor_core::verdict_for(&err);
                    (verdict, 0, None, None)
                }
            };

        {
            let mut subs = sqljudge_server::state::write_lock(&state.submissions);
            if let Some(sub) = subs.iter_mut().find(|s| s.id == job.id) {
                sub.verdict = final_verdict;
                sub.score = final_score;
                if final_verdict == Verdict::Accepted {
                    sub.passed_test_count = 1;
                }
                sub.execution_time_ms = exec_time;
            }
        }

        let _ = state.event_broadcaster.send(SubmissionEvent {
            submission_id: job.id,
            verdict: final_verdict,
            current_dataset: if final_verdict == Verdict::Accepted {
                1
            } else {
                0
            },
            total_datasets: 1,
            output: output_opt,
        });

        // Release in-flight judging semaphore for user
        state.rate_limiter.release_judging(job.user_id);
    }
}
