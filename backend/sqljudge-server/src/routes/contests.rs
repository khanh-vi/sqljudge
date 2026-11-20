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
) -> Result<Json<Vec<ContestListDto>>, (StatusCode, Json<serde_json::Value>)> {
    let user_opt = extract_optional_user(&headers);
    let now = Utc::now();

    if let Some(ref db) = state.db {
        let contests = db.list_contests().await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?;
        let mut out = Vec::with_capacity(contests.len());
        for c in contests {
            let is_joined = match &user_opt {
                Some(u) => db.is_contest_participant(c.id, u.id).await.unwrap_or(false),
                None => false,
            };
            out.push(ContestListDto {
                id: c.id,
                slug: c.slug.clone(),
                title: c.title.clone(),
                description_md: c.description_md.clone(),
                start_time: c.start_time.to_rfc3339(),
                end_time: c.end_time.to_rfc3339(),
                freeze_time: c.freeze_time.map(|t| t.to_rfc3339()),
                is_joined,
                status: compute_contest_status(&c, now),
            });
        }
        return Ok(Json(out));
    }

    let contests = crate::state::read_lock(&state.contests);
    let participants = crate::state::read_lock(&state.contest_participants);

    let list = contests
        .values()
        .map(|c| {
            let is_joined = user_opt
                .as_ref()
                .is_some_and(|u| participants.contains(&(c.id, u.id)));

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

    Ok(Json(list))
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

    Ok(Json(ContestListDto {
        id: contest.id,
        slug: contest.slug.clone(),
        title: contest.title.clone(),
        description_md: contest.description_md.clone(),
        start_time: contest.start_time.to_rfc3339(),
        end_time: contest.end_time.to_rfc3339(),
        freeze_time: contest.freeze_time.map(|t| t.to_rfc3339()),
        is_joined,
        status: compute_contest_status(&contest, now),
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
    let contest = find_contest_by_slug(&state, &slug).await?;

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

    // 1. Privilege bypass: Admin or contest owner Subadmin
    if user.role.is_admin() || (user.role.is_subadmin_or_higher() && contest.created_by == user.id)
    {
        return Ok(());
    }

    // 2. Registration Check (Strict Gate)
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
    let contest = find_contest_by_slug(&state, &slug).await?;

    // Enforce Contest Access Gate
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

    let tuples = if let Some(ref db) = state.db {
        db.get_contest_problems(contest.id).await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?
    } else {
        let cp = crate::state::read_lock(&state.contest_problems);
        cp.get(&contest.id).cloned().unwrap_or_default()
    };

    let problems = tuples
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
        .collect();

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
    let contest = find_contest_by_slug(&state, &slug).await?;

    // Enforce Contest Access Gate (allow viewing standings after contest starts or if joined)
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

    let raw_standings = if let Some(ref db) = state.db {
        db.get_contest_standings(contest.id).await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?
    } else {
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

/// GET /api/v1/subadmin/classes/:id/gradebook/export — UTF-8 BOM CSV export for university MSSV.
pub async fn export_class_gradebook(
    State(state): State<AppState>,
    _subadmin: SubadminUser,
    Path(class_id): Path<i64>,
) -> Response {
    let mut csv_data = String::new();
    // Prepend UTF-8 BOM so Excel opens Vietnamese characters and student IDs without corruption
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
