#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
};
use fulgor_core::UserRole;
use http_body_util::BodyExt;
use sqljudge_server::{
    auth::create_jwt,
    create_app,
    er_problems::{install_bank, load_bank},
    state::{AppState, SubmissionEvent, SubmissionJob},
};
use tokio::sync::broadcast;
use tower::ServiceExt;

#[tokio::test]
async fn answer_requires_an_attempt_by_the_same_user() {
    std::env::set_var("JWT_SECRET", "er-tests-only-jwt-secret-at-least-32-bytes");
    std::env::set_var("INITIAL_ADMIN_PASSWORD", "Password123!");
    let (jobs, _receiver) = flume::bounded::<SubmissionJob>(10);
    let (events, _) = broadcast::channel::<SubmissionEvent>(10);
    let state = AppState::new(jobs, events);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("problem-bank");
    let bank = load_bank(&root).unwrap();
    assert_eq!(bank.len(), 8);
    install_bank(&state, bank).await.unwrap();
    let app = create_app(state);
    let token = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();
    let other = create_jwt(4, "student_mai", UserRole::Member).unwrap();
    let request = |method: &str, uri: &str, token: Option<&str>, body: &str| {
        let mut builder = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(token) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        builder.body(Body::from(body.to_owned())).unwrap()
    };
    let response = app
        .clone()
        .oneshot(request("GET", "/api/v1/er-problems", None, ""))
        .await
        .unwrap();
    let list = response.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&list).unwrap();
    assert!(json[0].get("answer_key").is_none());
    assert!(!String::from_utf8_lossy(&list).contains("ENTITY KHOA"));
    let key_uri = "/api/v1/er-problems/er01-qlgv-rut-gon/key";
    assert_eq!(
        app.clone()
            .oneshot(request("GET", key_uri, Some(&token), ""))
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    let grade = app
        .clone()
        .oneshot(request(
            "POST",
            "/api/v1/er-problems/er01-qlgv-rut-gon/grade",
            Some(&token),
            r#"{"entities":[],"rels":[]}"#,
        ))
        .await
        .unwrap();
    assert_eq!(grade.status(), StatusCode::OK);
    assert_eq!(
        app.clone()
            .oneshot(request("GET", key_uri, Some(&other), ""))
            .await
            .unwrap()
            .status(),
        StatusCode::FORBIDDEN
    );
    let response = app
        .oneshot(request("GET", key_uri, Some(&token), ""))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    assert!(String::from_utf8_lossy(&bytes).contains("ENTITY KHOA"));
}
