#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use fulgor_core::UserRole;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqljudge_server::{
    auth::create_jwt,
    create_app,
    er_problems::{install_bank, load_bank},
    state::{AppState, SubmissionEvent, SubmissionJob},
};
use tokio::sync::broadcast;
use tower::ServiceExt;

async fn app() -> (Router, AppState) {
    std::env::set_var("JWT_SECRET", "practice-tests-only-jwt-secret-32-bytes");
    std::env::set_var("INITIAL_ADMIN_PASSWORD", "Password123!");
    let (jobs, _receiver) = flume::bounded::<SubmissionJob>(10);
    let (events, _) = broadcast::channel::<SubmissionEvent>(10);
    let state = AppState::new(jobs, events);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../problem-bank");
    install_bank(&state, load_bank(&root).unwrap())
        .await
        .unwrap();
    (create_app(state.clone()), state)
}

async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    token: &str,
    body: Value,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn token(id: i64, role: UserRole) -> String {
    create_jwt(id, &format!("user{id}"), role).unwrap()
}

#[tokio::test]
async fn server_grades_and_ignores_client_verdict() {
    let (app, _) = app().await;
    let me = token(3, UserRole::Member);
    let (status, body) = call(
        &app,
        "POST",
        "/api/v1/practice/fd",
        &me,
        json!({ "kind": "normal-form", "seed": 661, "answer": "sai", "correct": true }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["correct"], false);
    let (_, progress) = call(&app, "GET", "/api/v1/practice/results", &me, Value::Null).await;
    assert_eq!(progress["fd"], json!([]));

    let mut solved = false;
    for form in ["1NF", "2NF", "3NF", "BCNF"] {
        let (_, body) = call(
            &app,
            "POST",
            "/api/v1/practice/fd",
            &me,
            json!({ "kind": "normal-form", "seed": 661, "answer": form }),
        )
        .await;
        solved |= body["correct"] == true;
    }
    assert!(solved);
    let (_, progress) = call(&app, "GET", "/api/v1/practice/results", &me, Value::Null).await;
    assert_eq!(
        progress["fd"],
        json!([{ "kind": "normal-form", "seed": 661 }])
    );
}

#[tokio::test]
async fn er_grading_saves_the_latest_diagram_per_user() {
    let (app, _) = app().await;
    let me = token(3, UserRole::Member);
    let other = token(4, UserRole::Member);
    let diagram = json!({ "entities": [], "rels": [] });
    let (status, _) = call(
        &app,
        "POST",
        "/api/v1/er-problems/er01-qlgv-rut-gon/grade",
        &me,
        diagram,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let uri = "/api/v1/practice/er/er01-qlgv-rut-gon";
    let (_, mine) = call(&app, "GET", uri, &me, Value::Null).await;
    assert!(mine["diagram"].is_object());
    let (_, theirs) = call(&app, "GET", uri, &other, Value::Null).await;
    assert!(theirs["diagram"].is_null());
    let (_, progress) = call(&app, "GET", "/api/v1/practice/results", &me, Value::Null).await;
    assert_eq!(
        progress["er"],
        json!([]),
        "sơ đồ rỗng không được tính là đạt"
    );
}

#[tokio::test]
async fn only_the_class_instructor_manages_sets() {
    let (app, state) = app().await;
    let admin = token(1, UserRole::Admin);
    let (status, class) = call(
        &app,
        "POST",
        "/api/v1/classes",
        &admin,
        json!({ "code": "IT207.T1", "name": "Thử", "semester": "HK1" }),
    )
    .await;
    assert!(status.is_success(), "{class}");
    let class_id = state
        .classes
        .read()
        .unwrap()
        .iter()
        .find(|c| c.code == "IT207.T1")
        .unwrap()
        .id;
    state.class_members.write().unwrap().insert((class_id, 3));
    let student = token(3, UserRole::Member);
    let outsider = token(4, UserRole::Member);
    let uri = "/api/v1/classes/IT207.T1/practice";
    let set = json!({ "title": "Tuần 1", "items": [{ "kind": "keys", "seed": 661 }] });

    let (status, _) = call(&app, "POST", uri, &student, set.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = call(&app, "GET", uri, &outsider, Value::Null).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = call(&app, "POST", uri, &admin, set).await;
    assert_eq!(status, StatusCode::CREATED);

    let (_, seen) = call(&app, "GET", uri, &student, Value::Null).await;
    assert_eq!(seen["can_manage"], false);
    assert_eq!(seen["sets"][0]["items"][0]["solved"], false);
    assert_eq!(seen["students"], json!([]));
    let (_, managed) = call(&app, "GET", uri, &admin, Value::Null).await;
    assert_eq!(managed["can_manage"], true);
}
