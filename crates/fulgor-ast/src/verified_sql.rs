//! Type-safe wrapper for SQL statements that have passed AST semantic verification.

use serde::{Deserialize, Serialize};

/// Newtype guaranteeing that the encapsulated SQL statement has undergone
/// complete syntactic analysis, semantic firewall inspection, and namespace rewriting.
///
/// Only the `fulgor-ast` crate is permitted to construct instances of this type.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VerifiedSql(pub(crate) String);

impl VerifiedSql {
    /// Internal constructor available only within `fulgor-ast`.
    #[must_use]
    pub(crate) fn new(sql: String) -> Self {
        Self(sql)
    }

    /// Borrows the verified SQL as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consumes the wrapper and returns the underlying verified SQL String.
    #[must_use]
    pub fn into_inner(self) -> String {
        self.0
    }
}

impl AsRef<str> for VerifiedSql {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for VerifiedSql {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
