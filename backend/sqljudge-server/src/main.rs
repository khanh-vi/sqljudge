//! # SQL Judge Server Binary

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use fulgor_ast::verify_and_rewrite;
use fulgor_core::{Dialect, FulgorError, Verdict};
use fulgor_judge::execute_sandbox;
use sqljudge_server::create_app;
use sqljudge_server::security::RateLimiter;
use sqljudge_server::state::{AppState, SubmissionEvent, SubmissionJob};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::{broadcast, Semaphore};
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
        let events = event_tx.clone();
        let limiter = state.rate_limiter.clone();
        let mssql_semaphore = Arc::clone(&state.mssql_semaphore);
        tokio::spawn(async move {
            run_worker_loop(worker_id, rx, events, limiter, mssql_semaphore).await;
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
    event_tx: broadcast::Sender<SubmissionEvent>,
    rate_limiter: RateLimiter,
    mssql_semaphore: Arc<Semaphore>,
) {
    info!("Fulgor Judge Worker #{} started", worker_id);

    while let Ok(job) = job_rx.recv_async().await {
        let _ = event_tx.send(SubmissionEvent {
            submission_id: job.id,
            verdict: Verdict::Judging,
            current_dataset: 1,
            total_datasets: 1,
            output: None,
        });

        let namespace = sqljudge_server::fixtures::new_sandbox_namespace();
        let dataset = sqljudge_server::fixtures::sample_dataset(
            job.dialect,
            job.problem.id,
            job.problem.mode,
            &namespace,
        );

        match verify_and_rewrite(&job.source_code, &job.problem, job.dialect, &namespace) {
            Ok((verified_sql, _)) => {
                let execution = match job.dialect {
                    Dialect::Mssql if sqljudge_server::mssql_judge_enabled() => {
                        match std::env::var("MSSQL_CONNECTION_STRING") {
                            Ok(connection_string) => {
                                match Arc::clone(&mssql_semaphore).acquire_owned().await {
                                    Ok(_permit) => {
                                        fulgor_judge::sandbox::mssql::run_mssql_sandbox(
                                            verified_sql,
                                            job.problem,
                                            dataset,
                                            &connection_string,
                                        )
                                        .await
                                    }
                                    Err(_) => Err(FulgorError::ConfigurationError(
                                        "MSSQL sandbox execution limit is unavailable".to_string(),
                                    )),
                                }
                            }
                            Err(_) => Err(FulgorError::ConfigurationError(
                                "MSSQL sandbox connection is not configured".to_string(),
                            )),
                        }
                    }
                    Dialect::Mssql => Err(FulgorError::ConfigurationError(
                        "MSSQL judging is disabled".to_string(),
                    )),
                    _ => execute_sandbox(verified_sql, job.problem, dataset).await,
                };

                match execution {
                    Ok(output) => {
                        let _ = event_tx.send(SubmissionEvent {
                            submission_id: job.id,
                            verdict: output.verdict,
                            current_dataset: 1,
                            total_datasets: 1,
                            output: Some(output),
                        });
                    }
                    Err(_error) => {
                        let _ = event_tx.send(SubmissionEvent {
                            submission_id: job.id,
                            verdict: Verdict::RuntimeError,
                            current_dataset: 1,
                            total_datasets: 1,
                            output: None,
                        });
                    }
                }
            }
            Err(_) => {
                let _ = event_tx.send(SubmissionEvent {
                    submission_id: job.id,
                    verdict: Verdict::SyntaxError,
                    current_dataset: 1,
                    total_datasets: 1,
                    output: None,
                });
            }
        }

        // Release in-flight judging semaphore for user
        rate_limiter.release_judging(job.user_id);
    }
}
