//! JWT Token encoding and validation for SQL Judge.

use fulgor_core::UserRole;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

const DEFAULT_SECRET: &[u8] = b"sqljudge-fulgor-production-secret-key-change-in-env";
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

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(DEFAULT_SECRET),
    )
    .map_err(|e| format!("JWT generation error: {e}"))
}

/// Validates and decodes a JWT token string.
pub fn verify_jwt(token: &str) -> Result<Claims, String> {
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(DEFAULT_SECRET),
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
    #[allow(clippy::unwrap_used)]
    fn test_jwt_roundtrip() {
        let token = create_jwt(42, "baryuh", UserRole::Admin).unwrap();
        let claims = verify_jwt(&token).unwrap();
        assert_eq!(claims.user_id, 42);
        assert_eq!(claims.username, "baryuh");
        assert_eq!(claims.role, UserRole::Admin);
    }
}
