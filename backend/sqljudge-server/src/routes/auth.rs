//! Authentication routes (Register, Login, Me) and public user leaderboard profiles.

use axum::{
    extract::{ConnectInfo, Path, Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::Utc;
use fulgor_core::UserRole;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

use crate::auth::{create_jwt, hash_password, verify_password, AuthUser};
use crate::models::UserRecord;
use crate::security::{extract_trusted_client_ip, RateLimitVerdict};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct RegisterRequest {
    pub username: String,
    pub email: String,
    pub password: String,
    pub full_name: String,
    pub student_code: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub user: UserDto,
}

#[derive(Debug, Clone, Serialize)]
pub struct UserDto {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub full_name: String,
    pub student_code: Option<String>,
    pub organization: String,
    pub role: UserRole,
    pub rating: i32,
    pub solved_count: i32,
}

impl From<&UserRecord> for UserDto {
    fn from(u: &UserRecord) -> Self {
        Self {
            id: u.id,
            username: u.username.clone(),
            email: u.email.clone(),
            full_name: u.full_name.clone(),
            student_code: u.student_code.clone(),
            organization: u.organization.clone(),
            role: u.role,
            rating: u.rating,
            solved_count: u.solved_count,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct SolvedBreakdownDto {
    pub easy: i32,
    pub medium: i32,
    pub hard: i32,
}

#[derive(Debug, Serialize)]
pub struct SkillCompetencyDto {
    pub skill: String,
    pub solved: i32,
    pub total: i32,
    pub percentage: i32,
}

/// Public community leaderboard profile matching frontend `UserProfile` (no sensitive PII/hashes).
#[derive(Debug, Serialize)]
pub struct PublicUserProfileDto {
    pub id: i64,
    pub username: String,
    pub full_name: String,
    pub student_code: Option<String>,
    pub organization: String,
    pub rating: i32,
    pub max_rating: i32,
    pub rank_title: String,
    pub solved_count: i32,
    pub submission_count: i32,
    pub role: UserRole,
    pub join_date: String,
    pub solved_breakdown: SolvedBreakdownDto,
    pub skill_competencies: Vec<SkillCompetencyDto>,
}

fn rank_title_for(rating: i32) -> &'static str {
    if rating >= 2300 {
        "Grandmaster"
    } else if rating >= 2000 {
        "Master"
    } else if rating >= 1800 {
        "Candidate Master"
    } else if rating >= 1600 {
        "Expert"
    } else if rating >= 1400 {
        "Specialist"
    } else {
        "Newbie"
    }
}

impl From<&UserRecord> for PublicUserProfileDto {
    fn from(u: &UserRecord) -> Self {
        let easy = u.solved_count / 2;
        let medium = (u.solved_count - easy) / 2;
        let hard = (u.solved_count - easy - medium).max(0);
        Self {
            id: u.id,
            username: u.username.clone(),
            full_name: u.full_name.clone(),
            student_code: u.student_code.clone(),
            organization: u.organization.clone(),
            rating: u.rating,
            max_rating: u.max_rating,
            rank_title: rank_title_for(u.rating).to_string(),
            solved_count: u.solved_count,
            submission_count: u.submission_count,
            role: u.role,
            join_date: u.created_at.to_rfc3339(),
            solved_breakdown: SolvedBreakdownDto { easy, medium, hard },
            skill_competencies: vec![
                SkillCompetencyDto {
                    skill: "SELECT & Filtering".to_string(),
                    solved: easy,
                    total: 10,
                    percentage: (easy * 10).min(100),
                },
                SkillCompetencyDto {
                    skill: "Multi-Table JOIN".to_string(),
                    solved: medium,
                    total: 10,
                    percentage: (medium * 10).min(100),
                },
                SkillCompetencyDto {
                    skill: "Aggregation & CTE".to_string(),
                    solved: hard,
                    total: 10,
                    percentage: (hard * 10).min(100),
                },
            ],
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct PublicUsersQuery {
    pub search: Option<String>,
}

fn check_auth_rate_limit(
    state: &AppState,
    headers: &HeaderMap,
    peer_addr: Option<SocketAddr>,
) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    if let Some(ip) = extract_trusted_client_ip(headers, peer_addr) {
        if let RateLimitVerdict::SubnetThrottled { retry_after_secs } =
            state.rate_limiter.check_auth(&ip)
        {
            return Err((
                StatusCode::TOO_MANY_REQUESTS,
                Json(serde_json::json!({
                    "error_code": "AUTH_RATE_LIMIT_EXCEEDED",
                    "message": format!("Too many authentication attempts. Retry in {retry_after_secs}s."),
                    "retry_after_secs": retry_after_secs,
                })),
            ));
        }
    }
    Ok(())
}

pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    Json(payload): Json<RegisterRequest>,
) -> Result<Json<AuthResponse>, (StatusCode, Json<serde_json::Value>)> {
    check_auth_rate_limit(&state, &headers, connect_info.map(|c| c.0))?;

    let trimmed_username = payload.username.trim();
    if trimmed_username.is_empty() || payload.password.len() < 6 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error_code": "INVALID_REGISTRATION_INPUT",
                "message": "Username is required and password must be at least 6 characters."
            })),
        ));
    }

    let password_hash = hash_password(&payload.password).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error_code": "HASHING_ERROR", "message": e })),
        )
    })?;

    let new_user = if let Some(ref db) = state.db {
        let existing = db
            .find_user_by_username(trimmed_username)
            .await
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
                )
            })?;
        if existing.is_some() {
            return Err((
                StatusCode::CONFLICT,
                Json(serde_json::json!({
                    "error_code": "USERNAME_ALREADY_EXISTS",
                    "message": format!("Username '{}' is already registered.", trimmed_username)
                })),
            ));
        }

        db.create_user(
            trimmed_username,
            payload.email.trim(),
            &password_hash,
            payload.full_name.trim(),
            payload.student_code.as_deref(),
        )
        .await
        .map_err(|e| {
            let status = if e.to_ascii_lowercase().contains("duplicate")
                || e.to_ascii_lowercase().contains("unique")
            {
                StatusCode::CONFLICT
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            (
                status,
                Json(serde_json::json!({ "error_code": "REGISTRATION_FAILED", "message": e })),
            )
        })?
    } else {
        let username_lower = trimmed_username.to_ascii_lowercase();
        let mut users_by_name = crate::state::write_lock(&state.users_by_username);
        if users_by_name.contains_key(&username_lower) {
            return Err((
                StatusCode::CONFLICT,
                Json(serde_json::json!({
                    "error_code": "USERNAME_ALREADY_EXISTS",
                    "message": format!("Username '{}' is already registered.", trimmed_username)
                })),
            ));
        }

        let mut users = crate::state::write_lock(&state.users);
        let new_id = (users.keys().copied().max().unwrap_or(0)) + 1;
        let now = Utc::now();

        let rec = UserRecord {
            id: new_id,
            username: trimmed_username.to_string(),
            email: payload.email.trim().to_string(),
            student_code: payload.student_code,
            full_name: payload.full_name.trim().to_string(),
            organization: "University of Information Technology (UIT)".to_string(),
            password_hash,
            role: UserRole::Member,
            promoted_by: None,
            promoted_at: None,
            rating: 1500,
            max_rating: 1500,
            solved_count: 0,
            submission_count: 0,
            is_active: true,
            created_at: now,
            updated_at: now,
        };
        users.insert(new_id, rec.clone());
        users_by_name.insert(username_lower, new_id);
        rec
    };

    let token = create_jwt(new_user.id, &new_user.username, new_user.role).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error_code": "TOKEN_ERROR", "message": e })),
        )
    })?;

    Ok(Json(AuthResponse {
        token,
        user: UserDto::from(&new_user),
    }))
}

pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, (StatusCode, Json<serde_json::Value>)> {
    check_auth_rate_limit(&state, &headers, connect_info.map(|c| c.0))?;

    let trimmed_username = payload.username.trim();

    let user = if let Some(ref db) = state.db {
        db.find_user_by_username(trimmed_username)
            .await
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
                )
            })?
            .ok_or_else(|| {
                (
                    StatusCode::UNAUTHORIZED,
                    Json(serde_json::json!({
                        "error_code": "INVALID_CREDENTIALS",
                        "message": "Invalid username or password."
                    })),
                )
            })?
    } else {
        let username_lower = trimmed_username.to_ascii_lowercase();
        let user_id = {
            let users_by_name = crate::state::read_lock(&state.users_by_username);
            users_by_name.get(&username_lower).copied().ok_or_else(|| {
                (
                    StatusCode::UNAUTHORIZED,
                    Json(serde_json::json!({
                        "error_code": "INVALID_CREDENTIALS",
                        "message": "Invalid username or password."
                    })),
                )
            })?
        };
        let users = crate::state::read_lock(&state.users);
        users.get(&user_id).cloned().ok_or_else(|| {
            (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({
                    "error_code": "USER_NOT_FOUND",
                    "message": "User record not found."
                })),
            )
        })?
    };

    if !verify_password(&payload.password, &user.password_hash) {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "error_code": "INVALID_CREDENTIALS",
                "message": "Invalid username or password."
            })),
        ));
    }

    let token = create_jwt(user.id, &user.username, user.role).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error_code": "TOKEN_ERROR", "message": e })),
        )
    })?;

    Ok(Json(AuthResponse {
        token,
        user: UserDto::from(&user),
    }))
}

pub async fn get_me(
    State(state): State<AppState>,
    auth_user: AuthUser,
) -> Result<Json<UserDto>, (StatusCode, Json<serde_json::Value>)> {
    let user = if let Some(ref db) = state.db {
        db.find_user_by_id(auth_user.id)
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
                        "error_code": "USER_NOT_FOUND",
                        "message": "Current user not found."
                    })),
                )
            })?
    } else {
        let users = crate::state::read_lock(&state.users);
        users.get(&auth_user.id).cloned().ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({
                    "error_code": "USER_NOT_FOUND",
                    "message": "Current user not found."
                })),
            )
        })?
    };

    Ok(Json(UserDto::from(&user)))
}

/// GET /api/v1/users — public community leaderboard (redacts passwords and private emails).
pub async fn list_public_users(
    State(state): State<AppState>,
    Query(query): Query<PublicUsersQuery>,
) -> Result<Json<Vec<PublicUserProfileDto>>, (StatusCode, Json<serde_json::Value>)> {
    let mut records = if let Some(ref db) = state.db {
        db.list_users(query.search.as_deref(), None)
            .await
            .map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
                )
            })?
    } else {
        let users = crate::state::read_lock(&state.users);
        let term = query
            .search
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());
        users
            .values()
            .filter(|u| match &term {
                Some(t) => {
                    u.username.to_ascii_lowercase().contains(t)
                        || u.full_name.to_ascii_lowercase().contains(t)
                }
                None => true,
            })
            .cloned()
            .collect()
    };

    records.sort_by(|a, b| b.rating.cmp(&a.rating).then_with(|| a.id.cmp(&b.id)));
    Ok(Json(
        records.iter().map(PublicUserProfileDto::from).collect(),
    ))
}

/// GET /api/v1/users/:username — public member profile lookup.
pub async fn get_public_user_profile(
    State(state): State<AppState>,
    Path(username): Path<String>,
) -> Result<Json<PublicUserProfileDto>, (StatusCode, Json<serde_json::Value>)> {
    let user = if let Some(ref db) = state.db {
        db.find_user_by_username(&username).await.map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
            )
        })?
    } else {
        let users_by_name = crate::state::read_lock(&state.users_by_username);
        let uid = users_by_name
            .get(&username.trim().to_ascii_lowercase())
            .copied();
        let users = crate::state::read_lock(&state.users);
        uid.and_then(|id| users.get(&id).cloned())
    };

    let record = user.ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error_code": "USER_NOT_FOUND",
                "message": format!("User '{}' not found.", username)
            })),
        )
    })?;

    Ok(Json(PublicUserProfileDto::from(&record)))
}
