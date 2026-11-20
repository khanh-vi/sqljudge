//! Structured HTTP error helpers for SQL Judge API handlers.

use axum::{http::StatusCode, Json};

use crate::routes::submissions::MAX_SOURCE_CODE_BYTES;

pub type ApiError = (StatusCode, Json<serde_json::Value>);

/// Builds a machine-readable JSON error response tuple.
pub fn api_error(status: StatusCode, code: &'static str, message: impl Into<String>) -> ApiError {
    (
        status,
        Json(serde_json::json!({
            "error_code": code,
            "message": message.into(),
        })),
    )
}

/// Returns HTTP 413 Payload Too Large (`SOURCE_TOO_LARGE`) when submitted SQL exceeds 64 KiB.
pub fn source_too_large_error() -> ApiError {
    api_error(
        StatusCode::PAYLOAD_TOO_LARGE,
        "SOURCE_TOO_LARGE",
        format!(
            "Source code exceeds maximum size limit of {} bytes ({} KiB).",
            MAX_SOURCE_CODE_BYTES,
            MAX_SOURCE_CODE_BYTES / 1024
        ),
    )
}
