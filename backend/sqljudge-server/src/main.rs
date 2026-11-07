//! # SQL Judge Server Binary

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use fulgor_ast::verify_and_rewrite;
use fulgor_core::Verdict;
use fulgor_judge::execute_sandbox;
use sqljudge_server::create_app;
use sqljudge_server::security::RateLimiter;
use sqljudge_server::state::{AppState, SubmissionEvent, SubmissionJob};
use std::net::SocketAddr;
use tokio::sync::broadcast;
use tracing::info;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    info!("Initializing SQL Judge Server (Powered by Fulgor Engine v1.0)...");

    let (job_tx, job_rx) = flume::bounded::<SubmissionJob>(10_000);
    let (event_tx, _) = broadcast::channel::<SubmissionEvent>(10_000);

    let state = AppState::new(job_tx, event_tx.clone());

    // Spawn 4 in-process judge workers
    for worker_id in 0..4 {
        let rx = job_rx.clone();
        let events = event_tx.clone();
        let limiter = state.rate_limiter.clone();
        tokio::spawn(async move {
            run_worker_loop(worker_id, rx, events, limiter).await;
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

        // Test dataset
        let dataset = fulgor_core::DatasetSpec {
            id: 1,
            problem_id: job.problem.id,
            dialect: job.dialect,
            schema_namespace: "sample".to_string(),
            is_public: true,
            weight_score: 100,
            ddl_script:
                "CREATE TABLE Employees (id INTEGER PRIMARY KEY, name TEXT, Department TEXT);"
                    .to_string(),
            seed_script:
                "INSERT INTO Employees VALUES (1, 'Alice', 'Engineering'), (2, 'Bob', 'HR');"
                    .to_string(),
            expected_columns: vec![
                "id".to_string(),
                "name".to_string(),
                "Department".to_string(),
            ],
            expected_row_count: 1,
            expected_hashes: vec![],
            expected_preview: Some(vec![vec![
                "1".to_string(),
                "Alice".to_string(),
                "Engineering".to_string(),
            ]]),
        };

        match verify_and_rewrite(&job.source_code, &job.problem, job.dialect, "sample") {
            Ok((verified_sql, _)) => {
                match execute_sandbox(verified_sql, job.problem, dataset).await {
                    Ok(output) => {
                        let _ = event_tx.send(SubmissionEvent {
                            submission_id: job.id,
                            verdict: output.verdict,
                            current_dataset: 1,
                            total_datasets: 1,
                            output: Some(output),
                        });
                    }
                    Err(_e) => {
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
