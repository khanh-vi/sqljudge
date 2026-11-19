//! Cryptographically isolated schema namespace identifier.

use chrono::{DateTime, Utc};
use fulgor_core::error::FulgorError;
use uuid::Uuid;

/// A cryptographically isolated schema namespace (e.g., `sj_<uuidv7>`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Namespace {
    raw: String,
    created_at: DateTime<Utc>,
}

impl Default for Namespace {
    fn default() -> Self {
        Self::new()
    }
}

impl Namespace {
    /// Generates a new unique namespace using UUIDv7.
    #[must_use]
    pub fn new() -> Self {
        let u = Uuid::now_v7();
        let raw = format!("sj_{}", u.simple());
        let created_at = Utc::now();
        Self { raw, created_at }
    }

    /// Creates a Namespace from a validated raw string.
    ///
    /// # Errors
    /// Returns `FulgorError::ConfigurationError` if the raw string does not match
    /// the safe identifier pattern `sj_[0-9a-fA-F_]+`.
    pub fn parse(raw: impl Into<String>) -> Result<Self, FulgorError> {
        let raw = raw.into();
        Self::validate_identifier(&raw)?;
        Ok(Self {
            raw,
            created_at: Utc::now(),
        })
    }

    /// Validates that an identifier strictly conforms to `sj_[a-zA-Z0-9_]+` and contains
    /// no SQL injection vectors or dangerous characters.
    ///
    /// # Errors
    /// Returns `FulgorError::ConfigurationError` if the identifier is malformed.
    pub fn validate_identifier(s: &str) -> Result<(), FulgorError> {
        if s.len() < 4 || s.len() > 64 {
            return Err(FulgorError::ConfigurationError(format!(
                "Invalid namespace length {}: must be 4..=64 characters",
                s.len()
            )));
        }
        if !s.starts_with("sj_") {
            return Err(FulgorError::ConfigurationError(
                "Namespace identifier must start with 'sj_'".to_string(),
            ));
        }
        if !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(FulgorError::ConfigurationError(
                "Namespace identifier contains invalid non-alphanumeric characters".to_string(),
            ));
        }
        Ok(())
    }

    /// Returns the raw namespace string slice (e.g. `sj_018f...`).
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.raw
    }

    /// Returns the creation timestamp of this namespace.
    #[must_use]
    pub const fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
}

impl std::fmt::Display for Namespace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.raw)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn test_namespace_generation_and_validation() {
        let ns = Namespace::new();
        assert!(ns.as_str().starts_with("sj_"));
        assert_eq!(ns.as_str().len(), 35); // sj_ (3) + 32 hex = 35
        assert!(Namespace::validate_identifier(ns.as_str()).is_ok());

        assert!(Namespace::parse("sj_abc123").is_ok());
        assert!(Namespace::parse("non_sj_abc").is_err());
        assert!(Namespace::parse("sj_abc;DROP TABLE students;").is_err());
        assert!(Namespace::parse("sj_").is_err()); // too short
    }
}
