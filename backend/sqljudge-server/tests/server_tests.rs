#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Comprehensive integration tests for SQL Judge Server endpoints:
//! - 3-Tier RBAC authorization
//! - Contest Registration Gatekeeper
//! - Scoreboard Freeze Masking
//! - Anti-bot rate limiting & concurrency semaphore
//! - AST Plagiarism inspection and CSV gradebook export

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use fulgor_ast::verify_and_rewrite;
use fulgor_core::{Dialect, ProblemSpec, UserRole};
use http_body_util::BodyExt;
use sqljudge_server::auth::create_jwt;
use sqljudge_server::create_app;
use sqljudge_server::state::{AppState, SubmissionEvent, SubmissionJob};
use std::sync::OnceLock;
use tokio::sync::broadcast;
use tower::ServiceExt;

static TEST_AUTH_ENV: OnceLock<()> = OnceLock::new();

fn setup_test_app() -> axum::Router {
    TEST_AUTH_ENV.get_or_init(|| {
        std::env::set_var("JWT_SECRET", "server-tests-only-jwt-secret-at-least-32");
        std::env::set_var("INITIAL_ADMIN_PASSWORD", "Password123!");
    });
    let (job_tx, _job_rx) = flume::bounded::<SubmissionJob>(100);
    let (event_tx, _) = broadcast::channel::<SubmissionEvent>(100);
    let state = AppState::new(job_tx, event_tx);
    create_app(state)
}

#[tokio::test]
async fn test_health_check() {
    let app = setup_test_app();
    let response = app
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_pre_flight_firewall_validation() {
    let problem = ProblemSpec {
        id: 1,
        allowed_tables: vec!["Employees".to_string()],
        ..Default::default()
    };

    let valid = "SELECT * FROM Employees";
    assert!(verify_and_rewrite(valid, &problem, Dialect::Sqlite, "sample").is_ok());

    let attack = "SELECT * FROM Employees; DROP TABLE Employees;";
    assert!(verify_and_rewrite(attack, &problem, Dialect::Sqlite, "sample").is_err());
}

#[tokio::test]
async fn test_auth_login_and_me() {
    let app = setup_test_app();

    // 1. Login with seeded admin credentials
    let login_payload = serde_json::json!({
        "username": "admin",
        "password": "Password123!"
    });

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(login_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    let body_bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body_json: serde_json::Value = serde_json::from_slice(&body_bytes).unwrap();
    let token = body_json["token"].as_str().unwrap();
    assert_eq!(body_json["user"]["role"], "admin");

    // 2. Call /api/v1/auth/me with Bearer token
    let me_res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/auth/me")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(me_res.status(), StatusCode::OK);
    let me_bytes = me_res.into_body().collect().await.unwrap().to_bytes();
    let me_json: serde_json::Value = serde_json::from_slice(&me_bytes).unwrap();
    assert_eq!(me_json["username"], "admin");
}

#[tokio::test]
async fn test_admin_role_promotion_and_rbac_guards() {
    let app = setup_test_app();

    let admin_token = create_jwt(1, "admin", UserRole::Admin).unwrap();
    let member_token = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();

    // 1. Member tries to access admin endpoint -> 403 Forbidden
    let forbidden_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/admin/users")
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(forbidden_res.status(), StatusCode::FORBIDDEN);
    let bytes = forbidden_res
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["error_code"], "INSUFFICIENT_ROLE_ADMIN_REQUIRED");

    // 2. Admin promotes Member (user 3) to Subadmin
    let promote_payload = serde_json::json!({
        "new_role": "subadmin",
        "reason": "Promoted to Teaching Assistant for IT004"
    });

    let promote_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri("/api/v1/admin/users/3/role")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(promote_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(promote_res.status(), StatusCode::OK);
    let promote_bytes = promote_res.into_body().collect().await.unwrap().to_bytes();
    let promote_json: serde_json::Value = serde_json::from_slice(&promote_bytes).unwrap();
    assert_eq!(promote_json["previous_role"], "member");
    assert_eq!(promote_json["new_role"], "subadmin");

    // 3. Verify audit log entry
    let audit_res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/admin/audit-logs")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(audit_res.status(), StatusCode::OK);
    let audit_bytes = audit_res.into_body().collect().await.unwrap().to_bytes();
    let audit_json: serde_json::Value = serde_json::from_slice(&audit_bytes).unwrap();
    assert_eq!(audit_json.as_array().unwrap().len(), 1);
    assert_eq!(audit_json[0]["target_user_id"], 3);
    assert_eq!(audit_json[0]["new_role"], "subadmin");
}

#[tokio::test]
async fn test_contest_registration_gatekeeper() {
    let app = setup_test_app();
    let contest_slug = "fulgor-national-sql-cup-2026";

    // User 99 (Member, has NOT joined)
    let member_token = create_jwt(99, "new_student", UserRole::Member).unwrap();

    // 1. Try to access contest problems before joining -> 403 CONTEST_NOT_JOINED
    let gated_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/contests/{contest_slug}/problems"))
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(gated_res.status(), StatusCode::FORBIDDEN);
    let bytes = gated_res.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["error_code"], "CONTEST_NOT_JOINED");

    // 2. Member joins the contest
    let join_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/contests/{contest_slug}/join"))
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(join_res.status(), StatusCode::OK);

    // 3. Now access is unlocked -> 200 OK
    let unlocked_res = app
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/contests/{contest_slug}/problems"))
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(unlocked_res.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_scoreboard_freeze_masking() {
    let app = setup_test_app();
    let contest_slug = "fulgor-national-sql-cup-2026";

    // Register user 3 (Member) for the contest
    let member_token = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/contests/{contest_slug}/join"))
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // 1. Member views standings during freeze window -> masked cells
    let member_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/contests/{contest_slug}/standings"))
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(member_res.status(), StatusCode::OK);
    let member_bytes = member_res.into_body().collect().await.unwrap().to_bytes();
    let member_json: serde_json::Value = serde_json::from_slice(&member_bytes).unwrap();
    assert_eq!(member_json["is_frozen"], true);
    assert_eq!(member_json["is_god_view"], false);
    // Problem B submitted during freeze must be masked
    assert_eq!(
        member_json["standings"][0]["problem_breakdown"]["B"]["status"],
        "frozen"
    );

    // 2. Admin views standings during freeze window -> Unmasked God View
    let admin_token = create_jwt(1, "admin", UserRole::Admin).unwrap();
    let admin_res = app
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/contests/{contest_slug}/standings"))
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(admin_res.status(), StatusCode::OK);
    let admin_bytes = admin_res.into_body().collect().await.unwrap().to_bytes();
    let admin_json: serde_json::Value = serde_json::from_slice(&admin_bytes).unwrap();
    assert_eq!(admin_json["is_god_view"], true);
    assert_eq!(
        admin_json["standings"][0]["problem_breakdown"]["B"]["status"],
        "accepted"
    );
}

#[tokio::test]
async fn test_subadmin_plagiarism_and_gradebook_export() {
    let app = setup_test_app();
    let subadmin_token = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();

    // 1. Plagiarism report
    let plag_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/subadmin/contests/fulgor-national-sql-cup-2026/plagiarism")
                .header(header::AUTHORIZATION, format!("Bearer {subadmin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(plag_res.status(), StatusCode::OK);
    let bytes = plag_res.into_body().collect().await.unwrap().to_bytes();
    let clusters: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(!clusters.as_array().unwrap().is_empty());

    // 2. Gradebook CSV export with UTF-8 BOM
    let csv_res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/subadmin/classes/101/gradebook/export")
                .header(header::AUTHORIZATION, format!("Bearer {subadmin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(csv_res.status(), StatusCode::OK);
    let csv_bytes = csv_res.into_body().collect().await.unwrap().to_bytes();
    // Verify UTF-8 BOM (0xEF, 0xBB, 0xBF)
    assert_eq!(&csv_bytes[0..3], &[0xEF, 0xBB, 0xBF]);
    let csv_str = String::from_utf8(csv_bytes[3..].to_vec()).unwrap();
    assert!(csv_str.contains("MSSV"));
    assert!(csv_str.contains("22520001"));
}

#[tokio::test]
async fn mssql_admin_sandbox_route_rejects_non_admins() {
    let app = setup_test_app();
    let member_token = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();
    let payload = serde_json::json!({
        "dialect": "mssql",
        "source_code": "SELECT id, name, Department FROM Employees"
    });

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/admin/sandboxes/engineering-staff-roster/run")
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn public_dry_run_rejects_mssql_before_execution() {
    let app = setup_test_app();
    let payload = serde_json::json!({
        "dialect": "mssql",
        "source_code": "SELECT id, name, Department FROM Employees"
    });

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/problems/engineering-staff-roster/run")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}
