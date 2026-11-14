//! JWT Token encoding and validation for SQL Judge.

use fulgor_core::UserRole;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

const MIN_JWT_SECRET_BYTES: usize = 32;
const TOKEN_EXPIRATION_SECS: i64 = 86400 * 7; // 7 days

/// JWT Claims containing authenticated user identity and RBAC role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub user_id: i64,
    pub username: String,
    pub role: UserRole,
    pub exp: usize,
}

/// Validates the signing secret required by the server process.
pub fn validate_jwt_secret() -> Result<(), String> {
    let secret =
        std::env::var("JWT_SECRET").map_err(|_| "JWT_SECRET is not configured".to_string())?;
    validate_secret(&secret)
}

fn validate_secret(secret: &str) -> Result<(), String> {
    if secret.len() < MIN_JWT_SECRET_BYTES {
        return Err("JWT_SECRET must contain at least 32 bytes".to_string());
    }
    Ok(())
}

fn load_jwt_secret() -> Result<String, String> {
    let secret =
        std::env::var("JWT_SECRET").map_err(|_| "JWT_SECRET is not configured".to_string())?;
    validate_secret(&secret)?;
    Ok(secret)
}

/// Creates a signed JWT for the given user.
pub fn create_jwt(user_id: i64, username: &str, role: UserRole) -> Result<String, String> {
    let expiration = chrono::Utc::now()
        .checked_add_signed(chrono::Duration::seconds(TOKEN_EXPIRATION_SECS))
        .ok_or_else(|| "Failed to compute token expiration".to_string())?
        .timestamp() as usize;

    let claims = Claims {
        sub: user_id.to_string(),
        user_id,
        username: username.to_string(),
        role,
        exp: expiration,
    };

    let secret = load_jwt_secret()?;
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| format!("JWT generation error: {e}"))
}

/// Validates and decodes a JWT token string.
pub fn verify_jwt(token: &str) -> Result<Claims, String> {
    let secret = load_jwt_secret()?;
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map(|data| data.claims)
    .map_err(|e| format!("Invalid or expired token: {e}"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn rejects_short_signing_secrets() {
        assert!(validate_secret("too-short").is_err());
    }

    #[test]
    fn accepts_signing_secrets_at_minimum_length() {
        assert!(validate_secret("0123456789abcdef0123456789abcdef").is_ok());
    }

    #[test]
    fn test_jwt_roundtrip_and_secret_rotation() {
        std::env::set_var("JWT_SECRET", "test-jwt-secret-with-at-least-32-bytes");
        let token = create_jwt(42, "baryuh", UserRole::Admin).unwrap();
        let claims = verify_jwt(&token).unwrap();
        assert_eq!(claims.user_id, 42);
        assert_eq!(claims.username, "baryuh");
        assert_eq!(claims.role, UserRole::Admin);

        std::env::set_var("JWT_SECRET", "rotated-jwt-secret-also-at-least-32-bytes");
        assert!(verify_jwt(&token).is_err());
    }
}
