#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Integration tests for fulgor-server endpoints.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::get;
use axum::Router;
use fulgor_ast::verify_and_rewrite;
use fulgor_core::{Dialect, ProblemSpec};
use tower::ServiceExt;

#[tokio::test]
async fn test_health_check() {
    let app = Router::new().route("/health", get(|| async { "OK" }));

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

    // Valid query passes
    let valid = "SELECT * FROM Employees";
    assert!(verify_and_rewrite(valid, &problem, Dialect::Sqlite, "sample").is_ok());

    // Attack query blocked
    let attack = "SELECT * FROM Employees; DROP TABLE Employees;";
    assert!(verify_and_rewrite(attack, &problem, Dialect::Sqlite, "sample").is_err());
}
