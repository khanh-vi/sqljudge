//! Typed Axum request extractors enforcing 3-tier Role-Based Access Control.

use axum::{
    async_trait,
    extract::FromRequestParts,
    http::{header, request::Parts, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use fulgor_core::UserRole;

use crate::auth::jwt::verify_jwt;

/// Structured error response for authentication and RBAC authorization failures.
#[derive(Debug)]
pub struct AuthError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        let body = serde_json::json!({
            "error_code": self.code,
            "message": self.message,
        });
        (self.status, Json(body)).into_response()
    }
}

/// Extractor for any authenticated user (`member`, `subadmin`, `admin`).
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: i64,
    pub username: String,
    pub role: UserRole,
}

fn extract_stream_query_token(parts: &Parts) -> Option<String> {
    if !parts.uri.path().trim_end_matches('/').ends_with("/stream") {
        return None;
    }
    let query = parts.uri.query()?;
    for pair in query.split('&') {
        if let Some(raw_token) = pair.strip_prefix("token=") {
            let trimmed = raw_token.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

#[async_trait]
impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = AuthError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        // 1. Try Bearer header -> auth_token cookie -> ?token= for SSE EventSource /stream
        let token = if let Some(auth_header) = parts.headers.get(header::AUTHORIZATION) {
            let auth_str = auth_header.to_str().map_err(|_| AuthError {
                status: StatusCode::UNAUTHORIZED,
                code: "INVALID_AUTHORIZATION_HEADER",
                message: "Authorization header must be valid ASCII".to_string(),
            })?;

            if let Some(token) = auth_str.strip_prefix("Bearer ") {
                token.trim().to_string()
            } else {
                return Err(AuthError {
                    status: StatusCode::UNAUTHORIZED,
                    code: "MALFORMED_AUTHORIZATION_HEADER",
                    message: "Authorization header format must be 'Bearer <token>'".to_string(),
                });
            }
        } else if let Some(cookie_header) = parts.headers.get(header::COOKIE) {
            let cookie_str = cookie_header.to_str().unwrap_or_default();
            let mut extracted = None;
            for cookie in cookie_str.split(';') {
                let trimmed = cookie.trim();
                if let Some(val) = trimmed.strip_prefix("auth_token=") {
                    if !val.trim().is_empty() {
                        extracted = Some(val.trim().to_string());
                        break;
                    }
                }
            }
            if let Some(t) = extracted {
                t
            } else if let Some(t) = extract_stream_query_token(parts) {
                t
            } else {
                return Err(AuthError {
                    status: StatusCode::UNAUTHORIZED,
                    code: "MISSING_CREDENTIALS",
                    message: "Authentication token required via Bearer header or auth_token cookie"
                        .to_string(),
                });
            }
        } else if let Some(t) = extract_stream_query_token(parts) {
            t
        } else {
            return Err(AuthError {
                status: StatusCode::UNAUTHORIZED,
                code: "MISSING_CREDENTIALS",
                message: "Authentication credentials required".to_string(),
            });
        };

        // 2. Decode and verify JWT claims
        let claims = verify_jwt(&token).map_err(|e| AuthError {
            status: StatusCode::UNAUTHORIZED,
            code: "INVALID_TOKEN",
            message: e,
        })?;

        Ok(AuthUser {
            id: claims.user_id,
            username: claims.username,
            role: claims.role,
        })
    }
}

/// Optional authenticated user extractor for mixed public/authenticated endpoints.
#[derive(Debug, Clone)]
pub struct OptionalAuthUser(pub Option<AuthUser>);

#[async_trait]
impl<S> FromRequestParts<S> for OptionalAuthUser
where
    S: Send + Sync,
{
    type Rejection = AuthError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(AuthUser::from_request_parts(parts, state).await.ok()))
    }
}

/// Extractor requiring `subadmin` or `admin` role.
#[derive(Debug, Clone)]
pub struct SubadminUser(pub AuthUser);

#[async_trait]
impl<S> FromRequestParts<S> for SubadminUser
where
    S: Send + Sync,
{
    type Rejection = AuthError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let user = AuthUser::from_request_parts(parts, state).await?;

        if !user.role.is_subadmin_or_higher() {
            return Err(AuthError {
                status: StatusCode::FORBIDDEN,
                code: "INSUFFICIENT_ROLE_SUBADMIN_REQUIRED",
                message: "Access forbidden: subadmin or admin privileges required.".to_string(),
            });
        }

        Ok(SubadminUser(user))
    }
}

/// Extractor requiring `admin` role exclusively.
#[derive(Debug, Clone)]
pub struct AdminUser(pub AuthUser);

#[async_trait]
impl<S> FromRequestParts<S> for AdminUser
where
    S: Send + Sync,
{
    type Rejection = AuthError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let user = AuthUser::from_request_parts(parts, state).await?;

        if !user.role.is_admin() {
            return Err(AuthError {
                status: StatusCode::FORBIDDEN,
                code: "INSUFFICIENT_ROLE_ADMIN_REQUIRED",
                message: "Access forbidden: system administrator privileges required.".to_string(),
            });
        }

        Ok(AdminUser(user))
    }
}
