//! Unified error types for Fulgor systems.

use thiserror::Error;

/// Comprehensive error type for the Fulgor system.
#[derive(Debug, Error)]
pub enum FulgorError {
    #[error("Configuration error: {0}")]
    ConfigurationError(String),

    #[error("SQL syntax error: {0}")]
    SyntaxError(String),

    #[error("Security policy violation: {0}")]
    SecurityViolation(String),

    #[error("Execution timeout after {0} ms")]
    Timeout(u64),

    #[error("Output limit exceeded: {0}")]
    OutputLimitExceeded(String),

    #[error("Database engine runtime error: {0}")]
    RuntimeError(String),

    #[error("Connection failure: {0}")]
    ConnectionError(String),

    #[error("Internal system error: {0}")]
    InternalError(String),
}
