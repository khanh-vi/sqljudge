//! Contest lifecycle, password gate, frozen scoreboard, plagiarism tools, and classrooms.

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    Json,
};
use chrono::{DateTime, Utc};
use fulgor_core::{Dialect, ScoringRule};
use futures_util::stream::Stream;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use std::time::Duration;

use crate::auth::jwt::verify_jwt;
use crate::auth::{hash_password, verify_password, AuthError, AuthUser, SubadminUser};
use crate::contest_stats::{compute_stats, ContestStats, StatsProblem};
use crate::models::{
    ContestRecord, ContestStandingRecord, ProblemScoreboardCell, SubmissionRecord,
};
use crate::plagiarism::{build_report, reference_forms, PlagiarismReportDto};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
pub struct ContestProblemDto {
    pub problem_id: i64,
    pub display_label: String,
    pub title: String,
    pub slug: String,
    pub points: i32,
}

#[derive(Debug, Serialize)]
pub struct ContestListDto {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub description_md: Option<String>,
    pub rule_type: ScoringRule,
    pub allowed_dialects: Vec<Dialect>,
    pub penalty_minutes: i32,
    pub start_time: String,
    pub end_time: String,
    pub freeze_time: Option<String>,
    pub is_published: bool,
    pub is_joined: bool,
    pub status: String, // "UPCOMING" | "RUNNING" | "FROZEN" | "ENDED"
    /// "public" | "password" | "classroom": who may join.
    pub privacy_mode: String,
    /// True when joining needs the contest password.
    pub requires_password: bool,
    /// Class whose students may join (classroom contests only).
    pub class_id: Option<i64>,
    pub enable_plagiarism_detection: bool,
    /// Verdicts, scores and the scoreboard stay hidden from students until the contest ends.
    pub hide_verdict: bool,
    /// True when the viewer is the creator or an admin: they may edit or delete it.
    pub can_manage: bool,
    pub problems: Vec<ContestProblemDto>,
}

fn contest_privacy_mode(c: &ContestRecord) -> &'static str {
    if c.access_password_hash.is_some() {
        "password"
    } else if c.class_id.is_some() {
        "classroom"
    } else {
        "public"
    }
}

/// Least time between two refreshes of a live scoreboard.
const STANDINGS_REFRESH_GAP: Duration = Duration::from_secs(2);

/// How often a live scoreboard re-checks the contest when no submission arrives.
/// `SQLJUDGE_STANDINGS_POLL_MS` overrides it (used by the tests).
fn standings_poll_interval() -> Duration {
    let ms = std::env::var("SQLJUDGE_STANDINGS_POLL_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|v| *v > 0)
        .unwrap_or(15_000);
    Duration::from_millis(ms)
}

/// Column limits of `contests.title` (VARCHAR(255)) and `contest_problems.display_label` (VARCHAR(10)).
const MAX_CONTEST_TITLE_CHARS: usize = 255;
const MAX_PROBLEM_LABEL_CHARS: usize = 10;

fn contest_error(
    status: StatusCode,
    code: &str,
    message: &str,
) -> (StatusCode, Json<serde_json::Value>) {
    (
        status,
        Json(serde_json::json!({ "error_code": code, "message": message })),
    )
}

/// Helper to optionally extract auth user from headers if present.
fn extract_optional_user(headers: &HeaderMap) -> Option<AuthUser> {
    let auth_header = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let token = auth_header.strip_prefix("Bearer ")?.trim();
    let claims = verify_jwt(token).ok()?;
    Some(AuthUser {
        id: claims.user_id,
        username: claims.username,
        role: claims.role,
    })
}

/// Admin, or the teacher who created the contest.
pub(crate) fn is_contest_organizer(contest: &ContestRecord, user: &AuthUser) -> bool {
    user.role.is_admin() || (user.role.is_subadmin_or_higher() && contest.created_by == user.id)
}

/// Looks a contest up by id, in the database or in the in-memory store.
/// Organizers (admins and the teacher who created the contest) may submit to
/// test the problems, but they are not contestants: their submissions must not
/// create a row on the scoreboard (#85).
pub async fn is_excluded_from_standings(state: &AppState, contest_id: i64, user_id: i64) -> bool {
    if let Ok(Some(contest)) = load_contest_by_id(state, contest_id).await {
        if contest.created_by == user_id {
            return true;
        }
    }
    let user = if let Some(ref db) = state.db {
        db.find_user_by_id(user_id).await.unwrap_or(None)
    } else {
        crate::state::read_lock(&state.users).get(&user_id).cloned()
    };
    user.is_some_and(|u| u.role.is_admin())
}

pub(crate) async fn load_contest_by_id(
    state: &AppState,
    contest_id: i64,
) -> Result<Option<ContestRecord>, String> {
    if let Some(ref db) = state.db {
        return db.get_contest_by_id(contest_id).await;
    }
    let contests = crate::state::read_lock(&state.contests);
    Ok(contests.values().find(|c| c.id == contest_id).cloned())
}

/// True when `viewer` is outside the class a contest belongs to, so the contest must look as if it
/// did not exist. Contestants who left the class afterwards still see it. A lookup that fails hides
/// the contest rather than leaking it.
pub(crate) async fn outside_contest_class(
    state: &AppState,
    contest: &ContestRecord,
    viewer: Option<&AuthUser>,
) -> bool {
    let Some(class_id) = contest.class_id else {
        return false;
    };
    let Some(user) = viewer else {
        return true;
    };
    if is_contest_organizer(contest, user)
        || state.is_in_class(class_id, user.id).await.unwrap_or(false)
    {
        return false;
    }
    let is_joined = if let Some(ref db) = state.db {
        db.is_contest_participant(contest.id, user.id)
            .await
            .unwrap_or(false)
    } else {
        crate::state::read_lock(&state.contest_participants).contains(&(contest.id, user.id))
    };
    !is_joined
}

/// Who may see the problem list of a contest in the contest APIs (#84).
///
/// Before the start the problems are secret, so only the organizers see them. While the contest
/// runs, only registered participants do. Once it has ended the problems are open to everyone who
/// can see the contest (see [`outside_contest_class`]).
fn viewer_sees_contest_problems(
    contest: &ContestRecord,
    viewer: Option<&AuthUser>,
    is_joined: bool,
    now: DateTime<Utc>,
) -> bool {
    if now >= contest.end_time {
        return true;
    }
    if viewer.is_some_and(|u| is_contest_organizer(contest, u)) {
        return true;
    }
    is_joined && now >= contest.start_time
}

/// Helper to calculate contest timing state.
fn compute_contest_status(c: &ContestRecord, now: DateTime<Utc>) -> String {
    if now < c.start_time {
        "UPCOMING".to_string()
    } else if now >= c.end_time {
        "ENDED".to_string()
    } else if let Some(freeze) = c.freeze_time {
        if now >= freeze {
            "FROZEN".to_string()
        } else {
            "RUNNING".to_string()
        }
    } else {
        "RUNNING".to_string()
    }
}

pub(crate) async fn load_contest_problem_dtos(
    state: &AppState,
    contest_id: i64,
) -> Vec<ContestProblemDto> {
    let tuples = if let Some(ref db) = state.db {
        db.get_contest_problems(contest_id)
            .await
            .unwrap_or_default()
    } else {
        let cp = crate::state::read_lock(&state.contest_problems);
        cp.get(&contest_id).cloned().unwrap_or_default()
    };

    tuples
        .into_iter()
        .map(
            |(problem_id, display_label, title, slug, points)| ContestProblemDto {
                problem_id,
                display_label,
                title,
                slug,
                points,
            },
        )
        .collect()
}

/// GET /api/v1/contests — list available contests with user registration state.
pub async fn list_contests(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ContestListDto>>, (StatusCode, Json<serde_json::Value>)> {
    let user_opt = extract_optional_user(&headers);
    let now = Utc::now();

    let contests = if let Some(ref db) = state.db {
        db.list_contests().await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?
    } else {
        let map = crate::state::read_lock(&state.contests);
        let mut list: Vec<ContestRecord> = map.values().cloned().collect();
        list.sort_by_key(|c| std::cmp::Reverse(c.start_time));
        list
    };

    let mut out = Vec::with_capacity(contests.len());
    for c in contests {
        let is_joined = match &user_opt {
            Some(u) => {
                if let Some(ref db) = state.db {
                    db.is_contest_participant(c.id, u.id).await.unwrap_or(false)
                } else {
                    let participants = crate::state::read_lock(&state.contest_participants);
                    participants.contains(&(c.id, u.id))
                }
            }
            None => false,
        };
        let can_manage = user_opt
            .as_ref()
            .is_some_and(|u| is_contest_organizer(&c, u));
        if !c.is_published && !can_manage {
            continue; // hidden (deleted) contests are only listed for their organizer
        }
        if outside_contest_class(&state, &c, user_opt.as_ref()).await {
            continue;
        }
        let problems = if viewer_sees_contest_problems(&c, user_opt.as_ref(), is_joined, now) {
            load_contest_problem_dtos(&state, c.id).await
        } else {
            Vec::new()
        };
        out.push(ContestListDto {
            id: c.id,
            slug: c.slug.clone(),
            title: c.title.clone(),
            description_md: c.description_md.clone(),
            rule_type: c.rule_type,
            allowed_dialects: c.allowed_dialects.clone(),
            penalty_minutes: c.penalty_minutes,
            start_time: c.start_time.to_rfc3339(),
            end_time: c.end_time.to_rfc3339(),
            freeze_time: c.freeze_time.map(|t| t.to_rfc3339()),
            is_published: c.is_published,
            is_joined,
            status: compute_contest_status(&c, now),
            privacy_mode: contest_privacy_mode(&c).to_string(),
            requires_password: c.access_password_hash.is_some(),
            class_id: c.class_id,
            enable_plagiarism_detection: c.enable_plagiarism_detection,
            hide_verdict: c.hide_verdict,
            can_manage,
            problems,
        });
    }

    Ok(Json(out))
}

async fn find_contest_by_slug(
    state: &AppState,
    slug: &str,
) -> Result<ContestRecord, (StatusCode, Json<serde_json::Value>)> {
    if let Some(ref db) = state.db {
        return db
            .get_contest_by_slug(slug)
            .await
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
                )
            })?
            .ok_or_else(|| {
                (
                    StatusCode::NOT_FOUND,
                    Json(serde_json::json!({
                        "error_code": "CONTEST_NOT_FOUND",
                        "message": format!("Contest '{slug}' not found.")
                    })),
                )
            });
    }

    let contests = crate::state::read_lock(&state.contests);
    contests.get(slug).cloned().ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error_code": "CONTEST_NOT_FOUND",
                "message": format!("Contest '{slug}' not found.")
            })),
        )
    })
}

/// GET /api/v1/contests/:slug — get contest details with is_joined status.
pub async fn get_contest(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Json<ContestListDto>, (StatusCode, Json<serde_json::Value>)> {
    let user_opt = extract_optional_user(&headers);
    let now = Utc::now();
    let contest = find_contest_by_slug(&state, &slug).await?;

    let is_joined = match &user_opt {
        Some(u) => {
            if let Some(ref db) = state.db {
                db.is_contest_participant(contest.id, u.id)
                    .await
                    .unwrap_or(false)
            } else {
                let participants = crate::state::read_lock(&state.contest_participants);
                participants.contains(&(contest.id, u.id))
            }
        }
        None => false,
    };

    let can_manage = user_opt
        .as_ref()
        .is_some_and(|u| is_contest_organizer(&contest, u));
    if (!contest.is_published && !can_manage)
        || outside_contest_class(&state, &contest, user_opt.as_ref()).await
    {
        return Err(contest_error(
            StatusCode::NOT_FOUND,
            "CONTEST_NOT_FOUND",
            &format!("Contest '{slug}' not found."),
        ));
    }

    let problems = if viewer_sees_contest_problems(&contest, user_opt.as_ref(), is_joined, now) {
        load_contest_problem_dtos(&state, contest.id).await
    } else {
        Vec::new()
    };

    Ok(Json(ContestListDto {
        id: contest.id,
        slug: contest.slug.clone(),
        title: contest.title.clone(),
        description_md: contest.description_md.clone(),
        rule_type: contest.rule_type,
        allowed_dialects: contest.allowed_dialects.clone(),
        penalty_minutes: contest.penalty_minutes,
        start_time: contest.start_time.to_rfc3339(),
        end_time: contest.end_time.to_rfc3339(),
        freeze_time: contest.freeze_time.map(|t| t.to_rfc3339()),
        is_published: contest.is_published,
        is_joined,
        status: compute_contest_status(&contest, now),
        privacy_mode: contest_privacy_mode(&contest).to_string(),
        requires_password: contest.access_password_hash.is_some(),
        class_id: contest.class_id,
        enable_plagiarism_detection: contest.enable_plagiarism_detection,
        hide_verdict: contest.hide_verdict,
        can_manage,
        problems,
    }))
}

#[derive(Debug, Deserialize)]
pub struct ProblemCustomizationInput {
    pub label: String,
    pub points: i32,
}

#[derive(Debug, Deserialize)]
pub struct CreateContestRequest {
    pub title: String,
    pub slug: String,
    pub description_md: Option<String>,
    pub rule_type: ScoringRule,
    pub allowed_dialects: Vec<Dialect>,
    pub start_time: String,
    pub end_time: String,
    pub freeze_time: Option<String>,
    pub penalty_minutes: Option<i32>,
    pub problem_ids: Vec<i64>,
    pub access_password: Option<String>,
    pub problem_customizations: Option<HashMap<i64, ProblemCustomizationInput>>,
    /// Restrict the contest to the students of this class.
    #[serde(default)]
    pub class_code: Option<String>,
    /// Whether the teacher can open the similar-submissions report (default on).
    #[serde(default = "crate::models::default_true")]
    pub enable_plagiarism_detection: bool,
    /// Hide verdicts, scores and the scoreboard from students until the contest ends (#105).
    #[serde(default)]
    pub hide_verdict: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateContestResponse {
    pub contest_id: i64,
    pub slug: String,
}

type ApiError = (StatusCode, Json<serde_json::Value>);

/// Checks a contest's problem list and gives every problem its label and points.
///
/// `already_attached` holds the problems the contest has now (empty for a new contest).
async fn build_problem_labels(
    state: &AppState,
    actor: &AuthUser,
    already_attached: &std::collections::HashSet<i64>,
    problem_ids: &[i64],
    customizations: Option<&HashMap<i64, ProblemCustomizationInput>>,
) -> Result<Vec<(i64, String, i32)>, ApiError> {
    if problem_ids.is_empty() {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "NO_PROBLEMS",
            "Kỳ thi cần có ít nhất một đề.",
        ));
    }
    let mut seen_ids = std::collections::HashSet::new();
    if !problem_ids.iter().all(|id| seen_ids.insert(*id)) {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "DUPLICATE_PROBLEM",
            "Mỗi đề chỉ được xuất hiện một lần trong kỳ thi.",
        ));
    }
    let unusable = state
        .first_unusable_problem(problem_ids, actor, already_attached)
        .await
        .map_err(|e| contest_error(StatusCode::INTERNAL_SERVER_ERROR, "DATABASE_ERROR", &e))?;
    if let Some(pid) = unusable {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "UNKNOWN_PROBLEM",
            &format!("Đề ID {pid} không tồn tại hoặc là đề nháp của giảng viên khác."),
        ));
    }
    if let Some(custom) = customizations {
        if custom.values().any(|c| c.points <= 0) {
            return Err(contest_error(
                StatusCode::BAD_REQUEST,
                "INVALID_POINTS",
                "Điểm của đề phải lớn hơn 0.",
            ));
        }
    }

    let mut problems_with_labels = Vec::with_capacity(problem_ids.len());
    for (idx, pid) in problem_ids.iter().enumerate() {
        let cust = customizations.and_then(|m| m.get(pid));
        let label = cust
            .map(|c| c.label.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                let code = (b'A' + u8::try_from(idx % 26).unwrap_or(0)) as char;
                code.to_string()
            });
        let pts = cust.map(|c| c.points).unwrap_or(100);
        problems_with_labels.push((*pid, label, pts));
    }
    if problems_with_labels
        .iter()
        .any(|(_, label, _)| label.trim().chars().count() > MAX_PROBLEM_LABEL_CHARS)
    {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "INVALID_LABEL",
            "Nhãn đề tối đa 10 ký tự.",
        ));
    }
    let mut seen_labels = std::collections::HashSet::new();
    if !problems_with_labels
        .iter()
        .all(|(_, label, _)| seen_labels.insert(label.trim().to_string()))
    {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "DUPLICATE_LABEL",
            "Nhãn đề không được trùng nhau.",
        ));
    }
    Ok(problems_with_labels)
}
/// POST /api/v1/contests — create a new contest (Subadmin or Admin only).
pub async fn create_contest(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Json(payload): Json<CreateContestRequest>,
) -> Result<(StatusCode, Json<CreateContestResponse>), (StatusCode, Json<serde_json::Value>)> {
    let start_time = DateTime::parse_from_rfc3339(payload.start_time.trim())
        .map(|d| d.with_timezone(&Utc))
        .map_err(|_| {
            (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "error_code": "INVALID_START_TIME",
                    "message": "Thời gian bắt đầu không hợp lệ."
                })),
            )
        })?;
    let end_time = DateTime::parse_from_rfc3339(payload.end_time.trim())
        .map(|d| d.with_timezone(&Utc))
        .map_err(|_| {
            (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "error_code": "INVALID_END_TIME",
                    "message": "Thời gian kết thúc không hợp lệ."
                })),
            )
        })?;
    if end_time <= start_time {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error_code": "INVALID_CONTEST_WINDOW",
                "message": "Thời gian kết thúc phải sau thời gian bắt đầu."
            })),
        ));
    }
    if end_time <= Utc::now() {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "CONTEST_ALREADY_ENDED",
            "Thời gian kết thúc đã ở trong quá khứ.",
        ));
    }

    let freeze_time = match payload
        .freeze_time
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        Some(raw) => Some(
            DateTime::parse_from_rfc3339(raw.trim())
                .map(|d| d.with_timezone(&Utc))
                .map_err(|_| {
                    (
                        StatusCode::BAD_REQUEST,
                        Json(serde_json::json!({
                            "error_code": "INVALID_FREEZE_TIME",
                            "message": "Thời gian đóng băng không hợp lệ."
                        })),
                    )
                })?,
        ),
        None => None,
    };
    if let Some(freeze) = freeze_time {
        if freeze <= start_time || freeze >= end_time {
            return Err(contest_error(
                StatusCode::BAD_REQUEST,
                "INVALID_FREEZE_TIME",
                "Thời gian đóng băng phải sau lúc bắt đầu và trước lúc kết thúc.",
            ));
        }
    }

    let slug = payload.slug.trim().to_string();
    let slug_ok = (3..=120).contains(&slug.len())
        && slug
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-');
    if !slug_ok {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "INVALID_SLUG",
            "Đường dẫn (slug) dài 3-120 ký tự, chỉ gồm chữ thường, chữ số và dấu '-'.",
        ));
    }
    if payload.title.trim().is_empty() {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "INVALID_TITLE",
            "Tên kỳ thi không được để trống.",
        ));
    }
    if payload.title.trim().chars().count() > MAX_CONTEST_TITLE_CHARS {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "INVALID_TITLE",
            "Tên kỳ thi tối đa 255 ký tự.",
        ));
    }
    let problems_with_labels = build_problem_labels(
        &state,
        &subadmin.0,
        &std::collections::HashSet::new(),
        &payload.problem_ids,
        payload.problem_customizations.as_ref(),
    )
    .await?;

    let has_password = payload
        .access_password
        .as_deref()
        .is_some_and(|p| !p.trim().is_empty());
    let class_code = payload
        .class_code
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty());
    if has_password && class_code.is_some() {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "INVALID_PRIVACY",
            "Chỉ chọn mật khẩu hoặc lớp, không chọn cả hai.",
        ));
    }
    let class_id = match class_code {
        None => None,
        Some(code) => Some(class_id_for_organizer(&state, code, &subadmin.0).await?),
    };

    let access_password_hash = match payload
        .access_password
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(pw) => Some(hash_password(pw).map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "HASHING_ERROR", "message": e })),
            )
        })?),
        None => None,
    };

    let penalty_minutes = payload.penalty_minutes.unwrap_or(20).max(0);
    let dialects = if payload.allowed_dialects.is_empty() {
        // The UI only offers T-SQL; SQLite/Postgres must be asked for explicitly.
        vec![Dialect::Mssql]
    } else {
        payload.allowed_dialects
    };

    let contest_id = if let Some(ref db) = state.db {
        db.create_contest(
            &slug,
            payload.title.trim(),
            payload.description_md.as_deref(),
            payload.rule_type,
            &dialects,
            start_time,
            end_time,
            freeze_time,
            penalty_minutes,
            access_password_hash.as_deref(),
            true,
            subadmin.0.id,
            class_id,
            payload.enable_plagiarism_detection,
            payload.hide_verdict,
            &problems_with_labels,
        )
        .await
        .map_err(|e| {
            if e == crate::db::CONTEST_SLUG_EXISTS {
                contest_error(
                    StatusCode::CONFLICT,
                    "CONTEST_SLUG_EXISTS",
                    &format!("Kỳ thi '{slug}' đã tồn tại."),
                )
            } else {
                contest_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "CONTEST_CREATE_FAILED",
                    &e,
                )
            }
        })?
    } else {
        let mut contests = crate::state::write_lock(&state.contests);
        if contests.contains_key(&slug) {
            return Err((
                StatusCode::CONFLICT,
                Json(serde_json::json!({
                    "error_code": "CONTEST_SLUG_EXISTS",
                    "message": format!("Kỳ thi '{slug}' đã tồn tại.")
                })),
            ));
        }
        let cid = contests.values().map(|c| c.id).max().unwrap_or(100) + 1;
        contests.insert(
            slug.clone(),
            ContestRecord {
                id: cid,
                slug: slug.clone(),
                title: payload.title.trim().to_string(),
                description_md: payload.description_md,
                class_id,
                rule_type: payload.rule_type,
                allowed_dialects: dialects,
                start_time,
                end_time,
                freeze_time,
                penalty_minutes,
                access_password_hash,
                allowed_ip_cidrs: None,
                is_published: true,
                created_by: subadmin.0.id,
                created_at: Utc::now(),
                enable_plagiarism_detection: payload.enable_plagiarism_detection,
                hide_verdict: payload.hide_verdict,
            },
        );
        let probs_map = crate::state::read_lock(&state.problems);
        let tuples = problems_with_labels
            .into_iter()
            .filter_map(|(pid, label, pts)| {
                probs_map
                    .values()
                    .find(|p| p.id == pid)
                    .map(|p| (pid, label, p.title.clone(), p.slug.clone(), pts))
            })
            .collect();
        let mut cp = crate::state::write_lock(&state.contest_problems);
        cp.insert(cid, tuples);
        cid
    };

    Ok((
        StatusCode::CREATED,
        Json(CreateContestResponse { contest_id, slug }),
    ))
}

#[derive(Debug, Deserialize)]
pub struct JoinContestRequest {
    pub access_password: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct JoinContestResponse {
    pub success: bool,
    pub contest_slug: String,
    pub message: String,
}

/// POST /api/v1/contests/:slug/join — registers the user for the contest.
pub async fn join_contest(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(slug): Path<String>,
    payload: Option<Json<JoinContestRequest>>,
) -> Result<Json<JoinContestResponse>, (StatusCode, Json<serde_json::Value>)> {
    let contest = find_contest_by_slug(&state, &slug).await?;

    if !can_view_contest(&contest, Some(&auth_user)) {
        return Err(contest_error(
            StatusCode::NOT_FOUND,
            "CONTEST_NOT_FOUND",
            &format!("Contest '{slug}' not found."),
        ));
    }

    let bypass_pw = auth_user.role.is_admin()
        || (auth_user.role.is_subadmin_or_higher() && contest.created_by == auth_user.id);
    if !bypass_pw {
        if let Some(ref hash) = contest.access_password_hash {
            // The password is trimmed when the contest is created, so trim it here too.
            let provided = payload
                .as_ref()
                .and_then(|p| p.0.access_password.as_deref())
                .unwrap_or("")
                .trim();
            if provided.is_empty() || !verify_password(provided, hash) {
                return Err((
                    StatusCode::FORBIDDEN,
                    Json(serde_json::json!({
                        "error_code": "INVALID_CONTEST_PASSWORD",
                        "message": "Mật khẩu kỳ thi không đúng hoặc còn trống."
                    })),
                ));
            }
        }
    }

    if !bypass_pw {
        if let Some(class_id) = contest.class_id {
            let allowed = state
                .is_in_class(class_id, auth_user.id)
                .await
                .map_err(|e| {
                    contest_error(StatusCode::INTERNAL_SERVER_ERROR, "DATABASE_ERROR", &e)
                })?;
            if !allowed {
                return Err(contest_error(
                    StatusCode::FORBIDDEN,
                    "NOT_IN_CONTEST_CLASS",
                    "Kỳ thi này chỉ dành cho sinh viên của lớp.",
                ));
            }
        }
    }

    if let Some(ref db) = state.db {
        db.join_contest(contest.id, auth_user.id, None)
            .await
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
                )
            })?;
    } else {
        let mut participants = crate::state::write_lock(&state.contest_participants);
        participants.insert((contest.id, auth_user.id));
    }

    Ok(Json(JoinContestResponse {
        success: true,
        contest_slug: slug,
        message: "Đăng ký thành công. Đã mở danh sách đề và bảng xếp hạng trực tiếp.".to_string(),
    }))
}

/// Verification helper for contest-scoped access gate.
async fn verify_contest_access(
    state: &AppState,
    user: &AuthUser,
    contest: &ContestRecord,
    allow_upcoming: bool,
) -> Result<(), AuthError> {
    let now = Utc::now();

    if user.role.is_admin() || (user.role.is_subadmin_or_higher() && contest.created_by == user.id)
    {
        return Ok(());
    }

    // A hidden (deleted) contest only exists for its organizer.
    if !contest.is_published {
        return Err(AuthError {
            status: StatusCode::NOT_FOUND,
            code: "CONTEST_NOT_FOUND",
            message: "Không tìm thấy kỳ thi.".to_string(),
        });
    }

    // Once the contest is over its scoreboard is open to every signed-in user, like its
    // problems. A contest of a class stays with the class.
    if now >= contest.end_time {
        let open = match contest.class_id {
            None => true,
            Some(class_id) => state.is_in_class(class_id, user.id).await.unwrap_or(false),
        };
        if open {
            return Ok(());
        }
    }

    let is_joined = if let Some(ref db) = state.db {
        db.is_contest_participant(contest.id, user.id)
            .await
            .unwrap_or(false)
    } else {
        let participants = crate::state::read_lock(&state.contest_participants);
        participants.contains(&(contest.id, user.id))
    };

    if !is_joined {
        return Err(AuthError {
            status: StatusCode::FORBIDDEN,
            code: "CONTEST_NOT_JOINED",
            message: "Bạn cần đăng ký kỳ thi này trước khi xem đề hoặc bảng xếp hạng trực tiếp."
                .to_string(),
        });
    }

    if !allow_upcoming && now < contest.start_time {
        return Err(AuthError {
            status: StatusCode::FORBIDDEN,
            code: "CONTEST_NOT_STARTED",
            message: "Kỳ thi chưa bắt đầu. Vui lòng chờ đến giờ.".to_string(),
        });
    }

    Ok(())
}

/// GET /api/v1/contests/:slug/problems — GATED by Contest Access Gatekeeper.
pub async fn get_contest_problems(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(slug): Path<String>,
) -> Result<Json<Vec<ContestProblemDto>>, (StatusCode, Json<serde_json::Value>)> {
    let contest = find_contest_by_slug(&state, &slug).await?;

    if let Err(auth_err) = verify_contest_access(&state, &auth_user, &contest, false).await {
        return Err((
            auth_err.status,
            Json(serde_json::json!({
                "error_code": auth_err.code,
                "message": auth_err.message,
                "contest_slug": slug
            })),
        ));
    }

    let problems = load_contest_problem_dtos(&state, contest.id).await;
    Ok(Json(problems))
}

#[derive(Debug, Serialize)]
pub struct StandingsResponse {
    pub contest_slug: String,
    pub is_frozen: bool,
    /// The contest hides results until it ends and the viewer is not an organizer (#105).
    pub is_hidden: bool,
    pub is_god_view: bool,
    pub standings: Vec<ContestStandingRecord>,
}

/// Sets `is_first_to_solve` on the quickest accepted cell of each problem. Rows that solved it
/// at the same second all count as the fastest.
fn mark_fastest_solves(rule: ScoringRule, rows: &mut [ContestStandingRecord]) {
    if rule != ScoringRule::Icpc {
        return;
    }
    let mut fastest: HashMap<String, i64> = HashMap::new();
    for row in rows.iter() {
        for (label, cell) in &row.problem_breakdown {
            if cell.status == "accepted" {
                if let Some(sec) = cell.solved_time_sec {
                    fastest
                        .entry(label.clone())
                        .and_modify(|best| *best = (*best).min(sec))
                        .or_insert(sec);
                }
            }
        }
    }
    for row in rows.iter_mut() {
        for (label, cell) in &mut row.problem_breakdown {
            cell.is_first_to_solve = if cell.status == "accepted"
                && cell.solved_time_sec.is_some()
                && cell.solved_time_sec == fastest.get(label).copied()
            {
                Some(true)
            } else {
                None
            };
        }
    }
}

/// True when `viewer` must not see the scoreboard yet: the contest hides verdicts, it has not
/// ended and the viewer is neither its teacher nor an admin (#105).
pub(crate) fn standings_hidden_from(
    contest: &ContestRecord,
    viewer: &AuthUser,
    now: DateTime<Utc>,
) -> bool {
    contest.hide_verdict && now < contest.end_time && !is_contest_organizer(contest, viewer)
}

/// True when verdicts of `contest` are hidden from `viewer` right now (#105). The same rule
/// as the scoreboard: nobody but the teacher and admins sees results before the end.
pub(crate) fn verdicts_hidden_from(
    contest: &ContestRecord,
    viewer: Option<&AuthUser>,
    now: DateTime<Utc>,
) -> bool {
    contest.hide_verdict
        && now < contest.end_time
        && !viewer.is_some_and(|u| is_contest_organizer(contest, u))
}

/// Deductions of a contest as (user id, problem id, percent).
async fn load_deductions(
    state: &AppState,
    contest_id: i64,
) -> Result<Vec<(i64, i64, i32)>, String> {
    if let Some(ref db) = state.db {
        return db.list_contest_deductions(contest_id).await;
    }
    let mut list: Vec<_> = crate::state::read_lock(&state.contest_deductions)
        .iter()
        .filter(|((cid, _, _), _)| *cid == contest_id)
        .map(|((_, user_id, problem_id), percent)| (*user_id, *problem_id, *percent))
        .collect();
    list.sort_unstable();
    Ok(list)
}

async fn compute_standings_for_viewer(
    state: &AppState,
    contest: &ContestRecord,
    auth_user: &AuthUser,
) -> Result<Vec<ContestStandingRecord>, String> {
    let now = Utc::now();
    let is_in_freeze = contest
        .freeze_time
        .is_some_and(|freeze| now >= freeze && now < contest.end_time);

    let is_god_view = auth_user.role.is_admin()
        || (auth_user.role.is_subadmin_or_higher() && contest.created_by == auth_user.id);

    // A contest that hides verdicts also hides the scoreboard from students until it ends (#105).
    if standings_hidden_from(contest, auth_user, now) {
        return Ok(Vec::new());
    }

    let raw_standings = if let Some(ref db) = state.db {
        db.get_contest_standings(contest.id).await?
    } else {
        let standings_map = crate::state::read_lock(&state.contest_standings);
        standings_map
            .get(&contest.slug)
            .cloned()
            .unwrap_or_default()
    };

    // Rows saved before #85 may still contain the organizer.
    let mut raw_standings = raw_standings;
    raw_standings.retain(|row| row.user_id != contest.created_by);

    // Points the teacher took off come first: the fastest solve, the ranking and the freeze all
    // work on the result that counts.
    let deductions = load_deductions(state, contest.id).await?;
    if !deductions.is_empty() {
        let labels: HashMap<i64, String> = load_contest_problem_dtos(state, contest.id)
            .await
            .into_iter()
            .map(|p| (p.problem_id, p.display_label))
            .collect();
        for (user_id, problem_id, percent) in deductions {
            let row = raw_standings.iter_mut().find(|r| r.user_id == user_id);
            if let (Some(row), Some(label)) = (row, labels.get(&problem_id)) {
                crate::scoring::apply_deduction(contest.rule_type, row, label, percent);
                // Other students see the new score, not that it was taken off.
                if !is_god_view && user_id != auth_user.id {
                    if let Some(cell) = row.problem_breakdown.get_mut(label) {
                        cell.deducted_percent = None;
                    }
                }
            }
        }
    }

    // Mark the fastest correct answer of every problem (ICPC). Done on the full rows, so a
    // result hidden by the freeze is never marked for a student who cannot see it.
    mark_fastest_solves(contest.rule_type, &mut raw_standings);

    let final_standings = if is_in_freeze && !is_god_view {
        let mut masked = raw_standings;
        for row in &mut masked {
            // During the freeze a student still sees their own results; only the others are hidden.
            if row.user_id != auth_user.id {
                crate::scoring::mask_frozen_row(contest.rule_type, row);
            }
        }
        crate::scoring::sort_and_rank(&mut masked);
        masked
    } else {
        let mut rows = raw_standings;
        crate::scoring::sort_and_rank(&mut rows);
        rows
    };

    Ok(final_standings)
}

/// GET /api/v1/contests/:slug/standings — GATED by Contest Access Gatekeeper with Scoreboard Freeze Masking.
pub async fn get_contest_standings(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(slug): Path<String>,
) -> Result<Json<StandingsResponse>, (StatusCode, Json<serde_json::Value>)> {
    let contest = find_contest_by_slug(&state, &slug).await?;

    if let Err(auth_err) = verify_contest_access(&state, &auth_user, &contest, true).await {
        return Err((
            auth_err.status,
            Json(serde_json::json!({
                "error_code": auth_err.code,
                "message": auth_err.message,
                "contest_slug": slug
            })),
        ));
    }

    let now = Utc::now();
    let is_in_freeze = contest
        .freeze_time
        .is_some_and(|freeze| now >= freeze && now < contest.end_time);

    let is_god_view = auth_user.role.is_admin()
        || (auth_user.role.is_subadmin_or_higher() && contest.created_by == auth_user.id);

    let final_standings = compute_standings_for_viewer(&state, &contest, &auth_user)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?;

    Ok(Json(StandingsResponse {
        contest_slug: slug,
        is_frozen: is_in_freeze,
        is_hidden: standings_hidden_from(&contest, &auth_user, now),
        is_god_view,
        standings: final_standings,
    }))
}

/// Text of one problem cell in the exported results.
fn export_cell_text(rule: ScoringRule, cell: Option<&ProblemScoreboardCell>) -> String {
    let Some(cell) = cell.filter(|c| c.status != "unattempted") else {
        return String::new();
    };
    if rule != ScoringRule::Icpc {
        return match cell.deducted_percent {
            Some(percent) => format!("{} (đã trừ {percent}%)", cell.score),
            None => cell.score.to_string(),
        };
    }
    if cell.deducted_percent.is_some() {
        return format!("Huỷ kết quả - {} lần nộp", cell.attempts);
    }
    if cell.status == "accepted" {
        let minute = cell.solved_time_sec.unwrap_or(0) / 60;
        format!("Đúng - phút {minute} - {} lần nộp", cell.attempts)
    } else {
        format!("Sai - {} lần nộp", cell.attempts)
    }
}

/// GET /api/v1/contests/:slug/standings/export — contest results as a UTF-8 BOM CSV (opens in
/// Excel). Only the contest's teacher and admins. Registered students who never submitted are
/// listed at the end, so the file covers the whole class.
pub async fn export_contest_standings(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(slug): Path<String>,
) -> Result<Response, (StatusCode, Json<serde_json::Value>)> {
    let contest = find_contest_by_slug(&state, &slug).await?;
    if !is_contest_organizer(&contest, &auth_user) {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error_code": "CONTEST_FORBIDDEN",
                "message": "Chỉ giảng viên tạo kỳ thi hoặc quản trị viên mới tải được kết quả."
            })),
        ));
    }

    let database_error = |e: String| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
        )
    };
    let rows = compute_standings_for_viewer(&state, &contest, &auth_user)
        .await
        .map_err(database_error)?;
    let contestants = if let Some(ref db) = state.db {
        db.list_contestants(contest.id)
            .await
            .map_err(database_error)?
    } else {
        let participants = crate::state::read_lock(&state.contest_participants);
        let users = crate::state::read_lock(&state.users);
        let mut list: Vec<_> = users
            .values()
            .filter(|u| participants.contains(&(contest.id, u.id)))
            .filter(|u| u.id != contest.created_by && !u.role.is_admin())
            .map(|u| {
                (
                    u.id,
                    u.username.clone(),
                    u.student_code.clone(),
                    u.full_name.clone(),
                )
            })
            .collect();
        list.sort_by(|a, b| a.1.cmp(&b.1));
        list
    };
    let problems = load_contest_problem_dtos(&state, contest.id).await;
    let icpc = contest.rule_type == ScoringRule::Icpc;

    let mut lines: Vec<Vec<String>> = Vec::with_capacity(rows.len() + 1);
    let mut head: Vec<String> = ["Hạng", "MSSV", "Tên đăng nhập", "Họ và tên"]
        .map(String::from)
        .to_vec();
    if icpc {
        head.extend(["Số bài đúng", "Penalty (phút)"].map(String::from));
    } else {
        head.push("Tổng điểm".to_string());
    }
    head.extend(
        problems
            .iter()
            .map(|p| format!("{} - {}", p.display_label, p.title)),
    );
    head.push("Ghi chú".to_string());
    let columns = head.len();
    lines.push(head);

    let ranked: std::collections::HashSet<i64> = rows.iter().map(|r| r.user_id).collect();
    for row in &rows {
        let mut line = vec![
            row.rank.to_string(),
            row.student_code.clone().unwrap_or_default(),
            row.username.clone(),
            row.full_name.clone(),
            row.total_score.to_string(),
        ];
        if icpc {
            line.push((row.total_penalty_sec / 60).to_string());
        }
        line.extend(problems.iter().map(|p| {
            export_cell_text(
                contest.rule_type,
                row.problem_breakdown.get(&p.display_label),
            )
        }));
        line.push(String::new());
        lines.push(line);
    }
    for (user_id, username, student_code, full_name) in contestants {
        if ranked.contains(&user_id) {
            continue;
        }
        let mut line = vec![
            String::new(),
            student_code.unwrap_or_default(),
            username,
            full_name,
            "0".to_string(),
        ];
        line.resize(columns - 1, String::new());
        line.push("Không nộp bài".to_string());
        lines.push(line);
    }

    let mut csv = String::from('\u{FEFF}');
    for line in lines {
        let cells: Vec<String> = line
            .iter()
            .map(|c| crate::routes::classes::csv_escape(c))
            .collect();
        csv.push_str(&cells.join(","));
        csv.push_str("\r\n");
    }

    let safe_slug: String = slug
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"KetQua_{safe_slug}.csv\""),
            ),
        ],
        csv,
    )
        .into_response())
}

/// GET /api/v1/contests/:slug/stream — SSE real-time contest standings updates.
pub async fn stream_contest_standings(
    auth_user: AuthUser,
    Path(slug): Path<String>,
    State(state): State<AppState>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, (StatusCode, Json<serde_json::Value>)>
{
    let contest = find_contest_by_slug(&state, &slug).await?;

    if let Err(auth_err) = verify_contest_access(&state, &auth_user, &contest, true).await {
        return Err((
            auth_err.status,
            Json(serde_json::json!({
                "error_code": auth_err.code,
                "message": auth_err.message,
                "contest_slug": slug
            })),
        ));
    }

    let initial_standings = compute_standings_for_viewer(&state, &contest, &auth_user)
        .await
        .unwrap_or_default();

    let mut rx = state.event_broadcaster.subscribe();
    let contest_id = contest.id;
    let auth_user_clone = auth_user.clone();
    let state_clone = state.clone();
    let fallback_contest = contest.clone();

    let stream = async_stream::stream! {
        let mut last_json = serde_json::to_string(&initial_standings).unwrap_or_default();
        yield Ok(Event::default().data(last_json.clone()));

        // Besides finished submissions, re-check on a timer: the contest itself can change
        // (extended, freeze moved) or reach its end without any new submission.
        let mut poll = tokio::time::interval(standings_poll_interval());
        poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        poll.tick().await; // the first tick fires at once
        // At most one refresh every STANDINGS_REFRESH_GAP: a burst of results is merged into one.
        let mut last_refresh: Option<tokio::time::Instant> = None;
        loop {
            tokio::select! {
                received = rx.recv() => {
                    let relevant = match received {
                        // When a submission finishes evaluation, the standings of its contest change.
                        Ok(event) => event.verdict.is_final() && event.contest_id == Some(contest_id),
                        // Missed some events: refresh to be safe.
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => true,
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    };
                    if !relevant {
                        continue;
                    }
                    if let Some(last) = last_refresh {
                        let elapsed = last.elapsed();
                        if elapsed < STANDINGS_REFRESH_GAP {
                            tokio::time::sleep(STANDINGS_REFRESH_GAP - elapsed).await;
                        }
                    }
                    // Everything that arrived meanwhile is covered by the refresh below.
                    while rx.try_recv().is_ok() {}
                }
                _ = poll.tick() => {}
            }
            last_refresh = Some(tokio::time::Instant::now());
            // Reload the contest every time: its times may have been edited (e.g. a longer freeze).
            let current = match load_contest_by_id(&state_clone, contest_id).await {
                Ok(Some(c)) => c,
                _ => fallback_contest.clone(),
            };
            if let Ok(updated) = compute_standings_for_viewer(&state_clone, &current, &auth_user_clone).await {
                let json = serde_json::to_string(&updated).unwrap_or_default();
                // Nothing changed (the usual outcome of a timer tick): stay quiet.
                if json != last_json {
                    last_json = json.clone();
                    yield Ok(Event::default().data(json));
                }
            }
        }
    };

    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}

/// The report plus what the teacher already decided about it.
#[derive(Debug, Serialize)]
pub struct PlagiarismReviewDto {
    #[serde(flatten)]
    pub report: PlagiarismReportDto,
    pub rule_type: ScoringRule,
    /// Case id -> "meet" | "ok".
    pub decisions: HashMap<String, String>,
    pub deductions: Vec<DeductionDto>,
}

#[derive(Debug, Serialize)]
pub struct DeductionDto {
    pub user_id: i64,
    pub problem_id: i64,
    pub percent: i32,
}

#[derive(Debug, Deserialize)]
pub struct CaseDecisionRequest {
    pub case_id: String,
    /// "meet", "ok", or null to clear the decision.
    pub decision: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DeductionRequest {
    pub user_id: i64,
    pub problem_id: i64,
    /// 0 removes the deduction. ICPC contests only accept 0 and 100.
    pub percent: i32,
}

fn contest_db_error(e: impl AsRef<str>) -> (StatusCode, Json<serde_json::Value>) {
    contest_error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "DATABASE_ERROR",
        e.as_ref(),
    )
}

/// PUT /api/v1/subadmin/contests/:slug/case-decisions — what the teacher decided about a case.
pub async fn set_case_decision(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path(slug): Path<String>,
    Json(payload): Json<CaseDecisionRequest>,
) -> Result<StatusCode, (StatusCode, Json<serde_json::Value>)> {
    let contest = find_contest_by_slug(&state, &slug).await?;
    require_contest_organizer(&contest, &subadmin.0)?;

    let case_id = payload.case_id.trim();
    let decision = payload.decision.as_deref();
    if case_id.is_empty()
        || case_id.len() > 200
        || decision.is_some_and(|d| !matches!(d, "meet" | "ok"))
    {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "INVALID_DECISION",
            "Kết luận không hợp lệ.",
        ));
    }

    if let Some(ref db) = state.db {
        db.set_case_decision(contest.id, case_id, decision, subadmin.0.id)
            .await
            .map_err(contest_db_error)?;
    } else {
        let mut decisions = crate::state::write_lock(&state.contest_case_decisions);
        let key = (contest.id, case_id.to_string());
        match decision {
            Some(d) => decisions.insert(key, d.to_string()),
            None => decisions.remove(&key),
        };
    }
    Ok(StatusCode::NO_CONTENT)
}

/// PUT /api/v1/subadmin/contests/:slug/deductions — takes points off one student's answer.
pub async fn set_contest_deduction(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path(slug): Path<String>,
    Json(payload): Json<DeductionRequest>,
) -> Result<StatusCode, (StatusCode, Json<serde_json::Value>)> {
    let contest = find_contest_by_slug(&state, &slug).await?;
    require_contest_organizer(&contest, &subadmin.0)?;

    let DeductionRequest {
        user_id,
        problem_id,
        percent,
    } = payload;
    if !(0..=100).contains(&percent) {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "INVALID_DEDUCTION",
            "Mức trừ điểm phải từ 0 đến 100%.",
        ));
    }
    if contest.rule_type == ScoringRule::Icpc && !matches!(percent, 0 | 100) {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "INVALID_DEDUCTION",
            "Kỳ thi ICPC chỉ tính đúng hoặc sai, nên chỉ giữ hoặc huỷ kết quả của bài.",
        ));
    }
    let in_contest = load_contest_problem_dtos(&state, contest.id)
        .await
        .iter()
        .any(|p| p.problem_id == problem_id);
    let is_participant = if let Some(ref db) = state.db {
        db.is_contest_participant(contest.id, user_id)
            .await
            .map_err(contest_db_error)?
    } else {
        crate::state::read_lock(&state.contest_participants).contains(&(contest.id, user_id))
    };
    if !in_contest || !is_participant {
        return Err(contest_error(
            StatusCode::NOT_FOUND,
            "CONTEST_ANSWER_NOT_FOUND",
            "Không tìm thấy sinh viên hoặc đề này trong kỳ thi.",
        ));
    }

    if let Some(ref db) = state.db {
        db.set_contest_deduction(contest.id, user_id, problem_id, percent, subadmin.0.id)
            .await
            .map_err(contest_db_error)?;
    } else {
        let mut deductions = crate::state::write_lock(&state.contest_deductions);
        let key = (contest.id, user_id, problem_id);
        if percent == 0 {
            deductions.remove(&key);
        } else {
            deductions.insert(key, percent);
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

/// GET /api/v1/subadmin/contests/:slug/stats: post-contest statistics for the organizer.
///
/// Counts only registered contestants. Like the plagiarism report it is limited to the contest's
/// creator and admins, and it works while the contest runs too (the page says it is still open).
pub async fn get_contest_stats(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path(slug): Path<String>,
) -> Result<Json<ContestStats>, (StatusCode, Json<serde_json::Value>)> {
    let contest = find_contest_by_slug(&state, &slug).await?;
    require_contest_organizer(&contest, &subadmin.0)?;

    let problems: Vec<StatsProblem> = load_contest_problem_dtos(&state, contest.id)
        .await
        .into_iter()
        .map(|p| StatsProblem {
            problem_id: p.problem_id,
            label: p.display_label,
            title: p.title,
            points: p.points,
        })
        .collect();

    let (submissions, participants): (Vec<SubmissionRecord>, HashSet<i64>) =
        if let Some(ref db) = state.db {
            let rows = db
                .list_contest_submissions(contest.id)
                .await
                .map_err(contest_db_error)?;
            let contestants = db
                .list_contestants(contest.id)
                .await
                .map_err(contest_db_error)?;
            (
                rows.into_iter().map(|(s, _)| s).collect(),
                contestants.into_iter().map(|(id, ..)| id).collect(),
            )
        } else {
            let subs = crate::state::read_lock(&state.submissions)
                .iter()
                .filter(|s| s.contest_id == Some(contest.id))
                .cloned()
                .collect();
            let registered: Vec<i64> = crate::state::read_lock(&state.contest_participants)
                .iter()
                .filter(|(cid, _)| *cid == contest.id)
                .map(|(_, uid)| *uid)
                .collect();
            let users = crate::state::read_lock(&state.users);
            let contestants = registered
                .into_iter()
                .filter(|uid| {
                    *uid != contest.created_by && users.get(uid).is_some_and(|u| !u.role.is_admin())
                })
                .collect();
            (subs, contestants)
        };

    let status = compute_contest_status(&contest, Utc::now());
    Ok(Json(compute_stats(
        &contest.slug,
        &status,
        contest.start_time,
        &problems,
        &participants,
        &submissions,
    )))
}

/// GET /api/v1/subadmin/contests/:slug/plagiarism — groups of near-identical submissions.
pub async fn get_plagiarism_report(
    State(state): State<AppState>,
    subadmin: SubadminUser,
    Path(slug): Path<String>,
) -> Result<Json<PlagiarismReviewDto>, (StatusCode, Json<serde_json::Value>)> {
    let contest = find_contest_by_slug(&state, &slug).await?;
    // Only the teacher who made the contest (or an admin) reads the report: it shows students' code.
    require_contest_organizer(&contest, &subadmin.0)?;

    if !contest.enable_plagiarism_detection {
        return Err(contest_error(
            StatusCode::FORBIDDEN,
            "PLAGIARISM_DISABLED",
            "Kỳ thi này không bật tính năng phát hiện bài làm giống nhau.",
        ));
    }

    let (submissions, student_codes): (Vec<SubmissionRecord>, HashMap<i64, Option<String>>) =
        if let Some(ref db) = state.db {
            let rows = db.list_contest_submissions(contest.id).await.map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
                )
            })?;
            let codes = rows
                .iter()
                .map(|(s, code)| (s.user_id, code.clone()))
                .collect();
            (rows.into_iter().map(|(s, _)| s).collect(), codes)
        } else {
            let subs: Vec<SubmissionRecord> = crate::state::read_lock(&state.submissions)
                .iter()
                .filter(|s| s.contest_id == Some(contest.id))
                .cloned()
                .collect();
            let users = crate::state::read_lock(&state.users);
            let codes = subs
                .iter()
                .map(|s| {
                    let code = users.get(&s.user_id).and_then(|u| u.student_code.clone());
                    (s.user_id, code)
                })
                .collect();
            (subs, codes)
        };

    let problem_ids: std::collections::BTreeSet<i64> =
        submissions.iter().map(|s| s.problem_id).collect();
    let mut references = HashMap::new();
    for id in problem_ids {
        if let Ok(Some(problem)) = state.load_problem_by_id(id).await {
            references.insert(id, reference_forms(&problem.solution_queries));
        }
    }

    let decisions = if let Some(ref db) = state.db {
        db.list_case_decisions(contest.id)
            .await
            .map_err(contest_db_error)?
    } else {
        crate::state::read_lock(&state.contest_case_decisions)
            .iter()
            .filter(|((cid, _), _)| *cid == contest.id)
            .map(|((_, case_id), decision)| (case_id.clone(), decision.clone()))
            .collect()
    };
    let deductions = load_deductions(&state, contest.id)
        .await
        .map_err(contest_db_error)?
        .into_iter()
        .map(|(user_id, problem_id, percent)| DeductionDto {
            user_id,
            problem_id,
            percent,
        })
        .collect();

    Ok(Json(PlagiarismReviewDto {
        report: build_report(
            &contest.slug,
            &contest.title,
            &submissions,
            &student_codes,
            &references,
        ),
        rule_type: contest.rule_type,
        decisions,
        deductions,
    }))
}

// ---------------------------------------------------------------------------
// Editing and deleting contests (#73)
// ---------------------------------------------------------------------------

/// Whether a contest may be seen by `viewer`. Hidden contests (deleted after
/// they already had submissions) are only visible to their organizer.
pub(crate) fn can_view_contest(contest: &ContestRecord, viewer: Option<&AuthUser>) -> bool {
    contest.is_published || viewer.is_some_and(|u| is_contest_organizer(contest, u))
}

#[derive(Debug, Deserialize)]
pub struct UpdateContestRequest {
    pub title: Option<String>,
    pub description_md: Option<String>,
    pub rule_type: Option<ScoringRule>,
    pub allowed_dialects: Option<Vec<Dialect>>,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    /// An empty string removes the freeze.
    pub freeze_time: Option<String>,
    pub penalty_minutes: Option<i32>,
    pub problem_ids: Option<Vec<i64>>,
    pub problem_customizations: Option<HashMap<i64, ProblemCustomizationInput>>,
    /// "public" | "password" | "classroom". Only before the contest starts.
    pub privacy_mode: Option<String>,
    pub access_password: Option<String>,
    pub class_code: Option<String>,
    pub enable_plagiarism_detection: Option<bool>,
    /// Only before the contest starts (switching it mid-contest would leak or hide results).
    pub hide_verdict: Option<bool>,
}

fn parse_time(raw: &str, code: &str, field: &str) -> Result<DateTime<Utc>, ApiError> {
    DateTime::parse_from_rfc3339(raw.trim())
        .map(|d| d.with_timezone(&Utc))
        .map_err(|_| {
            contest_error(
                StatusCode::BAD_REQUEST,
                code,
                &format!("{field} không hợp lệ."),
            )
        })
}

fn require_contest_organizer(contest: &ContestRecord, user: &AuthUser) -> Result<(), ApiError> {
    if is_contest_organizer(contest, user) {
        Ok(())
    } else {
        Err(contest_error(
            StatusCode::FORBIDDEN,
            "NOT_CONTEST_OWNER",
            "Chỉ người tạo kỳ thi hoặc quản trị viên mới được sửa kỳ thi này.",
        ))
    }
}

/// Finds the class `code` and checks that `user` may attach contests to it: the class's instructor or an admin.
async fn class_id_for_organizer(
    state: &AppState,
    code: &str,
    user: &AuthUser,
) -> Result<i64, ApiError> {
    let found = if let Some(ref db) = state.db {
        db.get_class_id_and_instructor_by_code(code)
            .await
            .map_err(|e| contest_error(StatusCode::INTERNAL_SERVER_ERROR, "DATABASE_ERROR", &e))?
    } else {
        let classes = crate::state::read_lock(&state.classes);
        let instructors = crate::state::read_lock(&state.class_instructors);
        classes
            .iter()
            .find(|c| c.code.eq_ignore_ascii_case(code))
            .and_then(|c| instructors.get(&c.id).map(|inst_id| (c.id, *inst_id)))
    };
    let (class_id, instructor_id) = found.ok_or_else(|| {
        contest_error(
            StatusCode::BAD_REQUEST,
            "CLASS_NOT_FOUND",
            &format!("Không tìm thấy lớp '{code}'."),
        )
    })?;
    if !user.role.is_admin() && instructor_id != user.id {
        return Err(contest_error(
            StatusCode::FORBIDDEN,
            "FORBIDDEN",
            "Chỉ giảng viên phụ trách lớp này hoặc quản trị viên mới được gắn kỳ thi cho lớp.",
        ));
    }
    Ok(class_id)
}

fn hash_contest_password(password: &str) -> Result<String, ApiError> {
    hash_password(password.trim())
        .map_err(|e| contest_error(StatusCode::INTERNAL_SERVER_ERROR, "HASHING_ERROR", &e))
}

/// PUT /api/v1/contests/:slug — change a contest (its creator or an admin).
///
/// Before the start everything but the slug can change. Once the contest has
/// started only the safe parts can (title, rules text, end time, freeze,
/// password, plagiarism report): the problem list, scoring rule and start time
/// would make the scoreboard wrong. An ended contest is read-only.
#[allow(clippy::too_many_lines)]
pub async fn update_contest(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(slug): Path<String>,
    Json(payload): Json<UpdateContestRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let mut contest = find_contest_by_slug(&state, &slug).await?;
    require_contest_organizer(&contest, &auth_user)?;

    let now = Utc::now();
    if now >= contest.end_time {
        return Err(contest_error(
            StatusCode::CONFLICT,
            "CONTEST_ENDED_LOCKED",
            "Kỳ thi đã kết thúc thì không sửa được nữa.",
        ));
    }
    let started = now >= contest.start_time;
    if started
        && (payload.rule_type.is_some()
            || payload.allowed_dialects.is_some()
            || payload.start_time.is_some()
            || payload.penalty_minutes.is_some()
            || payload.problem_ids.is_some()
            || payload.problem_customizations.is_some()
            || payload.privacy_mode.is_some()
            || payload.hide_verdict.is_some()
            || payload.class_code.is_some())
    {
        return Err(contest_error(
            StatusCode::CONFLICT,
            "CONTEST_STARTED_LOCKED",
            "Khi kỳ thi đã bắt đầu, chỉ sửa được tên, nội dung luật, giờ kết thúc, giờ đóng băng, mật khẩu và báo cáo bài giống nhau.",
        ));
    }

    if let Some(title) = payload.title.as_deref() {
        let title = title.trim();
        if title.is_empty() {
            return Err(contest_error(
                StatusCode::BAD_REQUEST,
                "INVALID_TITLE",
                "Tên kỳ thi không được để trống.",
            ));
        }
        if title.chars().count() > MAX_CONTEST_TITLE_CHARS {
            return Err(contest_error(
                StatusCode::BAD_REQUEST,
                "INVALID_TITLE",
                "Tên kỳ thi tối đa 255 ký tự.",
            ));
        }
        contest.title = title.to_string();
    }
    if let Some(description) = payload.description_md.as_deref() {
        let description = description.trim();
        contest.description_md = (!description.is_empty()).then(|| description.to_string());
    }

    if let Some(raw) = payload.start_time.as_deref() {
        contest.start_time = parse_time(raw, "INVALID_START_TIME", "start_time")?;
    }
    if let Some(raw) = payload.end_time.as_deref() {
        contest.end_time = parse_time(raw, "INVALID_END_TIME", "end_time")?;
    }
    if contest.end_time <= contest.start_time {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "INVALID_CONTEST_WINDOW",
            "Thời gian kết thúc phải sau thời gian bắt đầu.",
        ));
    }
    if contest.end_time <= now {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "CONTEST_ALREADY_ENDED",
            "Thời gian kết thúc đã ở trong quá khứ.",
        ));
    }
    if let Some(raw) = payload.freeze_time.as_deref() {
        contest.freeze_time = if raw.trim().is_empty() {
            None
        } else {
            Some(parse_time(raw, "INVALID_FREEZE_TIME", "freeze_time")?)
        };
    }
    if let Some(freeze) = contest.freeze_time {
        if freeze <= contest.start_time || freeze >= contest.end_time {
            return Err(contest_error(
                StatusCode::BAD_REQUEST,
                "INVALID_FREEZE_TIME",
                "Thời gian đóng băng phải sau lúc bắt đầu và trước lúc kết thúc.",
            ));
        }
    }

    if let Some(rule) = payload.rule_type {
        contest.rule_type = rule;
    }
    if let Some(dialects) = payload.allowed_dialects.clone() {
        contest.allowed_dialects = if dialects.is_empty() {
            vec![Dialect::Mssql]
        } else {
            dialects
        };
    }
    if let Some(penalty) = payload.penalty_minutes {
        contest.penalty_minutes = penalty.max(0);
    }
    if let Some(flag) = payload.enable_plagiarism_detection {
        contest.enable_plagiarism_detection = flag;
    }
    if let Some(flag) = payload.hide_verdict {
        contest.hide_verdict = flag;
    }

    let new_password = payload
        .access_password
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty());
    match payload.privacy_mode.as_deref() {
        None => {
            if let Some(pw) = new_password {
                if contest.access_password_hash.is_none() {
                    return Err(contest_error(
                        StatusCode::BAD_REQUEST,
                        "INVALID_PRIVACY",
                        "Kỳ thi này chưa có mật khẩu; hãy chọn chế độ có mật khẩu trước.",
                    ));
                }
                contest.access_password_hash = Some(hash_contest_password(pw)?);
            }
        }
        Some("public") => {
            contest.access_password_hash = None;
            contest.class_id = None;
        }
        Some("password") => {
            match new_password {
                Some(pw) => contest.access_password_hash = Some(hash_contest_password(pw)?),
                None if contest.access_password_hash.is_some() => {}
                None => {
                    return Err(contest_error(
                        StatusCode::BAD_REQUEST,
                        "INVALID_PRIVACY",
                        "Hãy nhập mật khẩu cho kỳ thi.",
                    ));
                }
            }
            contest.class_id = None;
        }
        Some("classroom") => {
            let code = payload
                .class_code
                .as_deref()
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .ok_or_else(|| {
                    contest_error(
                        StatusCode::BAD_REQUEST,
                        "INVALID_PRIVACY",
                        "Hãy chọn lớp được tham gia.",
                    )
                })?;
            contest.class_id = Some(class_id_for_organizer(&state, code, &auth_user).await?);
            contest.access_password_hash = None;
        }
        Some(_) => {
            return Err(contest_error(
                StatusCode::BAD_REQUEST,
                "INVALID_PRIVACY",
                "Chế độ riêng tư phải là công khai, mật khẩu hoặc lớp học.",
            ));
        }
    }

    let problems = match payload.problem_ids.as_deref() {
        Some(ids) => {
            let attached = load_contest_problem_dtos(&state, contest.id)
                .await
                .into_iter()
                .map(|p| p.problem_id)
                .collect();
            Some(
                build_problem_labels(
                    &state,
                    &auth_user,
                    &attached,
                    ids,
                    payload.problem_customizations.as_ref(),
                )
                .await?,
            )
        }
        None => None,
    };

    if let Some(ref db) = state.db {
        db.update_contest(&contest, problems.as_deref())
            .await
            .map_err(|e| {
                contest_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "CONTEST_UPDATE_FAILED",
                    &e,
                )
            })?;
    } else {
        let contest_id = contest.id;
        crate::state::write_lock(&state.contests).insert(contest.slug.clone(), contest);
        if let Some(list) = problems {
            let tuples = {
                let probs_map = crate::state::read_lock(&state.problems);
                list.into_iter()
                    .filter_map(|(pid, label, pts)| {
                        probs_map
                            .values()
                            .find(|p| p.id == pid)
                            .map(|p| (pid, label, p.title.clone(), p.slug.clone(), pts))
                    })
                    .collect()
            };
            crate::state::write_lock(&state.contest_problems).insert(contest_id, tuples);
        }
    }

    Ok(Json(serde_json::json!({ "slug": slug })))
}

/// DELETE /api/v1/contests/:slug — remove a contest (its creator or an admin).
///
/// A contest nobody has submitted to is deleted. One that already has
/// submissions is only hidden, so students keep their history.
pub async fn delete_contest(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(slug): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let contest = find_contest_by_slug(&state, &slug).await?;
    require_contest_organizer(&contest, &auth_user)?;

    let submission_count = if let Some(ref db) = state.db {
        db.contest_submission_count(contest.id)
            .await
            .map_err(|e| contest_error(StatusCode::INTERNAL_SERVER_ERROR, "DATABASE_ERROR", &e))?
    } else {
        let subs = crate::state::read_lock(&state.submissions);
        i64::try_from(
            subs.iter()
                .filter(|s| s.contest_id == Some(contest.id))
                .count(),
        )
        .unwrap_or(i64::MAX)
    };

    let action = if submission_count == 0 {
        if let Some(ref db) = state.db {
            db.delete_contest(contest.id).await.map_err(|e| {
                contest_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "CONTEST_DELETE_FAILED",
                    &e,
                )
            })?;
        } else {
            crate::state::write_lock(&state.contests).remove(&contest.slug);
            crate::state::write_lock(&state.contest_problems).remove(&contest.id);
            crate::state::write_lock(&state.contest_standings).remove(&contest.slug);
            crate::state::write_lock(&state.contest_participants)
                .retain(|(cid, _)| *cid != contest.id);
        }
        "deleted"
    } else {
        if let Some(ref db) = state.db {
            db.set_contest_published(contest.id, false)
                .await
                .map_err(|e| {
                    contest_error(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "CONTEST_DELETE_FAILED",
                        &e,
                    )
                })?;
        } else if let Some(c) = crate::state::write_lock(&state.contests).get_mut(&contest.slug) {
            c.is_published = false;
        }
        "hidden"
    };

    Ok(Json(serde_json::json!({ "action": action })))
}
