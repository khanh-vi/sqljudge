//! # SQL Judge Server Binary

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use fulgor_ast::verify_and_rewrite;
use fulgor_core::{Dialect, ResultSetDiff, Verdict, VerificationOutput};
use fulgor_judge::{execute_sandbox, Janitor};
use sqljudge_server::create_app;
use sqljudge_server::db::Database;
use sqljudge_server::diff_builder::build_result_set_diff;
use sqljudge_server::models::ProblemDatasetRecord;
use sqljudge_server::problem_bank;
use sqljudge_server::sandbox_gate::SandboxKind;
use sqljudge_server::state::{write_lock, AppState, SubmissionEvent, SubmissionJob};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::broadcast;
use tracing::{info, warn};

async fn shutdown_signal() {
    if let Err(err) = tokio::signal::ctrl_c().await {
        warn!("Failed to install Ctrl+C handler: {err}");
    }
    info!("Shutdown signal received; draining active HTTP requests...");
}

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

    info!("Initializing SQL Judge Server (Powered by Fulgor Engine v1.0)...");

    let db = match std::env::var("DATABASE_URL") {
        Ok(url) if !url.trim().is_empty() => {
            info!("Connecting to PostgreSQL persistence database...");
            let db = Database::connect(&url)
                .map_err(|e| std::io::Error::other(format!("PostgreSQL config error: {e}")))?;
            db.ensure_schema_and_seed(&initial_admin_password)
                .await
                .map_err(|e| std::io::Error::other(format!("PostgreSQL migration error: {e}")))?;
            info!("PostgreSQL persistence ready.");
            Some(db)
        }
        _ => {
            warn!("DATABASE_URL is unset; running with in-memory ephemeral stores.");
            None
        }
    };
    drop(initial_admin_password);

    let (job_tx, job_rx) = flume::bounded::<SubmissionJob>(10_000);
    let (event_tx, _) = broadcast::channel::<SubmissionEvent>(10_000);

    let state = AppState::with_database(job_tx, event_tx.clone(), db);

    // Problem bank: a broken bank stops startup so a bad deploy never goes live.
    if let Some(dir) = problem_bank::resolve_dir().map_err(std::io::Error::other)? {
        let er_bank =
            sqljudge_server::er_problems::load_bank(&dir).map_err(std::io::Error::other)?;
        sqljudge_server::er_problems::install_bank(&state, er_bank)
            .await
            .map_err(std::io::Error::other)?;
        let bank = problem_bank::load(&dir).map_err(std::io::Error::other)?;
        problem_bank::install(&state, &bank)
            .await
            .map_err(std::io::Error::other)?;
        info!(
            "Problem bank loaded from {}: {} environments, {} problems.",
            dir.display(),
            bank.environments.len(),
            bank.problems.len()
        );
    } else {
        info!("No problem-bank directory found; skipping problem bank import.");
    }

    let janitor_handle = Janitor::default().spawn(Arc::clone(&state.endpoints));
    let warmup_handles = sqljudge_server::warmup::spawn_all(state.db.clone(), &state.warmup_state);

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
    .with_graceful_shutdown(shutdown_signal())
    .await?;

    janitor_handle.abort();
    for handle in warmup_handles {
        handle.abort();
    }
    Ok(())
}

struct JudgingGuard<'a> {
    rate_limiter: &'a sqljudge_server::security::RateLimiter,
    user_id: i64,
}

impl<'a> Drop for JudgingGuard<'a> {
    fn drop(&mut self) {
        self.rate_limiter.release_judging(self.user_id);
    }
}
struct HeartbeatGuard(tokio::task::JoinHandle<()>);

impl Drop for HeartbeatGuard {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn start_heartbeat(db: Database, id: i64, generation: i64) -> HeartbeatGuard {
    HeartbeatGuard(tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(15));
        interval.tick().await;
        loop {
            interval.tick().await;
            match db.renew_submission_claim(id, generation).await {
                Ok(true) => {}
                Ok(false) => break,
                Err(err) => warn!("Failed to renew claim for submission {id}: {err}"),
            }
        }
    }))
}

async fn load_claimed_job(state: &AppState, id: i64) -> Result<SubmissionJob, String> {
    let db = state
        .db
        .as_ref()
        .ok_or_else(|| "Persistence is unavailable".to_string())?;
    let submission = db
        .get_submission_by_id(id)
        .await?
        .ok_or_else(|| format!("Submission {id} no longer exists"))?;
    let problem_record = db
        .get_problem_by_id(submission.problem_id)
        .await?
        .ok_or_else(|| format!("Problem {} no longer exists", submission.problem_id))?;
    Ok(SubmissionJob {
        id,
        user_id: submission.user_id,
        contest_id: submission.contest_id,
        problem: problem_record.to_problem_spec(),
        problem_record,
        dialect: submission.dialect,
        source_code: submission.source_code,
        submitted_at: submission.created_at,
    })
}

async fn run_worker_loop(
    worker_id: usize,
    job_rx: flume::Receiver<SubmissionJob>,
    state: AppState,
) {
    info!("Fulgor Judge Worker #{} started", worker_id);

    let mut recovery_tick = tokio::time::interval(std::time::Duration::from_secs(5));
    'worker: loop {
        let queued = tokio::select! {
            result = job_rx.recv_async() => match result {
                Ok(job) => Some(job),
                Err(_) => break,
            },
            _ = recovery_tick.tick(), if state.db.is_some() => None,
        };
        let (job, generation, _heartbeat) = if let Some(db) = &state.db {
            let requested_id = queued.as_ref().map(|job| job.id);
            let (id, generation) = match db.claim_submission(requested_id).await {
                Ok(Some(claim)) => claim,
                Ok(None) => continue,
                Err(err) => {
                    warn!("Failed to claim submission: {err}");
                    continue;
                }
            };
            if requested_id.is_none() {
                recovery_tick.reset_immediately();
            }
            let heartbeat = start_heartbeat(db.clone(), id, generation);
            let job = match queued {
                Some(job) => job,
                None => match load_claimed_job(&state, id).await {
                    Ok(job) => job,
                    Err(err) => {
                        warn!("Failed to load claimed submission {id}: {err}");
                        continue;
                    }
                },
            };
            (job, Some(generation), Some(heartbeat))
        } else if let Some(job) = queued {
            (job, None, None)
        } else {
            continue;
        };
        let _judging_guard = JudgingGuard {
            rate_limiter: &state.rate_limiter,
            user_id: job.user_id,
        };
        let datasets = match state
            .load_datasets_for_problem(job.problem_record.environment_id, job.dialect)
            .await
        {
            Ok(list) if !list.is_empty() => list,
            _ => {
                let ns = sqljudge_server::fixtures::new_sandbox_namespace();
                let sample = sqljudge_server::fixtures::sample_dataset(
                    job.dialect,
                    job.problem.id,
                    job.problem.mode,
                    &ns,
                );
                vec![ProblemDatasetRecord {
                    id: sample.id,
                    environment_id: job.problem_record.environment_id,
                    dialect: job.dialect,
                    dataset_name: "Public Test #1".to_string(),
                    schema_namespace: ns,
                    is_public: true,
                    weight_score: 100,
                    ddl_script: sample.ddl_script,
                    seed_script: sample.seed_script,
                }]
            }
        };

        let total_datasets = datasets.len();
        let _ = state.event_broadcaster.send(SubmissionEvent {
            submission_id: job.id,
            result_hidden: false,
            contest_id: job.contest_id,
            verdict: Verdict::Judging,
            current_dataset: 0,
            total_datasets,
            score: None,
            output: None,
            diff: None,
            message: Some("Evaluating query across configured datasets...".to_string()),
        });

        let mut passed_count = 0usize;
        let mut total_score = 0i32;
        let mut max_exec_ms = 0u64;
        let mut first_failure_verdict: Option<Verdict> = None;
        let mut failed_dataset_id: Option<i64> = None;
        let mut first_error_message: Option<String> = None;
        let mut public_diff: Option<ResultSetDiff> = None;
        let mut last_output: Option<VerificationOutput> = None;

        for (idx, ds_rec) in datasets.iter().enumerate() {
            let current_num = idx + 1;
            let _ = state.event_broadcaster.send(SubmissionEvent {
                submission_id: job.id,
                result_hidden: false,
                contest_id: job.contest_id,
                verdict: Verdict::Judging,
                current_dataset: current_num,
                total_datasets,
                score: None,
                output: None,
                diff: None,
                message: Some(format!("Running dataset: {}", ds_rec.dataset_name)),
            });

            let runtime_ns = sqljudge_server::fixtures::new_sandbox_namespace();
            let dataset_spec = match state
                .prepare_dataset_spec(&job.problem, ds_rec, &runtime_ns)
                .await
            {
                Ok(spec) => spec,
                Err(err) => {
                    warn!(
                        "Failed to generate reference for problem {} dataset {}: {err}",
                        job.problem.id, ds_rec.id
                    );
                    first_failure_verdict = Some(Verdict::SystemError);
                    failed_dataset_id = Some(ds_rec.id);
                    first_error_message = Some(
                        "This problem is unavailable. Please contact your instructor.".to_string(),
                    );
                    passed_count = 0;
                    total_score = 0;
                    public_diff = None;
                    last_output = None;
                    break;
                }
            };

            let expected_cols = dataset_spec.expected_columns.clone();
            let expected_preview = dataset_spec.expected_preview.clone().unwrap_or_default();
            let expected_total_rows = dataset_spec.expected_row_count;

            let (ds_verdict, ds_exec_ms, ds_rows, ds_output, ds_err_msg) = match verify_and_rewrite(
                &job.source_code,
                &job.problem,
                job.dialect,
                &runtime_ns,
            ) {
                Ok((verified_sql, _)) => {
                    let gate_permit = if job.dialect == Dialect::Mssql {
                        let snap = state.sandbox_gate.snapshot();
                        if snap.active >= snap.capacity || snap.waiting > 0 {
                            let position = snap.waiting.saturating_add(1);
                            let _ = state.event_broadcaster.send(SubmissionEvent {
                                submission_id: job.id,
                                result_hidden: false,
                                contest_id: job.contest_id,
                                verdict: Verdict::Pending,
                                current_dataset: current_num,
                                total_datasets,
                                score: None,
                                output: None,
                                diff: None,
                                message: Some(format!(
                                    "Queued for sandbox (position {position}, queue depth {})",
                                    snap.waiting
                                )),
                            });
                        }
                        match state.sandbox_gate.acquire(SandboxKind::Judge, None).await {
                            Ok(permit) => Some(permit),
                            Err(rej) => {
                                warn!("Submission {} rejected by sandbox gate: {rej}", job.id);
                                None
                            }
                        }
                    } else {
                        None
                    };

                    if job.dialect == Dialect::Mssql && gate_permit.is_none() {
                        (
                            Verdict::SystemError,
                            0,
                            None,
                            None,
                            Some(
                                "Sandbox is temporarily busy; please retry your submission."
                                    .to_string(),
                            ),
                        )
                    } else {
                        let _permit = gate_permit;
                        match execute_sandbox(
                            verified_sql,
                            job.problem.clone(),
                            dataset_spec,
                            &state.endpoints,
                        )
                        .await
                        {
                            Ok(output) => {
                                let ms = output.execution_time_ms;
                                let rows = output.actual_row_count;
                                let v = output.verdict;
                                let msg = output.message.clone();
                                (v, ms, Some(rows), Some(output), msg)
                            }
                            Err(err) => {
                                let v = fulgor_core::verdict_for(&err);
                                (v, 0, None, None, Some(err.to_string()))
                            }
                        }
                    }
                }
                Err(err) => {
                    let v = fulgor_core::verdict_for(&err);
                    (v, 0, None, None, Some(err.to_string()))
                }
            };

            max_exec_ms = max_exec_ms.max(ds_exec_ms);

            let awarded = if ds_verdict == Verdict::Accepted {
                passed_count += 1;
                ds_rec.weight_score
            } else {
                if first_failure_verdict.is_none() {
                    first_failure_verdict = Some(ds_verdict);
                    failed_dataset_id = Some(ds_rec.id);
                    first_error_message = ds_err_msg.clone();
                }
                0
            };
            total_score += awarded;

            if ds_rec.is_public && public_diff.is_none() {
                if let Some(ref out) = ds_output {
                    public_diff = Some(build_result_set_diff(
                        &ds_rec.dataset_name,
                        true,
                        &job.problem,
                        &expected_cols,
                        &expected_preview,
                        expected_total_rows,
                        &out.actual_columns,
                        out.actual_preview.as_deref().unwrap_or(&[]),
                        out.actual_row_count,
                        out.verdict,
                    ));
                }
            }

            if ds_output.is_some() {
                last_output = ds_output;
            }

            if let (Some(db), Some(generation)) = (&state.db, generation) {
                match db
                    .insert_submission_test_result(
                        job.id, generation, ds_rec.id, ds_verdict, ds_exec_ms, ds_rows, awarded,
                    )
                    .await
                {
                    Ok(true) => {}
                    Ok(false) => continue 'worker,
                    Err(err) => {
                        warn!(
                            "Failed to record test result for submission {}: {err}",
                            job.id
                        );
                        continue 'worker;
                    }
                }
            }
        }

        let final_verdict = if passed_count == total_datasets && total_datasets > 0 {
            Verdict::Accepted
        } else {
            first_failure_verdict.unwrap_or(Verdict::WrongAnswer)
        };
        let final_score = if final_verdict == Verdict::Accepted {
            job.problem_record.total_points
        } else {
            total_score.min(job.problem_record.total_points)
        };

        if let (Some(db), Some(generation)) = (&state.db, generation) {
            match db
                .update_submission_verdict(
                    job.id,
                    generation,
                    final_verdict,
                    final_score,
                    passed_count,
                    total_datasets,
                    Some(max_exec_ms),
                    failed_dataset_id,
                    first_error_message.as_deref(),
                    public_diff.as_ref(),
                    job.problem.id,
                    job.user_id,
                )
                .await
            {
                Ok(true) => {}
                Ok(false) => continue 'worker,
                Err(err) => {
                    warn!(
                        "Failed to update DB verdict for submission {}: {err}",
                        job.id
                    );
                    continue 'worker;
                }
            }
        } else {
            {
                let mut subs = write_lock(&state.submissions);
                let first_ac = final_verdict == Verdict::Accepted
                    && !subs.iter().any(|s| {
                        s.id != job.id
                            && s.user_id == job.user_id
                            && s.problem_id == job.problem.id
                            && s.verdict == Verdict::Accepted
                    });
                if let Some(sub) = subs.iter_mut().find(|s| {
                    s.id == job.id && matches!(s.verdict, Verdict::Pending | Verdict::Judging)
                }) {
                    sub.verdict = final_verdict;
                    sub.score = final_score;
                    sub.passed_test_count = passed_count;
                    sub.total_test_count = total_datasets;
                    sub.execution_time_ms = Some(max_exec_ms);
                    sub.error_message = first_error_message.clone();
                    sub.diff_payload = public_diff.clone();
                    if final_verdict != Verdict::SystemError {
                        if let Some(user) = write_lock(&state.users).get_mut(&job.user_id) {
                            user.submission_count += 1;
                            user.solved_count += i32::from(first_ac);
                        }
                        if let Some(problem) = write_lock(&state.problems)
                            .values_mut()
                            .find(|p| p.id == job.problem.id)
                        {
                            problem.submission_count += 1;
                            problem.accepted_count += i32::from(final_verdict == Verdict::Accepted);
                        }
                    }
                }
            }
            if let Some(cid) = job.contest_id {
                if !sqljudge_server::routes::contests::is_excluded_from_standings(
                    &state,
                    cid,
                    job.user_id,
                )
                .await
                {
                    state
                        .record_contest_standing_in_memory(cid, job.user_id)
                        .await;
                }
            }
        }

        let _ = state.event_broadcaster.send(SubmissionEvent {
            submission_id: job.id,
            result_hidden: false,
            contest_id: job.contest_id,
            verdict: final_verdict,
            current_dataset: passed_count,
            total_datasets,
            score: Some(final_score),
            output: last_output,
            diff: public_diff,
            message: first_error_message,
        });

        // The guard releases the local admission slot.
    }
}
