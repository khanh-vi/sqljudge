//! Authentication routes: Register, Login, and Me.

use axum::{extract::State, http::StatusCode, Json};
use chrono::Utc;
use fulgor_core::UserRole;
use serde::{Deserialize, Serialize};

use crate::auth::{create_jwt, hash_password, verify_password, AuthUser};
use crate::models::UserRecord;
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

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

pub async fn register(
    State(state): State<AppState>,
    Json(payload): Json<RegisterRequest>,
) -> Result<Json<AuthResponse>, (StatusCode, Json<serde_json::Value>)> {
    let username_lower = payload.username.trim().to_ascii_lowercase();

    let mut users_by_name = crate::state::write_lock(&state.users_by_username);
    if users_by_name.contains_key(&username_lower) {
        return Err((
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "error_code": "USERNAME_ALREADY_EXISTS",
                "message": format!("Username '{}' is already registered.", payload.username)
            })),
        ));
    }

    let password_hash = hash_password(&payload.password).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error_code": "HASHING_ERROR", "message": e })),
        )
    })?;

    let mut users = crate::state::write_lock(&state.users);
    let new_id = (users.len() as i64) + 1;
    let now = Utc::now();

    let new_user = UserRecord {
        id: new_id,
        username: payload.username.clone(),
        email: payload.email,
        student_code: payload.student_code,
        full_name: payload.full_name,
        organization: "University of Information Technology (UIT)".to_string(),
        password_hash,
        role: UserRole::Member, // default 3-tier role is Member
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

    let user_dto = UserDto::from(&new_user);
    users.insert(new_id, new_user);
    users_by_name.insert(username_lower, new_id);

    let token = create_jwt(new_id, &payload.username, UserRole::Member).map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error_code": "TOKEN_ERROR", "message": e })),
        )
    })?;

    Ok(Json(AuthResponse {
        token,
        user: user_dto,
    }))
}

pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, (StatusCode, Json<serde_json::Value>)> {
    let username_lower = payload.username.trim().to_ascii_lowercase();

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

    let user = {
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
    let users = crate::state::read_lock(&state.users);
    let user = users.get(&auth_user.id).ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error_code": "USER_NOT_FOUND",
                "message": "Current user not found."
            })),
        )
    })?;

    Ok(Json(UserDto::from(user)))
}
