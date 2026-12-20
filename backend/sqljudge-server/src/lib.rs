//! # SQL Judge Server Library
//!
//! Core modules, security middleware, and router definitions for SQL Judge Axum Server.

pub mod auth;
pub mod contest_stats;
pub mod db;
pub mod diff_builder;
pub mod er_grader;
pub mod er_problems;
pub mod errors;
pub mod exam_visibility;
pub mod fd;
pub mod fixtures;
pub mod models;
pub mod plagiarism;
pub mod practice;
pub mod problem_bank;
pub mod routes;
pub mod sandbox_gate;
pub mod scoring;
pub mod security;
pub mod state;
pub mod tags;
pub mod warmup;

use axum::{
    extract::{DefaultBodyLimit, Request, State},
    http::{header, HeaderName, HeaderValue, Method},
    middleware::{self, Next},
    response::Response,
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::state::AppState;

const MAX_HTTP_BODY_BYTES: usize = 128 * 1024; // 128 KiB JSON envelope cap

fn build_cors_layer() -> CorsLayer {
    let raw_origins = std::env::var("CORS_ALLOWED_ORIGINS")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "http://localhost:3000,http://127.0.0.1:3000".to_string());

    let origins: Vec<HeaderValue> = raw_origins
        .split(',')
        .filter_map(|origin| {
            let trimmed = origin.trim();
            if trimmed.is_empty() {
                None
            } else {
                HeaderValue::from_str(trimmed).ok()
            }
        })
        .collect();

    let allow_origin = if origins.is_empty() {
        AllowOrigin::list([HeaderValue::from_static("http://localhost:3000")])
    } else {
        AllowOrigin::list(origins)
    };

    CorsLayer::new()
        .allow_origin(allow_origin)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::ACCEPT])
        // The frontend reads the CSV file name from this header.
        .expose_headers([header::CONTENT_DISPOSITION])
        .allow_credentials(true)
}

async fn security_headers_middleware(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers.insert(
        HeaderName::from_static("strict-transport-security"),
        HeaderValue::from_static("max-age=31536000; includeSubDomains"),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
    );
    res
}

/// Creates the primary Axum router for SQL Judge API with all RBAC guards and security hardening.
pub fn create_app(state: AppState) -> Router {
    Router::new()
        // Health & Readiness
        .route("/health", get(health_check))
        .route("/ready", get(readiness_check))
        // Authentication & Public Profiles
        .route("/api/v1/auth/register", post(routes::auth::register))
        .route("/api/v1/auth/login", post(routes::auth::login))
        .route("/api/v1/auth/me", get(routes::auth::get_me))
        .route("/api/v1/users", get(routes::auth::list_public_users))
        .route(
            "/api/v1/users/:username",
            get(routes::auth::get_public_user_profile),
        )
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
        .route(
            "/api/v1/contests",
            get(routes::contests::list_contests).post(routes::contests::create_contest),
        )
        .route(
            "/api/v1/contests/:slug",
            get(routes::contests::get_contest)
                .put(routes::contests::update_contest)
                .delete(routes::contests::delete_contest),
        )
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
        .route(
            "/api/v1/contests/:slug/standings/export",
            get(routes::contests::export_contest_standings),
        )
        .route(
            "/api/v1/contests/:slug/stream",
            get(routes::contests::stream_contest_standings),
        )
        // Classrooms & Gradebooks
        .route(
            "/api/v1/classes",
            get(routes::classes::list_classes).post(routes::classes::create_class),
        )
        .route("/api/v1/classes/join", post(routes::classes::join_class))
        .route(
            "/api/v1/classes/:code",
            get(routes::classes::get_class_detail)
                .put(routes::classes::update_class)
                .delete(routes::classes::delete_class),
        )
        .route(
            "/api/v1/classes/:code/invite-code/regenerate",
            post(routes::classes::regenerate_invite_code),
        )
        .route(
            "/api/v1/classes/:code/assignments",
            post(routes::classes::create_assignment),
        )
        .route(
            "/api/v1/classes/:code/assignments/:assignment_id",
            put(routes::classes::update_assignment).delete(routes::classes::delete_assignment),
        )
        .route(
            "/api/v1/classes/:code/members/:member_id",
            delete(routes::classes::remove_class_member),
        )
        .route(
            "/api/v1/classes/:code/grades",
            get(routes::classes::get_class_grades),
        )
        // Subadmin Portal
        .route(
            "/api/v1/subadmin/contests/:slug/plagiarism",
            get(routes::contests::get_plagiarism_report),
        )
        .route(
            "/api/v1/subadmin/contests/:slug/stats",
            get(routes::contests::get_contest_stats),
        )
        .route(
            "/api/v1/subadmin/contests/:slug/case-decisions",
            put(routes::contests::set_case_decision),
        )
        .route(
            "/api/v1/subadmin/contests/:slug/deductions",
            put(routes::contests::set_contest_deduction),
        )
        .route(
            "/api/v1/subadmin/classes/:id/gradebook/export",
            get(routes::classes::export_class_gradebook),
        )
        // Problem Bank, Schemas & Workspace
        .route("/api/v1/er-problems", get(er_problems::list))
        .route("/api/v1/er-problems/:slug", get(er_problems::detail))
        .route("/api/v1/er-problems/:slug/grade", post(er_problems::grade))
        .route("/api/v1/er-problems/:slug/key", get(er_problems::key))
        .route("/api/v1/subadmin/er-problems", post(er_problems::create))
        .route("/api/v1/practice/fd", post(practice::submit_fd))
        .route("/api/v1/practice/results", get(practice::progress))
        .route("/api/v1/practice/er/:slug", get(practice::er_diagram))
        .route(
            "/api/v1/classes/:id/practice",
            get(practice::class_practice).post(practice::create_set),
        )
        .route(
            "/api/v1/classes/:id/practice/:set_id",
            delete(practice::delete_set),
        )
        .route("/api/v1/tags", get(routes::problem_editor::list_tags))
        .route(
            "/api/v1/environments",
            get(routes::problem_editor::list_environments),
        )
        .route(
            "/api/v1/environments/:slug/schema",
            get(routes::problems::get_environment_schema),
        )
        .route(
            "/api/v1/subadmin/environments",
            post(routes::problem_editor::create_environment),
        )
        .route(
            "/api/v1/subadmin/environments/:slug",
            get(routes::problem_editor::get_environment_for_editor)
                .put(routes::problem_editor::update_environment),
        )
        .route(
            "/api/v1/subadmin/problems/verify",
            post(routes::problem_editor::verify_problem_draft),
        )
        .route(
            "/api/v1/subadmin/problems",
            get(routes::problem_editor::list_editable_problems)
                .post(routes::problem_editor::create_problem),
        )
        .route(
            "/api/v1/subadmin/problems/:slug",
            get(routes::problem_editor::get_problem_for_editor)
                .put(routes::problem_editor::update_problem),
        )
        .route(
            "/api/v1/subadmin/problems/:slug/visibility",
            patch(routes::problem_editor::set_problem_visibility),
        )
        .route("/api/v1/problems", get(routes::problems::list_problems))
        .route("/api/v1/problems/:slug", get(routes::problems::get_problem))
        .route(
            "/api/v1/problems/:slug/run",
            post(routes::problems::run_query),
        )
        // Submissions & Live SSE
        .route(
            "/api/v1/submissions",
            post(routes::submissions::submit_solution).get(routes::submissions::list_submissions),
        )
        .route(
            "/api/v1/submissions/:id",
            get(routes::submissions::get_submission_by_id),
        )
        .route(
            "/api/v1/submissions/:id/stream",
            get(routes::submissions::stream_submission_verdicts),
        )
        .layer(DefaultBodyLimit::max(MAX_HTTP_BODY_BYTES))
        .layer(build_cors_layer())
        .layer(middleware::from_fn(security_headers_middleware))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

pub async fn health_check() -> &'static str {
    "OK"
}

/// GET /ready — public readiness snapshot reporting Neon, Azure SQL, pool, and sandbox queue state.
pub async fn readiness_check(State(state): State<AppState>) -> Json<serde_json::Value> {
    let neon = state.warmup_state.neon.snapshot();
    let azure = state.warmup_state.azure.snapshot();
    let pool = state
        .endpoints
        .mssql
        .as_ref()
        .and_then(|e| e.pool.as_ref())
        .map(fulgor_judge::MssqlPool::state);
    let queue = state.sandbox_gate.snapshot();
    let status = if state.warmup_state.is_ready() {
        "ready"
    } else {
        "warming"
    };

    Json(serde_json::json!({
        "status": status,
        "neon": neon,
        "azure": {
            "state": azure.state,
            "last_ok_secs_ago": azure.last_ok_secs_ago,
            "pool": pool,
        },
        "sandbox_queue": queue,
    }))
}

/// Returns whether the internal Azure SQL judging path is enabled.
pub fn mssql_judge_enabled() -> bool {
    std::env::var("MSSQL_JUDGE_ENABLED").is_ok_and(|value| value.eq_ignore_ascii_case("true"))
}
