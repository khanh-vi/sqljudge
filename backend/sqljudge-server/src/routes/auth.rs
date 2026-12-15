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
use crate::db::CreateUserError;
use crate::models::{TagDto, UserRecord};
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

/// Solved problems per difficulty, counted over the problems on the practice page.
/// The `*_total` fields are how many such problems exist.
#[derive(Debug, Default, Serialize)]
pub struct SolvedBreakdownDto {
    pub easy: i32,
    pub medium: i32,
    pub hard: i32,
    pub easy_total: i32,
    pub medium_total: i32,
    pub hard_total: i32,
}

/// Progress on one topic of the tag catalog (`crate::tags`).
#[derive(Debug, Serialize)]
pub struct SkillCompetencyDto {
    pub slug: String,
    pub skill: String,
    pub color_hex: String,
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

/// Leaderboard rows leave `solved_breakdown` zeroed and `skill_competencies` empty; only the
/// single-profile route fills them in (see [`profile_progress`]).
impl From<&UserRecord> for PublicUserProfileDto {
    fn from(u: &UserRecord) -> Self {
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
            solved_breakdown: SolvedBreakdownDto::default(),
            skill_competencies: Vec::new(),
        }
    }
}

/// Real per-difficulty and per-topic progress of one user, over the practice-page problems.
async fn profile_progress(
    state: &AppState,
    user_id: i64,
) -> Result<(SolvedBreakdownDto, Vec<SkillCompetencyDto>), String> {
    let problems = state.visible_problems().await?;
    let status = state.user_problem_status(user_id).await?;

    let mut breakdown = SolvedBreakdownDto::default();
    // (position in the topic catalog, topic tag, solved, total)
    let mut topics: Vec<(usize, TagDto, i32, i32)> = Vec::new();
    for p in &problems {
        let solved = i32::from(status.get(&p.id).copied().unwrap_or(false));
        let (done, total) = match p.difficulty.to_ascii_lowercase().as_str() {
            "easy" => (&mut breakdown.easy, &mut breakdown.easy_total),
            "medium" => (&mut breakdown.medium, &mut breakdown.medium_total),
            _ => (&mut breakdown.hard, &mut breakdown.hard_total),
        };
        *done += solved;
        *total += 1;

        for tag in crate::tags::canonical_tags(&p.tags) {
            let Some(pos) = crate::tags::topic_position(&tag.slug) else {
                continue;
            };
            match topics.iter_mut().find(|t| t.0 == pos) {
                Some(t) => {
                    t.2 += solved;
                    t.3 += 1;
                }
                None => topics.push((pos, tag, solved, 1)),
            }
        }
    }
    topics.sort_by_key(|t| t.0);
    let skills = topics
        .into_iter()
        .map(|(_, tag, solved, total)| SkillCompetencyDto {
            slug: tag.slug,
            skill: tag.name,
            color_hex: tag.color_hex,
            solved,
            total,
            percentage: if total > 0 { solved * 100 / total } else { 0 },
        })
        .collect();
    Ok((breakdown, skills))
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
                    "message": format!("Bạn thử quá nhiều lần. Đợi khoảng {retry_after_secs} giây rồi thử lại."),
                    "retry_after_secs": retry_after_secs,
                })),
            ));
        }
    }
    Ok(())
}

fn valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && local.len() <= 64
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && local
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-/=?^_`{|}~.".contains(&b))
        && domain.contains('.')
        && domain.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

fn registration_error(code: &str, message: &str) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::CONFLICT,
        Json(serde_json::json!({ "error_code": code, "message": message })),
    )
}

pub async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    connect_info: Option<ConnectInfo<SocketAddr>>,
    Json(payload): Json<RegisterRequest>,
) -> Result<Json<AuthResponse>, (StatusCode, Json<serde_json::Value>)> {
    check_auth_rate_limit(&state, &headers, connect_info.map(|c| c.0))?;

    let trimmed_username = payload.username.trim();
    let email = payload.email.trim();
    let full_name = payload.full_name.trim();
    let student_code = payload
        .student_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let invalid = if !(3..=50).contains(&trimmed_username.len())
        || !trimmed_username
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    {
        Some("Username must be 3 to 50 characters and contain only letters, digits, underscores, periods, or hyphens.")
    } else if email.len() > 120 || !valid_email(email) {
        Some("Email must be a valid address of at most 120 characters.")
    } else if full_name.is_empty() || full_name.chars().count() > 120 {
        Some("Full name must contain 1 to 120 characters.")
    } else if student_code.is_some_and(|code| code.chars().count() > 30) {
        Some("Student code must contain at most 30 characters.")
    } else if payload.password.len() < 6 {
        Some("Password must be at least 6 characters.")
    } else {
        None
    };
    if let Some(message) = invalid {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error_code": "INVALID_REGISTRATION_INPUT", "message": message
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
        db.create_user(
            trimmed_username,
            email,
            &password_hash,
            full_name,
            student_code,
        )
        .await
        .map_err(|e| match e {
            CreateUserError::UsernameTaken => {
                registration_error("USERNAME_ALREADY_EXISTS", "Username is already registered.")
            }
            CreateUserError::EmailTaken => {
                registration_error("EMAIL_ALREADY_EXISTS", "Email is already registered.")
            }
            CreateUserError::StudentCodeTaken => registration_error(
                "STUDENT_CODE_ALREADY_EXISTS",
                "Student code is already registered.",
            ),
            CreateUserError::Database(message) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(
                    serde_json::json!({ "error_code": "REGISTRATION_FAILED", "message": message }),
                ),
            ),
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
        if users
            .values()
            .any(|user| user.email.eq_ignore_ascii_case(email))
        {
            return Err(registration_error(
                "EMAIL_ALREADY_EXISTS",
                "Email is already registered.",
            ));
        }
        if student_code.is_some_and(|code| {
            users
                .values()
                .any(|user| user.student_code.as_deref() == Some(code))
        }) {
            return Err(registration_error(
                "STUDENT_CODE_ALREADY_EXISTS",
                "Student code is already registered.",
            ));
        }
        let new_id = (users.keys().copied().max().unwrap_or(0)) + 1;
        let now = Utc::now();

        let rec = UserRecord {
            id: new_id,
            username: trimmed_username.to_string(),
            email: email.to_string(),
            student_code: student_code.map(str::to_owned),
            full_name: full_name.to_string(),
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

    // Per-account lock after repeated wrong passwords, whatever the client IP (#20).
    // Checked before the password so guessing cannot continue while locked.
    if let Some(retry_after_secs) = state.rate_limiter.login_locked_for(trimmed_username) {
        let minutes = retry_after_secs.div_ceil(60);
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({
                "error_code": "ACCOUNT_LOGIN_LOCKED",
                "message": format!(
                    "Tài khoản này đã nhập sai mật khẩu quá nhiều lần. Thử lại sau khoảng {minutes} phút."
                ),
                "retry_after_secs": retry_after_secs,
            })),
        ));
    }
    let login_failed = || state.rate_limiter.record_login_failure(trimmed_username);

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
                login_failed();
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
                login_failed();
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
        login_failed();
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "error_code": "INVALID_CREDENTIALS",
                "message": "Invalid username or password."
            })),
        ));
    }

    state.rate_limiter.clear_login_failures(trimmed_username);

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

    let mut profile = PublicUserProfileDto::from(&record);
    let (breakdown, skills) = profile_progress(&state, record.id).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error_code": "DATABASE_ERROR", "message": e })),
        )
    })?;
    profile.solved_breakdown = breakdown;
    profile.skill_competencies = skills;
    Ok(Json(profile))
}
