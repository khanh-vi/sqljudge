//! # SQL Judge Server Library
//!
//! Core modules and router definitions for SQL Judge Axum Server.

pub mod auth;
pub mod db;
pub mod diff_builder;
pub mod fixtures;
pub mod models;
pub mod routes;
pub mod security;
pub mod state;

use axum::{
    routing::{get, patch, post},
    Router,
};
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

use crate::state::AppState;

/// Creates the primary Axum router for SQL Judge API with all RBAC guards and routes.
pub fn create_app(state: AppState) -> Router {
    Router::new()
        // Health
        .route("/health", get(health_check))
        // Authentication
        .route("/api/v1/auth/register", post(routes::auth::register))
        .route("/api/v1/auth/login", post(routes::auth::login))
        .route("/api/v1/auth/me", get(routes::auth::get_me))
        // Admin Console (AdminUser Guard)
        .route("/api/v1/admin/users", get(routes::admin::list_users))
        .route(
            "/api/v1/admin/users/:id/role",
            patch(routes::admin::update_user_role),
        )
        .route(
            "/api/v1/admin/audit-logs",
            get(routes::admin::list_audit_logs),
        )
        .route(
            "/api/v1/admin/sandboxes",
            post(routes::admin::check_sandboxes),
        )
        .route(
            "/api/v1/admin/sandboxes/:slug/run",
            post(routes::problems::run_mssql_query),
        )
        // Contests & Gated Arena
        .route("/api/v1/contests", get(routes::contests::list_contests))
        .route("/api/v1/contests/:slug", get(routes::contests::get_contest))
        .route(
            "/api/v1/contests/:slug/join",
            post(routes::contests::join_contest),
        )
        .route(
            "/api/v1/contests/:slug/problems",
            get(routes::contests::get_contest_problems),
        )
        .route(
            "/api/v1/contests/:slug/standings",
            get(routes::contests::get_contest_standings),
        )
        // Subadmin Portal
        .route(
            "/api/v1/subadmin/contests/:slug/plagiarism",
            get(routes::contests::get_plagiarism_report),
        )
        .route(
            "/api/v1/subadmin/classes/:id/gradebook/export",
            get(routes::contests::export_class_gradebook),
        )
        // Problem Bank & Workspace
        .route("/api/v1/problems", get(routes::problems::list_problems))
        .route("/api/v1/problems/:slug", get(routes::problems::get_problem))
        .route(
            "/api/v1/problems/:slug/run",
            post(routes::problems::run_query),
        )
        // Submissions & Live SSE
        .route(
            "/api/v1/submissions",
            post(routes::submissions::submit_solution),
        )
        .route(
            "/api/v1/submissions",
            get(routes::submissions::list_submissions),
        )
        .route(
            "/api/v1/submissions/:id/stream",
            get(routes::submissions::stream_submission_verdicts),
        )
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

pub async fn health_check() -> &'static str {
    "OK"
}

/// Returns whether the internal Azure SQL judging path is enabled.
pub fn mssql_judge_enabled() -> bool {
    std::env::var("MSSQL_JUDGE_ENABLED").is_ok_and(|value| value.eq_ignore_ascii_case("true"))
}
