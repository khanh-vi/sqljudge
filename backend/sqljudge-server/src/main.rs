//! # Fulgor Server
//!
//! Production Axum Web API layer, in-memory MPMC job queue, and
//! real-time Server-Sent Events (SSE) broadcaster.

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use axum::{
    extract::{Path, State},
    response::sse::{Event, KeepAlive, Sse},
    response::Json,
    routing::{get, post},
    Router,
};
use fulgor_ast::verify_and_rewrite;
use fulgor_core::{Dialect, ProblemSpec, Verdict, VerificationOutput};
use fulgor_judge::execute_sandbox;
use futures_util::stream::Stream;
use serde::{Deserialize, Serialize};

use std::convert::Infallible;
use std::net::SocketAddr;

use std::time::Duration;
use tokio::sync::broadcast;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing::info;

/// Submission request payload.
#[derive(Debug, Deserialize)]
pub struct SubmitRequest {
    pub problem_id: i64,
    pub dialect: String,
    pub source_code: String,
}

/// Submission response payload.
#[derive(Debug, Serialize)]
pub struct SubmitResponse {
    pub submission_id: i64,
    pub verdict: Verdict,
    pub message: Option<String>,
}

/// Real-time submission event broadcast to clients via SSE.
#[derive(Debug, Clone, Serialize)]
pub struct SubmissionEvent {
    pub submission_id: i64,
    pub verdict: Verdict,
    pub current_dataset: usize,
    pub total_datasets: usize,
    pub output: Option<VerificationOutput>,
}

/// Job descriptor queued to judge workers.
#[derive(Debug)]
pub struct SubmissionJob {
    pub id: i64,
    pub problem: ProblemSpec,
    pub dialect: Dialect,
    pub source_code: String,
}

/// Shared application state.
#[derive(Clone, Debug)]
pub struct AppState {
    pub job_sender: flume::Sender<SubmissionJob>,
    pub event_broadcaster: broadcast::Sender<SubmissionEvent>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    info!("Initializing Fulgor Server...");

    let (job_tx, job_rx) = flume::bounded::<SubmissionJob>(10_000);
    let (event_tx, _) = broadcast::channel::<SubmissionEvent>(10_000);

    let state = AppState {
        job_sender: job_tx,
        event_broadcaster: event_tx.clone(),
    };

    // Spawn 4 in-process judge workers
    for worker_id in 0..4 {
        let rx = job_rx.clone();
        let events = event_tx.clone();
        tokio::spawn(async move {
            run_worker_loop(worker_id, rx, events).await;
        });
    }

    let app = Router::new()
        .route("/health", get(health_check))
        .route("/api/v1/submissions", post(submit_solution))
        .route("/api/v1/submissions/:id/stream", get(stream_verdicts))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    info!("Fulgor listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

async fn health_check() -> &'static str {
    "OK"
}

async fn submit_solution(
    State(state): State<AppState>,
    Json(payload): Json<SubmitRequest>,
) -> Result<Json<SubmitResponse>, (axum::http::StatusCode, String)> {
    let dialect = payload
        .dialect
        .parse::<Dialect>()
        .map_err(|e| (axum::http::StatusCode::BAD_REQUEST, e.to_string()))?;

    // Create problem spec (in production, loaded from database)
    let problem = ProblemSpec {
        id: payload.problem_id,
        allowed_tables: vec!["Employees".to_string(), "Departments".to_string()],
        ..Default::default()
    };

    // Pre-flight validation on HTTP thread (< 25 microseconds)
    let (_, _) = verify_and_rewrite(&payload.source_code, &problem, dialect, "preview")
        .map_err(|e| (axum::http::StatusCode::BAD_REQUEST, e.to_string()))?;

    let submission_id = chrono::Utc::now().timestamp_millis();

    let job = SubmissionJob {
        id: submission_id,
        problem,
        dialect,
        source_code: payload.source_code,
    };

    state
        .job_sender
        .send_async(job)
        .await
        .map_err(|e| (axum::http::StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(SubmitResponse {
        submission_id,
        verdict: Verdict::Pending,
        message: None,
    }))
}

async fn stream_verdicts(
    Path(id): Path<i64>,
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let mut rx = state.event_broadcaster.subscribe();

    let stream = async_stream::stream! {
        while let Ok(event) = rx.recv().await {
            if event.submission_id == id {
                let json = serde_json::to_string(&event).unwrap_or_default();
                yield Ok(Event::default().data(json));

                if event.verdict.is_final() {
                    break;
                }
            }
        }
    };

    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

async fn run_worker_loop(
    worker_id: usize,
    job_rx: flume::Receiver<SubmissionJob>,
    event_tx: broadcast::Sender<SubmissionEvent>,
) {
    info!("Worker #{} started", worker_id);

    while let Ok(job) = job_rx.recv_async().await {
        let _ = event_tx.send(SubmissionEvent {
            submission_id: job.id,
            verdict: Verdict::Judging,
            current_dataset: 1,
            total_datasets: 1,
            output: None,
        });

        // Execute against mock dataset
        let dataset = fulgor_core::DatasetSpec {
            id: 1,
            problem_id: job.problem.id,
            dialect: job.dialect,
            schema_namespace: "sample".to_string(),
            is_public: true,
            weight_score: 100,
            ddl_script: "CREATE TABLE Employees (id INTEGER PRIMARY KEY, name TEXT);".to_string(),
            seed_script: "INSERT INTO Employees VALUES (1, 'Alice');".to_string(),
            expected_columns: vec!["id".to_string(), "name".to_string()],
            expected_row_count: 1,
            expected_hashes: vec![],
            expected_preview: None,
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
    }
}
