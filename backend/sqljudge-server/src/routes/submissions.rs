//! Submission handling, privacy redaction, rate limiting enforcement, and real-time SSE streaming.

use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::sse::{Event, KeepAlive, Sse},
    Json,
};
use chrono::Utc;
use fulgor_ast::{compute_ast_fingerprint, verify_and_rewrite};
use fulgor_core::{Dialect, Verdict};
use futures_util::stream::Stream;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::time::Duration;

use crate::auth::{AuthUser, OptionalAuthUser};
use crate::errors::source_too_large_error;
use crate::models::{ContestRecord, SubmissionRecord};
use crate::routes::contests::{
    is_contest_organizer, load_contest_by_id, outside_contest_class, verdicts_hidden_from,
};
use crate::security::{extract_trusted_client_ip, RateLimitVerdict};
use crate::state::{AppState, SubmissionJob};

#[derive(Debug, Deserialize)]
pub struct SubmitSolutionRequest {
    pub problem_id: i64,
    pub contest_id: Option<i64>,
    pub dialect: String,
    pub source_code: String,
}

#[derive(Debug, Serialize)]
pub struct SubmitSolutionResponse {
    pub submission_id: i64,
    pub verdict: Verdict,
    pub message: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListSubmissionsQuery {
    pub limit: Option<usize>,
    /// `true`: only the signed-in viewer's submissions (empty list for anonymous visitors).
    pub mine: Option<bool>,
    /// Only submissions by this username (case-insensitive), e.g. for a profile page.
    pub user: Option<String>,
    /// Only submissions for this problem slug (e.g. `qlbh-01-san-pham-trung-quoc`).
    pub problem: Option<String>,
    /// Only submissions inside this contest slug. When omitted alongside `problem`,
    /// defaults to practice submissions (`contest_id IS NULL`) unless `practice_only=false`.
    pub contest: Option<String>,
    /// Explicit toggle for practice-only (`contest_id IS NULL`) filtering.
    pub practice_only: Option<bool>,
}

pub const MAX_SOURCE_CODE_BYTES: usize = 65_536;

/// A submission as sent to a viewer. `result_hidden` is true when its contest hides verdicts
/// until it ends: then only "submitted" and the time are real, the result fields are blanked (#105).
#[derive(Debug, Serialize)]
pub struct SubmissionView {
    #[serde(flatten)]
    pub submission: SubmissionRecord,
    pub result_hidden: bool,
}

/// Blanks everything that tells the author whether the answer was right.
fn conceal_result(rec: &mut SubmissionRecord) {
    rec.verdict = Verdict::Pending;
    rec.score = 0;
    rec.passed_test_count = 0;
    rec.execution_time_ms = None;
    rec.error_message = None;
    rec.diff_payload = None;
}

/// The "submitted, result hidden" form of a grading event (#105).
fn concealed_event(event: &crate::state::SubmissionEvent) -> crate::state::SubmissionEvent {
    crate::state::SubmissionEvent {
        submission_id: event.submission_id,
        contest_id: event.contest_id,
        verdict: Verdict::Pending,
        current_dataset: 0,
        total_datasets: 0,
        score: None,
        output: None,
        diff: None,
        message: None,
        result_hidden: true,
    }
}

fn redact_submission_for_viewer(
    mut rec: SubmissionRecord,
    viewer: Option<&AuthUser>,
) -> SubmissionRecord {
    let can_view_code =
        viewer.is_some_and(|u| u.id == rec.user_id || u.role.is_subadmin_or_higher());
    if !can_view_code {
        rec.source_code = String::new();
        rec.ast_fingerprint = None;
    }
    // The expected/actual result tables are for the author only (#79).
    if !viewer.is_some_and(|u| u.id == rec.user_id) {
        rec.diff_payload = None;
    }
    let can_view_ip = viewer.is_some_and(|u| u.role.is_subadmin_or_higher());
    if !can_view_ip {
        rec.submitter_ip = None;
    }
    rec
}

/// A contest as seen by the viewer of one request.
struct SeenContest {
    record: ContestRecord,
    /// The contest belongs to a class the viewer is not in.
    outside_class: bool,
}

/// Contest lookups made while serving one request (`None` = no such contest).
type ContestCache = HashMap<i64, Option<SeenContest>>;

async fn cached_contest<'a>(
    state: &AppState,
    contest_id: i64,
    viewer: Option<&AuthUser>,
    cache: &'a mut ContestCache,
) -> Result<Option<&'a SeenContest>, String> {
    if let std::collections::hash_map::Entry::Vacant(slot) = cache.entry(contest_id) {
        let seen = match load_contest_by_id(state, contest_id).await? {
            Some(record) => Some(SeenContest {
                outside_class: outside_contest_class(state, &record, viewer).await,
                record,
            }),
            None => None,
        };
        slot.insert(seen);
    }
    Ok(cache.get(&contest_id).and_then(Option::as_ref))
}

/// True when `viewer` must not see `rec` because it was submitted in a contest that has not ended
/// (#79). Otherwise anyone could read results during the contest and the scoreboard freeze would
/// be pointless. Only the author, the contest's teacher and admins may see them until it ends.
/// Submissions of a class contest stay hidden from people outside the class even after it ends.
/// A lookup that fails hides the submission rather than leaking it.
async fn is_hidden_contest_submission(
    state: &AppState,
    rec: &SubmissionRecord,
    viewer: Option<&AuthUser>,
    cache: &mut ContestCache,
) -> bool {
    let Some(contest_id) = rec.contest_id else {
        return false;
    };
    if viewer.is_some_and(|u| u.id == rec.user_id) {
        return false;
    }
    let Ok(found) = cached_contest(state, contest_id, viewer, cache).await else {
        return true;
    };
    found.is_some_and(|contest| {
        contest.outside_class
            || (Utc::now() < contest.record.end_time
                && !viewer.is_some_and(|u| is_contest_organizer(&contest.record, u)))
    })
}

/// True when the contest of `rec` hides its verdict from `viewer` right now (#105). A lookup that
/// fails hides the result rather than leaking it.
async fn verdict_hidden_for_viewer(
    state: &AppState,
    rec: &SubmissionRecord,
    viewer: Option<&AuthUser>,
    cache: &mut ContestCache,
) -> bool {
    let Some(contest_id) = rec.contest_id else {
        return false;
    };
    let Ok(found) = cached_contest(state, contest_id, viewer, cache).await else {
        return true;
    };
    found.is_some_and(|contest| verdicts_hidden_from(&contest.record, viewer, Utc::now()))
}

/// POST /api/v1/submissions — formal submission evaluated against public + hidden testcases.
pub async fn submit_solution(
    State(state): State<AppState>,
    auth_user: AuthUser,
    headers: HeaderMap,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    Json(payload): Json<SubmitSolutionRequest>,
) -> Result<Json<SubmitSolutionResponse>, (StatusCode, Json<serde_json::Value>)> {
    if payload.source_code.len() > MAX_SOURCE_CODE_BYTES {
        return Err(source_too_large_error());
    }

    let client_ip = extract_trusted_client_ip(&headers, connect_info.map(|c| c.0));

    // 1. Multi-Tier Anti-Bot & Rate Limiting Enforcement
    match state
        .rate_limiter
        .check_submission(auth_user.id, client_ip.as_deref())
    {
        RateLimitVerdict::ActiveJudgingInProgress => {
            return Err((
                StatusCode::TOO_MANY_REQUESTS,
                Json(serde_json::json!({
                    "error_code": "ACTIVE_JUDGING_IN_PROGRESS",
                    "message": "You already have a submission currently being evaluated. Please wait for completion.",
                })),
            ));
        }
        RateLimitVerdict::UserThrottled { retry_after_secs } => {
            return Err((
                StatusCode::TOO_MANY_REQUESTS,
                Json(serde_json::json!({
                    "error_code": "RATE_LIMIT_EXCEEDED",
                    "message": format!("Submission rate limit exceeded. Please wait {retry_after_secs}s before submitting again."),
                    "retry_after_secs": retry_after_secs,
                })),
            ));
        }
        RateLimitVerdict::SubnetThrottled { retry_after_secs } => {
            return Err((
                StatusCode::TOO_MANY_REQUESTS,
                Json(serde_json::json!({
                    "error_code": "SUBNET_RATE_LIMIT_EXCEEDED",
                    "message": format!("Network subnet rate limit exceeded. Retry after {retry_after_secs}s."),
                    "retry_after_secs": retry_after_secs,
                })),
            ));
        }
        RateLimitVerdict::Allowed => {}
    }

    // 2. Contest Access Gate Enforcement (if submitted inside a contest)
    let mut contest_dialects: Option<Vec<Dialect>> = None;
    if let Some(cid) = payload.contest_id {
        let contest_opt = if let Some(ref db) = state.db {
            db.get_contest_by_id(cid).await.unwrap_or(None)
        } else {
            let contests = crate::state::read_lock(&state.contests);
            contests.values().find(|c| c.id == cid).cloned()
        };

        let Some(contest) = contest_opt else {
            state.rate_limiter.release_judging(auth_user.id);
            return Err((
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({
                    "error_code": "CONTEST_NOT_FOUND",
                    "message": "Contest not found."
                })),
            ));
        };

        if !crate::routes::contests::can_view_contest(&contest, Some(&auth_user)) {
            state.rate_limiter.release_judging(auth_user.id);
            return Err((
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({
                    "error_code": "CONTEST_NOT_FOUND",
                    "message": "Contest not found."
                })),
            ));
        }

        {
            let now = Utc::now();
            let is_admin_or_owner = auth_user.role.is_admin()
                || (auth_user.role.is_subadmin_or_higher() && contest.created_by == auth_user.id);

            if !is_admin_or_owner {
                let is_joined = if let Some(ref db) = state.db {
                    db.is_contest_participant(contest.id, auth_user.id)
                        .await
                        .unwrap_or(false)
                } else {
                    let participants = crate::state::read_lock(&state.contest_participants);
                    participants.contains(&(contest.id, auth_user.id))
                };

                if !is_joined {
                    state.rate_limiter.release_judging(auth_user.id);
                    return Err((
                        StatusCode::FORBIDDEN,
                        Json(serde_json::json!({
                            "error_code": "CONTEST_NOT_JOINED",
                            "message": "Bạn cần đăng ký kỳ thi này trước khi nộp bài.",
                            "contest_slug": contest.slug
                        })),
                    ));
                }

                if now < contest.start_time {
                    state.rate_limiter.release_judging(auth_user.id);
                    return Err((
                        StatusCode::FORBIDDEN,
                        Json(serde_json::json!({
                            "error_code": "CONTEST_NOT_STARTED",
                            "message": "Kỳ thi chưa bắt đầu.",
                            "contest_slug": contest.slug
                        })),
                    ));
                }

                if now >= contest.end_time {
                    state.rate_limiter.release_judging(auth_user.id);
                    return Err((
                        StatusCode::FORBIDDEN,
                        Json(serde_json::json!({
                            "error_code": "CONTEST_ENDED",
                            "message": "Kỳ thi đã kết thúc, không nhận bài nộp trong kỳ thi nữa.",
                            "contest_slug": contest.slug
                        })),
                    ));
                }
            }

            let contest_problems =
                crate::routes::contests::load_contest_problem_dtos(&state, contest.id).await;
            if !contest_problems
                .iter()
                .any(|p| p.problem_id == payload.problem_id)
            {
                state.rate_limiter.release_judging(auth_user.id);
                return Err((
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({
                        "error_code": "PROBLEM_NOT_IN_CONTEST",
                        "message": "This problem is not part of the contest.",
                        "contest_slug": contest.slug
                    })),
                ));
            }
            contest_dialects = Some(contest.allowed_dialects.clone());
        }
    }

    // 3. Dialect parsing & AST Pre-flight validation (< 25 us)
    let dialect = payload.dialect.parse::<Dialect>().map_err(|e| {
        state.rate_limiter.release_judging(auth_user.id);
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error_code": "INVALID_DIALECT", "message": e.to_string() })),
        )
    })?;

    if let Some(allowed) = contest_dialects.as_ref() {
        if !allowed.is_empty() && !allowed.contains(&dialect) {
            state.rate_limiter.release_judging(auth_user.id);
            return Err((
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "error_code": "DIALECT_NOT_ALLOWED_IN_CONTEST",
                    "message": "This SQL dialect is not allowed in the contest.",
                    "allowed_dialects": allowed
                })),
            ));
        }
    }

    if dialect == Dialect::Mysql {
        state.rate_limiter.release_judging(auth_user.id);
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error_code": "DIALECT_NOT_SUPPORTED",
                "message": "MySQL is not enabled on this platform. Please use SQLite, PostgreSQL, or MSSQL."
            })),
        ));
    }

    if dialect == Dialect::Mssql {
        let rejection = if !crate::mssql_judge_enabled() {
            Some((
                StatusCode::SERVICE_UNAVAILABLE,
                "MSSQL_JUDGE_DISABLED",
                "Internal Azure SQL judging is disabled.",
            ))
        } else if std::env::var_os("MSSQL_CONNECTION_STRING").is_none() {
            Some((
                StatusCode::SERVICE_UNAVAILABLE,
                "MSSQL_SANDBOX_NOT_CONFIGURED",
                "Azure SQL sandbox connection is not configured.",
            ))
        } else {
            None
        };
        if let Some((status, error_code, message)) = rejection {
            state.rate_limiter.release_judging(auth_user.id);
            return Err((
                status,
                Json(serde_json::json!({
                    "error_code": error_code,
                    "message": message
                })),
            ));
        }
    }

    let problem_record = state
        .load_problem_by_id(payload.problem_id)
        .await
        .map_err(|e| {
            state.rate_limiter.release_judging(auth_user.id);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?
        .ok_or_else(|| {
            state.rate_limiter.release_judging(auth_user.id);
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error_code": "PROBLEM_NOT_FOUND", "message": "Problem not found." })),
            )
        })?;

    let can_access = state
        .can_access_problem(&problem_record, Some(&auth_user), payload.contest_id)
        .await
        .map_err(|e| {
            state.rate_limiter.release_judging(auth_user.id);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?;
    if !can_access {
        state.rate_limiter.release_judging(auth_user.id);
        return Err((
            StatusCode::NOT_FOUND,
            Json(
                serde_json::json!({ "error_code": "PROBLEM_NOT_FOUND", "message": "Problem not found." }),
            ),
        ));
    }

    let locked = state
        .locked_for_exam(&auth_user, problem_record.id, payload.contest_id)
        .await
        .map_err(|e| {
            state.rate_limiter.release_judging(auth_user.id);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?;
    if locked {
        state.rate_limiter.release_judging(auth_user.id);
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error_code": "PROBLEM_LOCKED_FOR_EXAM",
                "message": "Đề này đang nằm trong một kỳ thi đang diễn ra. Nếu bạn dự thi, hãy làm trong trang kỳ thi; luyện tập mở lại khi kỳ thi kết thúc."
            })),
        ));
    }

    if let Err(rejection) =
        crate::routes::problems::ensure_dialect_available(&state, &problem_record, dialect).await
    {
        state.rate_limiter.release_judging(auth_user.id);
        return Err(rejection);
    }

    let problem_spec = problem_record.to_problem_spec();

    if let Err(e) = verify_and_rewrite(&payload.source_code, &problem_spec, dialect, "preview") {
        state.rate_limiter.release_judging(auth_user.id);
        return Err((
            StatusCode::BAD_REQUEST,
            Json(
                serde_json::json!({ "error_code": "AST_FIREWALL_VIOLATION", "message": e.to_string() }),
            ),
        ));
    }

    // 4. Compute structural AST fingerprint for plagiarism detection
    let fingerprint = compute_ast_fingerprint(&payload.source_code, dialect);
    let total_test_count = state
        .load_datasets_for_problem(problem_record.environment_id, dialect)
        .await
        .map(|ds| ds.len().max(1))
        .unwrap_or(1);
    let now = Utc::now();

    let submission_id = if let Some(ref db) = state.db {
        db.create_submission(
            auth_user.id,
            problem_spec.id,
            payload.contest_id,
            dialect,
            &payload.source_code,
            fingerprint,
            total_test_count,
            client_ip.as_deref(),
        )
        .await
        .map_err(|e| {
            state.rate_limiter.release_judging(auth_user.id);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?
    } else {
        let mut subs = crate::state::write_lock(&state.submissions);
        let id = subs
            .iter()
            .map(|s| s.id)
            .max()
            .unwrap_or(0)
            .max(now.timestamp_millis())
            + 1;
        let record = SubmissionRecord {
            id,
            user_id: auth_user.id,
            username: auth_user.username.clone(),
            problem_id: problem_spec.id,
            problem_code: problem_record.code.clone(),
            problem_title: problem_record.title.clone(),
            contest_id: payload.contest_id,
            dialect,
            source_code: payload.source_code.clone(),
            ast_fingerprint: Some(fingerprint),
            verdict: Verdict::Pending,
            score: 0,
            passed_test_count: 0,
            total_test_count,
            execution_time_ms: None,
            error_message: None,
            diff_payload: None,
            submitter_ip: client_ip,
            created_at: now,
        };
        subs.push(record);
        id
    };

    let job = SubmissionJob {
        id: submission_id,
        user_id: auth_user.id,
        contest_id: payload.contest_id,
        problem_record,
        problem: problem_spec,
        dialect,
        source_code: payload.source_code,
        submitted_at: now,
    };

    state.job_sender.send_async(job).await.map_err(|e| {
        state.rate_limiter.release_judging(auth_user.id);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error_code": "QUEUE_DISPATCH_FAILURE", "message": e.to_string() })),
        )
    })?;

    Ok(Json(SubmitSolutionResponse {
        submission_id,
        verdict: Verdict::Pending,
        message: Some("Submission successfully queued for evaluation.".to_string()),
    }))
}

/// GET /api/v1/submissions/:id/stream — SSE real-time grading progress (authorized owner or staff).
pub async fn stream_submission_verdicts(
    auth_user: AuthUser,
    Path(id): Path<i64>,
    State(state): State<AppState>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, (StatusCode, Json<serde_json::Value>)>
{
    let mut rx = state.event_broadcaster.subscribe();

    let rec = if let Some(ref db) = state.db {
        db.get_submission_by_id(id).await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?
    } else {
        let subs = crate::state::read_lock(&state.submissions);
        subs.iter().find(|s| s.id == id).cloned()
    };

    let sub = rec.ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error_code": "SUBMISSION_NOT_FOUND",
                "message": format!("Submission #{id} not found.")
            })),
        )
    })?;

    if sub.user_id != auth_user.id && !auth_user.role.is_subadmin_or_higher() {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error_code": "SUBMISSION_ACCESS_DENIED",
                "message": "You do not have permission to subscribe to another user's submission stream."
            })),
        ));
    }

    // Does this contest hide verdicts from the viewer? Decided per event: the contest may end
    // while the stream is open, after which the real result is sent.
    let stream_contest = match sub.contest_id {
        Some(contest_id) => Some(load_contest_by_id(&state, contest_id).await),
        None => None,
    };
    let viewer_clone = auth_user.clone();
    let result_hidden_now = move || match &stream_contest {
        None => false,
        Some(Ok(Some(contest))) => verdicts_hidden_from(contest, Some(&viewer_clone), Utc::now()),
        Some(Ok(None)) => false,
        Some(Err(_)) => true,
    };

    let initial_event = if sub.verdict.is_final() {
        Some(crate::state::SubmissionEvent {
            submission_id: id,
            contest_id: sub.contest_id,
            verdict: sub.verdict,
            current_dataset: sub.passed_test_count,
            total_datasets: sub.total_test_count,
            score: Some(sub.score),
            output: None,
            diff: sub.diff_payload,
            message: sub.error_message,
            result_hidden: false,
        })
    } else {
        None
    };

    let stream = async_stream::stream! {
        if let Some(event) = initial_event {
            let event = if result_hidden_now() { concealed_event(&event) } else { event };
            let json = serde_json::to_string(&event).unwrap_or_default();
            yield Ok(Event::default().data(json));
            return;
        }

        while let Ok(event) = rx.recv().await {
            if event.submission_id == id {
                if result_hidden_now() {
                    // Progress and the verdict are secret: say only "submitted" once it is judged.
                    if event.verdict.is_final() {
                        let json = serde_json::to_string(&concealed_event(&event)).unwrap_or_default();
                        yield Ok(Event::default().data(json));
                        break;
                    }
                    continue;
                }
                let json = serde_json::to_string(&event).unwrap_or_default();
                yield Ok(Event::default().data(json));

                if event.verdict.is_final() {
                    break;
                }
            }
        }
    };

    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}

/// GET /api/v1/submissions — list recent submissions with privacy redaction.
pub async fn list_submissions(
    State(state): State<AppState>,
    OptionalAuthUser(viewer): OptionalAuthUser,
    Query(query): Query<ListSubmissionsQuery>,
) -> Result<Json<Vec<SubmissionView>>, (StatusCode, Json<serde_json::Value>)> {
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let only_user = if query.mine.unwrap_or(false) {
        match viewer.as_ref() {
            Some(user) => Some(user.id),
            None => return Ok(Json(Vec::new())),
        }
    } else {
        None
    };
    let only_username = query
        .user
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty());
    let problem_slug = query
        .problem
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty());
    let contest_slug = query
        .contest
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty());

    let only_problem_id = if let Some(slug) = problem_slug {
        let found = state.load_problem_by_slug(slug).await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?;
        match found {
            Some(prob) => Some(prob.id),
            None => return Ok(Json(Vec::new())),
        }
    } else {
        None
    };

    let contest_filter = if let Some(c_slug) = contest_slug {
        let contest_id = if let Some(ref db) = state.db {
            db.get_contest_by_slug(c_slug)
                .await
                .map_err(|e| {
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
                    )
                })?
                .map(|c| c.id)
        } else {
            let contests = crate::state::read_lock(&state.contests);
            contests.get(c_slug).map(|c| c.id)
        };
        match contest_id {
            Some(cid) => crate::db::SubmissionContestFilter::Contest(cid),
            None => return Ok(Json(Vec::new())),
        }
    } else if query.practice_only == Some(true)
        || (only_problem_id.is_some() && query.practice_only != Some(false))
    {
        crate::db::SubmissionContestFilter::PracticeOnly
    } else {
        crate::db::SubmissionContestFilter::All
    };

    let list = if let Some(ref db) = state.db {
        db.list_submissions(
            limit as i64,
            only_user,
            only_username,
            only_problem_id,
            contest_filter,
        )
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?
    } else {
        let subs = crate::state::read_lock(&state.submissions);
        let mut cloned: Vec<SubmissionRecord> = subs
            .iter()
            .filter(|s| only_user.is_none_or(|id| s.user_id == id))
            .filter(|s| only_username.is_none_or(|u| s.username.eq_ignore_ascii_case(u)))
            .filter(|s| only_problem_id.is_none_or(|pid| s.problem_id == pid))
            .filter(|s| match contest_filter {
                crate::db::SubmissionContestFilter::All => true,
                crate::db::SubmissionContestFilter::PracticeOnly => s.contest_id.is_none(),
                crate::db::SubmissionContestFilter::Contest(cid) => s.contest_id == Some(cid),
            })
            .cloned()
            .collect();
        cloned.sort_by_key(|s| std::cmp::Reverse(s.created_at));
        cloned.truncate(limit);
        cloned
    };

    let mut contests = ContestCache::new();
    let mut redacted: Vec<SubmissionView> = Vec::with_capacity(list.len());
    for rec in list {
        if is_hidden_contest_submission(&state, &rec, viewer.as_ref(), &mut contests).await {
            continue;
        }
        let result_hidden =
            verdict_hidden_for_viewer(&state, &rec, viewer.as_ref(), &mut contests).await;
        let mut submission = redact_submission_for_viewer(rec, viewer.as_ref());
        if result_hidden {
            conceal_result(&mut submission);
        }
        redacted.push(SubmissionView {
            submission,
            result_hidden,
        });
    }

    Ok(Json(redacted))
}

/// GET /api/v1/submissions/:id — fetch one submission with privacy redaction.
pub async fn get_submission_by_id(
    State(state): State<AppState>,
    OptionalAuthUser(viewer): OptionalAuthUser,
    Path(id): Path<i64>,
) -> Result<Json<SubmissionView>, (StatusCode, Json<serde_json::Value>)> {
    let rec = if let Some(ref db) = state.db {
        db.get_submission_by_id(id).await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?
    } else {
        let subs = crate::state::read_lock(&state.submissions);
        subs.iter().find(|s| s.id == id).cloned()
    };

    let sub = rec.ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error_code": "SUBMISSION_NOT_FOUND",
                "message": format!("Submission #{id} not found.")
            })),
        )
    })?;

    // Answer 404, not 403, so a hidden contest submission looks the same as one that does not exist.
    let mut contests = ContestCache::new();
    if is_hidden_contest_submission(&state, &sub, viewer.as_ref(), &mut contests).await {
        return Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error_code": "SUBMISSION_NOT_FOUND",
                "message": format!("Submission #{id} not found.")
            })),
        ));
    }

    let result_hidden =
        verdict_hidden_for_viewer(&state, &sub, viewer.as_ref(), &mut contests).await;
    let mut submission = redact_submission_for_viewer(sub, viewer.as_ref());
    if result_hidden {
        conceal_result(&mut submission);
    }
    Ok(Json(SubmissionView {
        submission,
        result_hidden,
    }))
}
