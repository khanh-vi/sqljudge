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
use std::collections::HashMap;
use std::convert::Infallible;
use std::time::Duration;

use crate::auth::jwt::verify_jwt;
use crate::auth::{hash_password, verify_password, AuthError, AuthUser, SubadminUser};
use crate::models::{
    ClassroomDto, ContestRecord, ContestStandingRecord, PlagiarismCluster, PlagiarismUserInfo,
    StudentGradeDto,
};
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
        let problems = load_contest_problem_dtos(&state, c.id).await;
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

    let problems = load_contest_problem_dtos(&state, contest.id).await;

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
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateContestResponse {
    pub contest_id: i64,
    pub slug: String,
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
                    "message": "start_time must be a valid RFC3339 timestamp."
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
                    "message": "end_time must be a valid RFC3339 timestamp."
                })),
            )
        })?;
    if end_time <= start_time {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error_code": "INVALID_CONTEST_WINDOW",
                "message": "end_time must be after start_time."
            })),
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
                            "message": "freeze_time must be a valid RFC3339 timestamp."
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
                "freeze_time must be after start_time and before end_time.",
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
            "slug must be 3-120 characters: lowercase letters, digits and '-'.",
        ));
    }
    if payload.title.trim().is_empty() {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "INVALID_TITLE",
            "title must not be empty.",
        ));
    }
    if payload.problem_ids.is_empty() {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "NO_PROBLEMS",
            "A contest needs at least one problem.",
        ));
    }
    let mut seen_ids = std::collections::HashSet::new();
    if !payload.problem_ids.iter().all(|id| seen_ids.insert(*id)) {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "DUPLICATE_PROBLEM",
            "Each problem can appear only once in a contest.",
        ));
    }
    for pid in &payload.problem_ids {
        match state.load_problem_by_id(*pid).await {
            Ok(Some(_)) => {}
            Ok(None) => {
                return Err(contest_error(
                    StatusCode::BAD_REQUEST,
                    "UNKNOWN_PROBLEM",
                    &format!("Problem {pid} does not exist."),
                ));
            }
            Err(e) => {
                return Err(contest_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "DATABASE_ERROR",
                    &e,
                ));
            }
        }
    }
    if let Some(custom) = payload.problem_customizations.as_ref() {
        if custom.values().any(|c| c.points <= 0) {
            return Err(contest_error(
                StatusCode::BAD_REQUEST,
                "INVALID_POINTS",
                "Problem points must be greater than 0.",
            ));
        }
    }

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
            "Choose either a password or a class, not both.",
        ));
    }
    let class_id = match class_code {
        None => None,
        Some(code) => {
            let found = if let Some(ref db) = state.db {
                db.get_class_id_by_code(code).await.map_err(|e| {
                    contest_error(StatusCode::INTERNAL_SERVER_ERROR, "DATABASE_ERROR", &e)
                })?
            } else {
                let classes = crate::state::read_lock(&state.classes);
                classes.iter().find(|c| c.code == code).map(|c| c.id)
            };
            Some(found.ok_or_else(|| {
                contest_error(
                    StatusCode::BAD_REQUEST,
                    "CLASS_NOT_FOUND",
                    &format!("Class '{code}' does not exist."),
                )
            })?)
        }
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

    let mut problems_with_labels = Vec::with_capacity(payload.problem_ids.len());
    for (idx, pid) in payload.problem_ids.iter().enumerate() {
        let cust = payload
            .problem_customizations
            .as_ref()
            .and_then(|m| m.get(pid));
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
    let mut seen_labels = std::collections::HashSet::new();
    if !problems_with_labels
        .iter()
        .all(|(_, label, _)| seen_labels.insert(label.trim().to_string()))
    {
        return Err(contest_error(
            StatusCode::BAD_REQUEST,
            "DUPLICATE_LABEL",
            "Problem labels must be unique.",
        ));
    }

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
            &problems_with_labels,
        )
        .await
        .map_err(|e| {
            if e == crate::db::CONTEST_SLUG_EXISTS {
                contest_error(
                    StatusCode::CONFLICT,
                    "CONTEST_SLUG_EXISTS",
                    &format!("Contest '{slug}' already exists."),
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
                    "message": format!("Contest '{slug}' already exists.")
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

    let bypass_pw = auth_user.role.is_admin()
        || (auth_user.role.is_subadmin_or_higher() && contest.created_by == auth_user.id);
    if !bypass_pw {
        if let Some(ref hash) = contest.access_password_hash {
            let provided = payload
                .as_ref()
                .and_then(|p| p.0.access_password.as_deref())
                .unwrap_or("");
            if provided.is_empty() || !verify_password(provided, hash) {
                return Err((
                    StatusCode::FORBIDDEN,
                    Json(serde_json::json!({
                        "error_code": "INVALID_CONTEST_PASSWORD",
                        "message": "Invalid or missing contest access password."
                    })),
                ));
            }
        }
    }

    if !bypass_pw {
        if let Some(class_id) = contest.class_id {
            // In-memory mode keeps no class membership list, so only the
            // database path can enforce this.
            if let Some(ref db) = state.db {
                let allowed = db
                    .is_class_member_or_instructor(class_id, auth_user.id)
                    .await
                    .map_err(|e| {
                        contest_error(StatusCode::INTERNAL_SERVER_ERROR, "DATABASE_ERROR", &e)
                    })?;
                if !allowed {
                    return Err(contest_error(
                        StatusCode::FORBIDDEN,
                        "NOT_IN_CONTEST_CLASS",
                        "This contest is only open to students of its class.",
                    ));
                }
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
        message:
            "Successfully registered and joined contest. Problems and live scoreboard unlocked."
                .to_string(),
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
            message: "You must register and join this contest before accessing problems or the live scoreboard.".to_string(),
        });
    }

    if !allow_upcoming && now < contest.start_time {
        return Err(AuthError {
            status: StatusCode::FORBIDDEN,
            code: "CONTEST_NOT_STARTED",
            message: "Contest has not started yet. Please wait for the countdown to reach zero."
                .to_string(),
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
    pub is_god_view: bool,
    pub standings: Vec<ContestStandingRecord>,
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

    let raw_standings = if let Some(ref db) = state.db {
        db.get_contest_standings(contest.id).await?
    } else {
        let standings_map = crate::state::read_lock(&state.contest_standings);
        standings_map
            .get(&contest.slug)
            .cloned()
            .unwrap_or_default()
    };

    let final_standings = if is_in_freeze && !is_god_view {
        let mut masked = raw_standings;
        for row in &mut masked {
            crate::scoring::mask_frozen_row(contest.rule_type, row);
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
        is_god_view,
        standings: final_standings,
    }))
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
    let contest_clone = contest.clone();
    let auth_user_clone = auth_user.clone();
    let state_clone = state.clone();

    let stream = async_stream::stream! {
        let initial_json = serde_json::to_string(&initial_standings).unwrap_or_default();
        yield Ok(Event::default().data(initial_json));

        while let Ok(event) = rx.recv().await {
            // When a submission finishes evaluation, broadcast updated standings
            if event.verdict.is_final() {
                if let Ok(updated) = compute_standings_for_viewer(&state_clone, &contest_clone, &auth_user_clone).await {
                    let json = serde_json::to_string(&updated).unwrap_or_default();
                    yield Ok(Event::default().data(json));
                }
            }
        }
    };

    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}

/// GET /api/v1/subadmin/contests/:slug/plagiarism — AST plagiarism cluster analysis.
pub async fn get_plagiarism_report(
    State(state): State<AppState>,
    _subadmin: SubadminUser,
    Path(slug): Path<String>,
) -> Result<Json<Vec<PlagiarismCluster>>, (StatusCode, Json<serde_json::Value>)> {
    if let Some(ref db) = state.db {
        let contest = find_contest_by_slug(&state, &slug).await?;
        let clusters = db.get_plagiarism_clusters(contest.id).await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?;
        return Ok(Json(clusters));
    }

    let now = Utc::now();
    let sample_clusters = vec![PlagiarismCluster {
        problem_code: "QLGV01".to_string(),
        similarity_score: 0.94,
        match_type: "WINNOWING_FUZZY".to_string(),
        user_a: PlagiarismUserInfo {
            id: 3,
            username: "student_baryuh".to_string(),
            student_code: Some("22520001".to_string()),
            submitted_at: now - chrono::Duration::minutes(10),
            ip: Some("10.0.4.12".to_string()),
        },
        user_b: PlagiarismUserInfo {
            id: 4,
            username: "student_suspect".to_string(),
            student_code: Some("22520199".to_string()),
            submitted_at: now - chrono::Duration::minutes(9),
            ip: Some("10.0.4.12".to_string()),
        },
        time_delta_sec: 42,
        shared_ip: true,
    }];

    Ok(Json(sample_clusters))
}

/// GET /api/v1/classes — list university classrooms.
pub async fn list_classes(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<Json<Vec<ClassroomDto>>, (StatusCode, Json<serde_json::Value>)> {
    if let Some(ref db) = state.db {
        let classes = db.list_classes().await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?;
        return Ok(Json(classes));
    }

    let classes = crate::state::read_lock(&state.classes);
    Ok(Json(classes.clone()))
}

/// GET /api/v1/classes/:code/grades — student grades for a class section (Subadmin/Admin only).
pub async fn get_class_grades(
    State(state): State<AppState>,
    _subadmin: SubadminUser,
    Path(class_code): Path<String>,
) -> Result<Json<Vec<StudentGradeDto>>, (StatusCode, Json<serde_json::Value>)> {
    if let Some(ref db) = state.db {
        let grades = db.get_class_grades(&class_code).await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?;
        return Ok(Json(grades));
    }

    Ok(Json(vec![
        StudentGradeDto {
            student_code: "22520001".to_string(),
            full_name: "Nguyen Gia Huy".to_string(),
            class_code: class_code.clone(),
            solved_problems: 3,
            total_problems: 3,
            grade_10: 10.0,
            submissions_count: 32,
            last_submission_at: Some(Utc::now().to_rfc3339()),
        },
        StudentGradeDto {
            student_code: "22520145".to_string(),
            full_name: "Tran Thi Mai".to_string(),
            class_code,
            solved_problems: 2,
            total_problems: 3,
            grade_10: 6.67,
            submissions_count: 28,
            last_submission_at: Some(Utc::now().to_rfc3339()),
        },
    ]))
}

/// GET /api/v1/subadmin/classes/:id/gradebook/export — UTF-8 BOM CSV export for university MSSV.
pub async fn export_class_gradebook(
    State(state): State<AppState>,
    _subadmin: SubadminUser,
    Path(class_id): Path<i64>,
) -> Response {
    let mut csv_data = String::new();
    csv_data.push('\u{FEFF}');
    csv_data.push_str(
        "STT,MSSV,Ho_Va_Ten,Lop_Hoc_Phan,So_Bai_Giai,Tong_So_Bai,Diem_He_10,So_Lan_Nop\n",
    );

    if let Some(ref db) = state.db {
        if let Ok(grades) = db.get_class_grades(&class_id.to_string()).await {
            for (idx, g) in grades.iter().enumerate() {
                csv_data.push_str(&format!(
                    "{},{},{},{},{},{},{:.2},{}\n",
                    idx + 1,
                    g.student_code,
                    g.full_name,
                    g.class_code,
                    g.solved_problems,
                    g.total_problems,
                    g.grade_10,
                    g.submissions_count
                ));
            }
        }
    } else {
        csv_data.push_str("1,22520001,Nguyen Gia Huy,IT004.O21,15,15,10.0,32\n");
        csv_data.push_str("2,22520145,Tran Thi Mai,IT004.O21,14,15,9.33,28\n");
        csv_data.push_str("3,22520202,Le Van C,IT004.O21,12,15,8.0,40\n");
    }

    let filename = format!("attachment; filename=\"BangDiem_Lop_{class_id}_MSSV.csv\"");

    (
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, &filename),
        ],
        csv_data,
    )
        .into_response()
}
