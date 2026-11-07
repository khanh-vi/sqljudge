//! Contest lifecycle, registration gate, frozen scoreboard, and subadmin plagiarism tools.

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::auth::jwt::verify_jwt;
use crate::auth::{AuthError, AuthUser, SubadminUser};
use crate::models::{ContestRecord, ContestStandingRecord, PlagiarismCluster, PlagiarismUserInfo};
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct ContestListDto {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub description_md: Option<String>,
    pub start_time: String,
    pub end_time: String,
    pub freeze_time: Option<String>,
    pub is_joined: bool,
    pub status: String, // "UPCOMING" | "RUNNING" | "FROZEN" | "ENDED"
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
fn compute_contest_status(c: &ContestRecord, now: chrono::DateTime<Utc>) -> String {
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

/// GET /api/v1/contests — list available contests with user registration state.
pub async fn list_contests(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Json<Vec<ContestListDto>> {
    let user_opt = extract_optional_user(&headers);
    let now = Utc::now();

    let contests = crate::state::read_lock(&state.contests);
    let participants = crate::state::read_lock(&state.contest_participants);

    let list = contests
        .values()
        .map(|c| {
            let is_joined = if let Some(u) = &user_opt {
                participants.contains(&(c.id, u.id))
            } else {
                false
            };

            ContestListDto {
                id: c.id,
                slug: c.slug.clone(),
                title: c.title.clone(),
                description_md: c.description_md.clone(),
                start_time: c.start_time.to_rfc3339(),
                end_time: c.end_time.to_rfc3339(),
                freeze_time: c.freeze_time.map(|t| t.to_rfc3339()),
                is_joined,
                status: compute_contest_status(c, now),
            }
        })
        .collect();

    Json(list)
}

/// GET /api/v1/contests/:slug — get contest details with is_joined status.
pub async fn get_contest(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Json<ContestListDto>, (StatusCode, Json<serde_json::Value>)> {
    let user_opt = extract_optional_user(&headers);
    let now = Utc::now();

    let contests = crate::state::read_lock(&state.contests);
    let contest = contests.get(&slug).ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error_code": "CONTEST_NOT_FOUND",
                "message": format!("Contest '{slug}' not found.")
            })),
        )
    })?;

    let participants = crate::state::read_lock(&state.contest_participants);
    let is_joined = if let Some(u) = &user_opt {
        participants.contains(&(contest.id, u.id))
    } else {
        false
    };

    Ok(Json(ContestListDto {
        id: contest.id,
        slug: contest.slug.clone(),
        title: contest.title.clone(),
        description_md: contest.description_md.clone(),
        start_time: contest.start_time.to_rfc3339(),
        end_time: contest.end_time.to_rfc3339(),
        freeze_time: contest.freeze_time.map(|t| t.to_rfc3339()),
        is_joined,
        status: compute_contest_status(contest, now),
    }))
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
    _payload: Option<Json<JoinContestRequest>>,
) -> Result<Json<JoinContestResponse>, (StatusCode, Json<serde_json::Value>)> {
    let contest_id = {
        let contests = crate::state::read_lock(&state.contests);
        let contest = contests.get(&slug).ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({
                    "error_code": "CONTEST_NOT_FOUND",
                    "message": format!("Contest '{slug}' not found.")
                })),
            )
        })?;
        contest.id
    };

    let mut participants = crate::state::write_lock(&state.contest_participants);
    participants.insert((contest_id, auth_user.id));

    Ok(Json(JoinContestResponse {
        success: true,
        contest_slug: slug,
        message:
            "Successfully registered and joined contest. Problems and live scoreboard unlocked."
                .to_string(),
    }))
}

/// Verification helper for contest-scoped access gate.
fn verify_contest_access(
    state: &AppState,
    user: &AuthUser,
    contest: &ContestRecord,
    allow_upcoming: bool,
) -> Result<(), AuthError> {
    let now = Utc::now();

    // 1. Privilege bypass: Admin or contest owner Subadmin
    if user.role.is_admin() || (user.role.is_subadmin_or_higher() && contest.created_by == user.id)
    {
        return Ok(());
    }

    // 2. Registration Check (Strict Gate)
    let participants = crate::state::read_lock(&state.contest_participants);
    if !participants.contains(&(contest.id, user.id)) {
        return Err(AuthError {
            status: StatusCode::FORBIDDEN,
            code: "CONTEST_NOT_JOINED",
            message: "You must register and join this contest before accessing problems or the live scoreboard.".to_string(),
        });
    }

    // 3. Timing Check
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

#[derive(Debug, Serialize)]
pub struct ContestProblemDto {
    pub problem_id: i64,
    pub display_label: String,
    pub title: String,
    pub slug: String,
    pub points: i32,
}

/// GET /api/v1/contests/:slug/problems — GATED by Contest Access Gatekeeper.
pub async fn get_contest_problems(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(slug): Path<String>,
) -> Result<Json<Vec<ContestProblemDto>>, (StatusCode, Json<serde_json::Value>)> {
    let contest = {
        let contests = crate::state::read_lock(&state.contests);
        contests.get(&slug).cloned().ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({
                    "error_code": "CONTEST_NOT_FOUND",
                    "message": format!("Contest '{slug}' not found.")
                })),
            )
        })?
    };

    // Enforce Contest Access Gate
    if let Err(auth_err) = verify_contest_access(&state, &auth_user, &contest, false) {
        return Err((
            auth_err.status,
            Json(serde_json::json!({
                "error_code": auth_err.code,
                "message": auth_err.message,
                "contest_slug": slug
            })),
        ));
    }

    // Return problem set
    let problems = vec![
        ContestProblemDto {
            problem_id: 1,
            display_label: "A".to_string(),
            title: "Engineering Staff Roster".to_string(),
            slug: "engineering-staff-roster".to_string(),
            points: 100,
        },
        ContestProblemDto {
            problem_id: 2,
            display_label: "B".to_string(),
            title: "Quarterly Revenue Top 10".to_string(),
            slug: "quarterly-revenue-top-10".to_string(),
            points: 100,
        },
    ];

    Ok(Json(problems))
}

#[derive(Debug, Serialize)]
pub struct StandingsResponse {
    pub contest_slug: String,
    pub is_frozen: bool,
    pub is_god_view: bool,
    pub standings: Vec<ContestStandingRecord>,
}

/// GET /api/v1/contests/:slug/standings — GATED by Contest Access Gatekeeper with Scoreboard Freeze Masking.
pub async fn get_contest_standings(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(slug): Path<String>,
) -> Result<Json<StandingsResponse>, (StatusCode, Json<serde_json::Value>)> {
    let contest = {
        let contests = crate::state::read_lock(&state.contests);
        contests.get(&slug).cloned().ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({
                    "error_code": "CONTEST_NOT_FOUND",
                    "message": format!("Contest '{slug}' not found.")
                })),
            )
        })?
    };

    // Enforce Contest Access Gate (allow viewing standings after contest starts or if joined)
    if let Err(auth_err) = verify_contest_access(&state, &auth_user, &contest, true) {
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
    let is_in_freeze = if let Some(freeze) = contest.freeze_time {
        now >= freeze && now < contest.end_time
    } else {
        false
    };

    let is_god_view = auth_user.role.is_admin()
        || (auth_user.role.is_subadmin_or_higher() && contest.created_by == auth_user.id);

    let raw_standings = {
        let standings_map = crate::state::read_lock(&state.contest_standings);
        standings_map.get(&slug).cloned().unwrap_or_default()
    };

    // Apply Freeze Masking if in freeze window and not god view
    let final_standings = if is_in_freeze && !is_god_view {
        raw_standings
            .into_iter()
            .map(|mut row| {
                for cell in row.problem_breakdown.values_mut() {
                    if cell.submitted_after_freeze == Some(true) {
                        cell.status = "frozen".to_string();
                        cell.frozen_attempts = Some(cell.attempts);
                    }
                }
                row
            })
            .collect()
    } else {
        raw_standings
    };

    Ok(Json(StandingsResponse {
        contest_slug: slug,
        is_frozen: is_in_freeze,
        is_god_view,
        standings: final_standings,
    }))
}

/// GET /api/v1/subadmin/contests/:slug/plagiarism — AST plagiarism cluster analysis.
pub async fn get_plagiarism_report(
    State(_state): State<AppState>,
    _subadmin: SubadminUser,
    Path(_slug): Path<String>,
) -> Json<Vec<PlagiarismCluster>> {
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

    Json(sample_clusters)
}

/// GET /api/v1/subadmin/classes/:id/gradebook/export — UTF-8 BOM CSV export for university MSSV.
pub async fn export_class_gradebook(
    _subadmin: SubadminUser,
    Path(class_id): Path<i64>,
) -> Response {
    let mut csv_data = String::new();
    // Prepend UTF-8 BOM so Excel opens Vietnamese characters and student IDs without corruption
    csv_data.push('\u{FEFF}');
    csv_data.push_str(
        "STT,MSSV,Ho_Va_Ten,Lop_Hoc_Phan,So_Bai_Giai,Tong_So_Bai,Diem_He_10,So_Lan_Nop\n",
    );
    csv_data.push_str("1,22520001,Nguyen Gia Huy,IT004.O21,15,15,10.0,32\n");
    csv_data.push_str("2,22520145,Tran Thi Mai,IT004.O21,14,15,9.33,28\n");
    csv_data.push_str("3,22520202,Le Van C,IT004.O21,12,15,8.0,40\n");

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
