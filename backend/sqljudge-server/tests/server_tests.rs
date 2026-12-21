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

fn setup_test_state() -> AppState {
    TEST_AUTH_ENV.get_or_init(|| {
        std::env::set_var("JWT_SECRET", "server-tests-only-jwt-secret-at-least-32");
        std::env::set_var("INITIAL_ADMIN_PASSWORD", "Password123!");
    });
    let (job_tx, job_rx) = flume::bounded::<SubmissionJob>(100);
    Box::leak(Box::new(job_rx));
    let (event_tx, _) = broadcast::channel::<SubmissionEvent>(100);
    AppState::new(job_tx, event_tx)
}

fn setup_test_app() -> axum::Router {
    create_app(setup_test_state())
}

#[tokio::test]
async fn repeated_wrong_passwords_lock_the_account_for_a_while() {
    let app = setup_test_app();
    let login = |username: &str, password: &str| {
        app.clone().oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({ "username": username, "password": password }).to_string(),
                ))
                .unwrap(),
        )
    };

    // A correct login in between resets the counter.
    for _ in 0..4 {
        assert_eq!(
            login("admin", "wrong").await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(
        login("admin", "Password123!").await.unwrap().status(),
        StatusCode::OK
    );

    for _ in 0..5 {
        assert_eq!(
            login("admin", "wrong").await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
    }
    // Locked now: even the right password (and any letter case) is refused with 429.
    let locked = login("ADMIN", "Password123!").await.unwrap();
    assert_eq!(locked.status(), StatusCode::TOO_MANY_REQUESTS);
    let body = locked.into_body().collect().await.unwrap().to_bytes();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["error_code"], "ACCOUNT_LOGIN_LOCKED");
    assert!(body["retry_after_secs"].as_u64().unwrap() > 0);

    // Other accounts are not affected.
    assert_eq!(
        login("instructor_khanhvi", "Password123!")
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn registration_validates_fields_and_reports_identity_conflicts() {
    let app = setup_test_app();
    let register = |payload: serde_json::Value| {
        app.clone().oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
    };
    let valid = serde_json::json!({
        "username": "new.student",
        "email": "Student@example.com",
        "password": "password",
        "full_name": "Student Name",
        "student_code": "S123"
    });
    for (field, value) in [
        ("username", serde_json::json!("ab")),
        ("username", serde_json::json!("bad name")),
        ("username", serde_json::json!("a".repeat(51))),
        ("email", serde_json::json!("bad@example")),
        (
            "email",
            serde_json::json!(format!("{}@example.com", "a".repeat(110))),
        ),
        ("full_name", serde_json::json!("  ")),
        ("full_name", serde_json::json!("a".repeat(121))),
        ("student_code", serde_json::json!("a".repeat(31))),
    ] {
        let mut payload = valid.clone();
        payload[field] = value;
        assert_eq!(
            register(payload).await.unwrap().status(),
            StatusCode::BAD_REQUEST
        );
    }
    assert_eq!(
        register(valid.clone()).await.unwrap().status(),
        StatusCode::OK
    );
    // The UI shows these messages as they are, so they must be Vietnamese (#109).
    for (field, value, code, message) in [
        (
            "username",
            "NEW.STUDENT",
            "USERNAME_ALREADY_EXISTS",
            "Tên đăng nhập này đã có người dùng.",
        ),
        (
            "email",
            "student@EXAMPLE.COM",
            "EMAIL_ALREADY_EXISTS",
            "Email này đã được đăng ký.",
        ),
        (
            "student_code",
            "S123",
            "STUDENT_CODE_ALREADY_EXISTS",
            "Mã số sinh viên này đã được đăng ký.",
        ),
    ] {
        let mut payload = valid.clone();
        payload["username"] = serde_json::json!("another.student");
        payload["email"] = serde_json::json!("another@example.com");
        payload["student_code"] = serde_json::json!("S456");
        payload[field] = serde_json::json!(value);
        let response = register(payload).await.unwrap();
        assert_eq!(response.status(), StatusCode::CONFLICT);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["error_code"], code);
        assert_eq!(json["message"], message);
    }
}

#[tokio::test]
async fn wrong_credentials_and_short_password_errors_are_vietnamese() {
    let app = setup_test_app();
    for (uri, payload, status, message) in [
        (
            "/api/v1/auth/login",
            serde_json::json!({ "username": "admin", "password": "wrong" }),
            StatusCode::UNAUTHORIZED,
            "Sai tên đăng nhập hoặc mật khẩu.",
        ),
        (
            "/api/v1/auth/login",
            serde_json::json!({ "username": "no-such-user", "password": "wrong" }),
            StatusCode::UNAUTHORIZED,
            "Sai tên đăng nhập hoặc mật khẩu.",
        ),
        (
            "/api/v1/auth/register",
            serde_json::json!({
                "username": "short.pw", "email": "short@example.com",
                "password": "12345", "full_name": "Short"
            }),
            StatusCode::BAD_REQUEST,
            "Mật khẩu phải có ít nhất 6 ký tự.",
        ),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(uri)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), status);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["message"], message);
    }
}

#[tokio::test]
async fn concurrent_registration_only_creates_one_user_for_an_email() {
    let app = setup_test_app();
    let request = |username: &str, email: &str| {
        Request::builder()
            .method("POST")
            .uri("/api/v1/auth/register")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                serde_json::json!({
                    "username": username,
                    "email": email,
                    "password": "password",
                    "full_name": "Student Name"
                })
                .to_string(),
            ))
            .unwrap()
    };
    let (first, second) = tokio::join!(
        app.clone()
            .oneshot(request("student.one", "race@example.com")),
        app.oneshot(request("student.two", "RACE@example.com"))
    );
    let statuses = [first.unwrap().status(), second.unwrap().status()];
    assert!(statuses.contains(&StatusCode::OK));
    assert!(statuses.contains(&StatusCode::CONFLICT));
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

    // Another student joins and looks at the board; the rows of others are masked for them.
    let viewer_token = create_jwt(99, "student_viewer", UserRole::Member).unwrap();
    let _ = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/contests/{contest_slug}/join"))
                .header(header::AUTHORIZATION, format!("Bearer {viewer_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // 1. A student views other students' results during the freeze window -> masked cells
    let member_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/contests/{contest_slug}/standings"))
                .header(header::AUTHORIZATION, format!("Bearer {viewer_token}"))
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
    // Score & penalty must be recalculated strictly from pre-freeze solves (Problem A only)
    assert_eq!(member_json["standings"][0]["total_score"], 1);
    assert_eq!(member_json["standings"][0]["total_penalty_sec"], 900);

    // 2. Admin views standings during freeze window -> Unmasked God View
    let admin_token = create_jwt(1, "admin", UserRole::Admin).unwrap();
    let admin_res = app
        .clone()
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
    // God view sees all accepted problems (A + B)
    assert_eq!(admin_json["standings"][0]["total_score"], 2);
    assert_eq!(admin_json["standings"][0]["total_penalty_sec"], 3600);

    // 3. The student whose row it is still sees their own frozen result.
    let own_res = app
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
    let own_bytes = own_res.into_body().collect().await.unwrap().to_bytes();
    let own_json: serde_json::Value = serde_json::from_slice(&own_bytes).unwrap();
    let own_row = own_json["standings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["user_id"] == 3)
        .unwrap();
    assert_eq!(own_row["problem_breakdown"]["B"]["status"], "accepted");
}

#[tokio::test]
async fn test_subadmin_plagiarism_and_gradebook_export() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let subadmin_token = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let member_token = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();
    let uri = "/api/v1/subadmin/contests/fulgor-national-sql-cup-2026/plagiarism";

    // Student 3 gets an unusual answer accepted. Student 4 first tries something
    // unrelated, then hands in student 3's answer with new aliases and layout but the
    // same comment. The instructor solves it the usual way.
    let record = |id: i64, user_id: i64, username: &str, sql: &str, verdict: &str, at: &str| {
        serde_json::from_value::<sqljudge_server::models::SubmissionRecord>(serde_json::json!({
            "id": id, "user_id": user_id, "username": username,
            "problem_id": 1, "problem_code": "QLBH01", "problem_title": "Bai 1",
            "contest_id": 101, "dialect": "mssql", "source_code": sql,
            "ast_fingerprint": null, "verdict": verdict, "score": 100,
            "passed_test_count": 1, "total_test_count": 1, "execution_time_ms": null,
            "error_message": null, "diff_payload": null, "submitter_ip": "10.0.4.12",
            "created_at": at
        }))
        .unwrap()
    };
    let original = "-- khach hang chua tung mua: dung not exists thay vi left join\n\
        SELECT K.MAKH, K.HOTEN FROM KHACHHANG K WHERE NOT EXISTS \
        (SELECT 1 FROM HOADON H WHERE H.MAKH = K.MAKH AND H.TRIGIA > 0)";
    let copy = "-- khach hang chua tung mua: dung not exists thay vi left join\n\
        select a.makh, a.hoten\nfrom khachhang a\nwhere not exists (select 1 from hoadon b \
        where b.makh = a.makh and b.trigia > 0)";
    {
        let mut subs = state.submissions.write().unwrap();
        subs.push(record(
            920_001,
            3,
            "student_baryuh",
            original,
            "Accepted",
            "2026-12-01T08:00:00Z",
        ));
        subs.push(record(
            920_002,
            4,
            "student_mai",
            "SELECT COUNT(*) FROM HOADON GROUP BY MAKH",
            "WrongAnswer",
            "2026-12-01T08:03:00Z",
        ));
        subs.push(record(
            920_003,
            4,
            "student_mai",
            copy,
            "Accepted",
            "2026-12-01T08:09:00Z",
        ));
        subs.push(record(
            920_004,
            2,
            "instructor_khanhvi",
            "SELECT MAKH, HOTEN FROM KHACHHANG WHERE MAKH NOT IN (SELECT MAKH FROM HOADON)",
            "Accepted",
            "2026-12-01T08:05:00Z",
        ));
    }

    // 1. Members cannot see the report.
    let (status, _) = send_json(&app, "GET", uri, &member_token, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, report) = send_json(&app, "GET", uri, &subadmin_token, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(report["participants"], 3);
    assert_eq!(report["accepted_checked"], 3);
    let cases = report["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 1, "{report}");
    let c = &cases[0];
    assert_eq!(c["solvers"], 3);
    assert_eq!(c["forms"], 2);
    let kinds: Vec<&str> = c["evidence"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["kind"].as_str().unwrap())
        .collect();
    assert!(
        kinds.contains(&"comment") && kinds.contains(&"jump"),
        "{kinds:?}"
    );
    assert_eq!(c["level"], "high");
    let members = c["members"].as_array().unwrap();
    assert_eq!(members[0]["username"], "student_baryuh");
    assert_eq!(members[0]["student_code"], "22520001");
    assert_eq!(members[0]["first"], true);
    assert_eq!(members[1]["submission_id"], 920_003);
    assert_eq!(members[1]["changed_approach"], true);
    assert_eq!(members[1]["attempts"].as_array().unwrap().len(), 2);

    let (status, _) = send_json(
        &app,
        "GET",
        "/api/v1/subadmin/contests/no-such-contest/plagiarism",
        &subadmin_token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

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
async fn numeric_class_code_does_not_alias_class_id_in_gradebooks() {
    let state = setup_test_state();
    {
        let mut classes = state.classes.write().unwrap();
        let mut numeric = classes[0].clone();
        numeric.id = 102;
        numeric.code = "101".to_string();
        classes.push(numeric);
    }
    {
        let mut members = state.class_members.write().unwrap();
        members.clear();
        members.insert((101, 4));
        members.insert((102, 3));
    }
    state.class_instructors.write().unwrap().insert(102, 1);
    let app = create_app(state);
    let admin = create_jwt(1, "admin", UserRole::Admin).unwrap();
    let instructor = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let member = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();

    let (status, detail) = send_json(&app, "GET", "/api/v1/classes/101", &member, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(detail["id"], 102);
    for token in [&admin, &member] {
        let (status, grades) =
            send_json(&app, "GET", "/api/v1/classes/101/grades", token, None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(grades.as_array().unwrap().len(), 1);
        assert_eq!(grades[0]["student_code"], "22520001");
        assert_eq!(grades[0]["class_code"], "101");
    }
    let (status, _) = send_json(&app, "GET", "/api/v1/classes/101/grades", &instructor, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    for (id, expected, unexpected) in [(101, "22520145", "22520001"), (102, "22520001", "22520145")]
    {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/subadmin/classes/{id}/gradebook/export"))
                    .header(header::AUTHORIZATION, format!("Bearer {admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let csv = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(csv.contains(expected), "{csv}");
        assert!(!csv.contains(unexpected), "{csv}");
    }
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/subadmin/classes/102/gradebook/export")
                .header(header::AUTHORIZATION, format!("Bearer {instructor}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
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
async fn anonymous_dry_run_is_rejected_with_401() {
    let app = setup_test_app();
    let payload = serde_json::json!({
        "dialect": "sqlite",
        "source_code": "SELECT id FROM Employees"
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
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn member_dry_run_mssql_is_open_but_requires_enabled_sandbox() {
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
                .header(
                    header::AUTHORIZATION,
                    format!(
                        "Bearer {}",
                        create_jwt(3, "student_baryuh", UserRole::Member).unwrap()
                    ),
                )
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    // No longer admin-only: with the sandbox disabled the route answers 503, never 403.
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn security_headers_present_on_health_and_api() {
    let app = setup_test_app();
    let res = app
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(res.status(), StatusCode::OK);
    let headers = res.headers();
    assert_eq!(
        headers
            .get("strict-transport-security")
            .unwrap()
            .to_str()
            .unwrap(),
        "max-age=31536000; includeSubDomains"
    );
    assert_eq!(
        headers
            .get("x-content-type-options")
            .unwrap()
            .to_str()
            .unwrap(),
        "nosniff"
    );
    assert_eq!(
        headers.get("x-frame-options").unwrap().to_str().unwrap(),
        "DENY"
    );
    assert_eq!(
        headers
            .get("content-security-policy")
            .unwrap()
            .to_str()
            .unwrap(),
        "default-src 'none'; frame-ancestors 'none'"
    );
}

#[tokio::test]
async fn source_code_exceeding_64kib_returns_413_source_too_large() {
    let app = setup_test_app();
    let oversized_sql = format!("SELECT id FROM Employees; -- {}", "a".repeat(65_536 + 64));
    let payload = serde_json::json!({
        "dialect": "sqlite",
        "source_code": oversized_sql
    });

    let dry_run_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/problems/engineering-staff-roster/run")
                .header(
                    header::AUTHORIZATION,
                    format!(
                        "Bearer {}",
                        create_jwt(3, "student_baryuh", UserRole::Member).unwrap()
                    ),
                )
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(dry_run_res.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let bytes = dry_run_res.into_body().collect().await.unwrap().to_bytes();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["error_code"], "SOURCE_TOO_LARGE");

    let member_token = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();
    let sub_payload = serde_json::json!({
        "problem_id": 1,
        "dialect": "sqlite",
        "source_code": format!("SELECT id FROM Employees; -- {}", "b".repeat(65_536 + 64))
    });
    let sub_res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/submissions")
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(sub_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(sub_res.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let sub_bytes = sub_res.into_body().collect().await.unwrap().to_bytes();
    let sub_json: serde_json::Value = serde_json::from_slice(&sub_bytes).unwrap();
    assert_eq!(sub_json["error_code"], "SOURCE_TOO_LARGE");
}

#[tokio::test]
async fn submissions_privacy_redaction_and_stream_authorization() {
    let (job_tx, _job_rx) = flume::bounded::<SubmissionJob>(100);
    let (event_tx, _) = broadcast::channel::<SubmissionEvent>(100);
    let state = AppState::new(job_tx, event_tx);
    let app = create_app(state);
    let owner_token = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();
    let other_member_token = create_jwt(4, "student_mai", UserRole::Member).unwrap();
    let admin_token = create_jwt(1, "admin", UserRole::Admin).unwrap();

    let sub_payload = serde_json::json!({
        "problem_id": 1,
        "dialect": "sqlite",
        "source_code": "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering';"
    });

    let submit_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/submissions")
                .header(header::AUTHORIZATION, format!("Bearer {owner_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(sub_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(submit_res.status(), StatusCode::OK);
    let submit_bytes = submit_res.into_body().collect().await.unwrap().to_bytes();
    let submit_json: serde_json::Value = serde_json::from_slice(&submit_bytes).unwrap();
    let sub_id = submit_json["submission_id"].as_i64().unwrap();

    // 1. Other member sees redacted source_code ("") on GET /api/v1/submissions/:id
    let other_get = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/submissions/{sub_id}"))
                .header(
                    header::AUTHORIZATION,
                    format!("Bearer {other_member_token}"),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(other_get.status(), StatusCode::OK);
    let other_bytes = other_get.into_body().collect().await.unwrap().to_bytes();
    let other_json: serde_json::Value = serde_json::from_slice(&other_bytes).unwrap();
    assert_eq!(other_json["source_code"], "");
    assert!(other_json["submitter_ip"].is_null());

    // 2. Owner sees own source_code
    let owner_get = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/submissions/{sub_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {owner_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(owner_get.status(), StatusCode::OK);
    let owner_bytes = owner_get.into_body().collect().await.unwrap().to_bytes();
    let owner_json: serde_json::Value = serde_json::from_slice(&owner_bytes).unwrap();
    assert!(owner_json["source_code"]
        .as_str()
        .unwrap()
        .contains("Employees"));

    // 3. Admin sees source_code on list
    let admin_list = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/submissions")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(admin_list.status(), StatusCode::OK);
    let list_bytes = admin_list.into_body().collect().await.unwrap().to_bytes();
    let list_json: serde_json::Value = serde_json::from_slice(&list_bytes).unwrap();
    assert!(list_json[0]["source_code"]
        .as_str()
        .unwrap()
        .contains("Employees"));

    // 4. Other member gets 403 on SSE /stream
    let forbidden_stream = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/submissions/{sub_id}/stream"))
                .header(
                    header::AUTHORIZATION,
                    format!("Bearer {other_member_token}"),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(forbidden_stream.status(), StatusCode::FORBIDDEN);

    // 5. Owner can open the SSE /stream with the Authorization header
    let owner_stream = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/submissions/{sub_id}/stream"))
                .header(header::AUTHORIZATION, format!("Bearer {owner_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(owner_stream.status(), StatusCode::OK);

    // 6. A token in the URL is not accepted any more (it would end up in server and proxy logs)
    let url_token = app
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/v1/submissions/{sub_id}/stream?token={owner_token}"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(url_token.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn password_protected_contest_and_environment_schema_routes() {
    let app = setup_test_app();
    let subadmin_token = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let member_token = create_jwt(99, "new_student", UserRole::Member).unwrap();

    let create_payload = serde_json::json!({
        "title": "Secret Lab Exam",
        "slug": "secret-lab-exam",
        "description_md": "Protected room",
        "rule_type": "icpc",
        "allowed_dialects": ["sqlite"],
        "start_time": "2025-01-01T00:00:00Z",
        "end_time": "2028-01-01T00:00:00Z",
        "penalty_minutes": 20,
        "problem_ids": [1],
        "access_password": "UIT-Lab-Password-2026"
    });
    let create_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/contests")
                .header(header::AUTHORIZATION, format!("Bearer {subadmin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(create_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_res.status(), StatusCode::CREATED);

    let bad_join = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/contests/secret-lab-exam/join")
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({ "access_password": "wrong" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_join.status(), StatusCode::FORBIDDEN);
    let bad_bytes = bad_join.into_body().collect().await.unwrap().to_bytes();
    let bad_json: serde_json::Value = serde_json::from_slice(&bad_bytes).unwrap();
    assert_eq!(bad_json["error_code"], "INVALID_CONTEST_PASSWORD");

    let ok_join = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/contests/secret-lab-exam/join")
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({ "access_password": "UIT-Lab-Password-2026" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ok_join.status(), StatusCode::OK);

    let schema_res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/environments/corporate-hr/schema")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(schema_res.status(), StatusCode::OK);
    let schema_bytes = schema_res.into_body().collect().await.unwrap().to_bytes();
    let schema_json: serde_json::Value = serde_json::from_slice(&schema_bytes).unwrap();
    assert_eq!(schema_json["tables"][0]["name"], "Employees");
}

#[tokio::test]
async fn test_ended_contest_submission_rejected_and_semaphore_released() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let subadmin_token = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let member_token = create_jwt(88, "student_tester", UserRole::Member).unwrap();

    // 1. Create a contest that has already ended
    // The API refuses a contest that is already over, so create it in the future and move it back below.
    let past_start = (chrono::Utc::now() + chrono::Duration::hours(1)).to_rfc3339();
    let past_end = (chrono::Utc::now() + chrono::Duration::hours(2)).to_rfc3339();

    let create_payload = serde_json::json!({
        "title": "Ended Grand Prix",
        "slug": "ended-grand-prix",
        "description_md": "Contest that has already concluded",
        "rule_type": "icpc",
        "allowed_dialects": ["sqlite"],
        "start_time": past_start,
        "end_time": past_end,
        "penalty_minutes": 20,
        "problem_ids": [1]
    });

    let create_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/contests")
                .header(header::AUTHORIZATION, format!("Bearer {subadmin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(create_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_res.status(), StatusCode::CREATED);
    let create_bytes = create_res.into_body().collect().await.unwrap().to_bytes();
    let create_json: serde_json::Value = serde_json::from_slice(&create_bytes).unwrap();
    let contest_id = create_json["contestId"].as_i64().unwrap();

    set_contest_window(&state, "ended-grand-prix", -5, -1);

    // 2. Member joins the ended contest
    let join_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/contests/ended-grand-prix/join")
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(join_res.status(), StatusCode::OK);

    // 3. Member attempts to submit to the ended contest -> 403 CONTEST_ENDED
    let sub_payload = serde_json::json!({
        "problem_id": 1,
        "dialect": "sqlite",
        "source_code": "SELECT id, name, department, salary FROM Employees",
        "contest_id": contest_id
    });

    let sub_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/submissions")
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(sub_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(sub_res.status(), StatusCode::FORBIDDEN);
    let sub_bytes = sub_res.into_body().collect().await.unwrap().to_bytes();
    let sub_json: serde_json::Value = serde_json::from_slice(&sub_bytes).unwrap();
    assert_eq!(sub_json["error_code"], "CONTEST_ENDED");

    // 4. Verify semaphore is released: member should immediately be able to submit a normal practice submission
    let practice_payload = serde_json::json!({
        "problem_id": 1,
        "dialect": "sqlite",
        "source_code": "SELECT id, name, department, salary FROM Employees"
    });

    let practice_res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/submissions")
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(practice_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(practice_res.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_contest_sse_stream_authorization_and_data() {
    let app = setup_test_app();
    let contest_slug = "fulgor-national-sql-cup-2026";

    // 1. Unauthenticated request to contest stream -> 401 UNAUTHORIZED
    let unauth_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/contests/{contest_slug}/stream"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unauth_res.status(), StatusCode::UNAUTHORIZED);

    // 2. Unregistered member request -> 403 FORBIDDEN (CONTEST_NOT_JOINED)
    let unjoined_token = create_jwt(999, "stranger", UserRole::Member).unwrap();
    let unjoined_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/contests/{contest_slug}/stream"))
                .header(header::AUTHORIZATION, format!("Bearer {unjoined_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unjoined_res.status(), StatusCode::FORBIDDEN);
    let unjoined_bytes = unjoined_res.into_body().collect().await.unwrap().to_bytes();
    let unjoined_json: serde_json::Value = serde_json::from_slice(&unjoined_bytes).unwrap();
    assert_eq!(unjoined_json["error_code"], "CONTEST_NOT_JOINED");

    // 3. Register user 3 and connect with the Authorization header -> 200 OK with text/event-stream
    let joined_member_token = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();
    let join_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/contests/{contest_slug}/join"))
                .header(
                    header::AUTHORIZATION,
                    format!("Bearer {joined_member_token}"),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(join_res.status(), StatusCode::OK);

    let stream_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/contests/{contest_slug}/stream"))
                .header(
                    header::AUTHORIZATION,
                    format!("Bearer {joined_member_token}"),
                )
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(stream_res.status(), StatusCode::OK);
    assert!(stream_res
        .headers()
        .get(header::CONTENT_TYPE)
        .unwrap()
        .to_str()
        .unwrap()
        .contains("text/event-stream"));

    // 4. Admin bypasses registration -> 200 OK
    let admin_token = create_jwt(1, "admin", UserRole::Admin).unwrap();
    let admin_stream = app
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/contests/{contest_slug}/stream"))
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(admin_stream.status(), StatusCode::OK);
}

fn setup_test_app_with_problem_bank() -> axum::Router {
    TEST_AUTH_ENV.get_or_init(|| {
        std::env::set_var("JWT_SECRET", "server-tests-only-jwt-secret-at-least-32");
        std::env::set_var("INITIAL_ADMIN_PASSWORD", "Password123!");
    });
    let (job_tx, job_rx) = flume::bounded::<SubmissionJob>(100);
    Box::leak(Box::new(job_rx));
    let (event_tx, _) = broadcast::channel::<SubmissionEvent>(100);
    let state = AppState::new(job_tx, event_tx);
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../problem-bank");
    let bank = sqljudge_server::problem_bank::load(&dir).unwrap();
    sqljudge_server::problem_bank::install_in_memory(&state, &bank);
    create_app(state)
}

async fn json_body(res: axum::response::Response) -> serde_json::Value {
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn problem_bank_problems_only_offer_and_accept_their_dialects() {
    let app = setup_test_app_with_problem_bank();

    // 1. The problem list reports which dialects each problem has datasets for.
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/problems")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let list = json_body(res).await;
    let find = |slug: &str| {
        list.as_array()
            .unwrap()
            .iter()
            .find(|p| p["slug"] == slug)
            .cloned()
            .unwrap_or_else(|| panic!("problem {slug} missing"))
    };
    let bank_problem = find("qlbh-01-san-pham-trung-quoc");
    assert_eq!(
        bank_problem["supported_dialects"],
        serde_json::json!(["mssql"])
    );
    // With problem-bank/ installed, the built-in sample problems leave the practice list but
    // can still be opened by slug (smoke scripts and contests use them).
    for sample in sqljudge_server::fixtures::SAMPLE_PROBLEM_SLUGS {
        assert!(
            list.as_array().unwrap().iter().all(|p| p["slug"] != sample),
            "sample problem {sample} should be hidden from the practice list"
        );
    }
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/problems/engineering-staff-roster")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        json_body(res).await["supported_dialects"],
        serde_json::json!(["sqlite", "postgres", "mssql"])
    );

    // 2. Dry run in a dialect without datasets is rejected instead of using sample data.
    let run_payload = serde_json::json!({
        "dialect": "sqlite",
        "source_code": "SELECT MASP, TENSP FROM SANPHAM"
    });
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/problems/qlbh-01-san-pham-trung-quoc/run")
                .header(
                    header::AUTHORIZATION,
                    format!(
                        "Bearer {}",
                        create_jwt(3, "student_baryuh", UserRole::Member).unwrap()
                    ),
                )
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(run_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    let json = json_body(res).await;
    assert_eq!(json["error_code"], "DIALECT_NOT_AVAILABLE_FOR_PROBLEM");
    assert_eq!(json["supported_dialects"], serde_json::json!(["mssql"]));

    // 3. Same for submissions, and the judging slot is released so the next submit works.
    let member_token = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();
    for _ in 0..2 {
        let sub_payload = serde_json::json!({
            "problem_id": bank_problem["id"],
            "dialect": "sqlite",
            "source_code": "SELECT MASP, TENSP FROM SANPHAM"
        });
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/submissions")
                    .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(sub_payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            json_body(res).await["error_code"],
            "DIALECT_NOT_AVAILABLE_FOR_PROBLEM"
        );
    }

    // 4. The schema tab of a bank environment is served.
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/environments/qlgv/schema")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(json_body(res).await["tables"].as_array().unwrap().len(), 8);
}

#[tokio::test]
async fn readiness_endpoint_reports_warming_then_ready_while_health_stays_200() {
    let (job_tx, _job_rx) = flume::bounded(16);
    let (event_tx, _) = tokio::sync::broadcast::channel(16);
    let mut state = sqljudge_server::state::AppState::new(job_tx, event_tx);
    let warmup_state = std::sync::Arc::new(sqljudge_server::warmup::WarmupState::new(true, true));
    state.warmup_state = std::sync::Arc::clone(&warmup_state);
    let app = sqljudge_server::create_app(state);

    // 1. Cold/warming state: /ready reports "warming", /health stays 200 OK.
    let health = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(health.status(), StatusCode::OK);

    let ready_cold = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/ready")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ready_cold.status(), StatusCode::OK);
    let cold_json = json_body(ready_cold).await;
    assert_eq!(cold_json["status"], "warming");
    assert_eq!(cold_json["neon"]["state"], "cold");
    assert_eq!(cold_json["azure"]["state"], "cold");
    assert!(cold_json["sandbox_queue"]["capacity"].as_u64().unwrap() >= 1);

    // 2. After both targets become warm, /ready reports "ready".
    warmup_state.neon.mark_warm();
    warmup_state.azure.mark_warm();

    let ready_warm = app
        .oneshot(
            Request::builder()
                .uri("/ready")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ready_warm.status(), StatusCode::OK);
    let warm_json = json_body(ready_warm).await;
    assert_eq!(warm_json["status"], "ready");
    assert_eq!(warm_json["neon"]["state"], "warm");
    assert_eq!(warm_json["azure"]["state"], "warm");
    assert!(warm_json["neon"]["last_ok_secs_ago"].is_number());
}

#[tokio::test]
async fn classroom_lifecycle_assignments_late_penalty_and_grades() {
    TEST_AUTH_ENV.get_or_init(|| {
        std::env::set_var("JWT_SECRET", "server-tests-only-jwt-secret-at-least-32");
        std::env::set_var("INITIAL_ADMIN_PASSWORD", "Password123!");
    });
    let (job_tx, job_rx) = flume::bounded::<SubmissionJob>(100);
    Box::leak(Box::new(job_rx));
    let (event_tx, _) = broadcast::channel::<SubmissionEvent>(100);
    let state = AppState::new(job_tx, event_tx);

    let member_token = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();
    let subadmin_token = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();

    let app = create_app(state.clone());

    // 1. Member cannot create a classroom -> 403
    let create_payload = serde_json::json!({
        "code": "IS201.P11",
        "name": "He quan tri CSDL",
        "semester": "HK1-2026"
    });
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/classes")
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(create_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // 2. Subadmin creates IS201.P11 -> 201, duplicate -> 409
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/classes")
                .header(header::AUTHORIZATION, format!("Bearer {subadmin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(create_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let created_class = json_body(res).await;
    let created_class_id = created_class["id"].as_i64().unwrap();
    let invite_code = created_class["invite_code"].as_str().unwrap().to_string();
    assert_eq!(invite_code.len(), 8);

    let dup_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/classes")
                .header(header::AUTHORIZATION, format!("Bearer {subadmin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(create_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(dup_res.status(), StatusCode::CONFLICT);

    // 3. Member cannot view unjoined class -> 403; invalid join code -> 404; valid join -> 200
    let unjoined = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/classes/IS201.P11")
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(unjoined.status(), StatusCode::FORBIDDEN);

    let bad_join = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/classes/join")
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({ "code": "IS201.P11" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_join.status(), StatusCode::NOT_FOUND);

    let join_ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/classes/join")
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({ "code": invite_code }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(join_ok.status(), StatusCode::OK);

    // 4. Create 3 assignments with future deadlines, then shift Lab 2 & Lab 3 deadlines
    // into the past to verify on-time, late-with-20%-penalty, and late-disallowed grading (#76).
    let now = chrono::Utc::now();
    let assignments = vec![
        serde_json::json!({
            "title": "Lab 1 (On time)",
            "deadline": (now + chrono::Duration::hours(2)).to_rfc3339(),
            "allow_late": false,
            "late_penalty_pct": 0,
            "problem_ids": [1]
        }),
        serde_json::json!({
            "title": "Lab 2 (Late 20% penalty)",
            "deadline": (now + chrono::Duration::hours(2)).to_rfc3339(),
            "allow_late": true,
            "late_penalty_pct": 20,
            "problem_ids": [2]
        }),
        serde_json::json!({
            "title": "Lab 3 (Closed)",
            "deadline": (now + chrono::Duration::hours(2)).to_rfc3339(),
            "allow_late": false,
            "late_penalty_pct": 0,
            "problem_ids": [3]
        }),
    ];
    for payload in assignments {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/classes/IS201.P11/assignments")
                    .header(header::AUTHORIZATION, format!("Bearer {subadmin_token}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);
    }

    // Seed Accepted submissions AFTER join & assignment creation (#87), then move Lab 2 & Lab 3
    // deadlines before those submissions so Lab 2 is late (-20%) and Lab 3 is closed (0%).
    let sub_time = chrono::Utc::now() + chrono::Duration::seconds(2);
    {
        let mut subs = sqljudge_server::state::write_lock(&state.submissions);
        for pid in [1_i64, 2_i64, 3_i64] {
            subs.push(sqljudge_server::models::SubmissionRecord {
                id: 900 + pid,
                user_id: 3,
                username: "student_baryuh".to_string(),
                problem_id: pid,
                problem_code: format!("P{pid}"),
                problem_title: format!("Problem {pid}"),
                contest_id: None,
                dialect: Dialect::Sqlite,
                source_code: "SELECT 1 FROM Employees".to_string(),
                ast_fingerprint: None,
                verdict: fulgor_core::Verdict::Accepted,
                score: 100,
                passed_test_count: 1,
                total_test_count: 1,
                execution_time_ms: Some(5),
                error_message: None,
                diff_payload: None,
                submitter_ip: None,
                created_at: sub_time,
            });
        }
    }
    {
        let mut classes = sqljudge_server::state::write_lock(&state.classes);
        if let Some(cls) = classes.iter_mut().find(|c| c.code == "IS201.P11") {
            let past = (sub_time - chrono::Duration::hours(1)).to_rfc3339();
            if let Some(a2) = cls
                .assignments
                .iter_mut()
                .find(|a| a.title.starts_with("Lab 2"))
            {
                a2.deadline = past.clone();
            }
            if let Some(a3) = cls
                .assignments
                .iter_mut()
                .find(|a| a.title.starts_with("Lab 3"))
            {
                a3.deadline = past;
            }
        }
    }

    // 5. Verify grade calculation: (100 + 80 + 0) / 300 * 10 = 6.0, solved_problems = 2/3
    let grades_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/classes/IS201.P11/grades")
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(grades_res.status(), StatusCode::OK);
    let grades = json_body(grades_res).await;
    let arr = grades.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["student_code"], "22520001");
    assert_eq!(arr[0]["solved_problems"], 2);
    assert_eq!(arr[0]["total_problems"], 3);
    assert!((arr[0]["grade_10"].as_f64().unwrap() - 6.0).abs() < 1e-6);

    // 6. Export CSV includes real calculated grade 6.00
    let csv_res = app
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/v1/subadmin/classes/{created_class_id}/gradebook/export"
                ))
                .header(header::AUTHORIZATION, format!("Bearer {subadmin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(csv_res.status(), StatusCode::OK);
    let csv_bytes = csv_res.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(&csv_bytes[0..3], &[0xEF, 0xBB, 0xBF]);
    let csv_text = String::from_utf8(csv_bytes[3..].to_vec()).unwrap();
    assert!(csv_text.contains("22520001"));
    assert!(csv_text.contains("6.00"));
}

#[tokio::test]
async fn gradebook_restricts_other_instructors_and_neutralizes_csv_formulas() {
    let state = setup_test_state();
    {
        let mut users = sqljudge_server::state::write_lock(&state.users);
        if let Some(u) = users.get_mut(&3) {
            u.full_name = "=SUM(A1:A2)".to_string();
        }
    }
    let app = create_app(state);

    let other_subadmin = create_jwt(99, "other_instructor", UserRole::Subadmin).unwrap();
    let owner_subadmin = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let admin_token = create_jwt(1, "admin", UserRole::Admin).unwrap();

    // Another instructor cannot view or export class 101 gradebook -> 403 Forbidden
    for uri in [
        "/api/v1/classes/IT004.O21.1/grades",
        "/api/v1/subadmin/classes/101/gradebook/export",
    ] {
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(uri)
                    .header(header::AUTHORIZATION, format!("Bearer {other_subadmin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::FORBIDDEN, "{uri}");
    }

    // Admin can access any class gradebook -> 200 OK
    let admin_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/classes/IT004.O21.1/grades")
                .header(header::AUTHORIZATION, format!("Bearer {admin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(admin_res.status(), StatusCode::OK);

    // Owner instructor export neutralizes leading formula character with `'`
    let export_res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/subadmin/classes/101/gradebook/export")
                .header(header::AUTHORIZATION, format!("Bearer {owner_subadmin}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(export_res.status(), StatusCode::OK);
    let bytes = export_res.into_body().collect().await.unwrap().to_bytes();
    let csv_text = String::from_utf8(bytes[3..].to_vec()).unwrap();
    assert!(csv_text.contains("'=SUM(A1:A2)"));
}

#[tokio::test]
async fn class_invite_code_regeneration_and_contest_class_ownership() {
    let app = setup_test_app();
    let teacher_a = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let teacher_b = create_jwt(99, "other_instructor", UserRole::Subadmin).unwrap();
    let student = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();

    let (status, created) = send_json(
        &app,
        "POST",
        "/api/v1/classes",
        &teacher_a,
        Some(serde_json::json!({
            "code": "IS201.INV",
            "name": "Bao mat lop hoc",
            "semester": "HK1-2026"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let old_invite = created["invite_code"].as_str().unwrap().to_string();

    // Joining by public class code is rejected (#75)
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/classes/join",
        &student,
        Some(serde_json::json!({ "code": "IS201.INV" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Other teacher cannot regenerate invite code -> 403
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/classes/IS201.INV/invite-code/regenerate",
        &teacher_b,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Owner regenerates invite code -> old code fails, new code succeeds and is hidden from student
    let (status, regen) = send_json(
        &app,
        "POST",
        "/api/v1/classes/IS201.INV/invite-code/regenerate",
        &teacher_a,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let new_invite = regen["invite_code"].as_str().unwrap().to_string();
    assert_ne!(new_invite, old_invite);

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/classes/join",
        &student,
        Some(serde_json::json!({ "code": old_invite })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, joined) = send_json(
        &app,
        "POST",
        "/api/v1/classes/join",
        &student,
        Some(serde_json::json!({ "invite_code": new_invite })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(joined["classroom"]["invite_code"].is_null());

    // Teacher B cannot attach a contest to Teacher A's class -> 403; Teacher A succeeds -> 201
    let mut contest_for_b = running_contest_payload("contest-other-class");
    contest_for_b["class_code"] = serde_json::json!("IS201.INV");
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/contests",
        &teacher_b,
        Some(contest_for_b),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let mut contest_for_a = running_contest_payload("contest-own-class");
    contest_for_a["class_code"] = serde_json::json!("IS201.INV");
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/contests",
        &teacher_a,
        Some(contest_for_a),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
}

#[tokio::test]
async fn class_and_assignment_crud_length_limits_and_past_deadline_guard() {
    let app = setup_test_app();
    let teacher_a = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let teacher_b = create_jwt(99, "other_instructor", UserRole::Subadmin).unwrap();

    // 1. Semester > 30 chars rejected with 400 (instead of DB 500)
    let (status, err_json) = send_json(
        &app,
        "POST",
        "/api/v1/classes",
        &teacher_a,
        Some(serde_json::json!({
            "code": "IS201.CRUD",
            "name": "Lop CRUD",
            "semester": "A".repeat(31)
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(err_json["message"].as_str().unwrap().contains("Học kỳ"));

    // 2. Create class successfully
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/classes",
        &teacher_a,
        Some(serde_json::json!({
            "code": "IS201.CRUD",
            "name": "Lop CRUD",
            "semester": "HK1-2026"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // 3. Past deadline assignment (year 2020) rejected with 400
    let (status, err_json) = send_json(
        &app,
        "POST",
        "/api/v1/classes/IS201.CRUD/assignments",
        &teacher_a,
        Some(serde_json::json!({
            "title": "Lab qua khu",
            "deadline": "2020-01-01T00:00:00Z",
            "allow_late": false,
            "late_penalty_pct": 0,
            "problem_ids": [1]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(err_json["message"].as_str().unwrap().contains("Hạn nộp"));

    // 4. Create future assignment -> 201
    let future_deadline = (chrono::Utc::now() + chrono::Duration::days(7)).to_rfc3339();
    let (status, created_assign) = send_json(
        &app,
        "POST",
        "/api/v1/classes/IS201.CRUD/assignments",
        &teacher_a,
        Some(serde_json::json!({
            "title": "Lab 1",
            "deadline": future_deadline,
            "allow_late": true,
            "late_penalty_pct": 10,
            "problem_ids": [1]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let assign_id = created_assign["id"].as_i64().unwrap();

    // 5. Other teacher cannot edit class or assignment -> 403
    let (status, _) = send_json(
        &app,
        "PUT",
        "/api/v1/classes/IS201.CRUD",
        &teacher_b,
        Some(serde_json::json!({
            "name": "Hack",
            "semester": "HK2-2026"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // 6. Owner updates class -> 200
    let (status, updated_cls) = send_json(
        &app,
        "PUT",
        "/api/v1/classes/IS201.CRUD",
        &teacher_a,
        Some(serde_json::json!({
            "name": "Lop CRUD Updated",
            "semester": "HK2-2026"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated_cls["name"], "Lop CRUD Updated");
    assert_eq!(updated_cls["semester"], "HK2-2026");

    // 7. Owner updates assignment -> 200
    let later_deadline = (chrono::Utc::now() + chrono::Duration::days(10)).to_rfc3339();
    let (status, updated_assign) = send_json(
        &app,
        "PUT",
        &format!("/api/v1/classes/IS201.CRUD/assignments/{assign_id}"),
        &teacher_a,
        Some(serde_json::json!({
            "title": "Lab 1 Edited",
            "deadline": later_deadline,
            "allow_late": false,
            "late_penalty_pct": 0,
            "problem_ids": [1, 2]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated_assign["title"], "Lab 1 Edited");
    assert_eq!(updated_assign["problem_count"], 2);

    // 8. Owner deletes assignment -> 200
    let (status, _) = send_json(
        &app,
        "DELETE",
        &format!("/api/v1/classes/IS201.CRUD/assignments/{assign_id}"),
        &teacher_a,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, cls_after_del_assign) =
        send_json(&app, "GET", "/api/v1/classes/IS201.CRUD", &teacher_a, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        cls_after_del_assign["assignments"]
            .as_array()
            .unwrap()
            .len(),
        0
    );

    // 9. Owner deletes class -> 200, then GET returns 404
    let (status, _) = send_json(
        &app,
        "DELETE",
        "/api/v1/classes/IS201.CRUD",
        &teacher_a,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = send_json(&app, "GET", "/api/v1/classes/IS201.CRUD", &teacher_a, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn class_grades_ignore_pre_assignment_and_contest_submissions() {
    let state = setup_test_state();
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let student = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();

    // Seed a historical Accepted submission (2 hours before class/assignment exists) on problem 1
    // and an Accepted contest submission (contest_id = Some(10)) on problem 2.
    let old_time = chrono::Utc::now() - chrono::Duration::hours(2);
    let contest_time = chrono::Utc::now() + chrono::Duration::seconds(5);
    {
        let mut subs = sqljudge_server::state::write_lock(&state.submissions);
        subs.push(sqljudge_server::models::SubmissionRecord {
            id: 9501,
            user_id: 3,
            username: "student_baryuh".to_string(),
            problem_id: 1,
            problem_code: "P1".to_string(),
            problem_title: "Problem 1".to_string(),
            contest_id: None,
            dialect: Dialect::Sqlite,
            source_code: "SELECT 1".to_string(),
            ast_fingerprint: None,
            verdict: fulgor_core::Verdict::Accepted,
            score: 100,
            passed_test_count: 1,
            total_test_count: 1,
            execution_time_ms: Some(4),
            error_message: None,
            diff_payload: None,
            submitter_ip: None,
            created_at: old_time,
        });
        subs.push(sqljudge_server::models::SubmissionRecord {
            id: 9502,
            user_id: 3,
            username: "student_baryuh".to_string(),
            problem_id: 2,
            problem_code: "P2".to_string(),
            problem_title: "Problem 2".to_string(),
            contest_id: Some(10),
            dialect: Dialect::Sqlite,
            source_code: "SELECT 1".to_string(),
            ast_fingerprint: None,
            verdict: fulgor_core::Verdict::Accepted,
            score: 100,
            passed_test_count: 1,
            total_test_count: 1,
            execution_time_ms: Some(4),
            error_message: None,
            diff_payload: None,
            submitter_ip: None,
            created_at: contest_time,
        });
    }

    let app = create_app(state.clone());

    let (status, created) = send_json(
        &app,
        "POST",
        "/api/v1/classes",
        &teacher,
        Some(serde_json::json!({
            "code": "IS201.CUTOFF",
            "name": "Lop Cutoff #87",
            "semester": "HK1-2026"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let invite_code = created["invite_code"].as_str().unwrap().to_string();

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/classes/IS201.CUTOFF/assignments",
        &teacher,
        Some(serde_json::json!({
            "title": "Lab Cutoff",
            "deadline": (chrono::Utc::now() + chrono::Duration::days(7)).to_rfc3339(),
            "allow_late": false,
            "late_penalty_pct": 0,
            "problem_ids": [1, 2]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/classes/join",
        &student,
        Some(serde_json::json!({ "code": invite_code })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Before submitting again: old submission & contest submission must NOT count (#87)
    let (status, grades) = send_json(
        &app,
        "GET",
        "/api/v1/classes/IS201.CUTOFF/grades",
        &student,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let arr = grades.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["solved_problems"], 0);
    assert_eq!(arr[0]["submissions_count"], 0);
    assert!(arr[0]["last_submission_at"].is_null());
    assert!((arr[0]["grade_10"].as_f64().unwrap() - 0.0).abs() < 1e-6);

    let (status, detail) =
        send_json(&app, "GET", "/api/v1/classes/IS201.CUTOFF", &student, None).await;
    assert_eq!(status, StatusCode::OK);
    let probs = detail["assignments"][0]["problems"].as_array().unwrap();
    assert_eq!(probs[0]["is_solved"], false);
    assert_eq!(probs[1]["is_solved"], false);

    // After submitting problem 1 post-assignment & post-join (non-contest): counted!
    {
        let mut subs = sqljudge_server::state::write_lock(&state.submissions);
        subs.push(sqljudge_server::models::SubmissionRecord {
            id: 9503,
            user_id: 3,
            username: "student_baryuh".to_string(),
            problem_id: 1,
            problem_code: "P1".to_string(),
            problem_title: "Problem 1".to_string(),
            contest_id: None,
            dialect: Dialect::Sqlite,
            source_code: "SELECT 1".to_string(),
            ast_fingerprint: None,
            verdict: fulgor_core::Verdict::Accepted,
            score: 100,
            passed_test_count: 1,
            total_test_count: 1,
            execution_time_ms: Some(4),
            error_message: None,
            diff_payload: None,
            submitter_ip: None,
            created_at: chrono::Utc::now() + chrono::Duration::seconds(2),
        });
    }

    let (status, grades_after) = send_json(
        &app,
        "GET",
        "/api/v1/classes/IS201.CUTOFF/grades",
        &student,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let arr = grades_after.as_array().unwrap();
    assert_eq!(arr[0]["solved_problems"], 1);
    assert_eq!(arr[0]["submissions_count"], 1);
    assert!((arr[0]["grade_10"].as_f64().unwrap() - 5.0).abs() < 1e-6);

    let (status, detail_after) =
        send_json(&app, "GET", "/api/v1/classes/IS201.CUTOFF", &student, None).await;
    assert_eq!(status, StatusCode::OK);
    let probs_after = detail_after["assignments"][0]["problems"]
        .as_array()
        .unwrap();
    assert_eq!(probs_after[0]["is_solved"], true);
    assert_eq!(probs_after[1]["is_solved"], false);
}

#[tokio::test]
async fn class_member_removal_non_instructor_subadmin_and_grade_breakdown() {
    let state = setup_test_state();
    // Seed a second subadmin user (id=99) in AppState.users so grades can resolve their row
    {
        let mut users = sqljudge_server::state::write_lock(&state.users);
        let mut other = users.get(&2).unwrap().clone();
        other.id = 99;
        other.username = "other_instructor".to_string();
        other.email = "other_instructor@uit.edu.vn".to_string();
        other.student_code = None;
        other.full_name = "GV Khac".to_string();
        other.role = UserRole::Subadmin;
        users.insert(99, other);
    }

    let app = create_app(state.clone());
    let teacher_a = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let teacher_b = create_jwt(99, "other_instructor", UserRole::Subadmin).unwrap();
    let student = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();

    // 1. Teacher A creates class -> is_instructor == true
    let (status, created) = send_json(
        &app,
        "POST",
        "/api/v1/classes",
        &teacher_a,
        Some(serde_json::json!({
            "code": "IS201.M88",
            "name": "Lop #88",
            "semester": "HK1-2026"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["is_instructor"], true);
    let class_id = created["id"].as_i64().unwrap();
    let invite_code = created["invite_code"].as_str().unwrap().to_string();

    // Create 2 assignments: Lab 1 (due) and Lab 2 (not yet due)
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/classes/IS201.M88/assignments",
        &teacher_a,
        Some(serde_json::json!({
            "title": "Lab 1",
            "deadline": (chrono::Utc::now() + chrono::Duration::hours(2)).to_rfc3339(),
            "allow_late": true,
            "late_penalty_pct": 20,
            "problem_ids": [1]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/classes/IS201.M88/assignments",
        &teacher_a,
        Some(serde_json::json!({
            "title": "Lab 2",
            "deadline": (chrono::Utc::now() + chrono::Duration::days(7)).to_rfc3339(),
            "allow_late": false,
            "late_penalty_pct": 0,
            "problem_ids": [2]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // 2. Both student (3) and Teacher B (99, non-instructor subadmin) join via invite code
    for tok in [&student, &teacher_b] {
        let (status, joined) = send_json(
            &app,
            "POST",
            "/api/v1/classes/join",
            tok,
            Some(serde_json::json!({ "code": invite_code })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(joined["classroom"]["is_instructor"], false);
    }

    // 3. Teacher B (enrolled as student, not instructor) sees own grade row (200, not 403),
    //    cannot remove student 3 (403), and can leave class via DELETE .../members/me (200).
    let (status, tb_grades) = send_json(
        &app,
        "GET",
        "/api/v1/classes/IS201.M88/grades",
        &teacher_b,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let tb_arr = tb_grades.as_array().unwrap();
    assert_eq!(tb_arr.len(), 1);
    assert_eq!(tb_arr[0]["user_id"], 99);

    let (status, _) = send_json(
        &app,
        "DELETE",
        "/api/v1/classes/IS201.M88/members/3",
        &teacher_b,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send_json(
        &app,
        "DELETE",
        "/api/v1/classes/IS201.M88/members/me",
        &teacher_b,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // 4. Student 3 submits problem 1 late (Lab 1 deadline moved before submission, Lab 2 still open)
    let sub_time = chrono::Utc::now() + chrono::Duration::seconds(2);
    {
        let mut subs = sqljudge_server::state::write_lock(&state.submissions);
        subs.push(sqljudge_server::models::SubmissionRecord {
            id: 9601,
            user_id: 3,
            username: "student_baryuh".to_string(),
            problem_id: 1,
            problem_code: "QLGV00".to_string(),
            problem_title: "Engineering Staff Roster".to_string(),
            contest_id: None,
            dialect: Dialect::Sqlite,
            source_code: "SELECT 1".to_string(),
            ast_fingerprint: None,
            verdict: fulgor_core::Verdict::Accepted,
            score: 100,
            passed_test_count: 1,
            total_test_count: 1,
            execution_time_ms: Some(3),
            error_message: None,
            diff_payload: None,
            submitter_ip: None,
            created_at: sub_time,
        });
    }
    {
        let mut classes = sqljudge_server::state::write_lock(&state.classes);
        if let Some(cls) = classes.iter_mut().find(|c| c.code == "IS201.M88") {
            if let Some(a1) = cls.assignments.iter_mut().find(|a| a.title == "Lab 1") {
                a1.deadline = (sub_time - chrono::Duration::hours(1)).to_rfc3339();
            }
        }
    }

    // Check per-problem details, due_grade_10 (8.0) vs overall grade_10 (4.0), and CSV breakdown
    let (status, grades) = send_json(
        &app,
        "GET",
        "/api/v1/classes/IS201.M88/grades",
        &teacher_a,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let arr = grades.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["user_id"], 3);
    assert!((arr[0]["grade_10"].as_f64().unwrap() - 4.0).abs() < 1e-6);
    assert_eq!(arr[0]["due_total_problems"], 1);
    assert!((arr[0]["due_grade_10"].as_f64().unwrap() - 8.0).abs() < 1e-6);
    let details = arr[0]["problem_details"].as_array().unwrap();
    assert_eq!(details.len(), 2);
    assert_eq!(details[0]["status"], "late");
    assert_eq!(details[1]["status"], "unsolved");

    let csv_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/v1/subadmin/classes/{class_id}/gradebook/export"
                ))
                .header(header::AUTHORIZATION, format!("Bearer {teacher_a}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(csv_res.status(), StatusCode::OK);
    let csv_bytes = csv_res.into_body().collect().await.unwrap().to_bytes();
    let csv_text = String::from_utf8(csv_bytes[3..].to_vec()).unwrap();
    assert!(csv_text.contains("Diem_Da_Den_Han"));
    assert!(csv_text.contains("Nop muon"));
    assert!(csv_text.contains("Chua giai"));

    // 5. Teacher A removes student 3 -> 200, gradebook is now empty
    let (status, _) = send_json(
        &app,
        "DELETE",
        "/api/v1/classes/IS201.M88/members/3",
        &teacher_a,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, grades_empty) = send_json(
        &app,
        "GET",
        "/api/v1/classes/IS201.M88/grades",
        &teacher_a,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(grades_empty.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn teacher_problem_and_environment_editor_lifecycle() {
    let app = setup_test_app();
    let member_token = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();
    let subadmin_token = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();

    // 1. Member is forbidden from creating environments or problems
    let env_payload = serde_json::json!({
        "slug": "qlkh-custom",
        "name": "Quan ly khach hang",
        "description_md": "CSDL khach hang mau",
        "schema_sql": "CREATE TABLE KHACHHANG (MAKH CHAR(4) PRIMARY KEY, HOTEN VARCHAR(40), DOANHSO MONEY);",
        "data_sql": "INSERT INTO KHACHHANG (MAKH, HOTEN, DOANHSO) VALUES ('KH01', 'Nguyen Van A', 1500000), ('KH02', 'Tran Thi B', 500000);",
        "hidden_patches": [
            { "name": "bien", "sql": "INSERT INTO KHACHHANG (MAKH, HOTEN, DOANHSO) VALUES ('KH03', 'Le Van C', 1000000);" }
        ]
    });

    let member_env = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/subadmin/environments")
                .header(header::AUTHORIZATION, format!("Bearer {member_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(env_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(member_env.status(), StatusCode::FORBIDDEN);

    // 2. Subadmin creates custom environment -> 201 with 2 datasets (public + 1 hidden)
    let create_env = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/subadmin/environments")
                .header(header::AUTHORIZATION, format!("Bearer {subadmin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(env_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_env.status(), StatusCode::CREATED);
    let env_json = json_body(create_env).await;
    assert_eq!(env_json["slug"], "qlkh-custom");
    assert_eq!(env_json["dataset_count"], 2);

    // 3. Verify DML problem without check_query fails with 400
    let bad_dml = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/subadmin/problems/verify")
                .header(header::AUTHORIZATION, format!("Bearer {subadmin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    serde_json::json!({
                        "code": "QLKH-01",
                        "slug": "qlkh-01-khach-vip",
                        "title": "Tang doanh so",
                        "environment_slug": "qlkh-custom",
                        "difficulty": "easy",
                        "mode": "dml_mutation",
                        "solution_sql": "UPDATE KHACHHANG SET DOANHSO = DOANHSO + 1000 WHERE MAKH = 'KH01';"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_dml.status(), StatusCode::BAD_REQUEST);

    // 4. Verify valid draft and wrong solutions AST check -> 200
    let draft = serde_json::json!({
        "code": "QLKH-01",
        "slug": "qlkh-01-khach-vip",
        "title": "Khach hang VIP",
        "environment_slug": "qlkh-custom",
        "difficulty": "easy",
        "mode": "query_only",
        "statement_md": "Liet ke MAKH, HOTEN co DOANHSO > 1000000.",
        "strict_order": false,
        "float_epsilon": 1e-6,
        "time_limit_ms": 2000,
        "tags": ["select", "where"],
        "solution_sql": "SELECT MAKH, HOTEN FROM KHACHHANG WHERE DOANHSO > 1000000;",
        "wrong_solutions": [
            { "name": "thieu-cot", "sql_code": "SELECT MAKH FROM KHACHHANG;" }
        ]
    });

    let verify_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/subadmin/problems/verify")
                .header(header::AUTHORIZATION, format!("Bearer {subadmin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(draft.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(verify_res.status(), StatusCode::OK);

    // 5. Create problem, reload for editor, and update it
    let create_prob = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/subadmin/problems")
                .header(header::AUTHORIZATION, format!("Bearer {subadmin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(draft.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_prob.status(), StatusCode::CREATED);

    let edit_get = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/subadmin/problems/qlkh-01-khach-vip")
                .header(header::AUTHORIZATION, format!("Bearer {subadmin_token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(edit_get.status(), StatusCode::OK);
    let edit_json = json_body(edit_get).await;
    assert_eq!(edit_json["wrong_solutions"].as_array().unwrap().len(), 1);
    assert_eq!(
        edit_json["solution_sql"],
        "SELECT MAKH, HOTEN FROM KHACHHANG WHERE DOANHSO > 1000000;"
    );

    let mut updated_draft = draft;
    updated_draft["title"] = serde_json::Value::String("Khach hang VIP (Updated)".to_string());
    let update_res = app
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/v1/subadmin/problems/qlkh-01-khach-vip")
                .header(header::AUTHORIZATION, format!("Bearer {subadmin_token}"))
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(updated_draft.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(update_res.status(), StatusCode::OK);
    let update_json = json_body(update_res).await;
    assert_eq!(update_json["title"], "Khach hang VIP (Updated)");
}

#[tokio::test]
async fn teacher_problem_editor_protects_bank_problems_and_rejects_duplicate_post_slug() {
    let app = setup_test_app_with_problem_bank();
    let token = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();

    // Create a custom environment so the teacher has a valid target alongside bank envs.
    let (status, env_json) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/environments",
        &token,
        Some(serde_json::json!({
            "slug": "qlkh-custom",
            "name": "Quan ly khach hang",
            "schema_sql": "CREATE TABLE KHACHHANG (MAKH CHAR(4) PRIMARY KEY, HOTEN VARCHAR(40));",
            "data_sql": "INSERT INTO KHACHHANG (MAKH, HOTEN) VALUES ('KH01', 'Nguyen Van A');"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(env_json["is_bank"], false);
    assert_eq!(env_json["is_custom"], true);

    let (status, envs_json) = send_json(&app, "GET", "/api/v1/environments", &token, None).await;
    assert_eq!(status, StatusCode::OK);
    let qlbh_env = envs_json
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["slug"] == "qlbh")
        .unwrap();
    assert_eq!(qlbh_env["is_bank"], true);
    assert_eq!(qlbh_env["is_custom"], false);

    // 1. Teachers may write their own problem on a problem-bank environment (`qlbh`)
    let bank_draft = serde_json::json!({
        "code": "QLBH-99",
        "slug": "qlbh-99-custom",
        "title": "Thu tao de trong qlbh",
        "environment_slug": "qlbh",
        "difficulty": "easy",
        "mode": "query_only",
        "statement_md": "Liet ke MASP.",
        "solution_sql": "SELECT MASP FROM SANPHAM;"
    });
    let (status, json) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/problems",
        &token,
        Some(bank_draft),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{json}");
    assert_eq!(json["is_bank"], false);
    let (status, json) = send_json(
        &app,
        "PATCH",
        "/api/v1/subadmin/problems/qlbh-99-custom/visibility",
        &token,
        Some(serde_json::json!({ "is_visible": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let (_, listed) = send_json(&app, "GET", "/api/v1/problems", &token, None).await;
    let is_bank = |slug: &str| {
        listed
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["slug"] == slug)
            .map(|p| p["is_bank"].clone())
    };
    assert_eq!(is_bank("qlbh-99-custom"), Some(serde_json::json!(false)));
    assert_eq!(
        is_bank("qlbh-01-san-pham-trung-quoc"),
        Some(serde_json::json!(true))
    );

    // 2. Updating a `problem-bank/` problem (`qlbh-01-...`) -> 409 (both on qlbh and custom env)
    let edit_bank = serde_json::json!({
        "code": "QLBH-01",
        "slug": "qlbh-01-san-pham-trung-quoc",
        "title": "Sua de ngan hang",
        "environment_slug": "qlbh",
        "difficulty": "easy",
        "mode": "query_only",
        "statement_md": "Noi dung sua.",
        "solution_sql": "SELECT MASP FROM SANPHAM;"
    });
    let (status, json) = send_json(
        &app,
        "PUT",
        "/api/v1/subadmin/problems/qlbh-01-san-pham-trung-quoc",
        &token,
        Some(edit_bank),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(json["error_code"], "BANK_PROBLEM_PROTECTED");

    let move_bank = serde_json::json!({
        "code": "QLBH-01",
        "slug": "qlbh-01-san-pham-trung-quoc",
        "title": "Chuyen de ngan hang sang custom",
        "environment_slug": "qlkh-custom",
        "difficulty": "easy",
        "mode": "query_only",
        "statement_md": "Noi dung sua.",
        "solution_sql": "SELECT MAKH FROM KHACHHANG;"
    });
    let (status, json) = send_json(
        &app,
        "PUT",
        "/api/v1/subadmin/problems/qlbh-01-san-pham-trung-quoc",
        &token,
        Some(move_bank),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(json["error_code"], "BANK_PROBLEM_PROTECTED");

    // 3. POST rejects duplicate slug with 409; PUT updates the existing custom problem
    let custom_draft = serde_json::json!({
        "code": "QLKH-01",
        "slug": "qlkh-01-dup-check",
        "title": "De custom 1",
        "environment_slug": "qlkh-custom",
        "difficulty": "easy",
        "mode": "query_only",
        "statement_md": "Liet ke MAKH.",
        "solution_sql": "SELECT MAKH FROM KHACHHANG;"
    });
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/problems",
        &token,
        Some(custom_draft.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let mut dup_post = custom_draft.clone();
    dup_post["code"] = serde_json::json!("QLKH-02");
    let (status, json) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/problems",
        &token,
        Some(dup_post),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(json["error_code"], "PROBLEM_SLUG_EXISTS");

    let mut put_update = custom_draft;
    put_update["title"] = serde_json::json!("De custom 1 (PUT)");
    let (status, json) = send_json(
        &app,
        "PUT",
        "/api/v1/subadmin/problems/qlkh-01-dup-check",
        &token,
        Some(put_update),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["title"], "De custom 1 (PUT)");
}

#[tokio::test]
async fn custom_environment_update_preserves_dataset_ids() {
    let app = setup_test_app();
    let token = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();

    let (status, created) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/environments",
        &token,
        Some(serde_json::json!({
            "slug": "qlkh-inplace",
            "name": "Quan ly khach hang",
            "schema_sql": "CREATE TABLE KHACHHANG (MAKH CHAR(4) PRIMARY KEY, HOTEN VARCHAR(40));",
            "data_sql": "INSERT INTO KHACHHANG (MAKH, HOTEN) VALUES ('KH01', 'Nguyen Van A');",
            "hidden_patches": [
                { "name": "bien", "sql": "INSERT INTO KHACHHANG (MAKH, HOTEN) VALUES ('KH02', 'Tran Thi B');" }
            ]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let created_ids: Vec<i64> = created["datasets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["id"].as_i64().unwrap())
        .collect();
    assert_eq!(created_ids.len(), 2);

    let (status, updated) = send_json(
        &app,
        "PUT",
        "/api/v1/subadmin/environments/qlkh-inplace",
        &token,
        Some(serde_json::json!({
            "slug": "qlkh-inplace",
            "name": "Quan ly khach hang v2",
            "schema_sql": "CREATE TABLE KHACHHANG (MAKH CHAR(4) PRIMARY KEY, HOTEN VARCHAR(60));",
            "data_sql": "INSERT INTO KHACHHANG (MAKH, HOTEN) VALUES ('KH01', 'Nguyen Van A');",
            "hidden_patches": [
                { "name": "bien", "sql": "INSERT INTO KHACHHANG (MAKH, HOTEN) VALUES ('KH09', 'Le Van C');" }
            ]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let updated_ids: Vec<i64> = updated["datasets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["id"].as_i64().unwrap())
        .collect();
    assert_eq!(updated_ids, created_ids);
}

#[tokio::test]
async fn draft_problems_default_hidden_toggle_visibility_and_redact_editorial() {
    let app = setup_test_app();
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let student = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/environments",
        &teacher,
        Some(serde_json::json!({
            "slug": "qlkh-draft-env",
            "name": "Moi truong draft",
            "schema_sql": "CREATE TABLE KHACHHANG (MAKH CHAR(4) PRIMARY KEY, HOTEN VARCHAR(40));",
            "data_sql": "INSERT INTO KHACHHANG (MAKH, HOTEN) VALUES ('KH01', 'Nguyen Van A');"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let draft_payload = serde_json::json!({
        "code": "DRAFT-01",
        "slug": "draft-01-secret",
        "title": "De thi giua ky bi mat",
        "environment_slug": "qlkh-draft-env",
        "difficulty": "easy",
        "mode": "query_only",
        "statement_md": "Liet ke MAKH.",
        "editorial_md": "SELECT MAKH FROM KHACHHANG;",
        "solution_sql": "SELECT MAKH FROM KHACHHANG;"
    });

    let (status, created) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/problems",
        &teacher,
        Some(draft_payload.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["is_visible"], false);
    let problem_id = created["id"].as_i64().unwrap();

    // Student cannot see draft in list, detail, run, or submit
    let (status, list_json) = send_json(&app, "GET", "/api/v1/problems", &student, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!list_json
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["slug"] == "draft-01-secret"));

    let (status, _) = send_json(
        &app,
        "GET",
        "/api/v1/problems/draft-01-secret",
        &student,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/problems/draft-01-secret/run",
        &student,
        Some(serde_json::json!({ "dialect": "sqlite", "source_code": "SELECT MAKH FROM KHACHHANG;" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/submissions",
        &student,
        Some(serde_json::json!({
            "problem_id": problem_id,
            "dialect": "sqlite",
            "source_code": "SELECT MAKH FROM KHACHHANG;"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Owner sees draft in editable list and sees editorial_md
    let (status, editable_list) =
        send_json(&app, "GET", "/api/v1/subadmin/problems", &teacher, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(editable_list
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["slug"] == "draft-01-secret" && p["is_visible"] == false));

    let (status, teacher_detail) = send_json(
        &app,
        "GET",
        "/api/v1/problems/draft-01-secret",
        &teacher,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        teacher_detail["editorial_md"],
        "SELECT MAKH FROM KHACHHANG;"
    );

    // Publish via PATCH -> student sees problem, but editorial_md is redacted until solved
    let (status, vis_res) = send_json(
        &app,
        "PATCH",
        "/api/v1/subadmin/problems/draft-01-secret/visibility",
        &teacher,
        Some(serde_json::json!({ "is_visible": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(vis_res["is_visible"], true);

    let (status, student_detail) = send_json(
        &app,
        "GET",
        "/api/v1/problems/draft-01-secret",
        &student,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(student_detail["editorial_md"].is_null());

    // Hide again and PUT without is_visible -> remains false
    let (status, _) = send_json(
        &app,
        "PATCH",
        "/api/v1/subadmin/problems/draft-01-secret/visibility",
        &teacher,
        Some(serde_json::json!({ "is_visible": false })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let mut update_no_vis = draft_payload;
    update_no_vis["title"] = serde_json::json!("De thi giua ky (Updated)");
    let (status, updated) = send_json(
        &app,
        "PUT",
        "/api/v1/subadmin/problems/draft-01-secret",
        &teacher,
        Some(update_no_vis),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["is_visible"], false);
}

#[tokio::test]
async fn drafts_are_usable_only_by_their_author_in_contests_and_assignments() {
    let app = setup_test_app();
    let teacher_a = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let teacher_b = create_jwt(10, "teacher_b", UserRole::Subadmin).unwrap();
    let admin = create_jwt(1, "admin", UserRole::Admin).unwrap();

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/environments",
        &teacher_a,
        Some(serde_json::json!({
            "slug": "owner-env",
            "name": "Moi truong rieng",
            "schema_sql": "CREATE TABLE KHACHHANG (MAKH CHAR(4) PRIMARY KEY, HOTEN VARCHAR(40));",
            "data_sql": "INSERT INTO KHACHHANG (MAKH, HOTEN) VALUES ('KH01', 'Nguyen Van A');"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, draft) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/problems",
        &teacher_a,
        Some(serde_json::json!({
            "code": "OWNER-01",
            "slug": "owner-01",
            "title": "De nhap cua A",
            "environment_slug": "owner-env",
            "difficulty": "easy",
            "mode": "query_only",
            "statement_md": "Liet ke MAKH.",
            "solution_sql": "SELECT MAKH FROM KHACHHANG;"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(draft["is_visible"], false);
    let draft_id = draft["id"].as_i64().unwrap();

    // Contests: the author and admins may use the draft, another teacher may not.
    for (slug, token, expected) in [
        ("draft-contest-b", &teacher_b, StatusCode::BAD_REQUEST),
        ("draft-contest-a", &teacher_a, StatusCode::CREATED),
        ("draft-contest-admin", &admin, StatusCode::CREATED),
    ] {
        let mut payload = running_contest_payload(slug);
        payload["problem_ids"] = serde_json::json!([draft_id]);
        payload
            .as_object_mut()
            .unwrap()
            .remove("problem_customizations");
        let (status, json) =
            send_json(&app, "POST", "/api/v1/contests", token, Some(payload)).await;
        if expected == StatusCode::BAD_REQUEST {
            assert_eq!(status, expected, "{slug}: {json}");
            assert_eq!(json["error_code"], "UNKNOWN_PROBLEM");
        } else {
            assert!(status.is_success(), "{slug}: {json}");
        }
    }

    // Assignments: same rule, but a draft an admin attached stays when its teacher edits the rest.
    let (status, json) = send_json(
        &app,
        "POST",
        "/api/v1/classes",
        &teacher_b,
        Some(serde_json::json!({
            "code": "IT004.DRAFT", "name": "Lop cua B", "semester": "HK1-2026"
        })),
    )
    .await;
    assert!(status.is_success(), "{json}");
    let assignment = |title: &str| {
        serde_json::json!({
            "title": title,
            "deadline": (chrono::Utc::now() + chrono::Duration::days(3)).to_rfc3339(),
            "allow_late": false,
            "late_penalty_pct": 0,
            "problem_ids": [draft_id]
        })
    };
    let path = "/api/v1/classes/IT004.DRAFT/assignments";
    let (status, _) = send_json(&app, "POST", path, &teacher_b, Some(assignment("B"))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, json) = send_json(&app, "POST", path, &admin, Some(assignment("Admin"))).await;
    assert_eq!(status, StatusCode::CREATED, "{json}");
    let (status, json) = send_json(
        &app,
        "PUT",
        &format!("{path}/{}", json["id"]),
        &teacher_b,
        Some(assignment("Doi ten")),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
}

#[tokio::test]
async fn drafts_stay_open_to_contest_participants_after_the_end() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let participant = create_jwt(101, "sv_thi", UserRole::Member).unwrap();
    let outsider = create_jwt(102, "sv_khac", UserRole::Member).unwrap();

    let mut payload = running_contest_payload("draft-after-end");
    payload["problem_ids"] = serde_json::json!([1]);
    let (status, json) = send_json(&app, "POST", "/api/v1/contests", &teacher, Some(payload)).await;
    assert!(status.is_success(), "{json}");
    let (status, json) = send_json(
        &app,
        "POST",
        "/api/v1/contests/draft-after-end/join",
        &participant,
        Some(serde_json::json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let slug = {
        let mut problems = state.problems.write().unwrap();
        let problem = problems.values_mut().find(|p| p.id == 1).unwrap();
        problem.is_visible = false;
        problem.slug.clone()
    };
    let path = format!("/api/v1/problems/{slug}");

    let hour = chrono::Duration::hours(1);
    for (start, end, expected) in [
        (hour, hour * 2, StatusCode::NOT_FOUND),
        (-hour, hour, StatusCode::OK),
        (-hour * 2, -hour, StatusCode::OK),
    ] {
        {
            let now = chrono::Utc::now();
            let mut contests = state.contests.write().unwrap();
            let contest = contests.get_mut("draft-after-end").unwrap();
            contest.start_time = now + start;
            contest.end_time = now + end;
        }
        let (status, json) = send_json(&app, "GET", &path, &participant, None).await;
        assert_eq!(status, expected, "start {start}: {json}");
        let (status, _) = send_json(&app, "GET", &path, &outsider, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "start {start}");
    }
}

#[tokio::test]
async fn problem_and_environment_ownership_put_404_and_impact_checks() {
    let app = setup_test_app();
    let teacher_a = create_jwt(2, "teacher_a", UserRole::Subadmin).unwrap();
    let teacher_b = create_jwt(10, "teacher_b", UserRole::Subadmin).unwrap();
    let admin = create_jwt(1, "admin", UserRole::Admin).unwrap();

    // Missing PUT slug must return 404 instead of creating a new problem
    let missing_put = serde_json::json!({
        "code": "MISS-01",
        "slug": "zz-khong-ton-tai",
        "title": "Khong ton tai",
        "environment_slug": "corporate-hr",
        "difficulty": "easy",
        "mode": "query_only",
        "statement_md": "Noi dung.",
        "solution_sql": "SELECT id FROM Employees;"
    });
    let (status, _) = send_json(
        &app,
        "PUT",
        "/api/v1/subadmin/problems/zz-khong-ton-tai",
        &teacher_a,
        Some(missing_put),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let env_payload = serde_json::json!({
        "slug": "env-owner-a",
        "name": "Env A",
        "schema_sql": "CREATE TABLE KHACHHANG (MAKH CHAR(4) PRIMARY KEY, HOTEN VARCHAR(40));",
        "data_sql": "INSERT INTO KHACHHANG (MAKH, HOTEN) VALUES ('KH01', 'Nguyen Van A');"
    });
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/environments",
        &teacher_a,
        Some(env_payload.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Duplicate POST environment slug -> 409
    let (status, dup_env) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/environments",
        &teacher_b,
        Some(env_payload),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(dup_env["error_code"], "ENVIRONMENT_SLUG_EXISTS");

    let prob_payload = serde_json::json!({
        "code": "OWN-01",
        "slug": "own-01-prob-a",
        "title": "De cua Teacher A",
        "environment_slug": "env-owner-a",
        "difficulty": "easy",
        "mode": "query_only",
        "statement_md": "Liet ke MAKH.",
        "solution_sql": "SELECT MAKH FROM KHACHHANG;"
    });
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/problems",
        &teacher_a,
        Some(prob_payload.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // Teacher B is forbidden from inspecting or editing Teacher A's environment or problem
    let (status, _) = send_json(
        &app,
        "GET",
        "/api/v1/subadmin/environments/env-owner-a",
        &teacher_b,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send_json(
        &app,
        "PUT",
        "/api/v1/subadmin/environments/env-owner-a",
        &teacher_b,
        Some(serde_json::json!({
            "slug": "env-owner-a",
            "name": "Hijacked",
            "schema_sql": "CREATE TABLE OTHER (ID INT PRIMARY KEY);",
            "data_sql": "INSERT INTO OTHER VALUES (1);"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send_json(
        &app,
        "GET",
        "/api/v1/subadmin/problems/own-01-prob-a",
        &teacher_b,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = send_json(
        &app,
        "PUT",
        "/api/v1/subadmin/problems/own-01-prob-a",
        &teacher_b,
        Some(prob_payload),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Admin can load Teacher A's environment editor details
    let (status, env_editor) = send_json(
        &app,
        "GET",
        "/api/v1/subadmin/environments/env-owner-a",
        &admin,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(env_editor["schema_sql"]
        .as_str()
        .unwrap()
        .contains("KHACHHANG"));

    // Updating environment to drop table KHACHHANG reports affected problem failure
    let (status, impact_res) = send_json(
        &app,
        "PUT",
        "/api/v1/subadmin/environments/env-owner-a",
        &teacher_a,
        Some(serde_json::json!({
            "slug": "env-owner-a",
            "name": "Env A Replaced",
            "schema_sql": "CREATE TABLE SANPHAM (MASP CHAR(4) PRIMARY KEY);",
            "data_sql": "INSERT INTO SANPHAM VALUES ('SP01');"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let affected = impact_res["affected_problems"].as_array().unwrap();
    assert_eq!(affected.len(), 1);
    assert_eq!(affected[0]["slug"], "own-01-prob-a");
    assert_eq!(affected[0]["ok"], false);
}

#[tokio::test]
async fn problem_tags_validate_against_canonical_catalog() {
    let app = setup_test_app();
    let teacher = create_jwt(2, "teacher_a", UserRole::Subadmin).unwrap();

    let (status, tags_json) = send_json(&app, "GET", "/api/v1/tags", "", None).await;
    assert_eq!(status, StatusCode::OK);
    let slugs: Vec<&str> = tags_json
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["slug"].as_str().unwrap())
        .collect();
    assert!(slugs.contains(&"date"));
    assert!(slugs.contains(&"division"));

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/environments",
        &teacher,
        Some(serde_json::json!({
            "slug": "env-tags-check",
            "name": "Env Tags",
            "schema_sql": "CREATE TABLE T (ID INT PRIMARY KEY);",
            "data_sql": "INSERT INTO T VALUES (1);"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    let (status, bad_tag_res) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/problems",
        &teacher,
        Some(serde_json::json!({
            "code": "TAG-01",
            "slug": "tag-01-invalid",
            "title": "Bad tag",
            "environment_slug": "env-tags-check",
            "difficulty": "easy",
            "mode": "query_only",
            "statement_md": "Select ID.",
            "tags": ["Tag Tu Do!!"],
            "solution_sql": "SELECT ID FROM T;"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_tag_res["error_code"], "INVALID_PROBLEM_TAG");

    let (status, ok_tag_res) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/problems",
        &teacher,
        Some(serde_json::json!({
            "code": "TAG-02",
            "slug": "tag-02-valid",
            "title": "Valid tags",
            "environment_slug": "env-tags-check",
            "difficulty": "easy",
            "mode": "query_only",
            "statement_md": "Select ID.",
            "tags": ["date-time", "division"],
            "solution_sql": "SELECT ID FROM T;"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(ok_tag_res["tags"], serde_json::json!(["date", "division"]));
}

#[tokio::test]
async fn problem_editor_validation_unicode_code_half_empty_syntax_wrong_and_env_auth() {
    let app = setup_test_app();
    let teacher = create_jwt(2, "teacher_a", UserRole::Subadmin).unwrap();

    // Unauthenticated GET /api/v1/environments must be rejected with 401
    let (status, _) = send_json(&app, "GET", "/api/v1/environments", "", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Half-empty hidden patch -> 400 INVALID_HIDDEN_PATCH
    let (status, bad_patch) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/environments",
        &teacher,
        Some(serde_json::json!({
            "slug": "env-half-patch",
            "name": "Env Half",
            "schema_sql": "CREATE TABLE T (ID INT PRIMARY KEY);",
            "data_sql": "INSERT INTO T VALUES (1);",
            "hidden_patches": [{ "name": "patch-rong", "sql": "   " }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_patch["error_code"], "INVALID_HIDDEN_PATCH");

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/environments",
        &teacher,
        Some(serde_json::json!({
            "slug": "env-vi-code",
            "name": "Env Unicode",
            "schema_sql": "CREATE TABLE T (ID INT PRIMARY KEY);",
            "data_sql": "INSERT INTO T VALUES (1);"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);

    // 28-character Vietnamese code (> 30 UTF-8 bytes) must be accepted (#72)
    let (status, vi_code_res) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/problems",
        &teacher,
        Some(serde_json::json!({
            "code": "ĐỀ-THI-CUỐI-KỲ-CƠ-SỞ-DỮ-LIỆU",
            "slug": "de-thi-cuoi-ky-csdl",
            "title": "De thi cuoi ky",
            "environment_slug": "env-vi-code",
            "difficulty": "easy",
            "mode": "query_only",
            "statement_md": "Select ID.",
            "solution_sql": "SELECT ID FROM T;"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(vi_code_res["code"], "ĐỀ-THI-CUỐI-KỲ-CƠ-SỞ-DỮ-LIỆU");

    // Half-empty wrong solution -> 400 INVALID_WRONG_SOLUTION
    let (status, bad_wrong) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/problems/verify",
        &teacher,
        Some(serde_json::json!({
            "code": "VI-02",
            "slug": "vi-02-bad-wrong",
            "title": "Bad wrong",
            "environment_slug": "env-vi-code",
            "difficulty": "easy",
            "mode": "query_only",
            "solution_sql": "SELECT ID FROM T;",
            "wrong_solutions": [{ "name": "khong-co-sql", "sql_code": "" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_wrong["error_code"], "INVALID_WRONG_SOLUTION");

    // Wrong solution with SQL syntax error is NOT counted as caught (#72)
    let (status, syntax_wrong) = send_json(
        &app,
        "POST",
        "/api/v1/subadmin/problems/verify",
        &teacher,
        Some(serde_json::json!({
            "code": "VI-03",
            "slug": "vi-03-syntax-wrong",
            "title": "Syntax wrong",
            "environment_slug": "env-vi-code",
            "difficulty": "easy",
            "mode": "query_only",
            "solution_sql": "SELECT ID FROM T;",
            "wrong_solutions": [{ "name": "sai-cu-phap", "sql_code": "SELECT FROM WHERE;" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(syntax_wrong["valid"], false);
    assert_eq!(syntax_wrong["wrong_results"][0]["caught"], false);
    assert_eq!(syntax_wrong["wrong_results"][0]["verdict"], "SyntaxError");
}

// ---------------------------------------------------------------------------
// Contest validation and submission gate
// ---------------------------------------------------------------------------

async fn send_json(
    app: &axum::Router,
    method: &str,
    uri: &str,
    token: &str,
    body: Option<serde_json::Value>,
) -> (StatusCode, serde_json::Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {token}"));
    let body = match body {
        Some(v) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let res = app
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, json)
}

fn running_contest_payload(slug: &str) -> serde_json::Value {
    let start = (chrono::Utc::now() - chrono::Duration::hours(1)).to_rfc3339();
    let end = (chrono::Utc::now() + chrono::Duration::hours(2)).to_rfc3339();
    serde_json::json!({
        "title": "Gate Test",
        "slug": slug,
        "rule_type": "icpc",
        "allowed_dialects": ["sqlite"],
        "start_time": start,
        "end_time": end,
        "penalty_minutes": 20,
        "problem_ids": [1]
    })
}

#[tokio::test]
async fn create_contest_rejects_invalid_input() {
    let app = setup_test_app();
    let token = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();

    let mut bad_freeze = running_contest_payload("bad-freeze");
    bad_freeze["freeze_time"] =
        serde_json::json!((chrono::Utc::now() + chrono::Duration::hours(5)).to_rfc3339());
    let (status, json) =
        send_json(&app, "POST", "/api/v1/contests", &token, Some(bad_freeze)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error_code"], "INVALID_FREEZE_TIME");

    let mut no_problems = running_contest_payload("no-problems");
    no_problems["problem_ids"] = serde_json::json!([]);
    let (status, json) =
        send_json(&app, "POST", "/api/v1/contests", &token, Some(no_problems)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error_code"], "NO_PROBLEMS");

    let mut dup = running_contest_payload("dup-problems");
    dup["problem_ids"] = serde_json::json!([1, 1]);
    let (status, json) = send_json(&app, "POST", "/api/v1/contests", &token, Some(dup)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error_code"], "DUPLICATE_PROBLEM");

    let mut unknown = running_contest_payload("unknown-problem");
    unknown["problem_ids"] = serde_json::json!([987_654]);
    let (status, json) = send_json(&app, "POST", "/api/v1/contests", &token, Some(unknown)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error_code"], "UNKNOWN_PROBLEM");

    let (status, json) = send_json(
        &app,
        "POST",
        "/api/v1/contests",
        &token,
        Some(running_contest_payload("Bad Slug!")),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error_code"], "INVALID_SLUG");

    let mut zero_points = running_contest_payload("zero-points");
    zero_points["rule_type"] = serde_json::json!("ioi");
    zero_points["problem_customizations"] =
        serde_json::json!({ "1": { "label": "A", "points": 0 } });
    let (status, json) =
        send_json(&app, "POST", "/api/v1/contests", &token, Some(zero_points)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error_code"], "INVALID_POINTS");

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/contests",
        &token,
        Some(running_contest_payload("dup-slug")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, json) = send_json(
        &app,
        "POST",
        "/api/v1/contests",
        &token,
        Some(running_contest_payload("dup-slug")),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(json["error_code"], "CONTEST_SLUG_EXISTS");
}

#[tokio::test]
async fn contest_reports_privacy_mode() {
    let app = setup_test_app();
    let token = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();

    let mut with_pw = running_contest_payload("privacy-password");
    with_pw["access_password"] = serde_json::json!("Room-Password-2026");
    let (status, _) = send_json(&app, "POST", "/api/v1/contests", &token, Some(with_pw)).await;
    assert_eq!(status, StatusCode::CREATED);
    let (_, json) = send_json(
        &app,
        "GET",
        "/api/v1/contests/privacy-password",
        &token,
        None,
    )
    .await;
    assert_eq!(json["privacy_mode"], "password");
    assert_eq!(json["requires_password"], true);

    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/contests",
        &token,
        Some(running_contest_payload("privacy-public")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (_, json) = send_json(&app, "GET", "/api/v1/contests/privacy-public", &token, None).await;
    assert_eq!(json["privacy_mode"], "public");
    assert_eq!(json["requires_password"], false);

    let mut bad_class = running_contest_payload("privacy-bad-class");
    bad_class["class_code"] = serde_json::json!("NO.SUCH.CLASS");
    let (status, json) = send_json(&app, "POST", "/api/v1/contests", &token, Some(bad_class)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error_code"], "CLASS_NOT_FOUND");
}

#[tokio::test]
async fn contest_submission_gate_checks_contest_problem_and_dialect() {
    let app = setup_test_app();
    let organizer = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();

    let (status, json) = send_json(
        &app,
        "POST",
        "/api/v1/contests",
        &organizer,
        Some(running_contest_payload("gate-contest")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let contest_id = json["contestId"].as_i64().unwrap();

    // One student per case: the per-user rate limit allows a burst of 2.
    let cases = [
        // (problem_id, dialect, contest_id, expected status, expected error code)
        (
            1,
            "sqlite",
            999_999,
            StatusCode::NOT_FOUND,
            Some("CONTEST_NOT_FOUND"),
        ),
        (
            2,
            "sqlite",
            contest_id,
            StatusCode::BAD_REQUEST,
            Some("PROBLEM_NOT_IN_CONTEST"),
        ),
        (
            1,
            "postgres",
            contest_id,
            StatusCode::BAD_REQUEST,
            Some("DIALECT_NOT_ALLOWED_IN_CONTEST"),
        ),
        (1, "sqlite", contest_id, StatusCode::OK, None),
    ];
    for (idx, (problem_id, dialect, cid, expected_status, expected_code)) in
        cases.into_iter().enumerate()
    {
        let user_id = 770 + i64::try_from(idx).unwrap();
        let member = create_jwt(user_id, &format!("gate_student_{idx}"), UserRole::Member).unwrap();
        let (status, _) = send_json(
            &app,
            "POST",
            "/api/v1/contests/gate-contest/join",
            &member,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        let (status, json) = send_json(
            &app,
            "POST",
            "/api/v1/submissions",
            &member,
            Some(serde_json::json!({
                "problem_id": problem_id, "dialect": dialect, "contest_id": cid,
                "source_code": "SELECT id, name, department, salary FROM Employees"
            })),
        )
        .await;
        assert_eq!(status, expected_status, "case {idx}: {json}");
        if let Some(code) = expected_code {
            assert_eq!(json["error_code"], code, "case {idx}");
        }
    }
}

#[tokio::test]
async fn public_profile_counts_real_progress_by_difficulty_and_topic() {
    TEST_AUTH_ENV.get_or_init(|| {
        std::env::set_var("JWT_SECRET", "server-tests-only-jwt-secret-at-least-32");
        std::env::set_var("INITIAL_ADMIN_PASSWORD", "Password123!");
    });
    let (job_tx, job_rx) = flume::bounded::<SubmissionJob>(100);
    Box::leak(Box::new(job_rx));
    let (event_tx, _) = broadcast::channel::<SubmissionEvent>(100);
    let state = AppState::new(job_tx, event_tx);
    let app = create_app(state.clone());

    let get = |uri: &'static str| {
        let app = app.clone();
        async move {
            let res = app
                .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::OK, "{uri}");
            json_body(res).await
        }
    };
    let problems = get("/api/v1/problems").await;
    let problems = problems.as_array().unwrap();
    assert!(problems.len() >= 2);
    let solved = &problems[0];
    let tried = &problems[1];

    // The seeded instructor account (id 2) solves the first problem and fails the second.
    let user_id = 2;
    let record =
        |id: i64, problem_id: i64, verdict: &str| -> sqljudge_server::models::SubmissionRecord {
            serde_json::from_value(serde_json::json!({
                "id": id, "user_id": user_id, "username": "instructor_khanhvi",
                "problem_id": problem_id, "problem_code": "X", "problem_title": "X",
                "contest_id": null, "dialect": "mssql", "source_code": "SELECT 1",
                "ast_fingerprint": null, "verdict": verdict, "score": 0,
                "passed_test_count": 0, "total_test_count": 1, "execution_time_ms": null,
                "error_message": null, "diff_payload": null, "submitter_ip": null,
                "created_at": "2026-12-01T00:00:00Z"
            }))
            .unwrap()
        };
    {
        let mut subs = state.submissions.write().unwrap();
        subs.push(record(910_001, solved["id"].as_i64().unwrap(), "Accepted"));
        subs.push(record(
            910_002,
            tried["id"].as_i64().unwrap(),
            "WrongAnswer",
        ));
    }

    let profile = get("/api/v1/users/instructor_khanhvi").await;
    let b = &profile["solved_breakdown"];
    let count = |key: &str| b[key].as_i64().unwrap();
    let difficulty_total = |d: &str| {
        problems
            .iter()
            .filter(|p| p["difficulty"].as_str().unwrap().eq_ignore_ascii_case(d))
            .count() as i64
    };
    for d in ["easy", "medium", "hard"] {
        assert_eq!(count(&format!("{d}_total")), difficulty_total(d), "{d}");
        let expected = i64::from(
            solved["difficulty"]
                .as_str()
                .unwrap()
                .eq_ignore_ascii_case(d),
        );
        assert_eq!(count(d), expected, "{d} solved");
    }

    // One entry per catalog topic present in the list, each with its own solved/total.
    let skills = profile["skill_competencies"].as_array().unwrap();
    assert!(!skills.is_empty());
    for s in skills {
        let slug = s["slug"].as_str().unwrap();
        let with_topic: Vec<_> = problems
            .iter()
            .filter(|p| {
                p["tags"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|t| t["slug"] == slug)
            })
            .collect();
        assert_eq!(
            s["total"].as_i64().unwrap(),
            with_topic.len() as i64,
            "{slug}"
        );
        let solved_here = with_topic.iter().any(|p| p["id"] == solved["id"]);
        assert_eq!(
            s["solved"].as_i64().unwrap(),
            i64::from(solved_here),
            "{slug}"
        );
    }

    // The leaderboard does not carry per-user progress.
    let users = get("/api/v1/users").await;
    assert!(users
        .as_array()
        .unwrap()
        .iter()
        .all(|u| u["skill_competencies"] == serde_json::json!([])));
}

#[tokio::test]
async fn problem_list_reports_solved_and_attempted_for_the_signed_in_viewer() {
    TEST_AUTH_ENV.get_or_init(|| {
        std::env::set_var("JWT_SECRET", "server-tests-only-jwt-secret-at-least-32");
        std::env::set_var("INITIAL_ADMIN_PASSWORD", "Password123!");
    });
    let (job_tx, job_rx) = flume::bounded::<SubmissionJob>(100);
    Box::leak(Box::new(job_rx));
    let (event_tx, _) = broadcast::channel::<SubmissionEvent>(100);
    let state = AppState::new(job_tx, event_tx);
    let app = create_app(state.clone());

    // Anonymous visitors get no per-viewer fields.
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/problems")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let anon = json_body(res).await;
    let anon = anon.as_array().unwrap();
    assert!(anon.len() >= 2, "need at least two sample problems");
    assert!(anon
        .iter()
        .all(|p| p.get("is_solved").is_none() && p.get("is_attempted").is_none()));
    let solved_id = anon[0]["id"].as_i64().unwrap();
    let tried_id = anon[1]["id"].as_i64().unwrap();

    // A student who failed then passed problem A, and only failed problem B.
    let user_id = 4242;
    let record =
        |id: i64, problem_id: i64, verdict: &str| -> sqljudge_server::models::SubmissionRecord {
            serde_json::from_value(serde_json::json!({
                "id": id, "user_id": user_id, "username": "progress_student",
                "problem_id": problem_id, "problem_code": "X", "problem_title": "X",
                "contest_id": null, "dialect": "mssql", "source_code": "SELECT 1",
                "ast_fingerprint": null, "verdict": verdict, "score": 0,
                "passed_test_count": 0, "total_test_count": 1, "execution_time_ms": null,
                "error_message": null, "diff_payload": null, "submitter_ip": null,
                "created_at": "2026-12-01T00:00:00Z"
            }))
            .unwrap()
        };
    {
        let mut subs = state.submissions.write().unwrap();
        subs.push(record(900_001, solved_id, "WrongAnswer"));
        subs.push(record(900_002, solved_id, "Accepted"));
        subs.push(record(900_003, tried_id, "WrongAnswer"));
    }

    let token = create_jwt(user_id, "progress_student", UserRole::Member).unwrap();
    let (status, list) = send_json(&app, "GET", "/api/v1/problems", &token, None).await;
    assert_eq!(status, StatusCode::OK);
    for p in list.as_array().unwrap() {
        let id = p["id"].as_i64().unwrap();
        let (solved, attempted) = (p["is_solved"].as_bool(), p["is_attempted"].as_bool());
        if id == solved_id {
            assert_eq!(
                (solved, attempted),
                (Some(true), Some(true)),
                "problem {id}"
            );
        } else if id == tried_id {
            assert_eq!(
                (solved, attempted),
                (Some(false), Some(true)),
                "problem {id}"
            );
        } else {
            assert_eq!(
                (solved, attempted),
                (Some(false), Some(false)),
                "problem {id}"
            );
        }
    }

    // `?mine=true` returns only the viewer's own submissions; anonymous visitors get none.
    let (status, mine) = send_json(
        &app,
        "GET",
        "/api/v1/submissions?limit=200&mine=true",
        &token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mine = mine.as_array().unwrap();
    assert_eq!(mine.len(), 3);
    assert!(mine.iter().all(|s| s["user_id"] == user_id));
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/submissions?mine=true")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(json_body(res).await, serde_json::json!([]));

    // `?user=` returns one account's submissions to anyone (profile page), case-insensitive.
    let (status, by_user) = send_json(
        &app,
        "GET",
        "/api/v1/submissions?limit=200&user=Progress_Student",
        &token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let by_user = by_user.as_array().unwrap();
    assert_eq!(by_user.len(), 3);
    assert!(by_user.iter().all(|s| s["username"] == "progress_student"));
    let (status, nobody) = send_json(
        &app,
        "GET",
        "/api/v1/submissions?user=no_such_user",
        &token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(nobody, serde_json::json!([]));

    // The single-problem endpoint used by the workspace reports the same status.
    let slug = anon[0]["slug"].as_str().unwrap();
    let (status, one) = send_json(
        &app,
        "GET",
        &format!("/api/v1/problems/{slug}"),
        &token,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(one["is_solved"], true);
}

/// GET without any credentials.
async fn get_anonymous(app: &axum::Router, uri: &str) -> (StatusCode, serde_json::Value) {
    let res = app
        .clone()
        .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, json)
}

/// Creates a contest as `token` and returns its id. `start_hours` / `end_hours` are offsets from now.
async fn create_contest_at(
    app: &axum::Router,
    token: &str,
    slug: &str,
    start_hours: i64,
    end_hours: i64,
    password: Option<&str>,
) -> i64 {
    let mut payload = running_contest_payload(slug);
    payload["start_time"] =
        serde_json::json!((chrono::Utc::now() + chrono::Duration::hours(start_hours)).to_rfc3339());
    payload["end_time"] =
        serde_json::json!((chrono::Utc::now() + chrono::Duration::hours(end_hours)).to_rfc3339());
    if let Some(pw) = password {
        payload["access_password"] = serde_json::json!(pw);
    }
    let (status, json) = send_json(app, "POST", "/api/v1/contests", token, Some(payload)).await;
    assert_eq!(status, StatusCode::CREATED, "{json}");
    json["contestId"].as_i64().unwrap()
}

fn contest_submission_record(
    id: i64,
    user_id: i64,
    username: &str,
    contest_id: i64,
) -> sqljudge_server::models::SubmissionRecord {
    sqljudge_server::models::SubmissionRecord {
        id,
        user_id,
        username: username.to_string(),
        problem_id: 1,
        problem_code: "P1".to_string(),
        problem_title: "Problem 1".to_string(),
        contest_id: Some(contest_id),
        dialect: Dialect::Sqlite,
        source_code: "SELECT 1".to_string(),
        ast_fingerprint: None,
        verdict: fulgor_core::Verdict::Accepted,
        score: 100,
        passed_test_count: 1,
        total_test_count: 1,
        execution_time_ms: Some(1),
        error_message: None,
        diff_payload: None,
        submitter_ip: None,
        created_at: chrono::Utc::now(),
    }
}

/// #79: results of a contest that has not ended are visible only to the author, the contest's
/// teacher and admins; once it ends they become public again.
#[tokio::test]
async fn contest_submissions_are_hidden_until_the_contest_ends() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let other_teacher = create_jwt(5, "other_teacher", UserRole::Subadmin).unwrap();
    let admin = create_jwt(1, "admin", UserRole::Admin).unwrap();
    let author = create_jwt(790, "hide_author", UserRole::Member).unwrap();
    let rival = create_jwt(791, "hide_rival", UserRole::Member).unwrap();

    let running_id = create_contest_at(&app, &teacher, "hide-running", -1, 2, None).await;
    let ended_id = create_ended_contest(&state, &app, &teacher, "hide-ended", -5, -1).await;
    {
        let mut subs = state.submissions.write().unwrap();
        subs.push(contest_submission_record(
            9001,
            790,
            "hide_author",
            running_id,
        ));
        subs.push(contest_submission_record(
            9002,
            790,
            "hide_author",
            ended_id,
        ));
    }

    let ids_in_list = |json: &serde_json::Value| -> Vec<i64> {
        json.as_array()
            .unwrap()
            .iter()
            .map(|s| s["id"].as_i64().unwrap())
            .collect()
    };

    // Anonymous visitors and other students: running-contest submission is hidden everywhere.
    let (status, list) = get_anonymous(&app, "/api/v1/submissions?limit=200").await;
    assert_eq!(status, StatusCode::OK);
    assert!(!ids_in_list(&list).contains(&9001));
    let (status, json) = get_anonymous(&app, "/api/v1/submissions/9001").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(json["error_code"], "SUBMISSION_NOT_FOUND");

    for token in [&rival, &other_teacher] {
        let (_, list) = send_json(&app, "GET", "/api/v1/submissions?limit=200", token, None).await;
        assert!(!ids_in_list(&list).contains(&9001));
        let (status, _) = send_json(&app, "GET", "/api/v1/submissions/9001", token, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    // The author, the contest's teacher and admins can see it.
    for token in [&author, &teacher, &admin] {
        let (_, list) = send_json(&app, "GET", "/api/v1/submissions?limit=200", token, None).await;
        assert!(ids_in_list(&list).contains(&9001));
        let (status, _) = send_json(&app, "GET", "/api/v1/submissions/9001", token, None).await;
        assert_eq!(status, StatusCode::OK);
    }

    // A contest that has ended no longer hides anything.
    let (_, list) = get_anonymous(&app, "/api/v1/submissions?limit=200").await;
    assert!(ids_in_list(&list).contains(&9002));
    let (status, _) = get_anonymous(&app, "/api/v1/submissions/9002").await;
    assert_eq!(status, StatusCode::OK);
}

/// #84: the contest APIs must not hand out the problem list before the contest starts, and during
/// the contest only to registered participants.
#[tokio::test]
async fn contest_api_hides_problem_list_from_people_who_may_not_see_it() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let other_teacher = create_jwt(5, "other_teacher", UserRole::Subadmin).unwrap();
    let admin = create_jwt(1, "admin", UserRole::Admin).unwrap();
    let student = create_jwt(795, "list_student", UserRole::Member).unwrap();

    let problem_count = |json: &serde_json::Value| json["problems"].as_array().unwrap().len();
    let listed_problem_count = |list: &serde_json::Value, slug: &str| -> usize {
        let entry = list
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["slug"] == slug)
            .unwrap();
        problem_count(entry)
    };

    // Upcoming contest with a password.
    create_contest_at(
        &app,
        &teacher,
        "list-upcoming",
        1,
        3,
        Some("Room-Password-2026"),
    )
    .await;
    let (_, json) = get_anonymous(&app, "/api/v1/contests/list-upcoming").await;
    assert_eq!(json["status"], "UPCOMING");
    assert_eq!(problem_count(&json), 0);
    let (_, list) = get_anonymous(&app, "/api/v1/contests").await;
    assert_eq!(listed_problem_count(&list, "list-upcoming"), 0);

    let (_, json) = send_json(
        &app,
        "GET",
        "/api/v1/contests/list-upcoming",
        &student,
        None,
    )
    .await;
    assert_eq!(problem_count(&json), 0);
    let (_, json) = send_json(
        &app,
        "GET",
        "/api/v1/contests/list-upcoming",
        &other_teacher,
        None,
    )
    .await;
    assert_eq!(problem_count(&json), 0);

    // Registered, but the contest has not started: still hidden.
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/contests/list-upcoming/join",
        &student,
        Some(serde_json::json!({ "access_password": "Room-Password-2026" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, json) = send_json(
        &app,
        "GET",
        "/api/v1/contests/list-upcoming",
        &student,
        None,
    )
    .await;
    assert_eq!(problem_count(&json), 0);

    // The creator and admins always see the problems.
    for token in [&teacher, &admin] {
        let (_, json) = send_json(&app, "GET", "/api/v1/contests/list-upcoming", token, None).await;
        assert_eq!(problem_count(&json), 1);
        let (_, list) = send_json(&app, "GET", "/api/v1/contests", token, None).await;
        assert_eq!(listed_problem_count(&list, "list-upcoming"), 1);
    }

    // Running contest: only registered participants see the problems.
    create_contest_at(&app, &teacher, "list-running", -1, 2, None).await;
    let (_, json) = get_anonymous(&app, "/api/v1/contests/list-running").await;
    assert_eq!(problem_count(&json), 0);
    let (_, json) = send_json(&app, "GET", "/api/v1/contests/list-running", &student, None).await;
    assert_eq!(problem_count(&json), 0);
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/contests/list-running/join",
        &student,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, json) = send_json(&app, "GET", "/api/v1/contests/list-running", &student, None).await;
    assert_eq!(problem_count(&json), 1);
    let (_, list) = send_json(&app, "GET", "/api/v1/contests", &student, None).await;
    assert_eq!(listed_problem_count(&list, "list-running"), 1);

    // Ended contest: the problems are open to everyone.
    create_ended_contest(&state, &app, &teacher, "list-ended", -5, -1).await;
    let (_, json) = get_anonymous(&app, "/api/v1/contests/list-ended").await;
    assert_eq!(problem_count(&json), 1);
}

#[tokio::test]
async fn organizers_are_not_listed_as_contestants_on_the_scoreboard() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let contest_id = create_contest_at(&app, &teacher, "no-organizer-rows", -1, 2, None).await;

    use sqljudge_server::routes::contests::is_excluded_from_standings as excluded;
    assert!(excluded(&state, contest_id, 2).await, "creator is excluded");
    assert!(excluded(&state, contest_id, 1).await, "admin is excluded");
    assert!(!excluded(&state, contest_id, 795).await, "students count");

    // A row saved before the fix for the creator is not shown either.
    {
        let mut map = state.contest_standings.write().unwrap();
        let row = |user_id: i64, name: &str| sqljudge_server::models::ContestStandingRecord {
            rank: 0,
            user_id,
            username: name.to_string(),
            student_code: None,
            full_name: name.to_string(),
            total_score: 100,
            total_penalty_sec: 0,
            problem_breakdown: Default::default(),
        };
        map.insert(
            "no-organizer-rows".to_string(),
            vec![row(2, "instructor_khanhvi"), row(795, "student")],
        );
    }
    let admin = create_jwt(1, "admin", UserRole::Admin).unwrap();
    let (status, json) = send_json(
        &app,
        "GET",
        "/api/v1/contests/no-organizer-rows/standings",
        &admin,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let names: Vec<&str> = json["standings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["username"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["student"]);
}

#[tokio::test]
async fn plagiarism_report_can_be_switched_off_per_contest() {
    let app = setup_test_app();
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();

    // On by default.
    create_contest_at(&app, &teacher, "plag-default", -1, 2, None).await;
    let (status, json) = send_json(
        &app,
        "GET",
        "/api/v1/subadmin/contests/plag-default/plagiarism",
        &teacher,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let (_, detail) = get_anonymous(&app, "/api/v1/contests/plag-default").await;
    assert_eq!(detail["enable_plagiarism_detection"], true);

    // Switched off at creation.
    let mut payload = running_contest_payload("plag-off");
    payload["enable_plagiarism_detection"] = serde_json::json!(false);
    let (status, json) = send_json(&app, "POST", "/api/v1/contests", &teacher, Some(payload)).await;
    assert_eq!(status, StatusCode::CREATED, "{json}");

    let (status, json) = send_json(
        &app,
        "GET",
        "/api/v1/subadmin/contests/plag-off/plagiarism",
        &teacher,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(json["error_code"], "PLAGIARISM_DISABLED");
    let (_, detail) = get_anonymous(&app, "/api/v1/contests/plag-off").await;
    assert_eq!(detail["enable_plagiarism_detection"], false);
}

/// Moves an existing contest's window, so tests can have an ended contest
/// (the API refuses to create one that is already over).
fn set_contest_window(state: &AppState, slug: &str, start_hours: i64, end_hours: i64) {
    let mut contests = state.contests.write().unwrap();
    let rec = contests.get_mut(slug).unwrap();
    rec.start_time = chrono::Utc::now() + chrono::Duration::hours(start_hours);
    rec.end_time = chrono::Utc::now() + chrono::Duration::hours(end_hours);
}

/// Creates a contest as `token` and then moves it into the past.
async fn create_ended_contest(
    state: &AppState,
    app: &axum::Router,
    token: &str,
    slug: &str,
    start_hours: i64,
    end_hours: i64,
) -> i64 {
    let id = create_contest_at(app, token, slug, 1, 2, None).await;
    set_contest_window(state, slug, start_hours, end_hours);
    id
}

#[tokio::test]
async fn create_contest_rejects_past_end_and_long_text() {
    let app = setup_test_app();
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();

    // An end time in the past.
    let mut past = running_contest_payload("already-over");
    past["start_time"] =
        serde_json::json!((chrono::Utc::now() - chrono::Duration::hours(5)).to_rfc3339());
    past["end_time"] =
        serde_json::json!((chrono::Utc::now() - chrono::Duration::hours(1)).to_rfc3339());
    let (status, json) = send_json(&app, "POST", "/api/v1/contests", &teacher, Some(past)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error_code"], "CONTEST_ALREADY_ENDED");

    // A title longer than the column (255) is a 400, not a 500.
    let mut long_title = running_contest_payload("long-title");
    long_title["title"] = serde_json::json!("x".repeat(256));
    let (status, json) =
        send_json(&app, "POST", "/api/v1/contests", &teacher, Some(long_title)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error_code"], "INVALID_TITLE");

    // A problem label longer than 10 characters.
    let mut long_label = running_contest_payload("long-label");
    long_label["problem_customizations"] =
        serde_json::json!({ "1": { "label": "ABCDEFGHIJK", "points": 100 } });
    let (status, json) =
        send_json(&app, "POST", "/api/v1/contests", &teacher, Some(long_label)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error_code"], "INVALID_LABEL");
}

#[tokio::test]
async fn contest_password_with_spaces_is_trimmed_when_joining() {
    let app = setup_test_app();
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let student = create_jwt(796, "pw_student", UserRole::Member).unwrap();

    let mut payload = running_contest_payload("spaced-password");
    payload["access_password"] = serde_json::json!("  Room-Pass  ");
    let (status, json) = send_json(&app, "POST", "/api/v1/contests", &teacher, Some(payload)).await;
    assert_eq!(status, StatusCode::CREATED, "{json}");

    // Typing it with the same spaces, or without them, both work.
    let (status, json) = send_json(
        &app,
        "POST",
        "/api/v1/contests/spaced-password/join",
        &student,
        Some(serde_json::json!({ "access_password": "  Room-Pass  " })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
}

#[tokio::test]
async fn contest_class_code_is_matched_ignoring_case() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    state
        .classes
        .write()
        .unwrap()
        .push(sqljudge_server::models::ClassroomDto {
            id: 4242,
            code: "ZZ-LOP-1".to_string(),
            name: "Case test".to_string(),
            semester: "HK1".to_string(),
            instructor_name: "Teacher".to_string(),
            student_count: 0,
            problem_count: 0,
            assignments: Vec::new(),
            invite_code: None,
            is_instructor: true,
        });
    state.class_instructors.write().unwrap().insert(4242, 2);

    let mut payload = running_contest_payload("class-lowercase");
    payload["class_code"] = serde_json::json!("zz-lop-1");
    let (status, json) = send_json(&app, "POST", "/api/v1/contests", &teacher, Some(payload)).await;
    assert_eq!(status, StatusCode::CREATED, "{json}");
}

#[tokio::test]
async fn contest_can_be_edited_before_it_starts_and_partly_after() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let other_teacher = create_jwt(5, "other_teacher", UserRole::Subadmin).unwrap();
    let admin = create_jwt(1, "admin", UserRole::Admin).unwrap();
    let student = create_jwt(797, "edit_student", UserRole::Member).unwrap();

    // Upcoming contest (starts in 2 hours): everything can change.
    create_contest_at(&app, &teacher, "edit-me", 2, 4, None).await;
    let uri = "/api/v1/contests/edit-me";
    let new_end = (chrono::Utc::now() + chrono::Duration::hours(6)).to_rfc3339();
    let change = serde_json::json!({
        "title": "Renamed",
        "end_time": new_end,
        "rule_type": "ioi",
        "privacy_mode": "password",
        "access_password": "  New-Pass  ",
        "enable_plagiarism_detection": false,
    });

    // Not the creator: refused. A student: refused.
    let (status, json) = send_json(&app, "PUT", uri, &other_teacher, Some(change.clone())).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{json}");
    assert_eq!(json["error_code"], "NOT_CONTEST_OWNER");
    let (status, _) = send_json(&app, "PUT", uri, &student, Some(change.clone())).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The creator and an admin can.
    let (status, json) = send_json(&app, "PUT", uri, &teacher, Some(change)).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let (_, detail) = send_json(&app, "GET", uri, &teacher, None).await;
    assert_eq!(detail["title"], "Renamed");
    assert_eq!(detail["rule_type"], "ioi");
    assert_eq!(detail["requires_password"], true);
    assert_eq!(detail["enable_plagiarism_detection"], false);
    assert_eq!(detail["can_manage"], true);
    let (_, as_student) = send_json(&app, "GET", uri, &student, None).await;
    assert_eq!(as_student["can_manage"], false);

    // The new password (spaces trimmed) lets a student in.
    let (status, json) = send_json(
        &app,
        "POST",
        "/api/v1/contests/edit-me/join",
        &student,
        Some(serde_json::json!({ "access_password": "New-Pass" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");

    let (status, _) = send_json(
        &app,
        "PUT",
        uri,
        &admin,
        Some(serde_json::json!({ "description_md": "Rules" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // A window that ends before it starts, or an empty title, is a 400.
    let (status, _) = send_json(
        &app,
        "PUT",
        uri,
        &teacher,
        Some(serde_json::json!({ "end_time": (chrono::Utc::now() + chrono::Duration::hours(1)).to_rfc3339() })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = send_json(
        &app,
        "PUT",
        uri,
        &teacher,
        Some(serde_json::json!({ "title": "  " })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Once it has started: only the safe parts.
    set_contest_window(&state, "edit-me", -1, 3);
    let (status, json) = send_json(
        &app,
        "PUT",
        uri,
        &teacher,
        Some(serde_json::json!({ "rule_type": "icpc" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(json["error_code"], "CONTEST_STARTED_LOCKED");
    let (status, _) = send_json(
        &app,
        "PUT",
        uri,
        &teacher,
        Some(serde_json::json!({ "problem_ids": [1] })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let extended = (chrono::Utc::now() + chrono::Duration::hours(5)).to_rfc3339();
    let (status, json) = send_json(
        &app,
        "PUT",
        uri,
        &teacher,
        Some(serde_json::json!({ "end_time": extended, "title": "Extended" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");

    // An ended contest is read-only.
    set_contest_window(&state, "edit-me", -5, -1);
    let (status, json) = send_json(
        &app,
        "PUT",
        uri,
        &teacher,
        Some(serde_json::json!({ "title": "Too late" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(json["error_code"], "CONTEST_ENDED_LOCKED");
}

#[tokio::test]
async fn contest_without_submissions_is_deleted_and_one_with_submissions_is_hidden() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let other_teacher = create_jwt(5, "other_teacher", UserRole::Subadmin).unwrap();
    let student = create_jwt(798, "del_student", UserRole::Member).unwrap();

    // No submissions: removed for good, and a rival cannot do it.
    create_contest_at(&app, &teacher, "delete-me", 1, 3, None).await;
    let (status, _) = send_json(
        &app,
        "DELETE",
        "/api/v1/contests/delete-me",
        &other_teacher,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, json) =
        send_json(&app, "DELETE", "/api/v1/contests/delete-me", &teacher, None).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["action"], "deleted");
    let (status, _) = get_anonymous(&app, "/api/v1/contests/delete-me").await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // With a submission: hidden from everybody except its organizer.
    let id = create_contest_at(&app, &teacher, "hide-me", -1, 2, None).await;
    state
        .submissions
        .write()
        .unwrap()
        .push(contest_submission_record(9101, 798, "del_student", id));
    let (status, json) =
        send_json(&app, "DELETE", "/api/v1/contests/hide-me", &teacher, None).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["action"], "hidden");

    let (status, _) = send_json(&app, "GET", "/api/v1/contests/hide-me", &student, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/contests/hide-me/join",
        &student,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, list) = send_json(&app, "GET", "/api/v1/contests", &student, None).await;
    assert!(list
        .as_array()
        .unwrap()
        .iter()
        .all(|c| c["slug"] != "hide-me"));

    let (status, _) = send_json(&app, "GET", "/api/v1/contests/hide-me", &teacher, None).await;
    assert_eq!(status, StatusCode::OK);
    let (_, list) = send_json(&app, "GET", "/api/v1/contests", &teacher, None).await;
    assert!(list
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["slug"] == "hide-me"));
}

#[tokio::test]
async fn only_the_author_sees_the_result_diff_of_a_submission() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let author = create_jwt(799, "diff_author", UserRole::Member).unwrap();
    let rival = create_jwt(800, "diff_rival", UserRole::Member).unwrap();
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();

    let mut rec = contest_submission_record(9201, 799, "diff_author", 0);
    rec.contest_id = None; // a practice submission, visible to everybody
    rec.diff_payload = Some(
        serde_json::from_value(serde_json::json!({
            "dataset_name": "d1",
            "is_public": true,
            "strict_order": false,
            "actual": { "columns": ["a"], "rows": [["1"]], "total_rows": 1 },
            "expected": { "columns": ["a"], "rows": [["2"]], "total_rows": 1 },
            "diff_summary": {
                "status": "WA_VALUE_MISMATCH",
                "mismatched_row_indices": [0],
                "mismatched_cells": [],
                "missing_row_count": 0,
                "extra_row_count": 0,
                "hint_message": null
            }
        }))
        .unwrap(),
    );
    state.submissions.write().unwrap().push(rec);

    let uri = "/api/v1/submissions/9201";
    let (status, json) = send_json(&app, "GET", uri, &author, None).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert!(!json["diff_payload"].is_null(), "the author sees the diff");

    for token in [&rival, &teacher] {
        let (status, json) = send_json(&app, "GET", uri, token, None).await;
        assert_eq!(status, StatusCode::OK, "{json}");
        assert!(json["diff_payload"].is_null(), "others do not");
    }
    let (_, json) = get_anonymous(&app, uri).await;
    assert!(json["diff_payload"].is_null());
    let (_, list) = send_json(&app, "GET", "/api/v1/submissions", &rival, None).await;
    let entry = list
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == 9201)
        .unwrap();
    assert!(entry["diff_payload"].is_null());
}

#[tokio::test]
async fn only_the_contest_creator_or_an_admin_reads_the_plagiarism_report() {
    let app = setup_test_app();
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let other_teacher = create_jwt(5, "other_teacher", UserRole::Subadmin).unwrap();
    let admin = create_jwt(1, "admin", UserRole::Admin).unwrap();
    create_contest_at(&app, &teacher, "plag-owner", -1, 2, None).await;
    let uri = "/api/v1/subadmin/contests/plag-owner/plagiarism";

    let (status, _) = send_json(&app, "GET", uri, &teacher, None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send_json(&app, "GET", uri, &admin, None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, json) = send_json(&app, "GET", uri, &other_teacher, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{json}");
    assert_eq!(json["error_code"], "NOT_CONTEST_OWNER");
}

fn standing_row(
    user_id: i64,
    name: &str,
    solved_sec: Option<i64>,
) -> sqljudge_server::models::ContestStandingRecord {
    let mut breakdown = std::collections::HashMap::new();
    if let Some(sec) = solved_sec {
        breakdown.insert(
            "A".to_string(),
            sqljudge_server::models::ProblemScoreboardCell {
                status: "accepted".to_string(),
                attempts: 1,
                penalty_minutes: i32::try_from(sec / 60).unwrap(),
                score: 100,
                solved_time_sec: Some(sec),
                is_first_to_solve: None,
                frozen_attempts: None,
                submitted_after_freeze: None,
                pre_freeze_score: None,
                deducted_percent: None,
            },
        );
    }
    sqljudge_server::models::ContestStandingRecord {
        rank: 0,
        user_id,
        username: name.to_string(),
        student_code: None,
        full_name: name.to_string(),
        total_score: i32::from(solved_sec.is_some()),
        total_penalty_sec: solved_sec.unwrap_or(0),
        problem_breakdown: breakdown,
    }
}

#[tokio::test]
async fn scoreboard_marks_fastest_solve_and_students_keep_seeing_their_own_row() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let fast = create_jwt(810, "sb_fast", UserRole::Member).unwrap();
    let slow = create_jwt(811, "sb_slow", UserRole::Member).unwrap();
    let id = create_contest_at(&app, &teacher, "sb-fastest", -1, 3, None).await;
    let _ = id;
    for (token, name) in [(&fast, "sb_fast"), (&slow, "sb_slow")] {
        let _ = name;
        let (status, _) = send_json(
            &app,
            "POST",
            "/api/v1/contests/sb-fastest/join",
            token,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }
    state.contest_standings.write().unwrap().insert(
        "sb-fastest".to_string(),
        vec![
            standing_row(810, "sb_fast", Some(600)),
            standing_row(811, "sb_slow", Some(1800)),
        ],
    );

    let cell = |json: &serde_json::Value, who: &str| -> serde_json::Value {
        json["standings"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["username"] == who)
            .unwrap()["problem_breakdown"]["A"]
            .clone()
    };
    let (status, json) = send_json(
        &app,
        "GET",
        "/api/v1/contests/sb-fastest/standings",
        &slow,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(cell(&json, "sb_fast")["is_first_to_solve"], true);
    assert!(cell(&json, "sb_slow")["is_first_to_solve"].is_null());

    // Freeze started 30 minutes ago and a result was submitted after it.
    {
        let mut contests = state.contests.write().unwrap();
        contests.get_mut("sb-fastest").unwrap().freeze_time =
            Some(chrono::Utc::now() - chrono::Duration::minutes(30));
        let mut map = state.contest_standings.write().unwrap();
        let rows = map.get_mut("sb-fastest").unwrap();
        for row in rows.iter_mut() {
            for cell in row.problem_breakdown.values_mut() {
                cell.submitted_after_freeze = Some(true);
                cell.pre_freeze_score = Some(0);
            }
        }
    }
    let (_, json) = send_json(
        &app,
        "GET",
        "/api/v1/contests/sb-fastest/standings",
        &slow,
        None,
    )
    .await;
    assert_eq!(
        cell(&json, "sb_slow")["status"],
        "accepted",
        "own row stays visible"
    );
    assert_eq!(
        cell(&json, "sb_fast")["status"],
        "frozen",
        "others are hidden"
    );
}

#[tokio::test]
async fn ended_contest_scoreboard_is_open_to_signed_in_users_not_to_outsiders_of_a_class() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let outsider = create_jwt(812, "sb_outsider", UserRole::Member).unwrap();

    create_ended_contest(&state, &app, &teacher, "sb-ended", -5, -1).await;
    let uri = "/api/v1/contests/sb-ended/standings";
    let (status, json) = send_json(&app, "GET", uri, &outsider, None).await;
    assert_eq!(status, StatusCode::OK, "{json}");

    // While it runs, an unregistered student is still turned away.
    create_contest_at(&app, &teacher, "sb-running", -1, 2, None).await;
    let (status, json) = send_json(
        &app,
        "GET",
        "/api/v1/contests/sb-running/standings",
        &outsider,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(json["error_code"], "CONTEST_NOT_JOINED");
}
#[tokio::test]
async fn submissions_filter_by_problem_and_contest_keeps_privacy() {
    let state = setup_test_state();
    let app = create_app(state.clone());

    let (status, list) = send_json(&app, "GET", "/api/v1/problems", "", None).await;
    assert_eq!(status, StatusCode::OK);
    let probs = list.as_array().unwrap();
    let p1_id = probs[0]["id"].as_i64().unwrap();
    let p1_slug = probs[0]["slug"].as_str().unwrap().to_string();
    let p2_id = probs[1]["id"].as_i64().unwrap();

    // Look up a seeded contest so we can verify contest vs practice isolation (#58)
    let (contest_id, contest_slug) = {
        let contests = sqljudge_server::state::read_lock(&state.contests);
        let c = contests.values().next().unwrap();
        (c.id, c.slug.clone())
    };

    let make_sub = |id: i64,
                    user_id: i64,
                    username: &str,
                    problem_id: i64,
                    contest: Option<i64>,
                    verdict: fulgor_core::Verdict,
                    sql: &str,
                    offset_secs: i64| {
        sqljudge_server::models::SubmissionRecord {
            id,
            user_id,
            username: username.to_string(),
            problem_id,
            problem_code: format!("P{problem_id}"),
            problem_title: format!("Problem {problem_id}"),
            contest_id: contest,
            dialect: Dialect::Sqlite,
            source_code: sql.to_string(),
            ast_fingerprint: None,
            verdict,
            score: if verdict == fulgor_core::Verdict::Accepted {
                100
            } else {
                0
            },
            passed_test_count: usize::from(verdict == fulgor_core::Verdict::Accepted),
            total_test_count: 1,
            execution_time_ms: Some(5),
            error_message: None,
            diff_payload: None,
            submitter_ip: None,
            created_at: chrono::Utc::now() + chrono::Duration::seconds(offset_secs),
        }
    };

    {
        let mut subs = sqljudge_server::state::write_lock(&state.submissions);
        // Student 3: two practice submissions on p1 (older AC, newer WA), one contest submission on p1, one practice on p2
        subs.push(make_sub(
            980_001,
            3,
            "student_baryuh",
            p1_id,
            None,
            fulgor_core::Verdict::Accepted,
            "SELECT 'ac_practice'",
            10,
        ));
        subs.push(make_sub(
            980_002,
            3,
            "student_baryuh",
            p1_id,
            None,
            fulgor_core::Verdict::WrongAnswer,
            "SELECT 'wa_practice'",
            20,
        ));
        subs.push(make_sub(
            980_003,
            3,
            "student_baryuh",
            p1_id,
            Some(contest_id),
            fulgor_core::Verdict::Accepted,
            "SELECT 'ac_contest'",
            30,
        ));
        subs.push(make_sub(
            980_004,
            3,
            "student_baryuh",
            p2_id,
            None,
            fulgor_core::Verdict::Accepted,
            "SELECT 'other_problem'",
            40,
        ));
        // Student 4: practice submission on p1 (source code must remain hidden from student 3)
        subs.push(make_sub(
            980_005,
            4,
            "student_mai",
            p1_id,
            None,
            fulgor_core::Verdict::Accepted,
            "SELECT 'secret_mai'",
            50,
        ));
    }

    let student3 = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();

    // 1. Practice workspace query: ?mine=true&problem=<p1_slug> -> only 2 practice submissions of student 3, newest first, with source_code
    let (status, practice) = send_json(
        &app,
        "GET",
        &format!("/api/v1/submissions?mine=true&problem={p1_slug}"),
        &student3,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let arr = practice.as_array().unwrap();
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0]["id"], 980_002);
    assert_eq!(arr[0]["source_code"], "SELECT 'wa_practice'");
    assert_eq!(arr[1]["id"], 980_001);
    assert_eq!(arr[1]["source_code"], "SELECT 'ac_practice'");

    // 2. Contest workspace query: ?mine=true&problem=<p1_slug>&contest=<contest_slug> -> only contest submission
    let (status, in_contest) = send_json(
        &app,
        "GET",
        &format!("/api/v1/submissions?mine=true&problem={p1_slug}&contest={contest_slug}"),
        &student3,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let arr = in_contest.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["id"], 980_003);
    assert_eq!(arr[0]["source_code"], "SELECT 'ac_contest'");

    // 3. Viewing another user's submissions via problem filter redacts their source_code
    let (status, other) = send_json(
        &app,
        "GET",
        &format!("/api/v1/submissions?user=student_mai&problem={p1_slug}"),
        &student3,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let arr = other.as_array().unwrap();
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["id"], 980_005);
    assert_eq!(arr[0]["source_code"], "");

    // 4. Unknown problem slug returns empty list
    let (status, missing) = send_json(
        &app,
        "GET",
        "/api/v1/submissions?mine=true&problem=does-not-exist",
        &student3,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(missing, serde_json::json!([]));
}

/// Next chunk of a live stream (5 seconds at most).
async fn next_event(body: &mut Body) -> String {
    let frame = tokio::time::timeout(std::time::Duration::from_secs(5), body.frame())
        .await
        .expect("an event arrives")
        .unwrap()
        .unwrap();
    String::from_utf8(frame.into_data().unwrap().to_vec()).unwrap()
}

fn register_class(state: &AppState, id: i64, code: &str, instructor_id: i64) {
    state
        .classes
        .write()
        .unwrap()
        .push(sqljudge_server::models::ClassroomDto {
            id,
            code: code.to_string(),
            name: code.to_string(),
            semester: "HK1".to_string(),
            instructor_name: "Teacher".to_string(),
            student_count: 0,
            problem_count: 0,
            assignments: Vec::new(),
            invite_code: None,
            is_instructor: false,
        });
    state
        .class_instructors
        .write()
        .unwrap()
        .insert(id, instructor_id);
}

#[tokio::test]
async fn editing_a_contest_cannot_attach_it_to_a_class_of_another_teacher() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let admin = create_jwt(1, "admin", UserRole::Admin).unwrap();
    register_class(&state, 5101, "OWN-CLASS", 2);
    register_class(&state, 5102, "OTHER-CLASS", 5);
    create_contest_at(&app, &teacher, "edit-class", 1, 3, None).await;
    let uri = "/api/v1/contests/edit-class";

    let attach =
        |code: &str| serde_json::json!({ "privacy_mode": "classroom", "class_code": code });
    let (status, json) = send_json(&app, "PUT", uri, &teacher, Some(attach("OTHER-CLASS"))).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{json}");
    assert_eq!(json["error_code"], "FORBIDDEN");

    let (status, json) = send_json(&app, "PUT", uri, &teacher, Some(attach("own-class"))).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    let (status, json) = send_json(&app, "PUT", uri, &admin, Some(attach("OTHER-CLASS"))).await;
    assert_eq!(status, StatusCode::OK, "{json}");
}

#[tokio::test]
async fn live_scoreboard_stays_frozen_when_the_contest_is_extended() {
    std::env::set_var("SQLJUDGE_STANDINGS_POLL_MS", "300");
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let student = create_jwt(820, "sse_student", UserRole::Member).unwrap();
    let contest_id = create_contest_at(&app, &teacher, "sse-extend", -1, 2, None).await;
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/contests/sse-extend/join",
        &student,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Frozen for half an hour, and the contest is about to end.
    let set_end = |hours_from_now_ms: i64| {
        let mut contests = state.contests.write().unwrap();
        let c = contests.get_mut("sse-extend").unwrap();
        c.freeze_time = Some(chrono::Utc::now() - chrono::Duration::minutes(30));
        c.end_time = chrono::Utc::now() + chrono::Duration::milliseconds(hours_from_now_ms);
    };
    set_end(1500);
    let mut other = standing_row(821, "sse_other", Some(600));
    for cell in other.problem_breakdown.values_mut() {
        cell.submitted_after_freeze = Some(true);
        cell.pre_freeze_score = Some(0);
    }
    state
        .contest_standings
        .write()
        .unwrap()
        .insert("sse-extend".to_string(), vec![other]);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/contests/sse-extend/stream")
                .header(header::AUTHORIZATION, format!("Bearer {student}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let mut body = res.into_body();
    let first = next_event(&mut body).await;
    assert!(first.contains("\"frozen\""), "frozen at first: {first}");

    // The teacher extends the contest while the board is frozen; the old end time then passes.
    set_end(3_600_000);
    tokio::time::sleep(std::time::Duration::from_millis(1700)).await;
    let _ = state.event_broadcaster.send(SubmissionEvent {
        submission_id: 1,
        result_hidden: false,
        contest_id: Some(contest_id),
        verdict: fulgor_core::Verdict::Accepted,
        current_dataset: 1,
        total_datasets: 1,
        score: Some(100),
        output: None,
        diff: None,
        message: None,
    });
    // Nothing new is sent: the board is still frozen. (The old code sent the unfrozen board.)
    let nothing = tokio::time::timeout(std::time::Duration::from_millis(1200), body.frame()).await;
    assert!(
        nothing.is_err(),
        "no update expected after the extension: {nothing:?}"
    );
}

#[tokio::test]
async fn live_scoreboard_unfreezes_by_itself_when_the_contest_ends() {
    std::env::set_var("SQLJUDGE_STANDINGS_POLL_MS", "300");
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let student = create_jwt(830, "end_student", UserRole::Member).unwrap();
    create_contest_at(&app, &teacher, "sse-end", -1, 2, None).await;
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/contests/sse-end/join",
        &student,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    {
        let mut contests = state.contests.write().unwrap();
        let c = contests.get_mut("sse-end").unwrap();
        c.freeze_time = Some(chrono::Utc::now() - chrono::Duration::minutes(30));
        c.end_time = chrono::Utc::now() + chrono::Duration::milliseconds(1200);
    }
    let mut other = standing_row(831, "end_other", Some(600));
    for cell in other.problem_breakdown.values_mut() {
        cell.submitted_after_freeze = Some(true);
        cell.pre_freeze_score = Some(0);
    }
    state
        .contest_standings
        .write()
        .unwrap()
        .insert("sse-end".to_string(), vec![other]);

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/contests/sse-end/stream")
                .header(header::AUTHORIZATION, format!("Bearer {student}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let mut body = res.into_body();
    let first = next_event(&mut body).await;
    assert!(first.contains("\"frozen\""), "frozen at first: {first}");

    // No submission and no edit: once the contest is over the board opens by itself.
    let second = next_event(&mut body).await;
    assert!(second.contains("\"accepted\""), "board is open: {second}");
}

#[tokio::test]
async fn scoreboard_stream_does_not_accept_a_token_in_the_url() {
    let app = setup_test_app();
    let admin = create_jwt(1, "admin", UserRole::Admin).unwrap();
    let slug = "fulgor-national-sql-cup-2026";

    let with_header = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/contests/{slug}/stream"))
                .header(header::AUTHORIZATION, format!("Bearer {admin}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(with_header.status(), StatusCode::OK);

    let in_url = app
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/contests/{slug}/stream?token={admin}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(in_url.status(), StatusCode::UNAUTHORIZED);
}

/// #105: a contest that hides verdicts shows its students only "submitted" and no scoreboard
/// until it ends; the teacher and admins still see everything.
#[tokio::test]
async fn contest_that_hides_verdicts_shows_students_only_submitted_until_it_ends() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let admin = create_jwt(1, "admin", UserRole::Admin).unwrap();
    let student = create_jwt(880, "blind_student", UserRole::Member).unwrap();

    let mut payload = running_contest_payload("blind-contest");
    payload["hide_verdict"] = serde_json::json!(true);
    let (status, json) = send_json(&app, "POST", "/api/v1/contests", &teacher, Some(payload)).await;
    assert_eq!(status, StatusCode::CREATED, "{json}");
    let contest_id = json["contestId"].as_i64().unwrap();
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/contests/blind-contest/join",
        &student,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    state
        .submissions
        .write()
        .unwrap()
        .push(contest_submission_record(
            8801,
            880,
            "blind_student",
            contest_id,
        ));

    let (_, json) = send_json(
        &app,
        "GET",
        "/api/v1/contests/blind-contest",
        &student,
        None,
    )
    .await;
    assert_eq!(json["hide_verdict"], true);
    let pending = serde_json::to_value(fulgor_core::Verdict::Pending).unwrap();
    let accepted = serde_json::to_value(fulgor_core::Verdict::Accepted).unwrap();

    // The author sees that it was submitted, but not whether it was right.
    let (status, json) = send_json(&app, "GET", "/api/v1/submissions/8801", &student, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["result_hidden"], true);
    assert_eq!(json["verdict"], pending);
    assert_eq!(json["score"], 0);
    assert_eq!(json["passed_test_count"], 0);
    let (_, list) = send_json(
        &app,
        "GET",
        "/api/v1/submissions?mine=true&limit=50",
        &student,
        None,
    )
    .await;
    let mine = list
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == 8801)
        .unwrap();
    assert_eq!(mine["result_hidden"], true);
    assert_eq!(mine["verdict"], pending);

    // The grading stream says only "submitted", never the verdict.
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/submissions/8801/stream")
                .header(header::AUTHORIZATION, format!("Bearer {student}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let mut body = res.into_body();
    let event = next_event(&mut body).await;
    assert!(event.contains("\"result_hidden\":true"), "{event}");
    assert!(!event.contains(&accepted.to_string()), "{event}");

    // The teacher and admins see the real result.
    for token in [&teacher, &admin] {
        let (_, json) = send_json(&app, "GET", "/api/v1/submissions/8801", token, None).await;
        assert_eq!(json["result_hidden"], false);
        assert_eq!(json["verdict"], accepted);
        assert_eq!(json["score"], 100);
    }

    // The scoreboard is hidden from the student, not from the teacher.
    let (status, json) = send_json(
        &app,
        "GET",
        "/api/v1/contests/blind-contest/standings",
        &student,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["is_hidden"], true);
    assert!(json["standings"].as_array().unwrap().is_empty());
    let (_, json) = send_json(
        &app,
        "GET",
        "/api/v1/contests/blind-contest/standings",
        &teacher,
        None,
    )
    .await;
    assert_eq!(json["is_hidden"], false);

    // The setting cannot be switched once the contest has started.
    let (status, json) = send_json(
        &app,
        "PUT",
        "/api/v1/contests/blind-contest",
        &teacher,
        Some(serde_json::json!({ "hide_verdict": false })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{json}");
    assert_eq!(json["error_code"], "CONTEST_STARTED_LOCKED");

    // Once the contest ends, everything becomes visible.
    state
        .contests
        .write()
        .unwrap()
        .get_mut("blind-contest")
        .unwrap()
        .end_time = chrono::Utc::now() - chrono::Duration::minutes(1);
    let (_, json) = send_json(&app, "GET", "/api/v1/submissions/8801", &student, None).await;
    assert_eq!(json["result_hidden"], false);
    assert_eq!(json["verdict"], accepted);
    assert_eq!(json["score"], 100);
    let (_, json) = send_json(
        &app,
        "GET",
        "/api/v1/contests/blind-contest/standings",
        &student,
        None,
    )
    .await;
    assert_eq!(json["is_hidden"], false);
}

/// #105: a normal contest and the practice page behave exactly as before.
#[tokio::test]
async fn contest_without_hidden_verdicts_keeps_showing_results() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let student = create_jwt(881, "open_student", UserRole::Member).unwrap();
    let contest_id = create_contest_at(&app, &teacher, "open-contest", -1, 2, None).await;
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/contests/open-contest/join",
        &student,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    state
        .submissions
        .write()
        .unwrap()
        .push(contest_submission_record(
            8811,
            881,
            "open_student",
            contest_id,
        ));
    let (_, json) = send_json(&app, "GET", "/api/v1/submissions/8811", &student, None).await;
    assert_eq!(json["result_hidden"], false);
    assert_eq!(
        json["verdict"],
        serde_json::to_value(fulgor_core::Verdict::Accepted).unwrap()
    );
    let (_, json) = send_json(
        &app,
        "GET",
        "/api/v1/contests/open-contest/standings",
        &student,
        None,
    )
    .await;
    assert_eq!(json["is_hidden"], false);
}

/// #105: while results are hidden, the problem API answers a right and a wrong submission the
/// same way, and the public counters move only once the contest is over.
#[tokio::test]
async fn hidden_contest_problem_gives_nothing_away_until_it_ends() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let right = create_jwt(881, "right_student", UserRole::Member).unwrap();
    let wrong = create_jwt(882, "wrong_student", UserRole::Member).unwrap();

    let mut payload = running_contest_payload("quiet-contest");
    payload["hide_verdict"] = serde_json::json!(true);
    let (status, json) = send_json(&app, "POST", "/api/v1/contests", &teacher, Some(payload)).await;
    assert_eq!(status, StatusCode::CREATED, "{json}");
    let contest_id = json["contestId"].as_i64().unwrap();
    for token in [&right, &wrong] {
        let (status, _) = send_json(
            &app,
            "POST",
            "/api/v1/contests/quiet-contest/join",
            token,
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }

    let slug = {
        let mut problems = state.problems.write().unwrap();
        let problem = problems.values_mut().find(|p| p.id == 1).unwrap();
        problem.editorial_md = Some("the answer".to_string());
        problem.slug.clone()
    };
    let url = format!("/api/v1/problems/{slug}");
    let (_, before) = send_json(&app, "GET", &url, &teacher, None).await;
    let accepted_before = before["accepted_count"].as_i64().unwrap();

    let good = contest_submission_record(8811, 881, "right_student", contest_id);
    let mut bad = contest_submission_record(8821, 882, "wrong_student", contest_id);
    bad.verdict = fulgor_core::Verdict::WrongAnswer;
    bad.score = 0;
    bad.passed_test_count = 0;
    state.submissions.write().unwrap().extend([good, bad]);
    state.count_graded_in_memory(8811);
    state.count_graded_in_memory(8821);
    state.release_deferred_counters().await.unwrap();

    let (_, seen_right) = send_json(&app, "GET", &url, &right, None).await;
    let (_, seen_wrong) = send_json(&app, "GET", &url, &wrong, None).await;
    assert_eq!(seen_right, seen_wrong);
    assert!(seen_right.get("is_solved").is_none(), "{seen_right}");
    assert!(seen_right.get("editorial_md").is_none(), "{seen_right}");
    assert_eq!(seen_right["is_attempted"], true);
    assert_eq!(seen_right["accepted_count"], accepted_before);
    let (_, list) = send_json(&app, "GET", "/api/v1/problems", &right, None).await;
    let row = list
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == 1)
        .unwrap();
    assert!(row.get("is_solved").is_none(), "{row}");

    // The teacher still gets the editorial.
    let (_, json) = send_json(&app, "GET", &url, &teacher, None).await;
    assert_eq!(json["editorial_md"], "the answer");

    state
        .contests
        .write()
        .unwrap()
        .get_mut("quiet-contest")
        .unwrap()
        .end_time = chrono::Utc::now() - chrono::Duration::minutes(1);
    state.release_deferred_counters().await.unwrap();
    state.release_deferred_counters().await.unwrap();
    let (_, seen_right) = send_json(&app, "GET", &url, &right, None).await;
    let (_, seen_wrong) = send_json(&app, "GET", &url, &wrong, None).await;
    assert_eq!(seen_right["is_solved"], true);
    assert_eq!(seen_right["editorial_md"], "the answer");
    assert_eq!(seen_wrong["is_solved"], false);
    assert_eq!(seen_right["accepted_count"], accepted_before + 1);
}

/// #105: while a hidden-result exam runs, its problems cannot be run or submitted outside it by
/// anyone but the organizer, registered or not, or the practice page would give the answer away.
#[tokio::test]
async fn exam_problems_are_locked_for_practice_until_the_exam_ends() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let sitting = create_jwt(883, "sitting_student", UserRole::Member).unwrap();
    let outsider = create_jwt(884, "outside_student", UserRole::Member).unwrap();

    let mut payload = running_contest_payload("locked-contest");
    payload["hide_verdict"] = serde_json::json!(true);
    let (status, json) = send_json(&app, "POST", "/api/v1/contests", &teacher, Some(payload)).await;
    assert_eq!(status, StatusCode::CREATED, "{json}");
    let contest_id = json["contestId"].as_i64().unwrap();
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/contests/locked-contest/join",
        &sitting,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let slug = state
        .problems
        .read()
        .unwrap()
        .values()
        .find(|p| p.id == 1)
        .unwrap()
        .slug
        .clone();
    let run_url = format!("/api/v1/problems/{slug}/run");
    let body = |contest: Option<i64>| {
        serde_json::json!({
            "problem_id": 1,
            "contest_id": contest,
            "dialect": "sqlite",
            "source_code": "SELECT 1"
        })
    };

    // Practice, and naming a contest the exam is not, are both refused.
    for contest in [None, Some(contest_id + 1000)] {
        let (status, json) = send_json(&app, "POST", &run_url, &sitting, Some(body(contest))).await;
        assert_eq!(
            json["error_code"], "PROBLEM_LOCKED_FOR_EXAM",
            "{status} {json}"
        );
    }
    let (status, json) = send_json(
        &app,
        "POST",
        "/api/v1/submissions",
        &sitting,
        Some(body(None)),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{json}");
    assert_eq!(json["error_code"], "PROBLEM_LOCKED_FOR_EXAM");

    // Not registering is no way around it.
    let (_, json) = send_json(&app, "POST", &run_url, &outsider, Some(body(None))).await;
    assert_eq!(json["error_code"], "PROBLEM_LOCKED_FOR_EXAM", "{json}");
    let (_, json) = send_json(
        &app,
        "POST",
        "/api/v1/submissions",
        &outsider,
        Some(body(None)),
    )
    .await;
    assert_eq!(json["error_code"], "PROBLEM_LOCKED_FOR_EXAM", "{json}");

    // Inside the exam, and for the organizer, nothing is locked.
    for (token, contest) in [(&sitting, Some(contest_id)), (&teacher, None)] {
        let (_, json) = send_json(&app, "POST", &run_url, token, Some(body(contest))).await;
        assert_ne!(json["error_code"], "PROBLEM_LOCKED_FOR_EXAM", "{json}");
    }

    state
        .contests
        .write()
        .unwrap()
        .get_mut("locked-contest")
        .unwrap()
        .end_time = chrono::Utc::now() - chrono::Duration::minutes(1);
    let (_, json) = send_json(&app, "POST", &run_url, &sitting, Some(body(None))).await;
    assert_ne!(json["error_code"], "PROBLEM_LOCKED_FOR_EXAM", "{json}");
}

#[tokio::test]
async fn contest_results_export_is_for_the_organizer_and_lists_absent_students() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let other_teacher = create_jwt(820, "other_teacher", UserRole::Subadmin).unwrap();
    let student = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();
    create_contest_at(&app, &teacher, "export-demo", -1, 3, None).await;
    let (status, _) = send_json(
        &app,
        "POST",
        "/api/v1/contests/export-demo/join",
        &student,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    state.contest_standings.write().unwrap().insert(
        "export-demo".to_string(),
        vec![standing_row(810, "=sb_fast", Some(600))],
    );

    let export = |token: String| {
        let app = app.clone();
        async move {
            app.oneshot(
                Request::builder()
                    .uri("/api/v1/contests/export-demo/standings/export")
                    .header(header::AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap()
        }
    };
    assert_eq!(export(student).await.status(), StatusCode::FORBIDDEN);
    assert_eq!(export(other_teacher).await.status(), StatusCode::FORBIDDEN);

    let response = export(teacher).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::CONTENT_DISPOSITION],
        "attachment; filename=\"KetQua_export-demo.csv\""
    );
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let csv = String::from_utf8(bytes.to_vec()).unwrap();
    let lines: Vec<&str> = csv.lines().collect();
    assert!(lines[0].starts_with("\u{FEFF}Hạng,MSSV,Tên đăng nhập,Họ và tên,Số bài đúng,"));
    assert!(lines[0].ends_with(",Ghi chú"));
    // A name that looks like a formula is neutralised.
    assert!(lines[1].starts_with("1,,'=sb_fast,"), "{csv}");
    assert!(lines[1].contains("Đúng - phút 10 - 1 lần nộp"), "{csv}");
    assert!(lines[2].contains("student_baryuh"), "{csv}");
    assert!(lines[2].ends_with("Không nộp bài"), "{csv}");
    assert_eq!(lines.len(), 3, "{csv}");
}

#[tokio::test]
async fn teacher_decision_and_deduction_are_saved_and_change_the_scoreboard() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let other_teacher = create_jwt(5, "other_teacher", UserRole::Subadmin).unwrap();
    let copier = create_jwt(820, "dd_copier", UserRole::Member).unwrap();
    let honest = create_jwt(821, "dd_honest", UserRole::Member).unwrap();
    create_contest_at(&app, &teacher, "dd-contest", -1, 3, None).await;
    for token in [&copier, &honest] {
        let uri = "/api/v1/contests/dd-contest/join";
        let (status, _) = send_json(&app, "POST", uri, token, None).await;
        assert_eq!(status, StatusCode::OK);
    }
    state.contest_standings.write().unwrap().insert(
        "dd-contest".to_string(),
        vec![
            standing_row(820, "dd_copier", Some(600)),
            standing_row(821, "dd_honest", Some(1800)),
        ],
    );
    let (_, detail) = send_json(&app, "GET", "/api/v1/contests/dd-contest", &teacher, None).await;
    let problem_id = detail["problems"][0]["problem_id"].as_i64().unwrap();
    let deductions = "/api/v1/subadmin/contests/dd-contest/deductions";
    let decisions = "/api/v1/subadmin/contests/dd-contest/case-decisions";
    let deduct = |percent: i32| serde_json::json!({ "user_id": 820, "problem_id": problem_id, "percent": percent });
    let decide = |d: Option<&str>| serde_json::json!({ "case_id": "QLBH01-abc", "decision": d });

    // Only the organizer decides, and ICPC has no partial deduction.
    for token in [&copier, &other_teacher] {
        let (status, _) = send_json(&app, "PUT", deductions, token, Some(deduct(100))).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _) = send_json(&app, "PUT", decisions, token, Some(decide(Some("ok")))).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    for percent in [-1, 50, 101] {
        let (status, _) = send_json(&app, "PUT", deductions, &teacher, Some(deduct(percent))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{percent}");
    }
    let stranger = serde_json::json!({ "user_id": 999, "problem_id": problem_id, "percent": 100 });
    let (status, _) = send_json(&app, "PUT", deductions, &teacher, Some(stranger)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = send_json(&app, "PUT", decisions, &teacher, Some(decide(Some("xoa")))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = send_json(&app, "PUT", decisions, &teacher, Some(decide(Some("meet")))).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = send_json(&app, "PUT", deductions, &teacher, Some(deduct(100))).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let report_uri = "/api/v1/subadmin/contests/dd-contest/plagiarism";
    let (_, report) = send_json(&app, "GET", report_uri, &teacher, None).await;
    assert_eq!(report["decisions"]["QLBH01-abc"], "meet");
    assert_eq!(report["deductions"][0]["user_id"], 820);
    assert_eq!(report["deductions"][0]["percent"], 100);

    // The copier drops below the other student. Only the teacher and the copier see why.
    let uri = "/api/v1/contests/dd-contest/standings";
    for (token, sees_mark) in [(&teacher, true), (&copier, true), (&honest, false)] {
        let (_, json) = send_json(&app, "GET", uri, token, None).await;
        let rows = json["standings"].as_array().unwrap();
        assert_eq!(rows[0]["username"], "dd_honest", "{json}");
        assert_eq!(rows[0]["problem_breakdown"]["A"]["is_first_to_solve"], true);
        assert_eq!(rows[1]["total_score"], 0);
        let mark = &rows[1]["problem_breakdown"]["A"]["deducted_percent"];
        assert_eq!(mark.as_i64(), sees_mark.then_some(100));
    }

    // Taking the deduction back restores the judged result.
    let (status, _) = send_json(&app, "PUT", deductions, &teacher, Some(deduct(0))).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, json) = send_json(&app, "GET", uri, &teacher, None).await;
    assert_eq!(json["standings"][0]["username"], "dd_copier");
    assert_eq!(json["standings"][0]["total_score"], 1);
}

#[tokio::test]
async fn contest_stats_count_only_registered_contestants_and_stay_with_the_organizer() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let student = create_jwt(3, "student_baryuh", UserRole::Member).unwrap();
    let uri = "/api/v1/subadmin/contests/fulgor-national-sql-cup-2026/stats";

    let at = |minutes_after_start: i64| {
        (chrono::Utc::now() - chrono::Duration::hours(2)
            + chrono::Duration::minutes(minutes_after_start))
        .to_rfc3339()
    };
    let record = |id: i64, user_id: i64, verdict: &str, minutes: i64| {
        serde_json::from_value::<sqljudge_server::models::SubmissionRecord>(serde_json::json!({
            "id": id, "user_id": user_id, "username": format!("u{user_id}"),
            "problem_id": 1, "problem_code": "QLBH01", "problem_title": "Bai 1",
            "contest_id": 101, "dialect": "mssql", "source_code": "SELECT 1",
            "ast_fingerprint": null, "verdict": verdict, "score": 100,
            "passed_test_count": 1, "total_test_count": 1, "execution_time_ms": null,
            "error_message": null, "diff_payload": null, "submitter_ip": "10.0.4.12",
            "created_at": at(minutes)
        }))
        .unwrap()
    };
    {
        let mut participants = state.contest_participants.write().unwrap();
        participants.insert((101, 3));
        participants.insert((101, 4));
        let mut subs = state.submissions.write().unwrap();
        subs.push(record(930_001, 3, "Accepted", 10));
        subs.push(record(930_002, 4, "WrongAnswer", 12));
        subs.push(record(930_003, 4, "Accepted", 30));
        // The teacher trying the problem out is not a contestant.
        subs.push(record(930_004, 2, "Accepted", 5));
    }

    let (status, json) = send_json(&app, "GET", uri, &teacher, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["participants"], 2);
    assert_eq!(json["active_participants"], 2);
    assert_eq!(json["total_submissions"], 3);
    assert_eq!(json["accepted_submissions"], 2);
    let first = json["problems"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["problem_id"] == 1)
        .expect("problem 1 is in the contest");
    assert_eq!(first["solvers"], 2);
    assert_eq!(first["submissions"], 3);
    assert_eq!(first["fastest_solve_minutes"], 10);
    assert_eq!(first["median_solve_minutes"], 20);
    assert_eq!(first["avg_attempts_to_solve"], 1.5);

    // Students cannot read it, and an unknown contest is a 404.
    let (status, _) = send_json(&app, "GET", uri, &student, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = send_json(
        &app,
        "GET",
        "/api/v1/subadmin/contests/no-such-contest/stats",
        &teacher,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// A contest of a class looks as if it did not exist to everyone outside the class, also after it
/// ends: no title, no problems, no list of who submitted what.
#[tokio::test]
async fn class_contest_is_invisible_outside_the_class() {
    let state = setup_test_state();
    let app = create_app(state.clone());
    let teacher = create_jwt(2, "instructor_khanhvi", UserRole::Subadmin).unwrap();
    let other_teacher = create_jwt(5, "other_teacher", UserRole::Subadmin).unwrap();
    let admin = create_jwt(1, "admin", UserRole::Admin).unwrap();
    let member = create_jwt(830, "class_member", UserRole::Member).unwrap();
    let left = create_jwt(831, "left_member", UserRole::Member).unwrap();
    let outsider = create_jwt(832, "outsider", UserRole::Member).unwrap();
    register_class(&state, 5201, "PRIVATE-CLASS", 2);
    state.class_members.write().unwrap().insert((5201, 830));

    let contest_id = create_contest_at(&app, &teacher, "class-only", -2, 2, None).await;
    let uri = "/api/v1/contests/class-only";
    let attach = serde_json::json!({ "privacy_mode": "classroom", "class_code": "PRIVATE-CLASS" });
    state
        .contests
        .write()
        .unwrap()
        .get_mut("class-only")
        .unwrap()
        .start_time = chrono::Utc::now() + chrono::Duration::hours(1);
    let (status, json) = send_json(&app, "PUT", uri, &teacher, Some(attach)).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    // Took part, then left the class.
    state
        .contest_participants
        .write()
        .unwrap()
        .insert((contest_id, 831));
    state
        .submissions
        .write()
        .unwrap()
        .push(contest_submission_record(
            9701,
            830,
            "class_member",
            contest_id,
        ));

    async fn get(app: &axum::Router, uri: &str, token: Option<&str>) -> (StatusCode, String) {
        let mut builder = Request::builder().uri(uri);
        if let Some(token) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
        }
        let res = app
            .clone()
            .oneshot(builder.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = res.status();
        (status, json_body(res).await.to_string())
    }

    for ended in [false, true] {
        if ended {
            let mut contests = state.contests.write().unwrap();
            let c = contests.get_mut("class-only").unwrap();
            c.start_time = chrono::Utc::now() - chrono::Duration::hours(2);
            c.end_time = chrono::Utc::now() - chrono::Duration::hours(1);
        }
        for viewer in [None, Some(&outsider), Some(&other_teacher)] {
            let token = viewer.map(String::as_str);
            let (_, list) = get(&app, "/api/v1/contests", token).await;
            assert!(!list.contains("class-only"), "ended={ended} {viewer:?}");
            let (status, _) = get(&app, uri, token).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "ended={ended} {viewer:?}");
            for path in [
                "/api/v1/submissions?contest=class-only",
                "/api/v1/submissions?practice_only=false",
            ] {
                let (_, subs) = get(&app, path, token).await;
                assert!(!subs.contains("9701"), "ended={ended} {viewer:?} {path}");
            }
            let (status, _) = get(&app, "/api/v1/submissions/9701", token).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "ended={ended} {viewer:?}");
        }
        for token in [&teacher, &admin, &member, &left] {
            let (_, list) = get(&app, "/api/v1/contests", Some(token)).await;
            assert!(list.contains("class-only"), "ended={ended}");
            let (status, _) = get(&app, uri, Some(token)).await;
            assert_eq!(status, StatusCode::OK, "ended={ended}");
        }
    }

    let (status, _) = get(&app, &format!("{uri}/standings"), Some(&member)).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = get(&app, &format!("{uri}/standings"), Some(&outsider)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, json) = send_json(&app, "POST", &format!("{uri}/join"), &outsider, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{json}");
    assert_eq!(json["error_code"], "NOT_IN_CONTEST_CLASS");
}
