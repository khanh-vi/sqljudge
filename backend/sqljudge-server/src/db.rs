//! PostgreSQL persistence repository backed by `deadpool-postgres` and `ring` TLS.

use chrono::{DateTime, Utc};
use deadpool_postgres::{Manager, ManagerConfig, Pool, RecyclingMethod, Runtime, Timeouts};
use fulgor_core::{Dialect, ProblemMode, ResultSetDiff, ScoringRule, UserRole, Verdict};
use serde_json::Value as JsonValue;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio_postgres::types::Json;
use tokio_postgres::{Config, NoTls, Row};

use crate::auth::hash_password;
use crate::models::{
    AssignmentProblemDto, ClassroomAssignmentDto, ClassroomDto, ContestRecord,
    ContestStandingRecord, DatasetSummaryDto, EnvironmentEditorDto, EnvironmentRecord,
    EnvironmentSummaryDto, HiddenPatchDto, ProblemDatasetRecord, ProblemEditorDto, ProblemRecord,
    ProblemScoreboardCell, RoleAuditLog, StudentGradeDto, StudentProblemGradeDto, SubmissionRecord,
    TagDto, UserRecord, WrongSolutionDto,
};
use crate::problem_bank::{BankEnvironment, ProblemBank, BANK_DIALECT, BANK_NAMESPACE_PREFIX};

const GENESIS_SQL: &str = include_str!("../../../migrations/0001_sqljudge_genesis.sql");
const CLASS_ASSIGNMENTS_SQL: &str = include_str!("../../../migrations/0002_class_assignments.sql");
const CONTEST_PLAGIARISM_FLAG_SQL: &str =
    include_str!("../../../migrations/0011_contest_plagiarism_flag.sql");
const CONTEST_HIDE_VERDICT_SQL: &str =
    include_str!("../../../migrations/0012_contest_hide_verdict.sql");
const DEFERRED_COUNTERS_SQL: &str =
    include_str!("../../../migrations/0013_submission_deferred_counters.sql");
const PRACTICE_SQL: &str = include_str!("../../../migrations/0014_practice.sql");
const PROBLEM_WRONG_SOLUTIONS_SQL: &str =
    include_str!("../../../migrations/0003_problem_wrong_solutions.sql");
const DATASET_FK_SQL: &str =
    include_str!("../../../migrations/0004_dataset_fk_on_delete_set_null.sql");
const EDITOR_ENV_SOURCES_SQL: &str =
    include_str!("../../../migrations/0005_environment_editor_sources.sql");
const USER_IDENTITY_UNIQUENESS_SQL: &str =
    include_str!("../../../migrations/0006_user_identity_uniqueness.sql");
const ER_PROBLEMS_SQL: &str = include_str!("../../../migrations/0007_er_problems.sql");
const SUBMISSION_LEASES_SQL: &str = include_str!("../../../migrations/0008_submission_leases.sql");
const RECONCILE_SUBMISSION_COUNTERS_SQL: &str =
    include_str!("../../../migrations/0009_reconcile_submission_counters.sql");
const CLASS_INVITE_CODE_SQL: &str = include_str!("../../../migrations/0010_class_invite_code.sql");
const PROBLEM_BANK_MANAGED_SQL: &str =
    include_str!("../../../migrations/0015_problem_bank_managed.sql");
const CONTEST_REVIEWS_SQL: &str = include_str!("../../../migrations/0016_contest_reviews.sql");

/// Generates a random 8-character uppercase alphanumeric invite code for classroom enrollment.
#[must_use]
pub fn generate_class_invite_code() -> String {
    uuid::Uuid::new_v4()
        .simple()
        .to_string()
        .chars()
        .take(8)
        .collect::<String>()
        .to_ascii_uppercase()
}

#[derive(Debug)]
pub enum CreateUserError {
    UsernameTaken,
    EmailTaken,
    StudentCodeTaken,
    Database(String),
}

/// Contest scope filter when listing submissions (#58).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmissionContestFilter {
    All,
    PracticeOnly,
    Contest(i64),
}

/// Access outcome when reading a specific classroom by code.
#[derive(Debug)]
pub enum ClassAccessResult {
    NotFound,
    Forbidden,
    Allowed(ClassroomDto),
}

/// Access level when reading a classroom's gradebook (#88).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradebookAccess {
    NotFound,
    Forbidden,
    Instructor(i64),
    Member(i64),
}

/// Domain-level validation/permission errors for classroom mutations.
#[derive(Debug)]
pub enum ClassActionError {
    NotFound(String),
    Forbidden(String),
    Conflict(String),
    BadRequest(String),
}

#[derive(Clone, Copy, Debug)]
pub enum GradebookClass<'a> {
    Code(&'a str),
    Id(i64),
}

impl std::fmt::Display for GradebookClass<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Code(code) => write!(f, "{code}"),
            Self::Id(id) => write!(f, "{id}"),
        }
    }
}

/// Scores a single assigned problem based on first `Accepted` timestamp vs deadline and late policy.
/// Returns `(earned_points, is_solved, is_late_solved)`.
#[must_use]
pub fn score_assignment_problem(
    first_accepted_at: Option<DateTime<Utc>>,
    deadline: DateTime<Utc>,
    allow_late: bool,
    late_penalty_pct: i32,
    points: i32,
) -> (f64, bool, bool) {
    let Some(ac_at) = first_accepted_at else {
        return (0.0, false, false);
    };
    let pts = f64::from(points.max(0));
    if ac_at <= deadline {
        return (pts, true, false);
    }
    if allow_late {
        let penalty = late_penalty_pct.clamp(0, 100);
        let factor = f64::from(100 - penalty) / 100.0;
        return (pts * factor, true, true);
    }
    (0.0, false, false)
}

/// Shared PostgreSQL database access handle.
#[derive(Clone)]
pub struct Database {
    pool: Pool,
}

impl std::fmt::Debug for Database {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Database").finish()
    }
}

fn build_rustls_connect() -> Result<tokio_postgres_rustls::MakeRustlsConnect, String> {
    let mut root_store = rustls::RootCertStore::empty();
    root_store.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let client_config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("Failed to configure Postgres TLS protocol versions: {e}"))?
        .with_root_certificates(root_store)
        .with_no_client_auth();

    Ok(tokio_postgres_rustls::MakeRustlsConnect::new(client_config))
}

fn parse_role(s: &str) -> UserRole {
    match s.trim().to_ascii_lowercase().as_str() {
        "admin" => UserRole::Admin,
        "subadmin" => UserRole::Subadmin,
        _ => UserRole::Member,
    }
}

fn parse_difficulty(s: &str) -> String {
    match s.trim().to_ascii_lowercase().as_str() {
        "medium" => "medium".to_string(),
        "hard" => "hard".to_string(),
        _ => "easy".to_string(),
    }
}

fn parse_problem_mode(s: &str) -> ProblemMode {
    match s.trim().to_ascii_lowercase().as_str() {
        "dml_mutation" => ProblemMode::DmlMutation,
        _ => ProblemMode::QueryOnly,
    }
}

/// Error message returned by [`Database::create_contest`] when the slug is taken.
pub const CONTEST_SLUG_EXISTS: &str = "CONTEST_SLUG_EXISTS";

fn parse_scoring_rule(s: &str) -> ScoringRule {
    match s.trim().to_ascii_lowercase().as_str() {
        "ioi" => ScoringRule::Ioi,
        _ => ScoringRule::Icpc,
    }
}

fn parse_verdict(s: &str) -> Verdict {
    match s.trim() {
        "Pending" => Verdict::Pending,
        "Judging" => Verdict::Judging,
        "Accepted" => Verdict::Accepted,
        "PartialAccepted" => Verdict::PartialAccepted,
        "WrongAnswer" => Verdict::WrongAnswer,
        "TimeLimitExceeded" => Verdict::TimeLimitExceeded,
        "MemoryLimitExceeded" => Verdict::MemoryLimitExceeded,
        "RuntimeError" => Verdict::RuntimeError,
        "SyntaxError" => Verdict::SyntaxError,
        "SecurityViolation" => Verdict::SecurityViolation,
        _ => Verdict::SystemError,
    }
}

fn verdict_to_str(v: Verdict) -> &'static str {
    match v {
        Verdict::Pending => "Pending",
        Verdict::Judging => "Judging",
        Verdict::Accepted => "Accepted",
        Verdict::PartialAccepted => "PartialAccepted",
        Verdict::WrongAnswer => "WrongAnswer",
        Verdict::TimeLimitExceeded => "TimeLimitExceeded",
        Verdict::MemoryLimitExceeded => "MemoryLimitExceeded",
        Verdict::RuntimeError => "RuntimeError",
        Verdict::SyntaxError => "SyntaxError",
        Verdict::SecurityViolation => "SecurityViolation",
        Verdict::SystemError => "SystemError",
    }
}

/// Tên hiển thị của tag (problem.toml và seed chỉ ghi slug). Giữ thuật ngữ SQL bằng tiếng Anh
/// cho thống nhất với giáo trình và tài liệu tra cứu. Slug lạ thì hiện nguyên slug.
pub(crate) fn tag_display_name(slug: &str) -> String {
    match slug {
        "select-basics" => "SELECT Basics",
        "select" => "SELECT",
        "where" => "WHERE",
        "order-by" => "ORDER BY",
        "group-by" => "GROUP BY & Aggregation",
        "having" => "HAVING",
        "distinct" => "DISTINCT",
        "join" => "JOIN",
        "subquery" => "Subquery & CTE",
        "cte" => "CTE",
        "exists" => "EXISTS",
        "not-exists" => "NOT EXISTS",
        "aggregate" => "Aggregate Functions",
        "null" => "NULL",
        "date" => "Date & Time",
        "string" => "String Functions",
        "window" => "Window Functions",
        "union" => "UNION",
        "division" => "Relational Division",
        "except" => "EXCEPT",
        "dai-so-quan-he" => "Đại số quan hệ",
        "insert" => "INSERT",
        "update" => "UPDATE",
        "delete" => "DELETE",
        other => other,
    }
    .to_string()
}

fn json_string_map(val: Option<JsonValue>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(JsonValue::Object(obj)) = val {
        for (k, v) in obj {
            if let Some(s) = v.as_str() {
                map.insert(k, s.to_string());
            }
        }
    }
    map
}

fn row_to_user(row: &Row) -> UserRecord {
    let role_str: String = row.get(7);
    UserRecord {
        id: row.get(0),
        username: row.get(1),
        email: row.get(2),
        student_code: row.get(3),
        full_name: row.get(4),
        organization: row
            .get::<_, Option<String>>(5)
            .unwrap_or_else(|| "University of Information Technology (UIT)".to_string()),
        password_hash: row.get(6),
        role: parse_role(&role_str),
        promoted_by: row.get(8),
        promoted_at: row.get(9),
        rating: row.get(10),
        max_rating: row.get(11),
        solved_count: row.get(12),
        submission_count: row.get(13),
        is_active: row.get(14),
        created_at: row.get(15),
        updated_at: row.get(16),
    }
}

fn row_to_contest(row: &Row) -> ContestRecord {
    let rule_str: String = row.get(5);
    let dialect_strs: Vec<String> = row.get(6);
    let allowed_dialects = dialect_strs
        .into_iter()
        .filter_map(|d| d.parse::<Dialect>().ok())
        .collect();
    ContestRecord {
        id: row.get(0),
        slug: row.get(1),
        title: row.get(2),
        description_md: row.get(3),
        class_id: row.get(4),
        rule_type: parse_scoring_rule(&rule_str),
        allowed_dialects,
        start_time: row.get(7),
        end_time: row.get(8),
        freeze_time: row.get(9),
        penalty_minutes: row.get(10),
        access_password_hash: row.get(11),
        allowed_ip_cidrs: row.get(12),
        is_published: row.get(13),
        created_by: row.get::<_, Option<i64>>(14).unwrap_or(1),
        created_at: row.get(15),
        enable_plagiarism_detection: row.get(16),
        hide_verdict: row.get(17),
    }
}

impl Database {
    /// Builds a `deadpool-postgres` pool from `DATABASE_URL`.
    pub fn connect(database_url: &str) -> Result<Self, String> {
        let max_pool_size = std::env::var("DATABASE_MAX_POOL_SIZE")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(16)
            .clamp(2, 64);

        let pg_cfg: Config = database_url
            .parse()
            .map_err(|e| format!("Invalid DATABASE_URL: {e}"))?;

        let mgr_cfg = ManagerConfig {
            recycling_method: RecyclingMethod::Verified,
        };
        let timeouts = Timeouts {
            wait: Some(std::time::Duration::from_secs(45)),
            create: Some(std::time::Duration::from_secs(45)),
            recycle: Some(std::time::Duration::from_secs(15)),
        };

        let is_ssl_disabled = database_url.contains("sslmode=disable")
            || database_url.contains("sslmode=allow")
            || database_url.contains("sslmode=prefer");

        let pool = if is_ssl_disabled {
            let mgr = Manager::from_config(pg_cfg, NoTls, mgr_cfg);
            Pool::builder(mgr)
                .max_size(max_pool_size)
                .timeouts(timeouts)
                .runtime(Runtime::Tokio1)
                .build()
                .map_err(|e| format!("Failed to construct NoTls Postgres pool: {e}"))?
        } else {
            let tls = build_rustls_connect()?;
            let mgr = Manager::from_config(pg_cfg, tls, mgr_cfg);
            Pool::builder(mgr)
                .max_size(max_pool_size)
                .timeouts(timeouts)
                .runtime(Runtime::Tokio1)
                .build()
                .map_err(|e| format!("Failed to construct TLS Postgres pool: {e}"))?
        };

        Ok(Self { pool })
    }

    pub(crate) async fn client(&self) -> Result<deadpool_postgres::Client, String> {
        self.pool
            .get()
            .await
            .map_err(|e| format!("PostgreSQL connection error: {e}"))
    }

    /// Executes a lightweight health probe (`SELECT 1`) against PostgreSQL / Neon.
    pub async fn ping(&self) -> Result<(), String> {
        let client = self.client().await?;
        client
            .query_one("SELECT 1", &[])
            .await
            .map(|_| ())
            .map_err(|e| format!("PostgreSQL ping failed: {e}"))
    }

    /// Pre-fills the PostgreSQL / Neon pool with up to `target_conns` warm connections.
    pub async fn prewarm(&self, target_conns: usize) -> Result<usize, String> {
        if target_conns == 0 {
            return Ok(0);
        }
        let limit = target_conns.min(self.pool.status().max_size);
        let mut clients = Vec::with_capacity(limit);
        for _ in 0..limit {
            let client = self.client().await?;
            client
                .query_one("SELECT 1", &[])
                .await
                .map_err(|e| format!("PostgreSQL prewarm query failed: {e}"))?;
            clients.push(client);
        }
        let opened = clients.len();
        drop(clients);
        Ok(opened)
    }

    /// Runs `0001_sqljudge_genesis.sql` if tables do not exist yet, and idempotently seeds demo data.
    pub async fn ensure_schema_and_seed(&self, initial_admin_password: &str) -> Result<(), String> {
        let client = self.client().await?;

        let schema_exists: bool = client
            .query_one("SELECT to_regclass('public.users') IS NOT NULL", &[])
            .await
            .map_err(|e| format!("Failed to check schema status: {e}"))?
            .get(0);

        if !schema_exists {
            client
                .batch_execute(GENESIS_SQL)
                .await
                .map_err(|e| format!("Failed to apply genesis migration: {e}"))?;
        }
        client
            .batch_execute(CLASS_ASSIGNMENTS_SQL)
            .await
            .map_err(|e| format!("Failed to apply class assignments migration: {e}"))?;
        client
            .batch_execute(PROBLEM_WRONG_SOLUTIONS_SQL)
            .await
            .map_err(|e| format!("Failed to apply problem_wrong_solutions migration: {e}"))?;
        client
            .batch_execute(DATASET_FK_SQL)
            .await
            .map_err(|e| format!("Failed to apply dataset_fk migration: {e}"))?;
        client
            .batch_execute(EDITOR_ENV_SOURCES_SQL)
            .await
            .map_err(|e| format!("Failed to apply editor_env_sources migration: {e}"))?;
        client
            .batch_execute(USER_IDENTITY_UNIQUENESS_SQL)
            .await
            .map_err(|e| format!("Failed to apply user identity uniqueness migration (resolve existing case-insensitive duplicates): {e}"))?;
        client
            .batch_execute(ER_PROBLEMS_SQL)
            .await
            .map_err(|e| format!("Failed to apply ER problems migration: {e}"))?;
        client
            .batch_execute(SUBMISSION_LEASES_SQL)
            .await
            .map_err(|e| format!("Failed to apply submission leases migration: {e}"))?;
        client
            .batch_execute(RECONCILE_SUBMISSION_COUNTERS_SQL)
            .await
            .map_err(|e| format!("Failed to reconcile submission counters: {e}"))?;
        client
            .batch_execute(CLASS_INVITE_CODE_SQL)
            .await
            .map_err(|e| format!("Failed to apply class_invite_code migration: {e}"))?;
        client
            .batch_execute(CONTEST_PLAGIARISM_FLAG_SQL)
            .await
            .map_err(|e| format!("Failed to apply contest plagiarism flag migration: {e}"))?;
        client
            .batch_execute(CONTEST_HIDE_VERDICT_SQL)
            .await
            .map_err(|e| format!("Failed to apply contest hide_verdict migration: {e}"))?;
        client
            .batch_execute(DEFERRED_COUNTERS_SQL)
            .await
            .map_err(|e| format!("Failed to apply deferred counters migration: {e}"))?;
        client
            .batch_execute(PRACTICE_SQL)
            .await
            .map_err(|e| format!("Failed to apply practice migration: {e}"))?;
        client
            .batch_execute(PROBLEM_BANK_MANAGED_SQL)
            .await
            .map_err(|e| format!("Failed to apply problem bank_managed migration: {e}"))?;
        client
            .batch_execute(CONTEST_REVIEWS_SQL)
            .await
            .map_err(|e| format!("Failed to apply contest reviews migration: {e}"))?;

        let admin_hash = hash_password(initial_admin_password)?;
        let demo_pw = if cfg!(debug_assertions) {
            "Password123!"
        } else {
            initial_admin_password
        };
        let demo_hash = hash_password(demo_pw)?;

        // 1. Seed users (plus repair fake password hash if seed-neon-data.mjs ran earlier)
        client
            .execute(
                "INSERT INTO users (username, email, student_code, full_name, password_hash, role, rating, max_rating, solved_count, submission_count)
                 VALUES ('admin', 'admin@sqljudge.uit.edu.vn', NULL, 'Super Administrator', $1, 'admin', 2400, 2400, 0, 0)
                 ON CONFLICT (username) DO NOTHING",
                &[&admin_hash],
            )
            .await
            .map_err(|e| format!("Failed to seed admin user: {e}"))?;

        client
            .execute(
                "UPDATE users SET password_hash = $1 WHERE username = 'admin' AND password_hash LIKE '%fakeadminhash%'",
                &[&admin_hash],
            )
            .await
            .map_err(|e| format!("Failed to repair placeholder admin password hash: {e}"))?;

        client
            .execute(
                "INSERT INTO users (username, email, student_code, full_name, password_hash, role, promoted_by, promoted_at, rating, max_rating, solved_count, submission_count)
                 VALUES ('instructor_khanhvi', 'khanhvi@uit.edu.vn', 'GV202401', 'Dr. Khanh Vi', $1, 'subadmin', 1, NOW(), 2100, 2100, 0, 0)
                 ON CONFLICT (username) DO NOTHING",
                &[&demo_hash],
            )
            .await
            .map_err(|e| format!("Failed to seed subadmin user: {e}"))?;

        client
            .execute(
                "INSERT INTO users (username, email, student_code, full_name, password_hash, role, rating, max_rating, solved_count, submission_count)
                 VALUES ('student_baryuh', 'baryuh@student.uit.edu.vn', '22520001', 'Nguyen Gia Huy', $1, 'member', 1650, 1680, 0, 0)
                 ON CONFLICT (username) DO NOTHING",
                &[&demo_hash],
            )
            .await
            .map_err(|e| format!("Failed to seed student user: {e}"))?;

        client
            .execute(
                "INSERT INTO users (username, email, student_code, full_name, password_hash, role, rating, max_rating, solved_count, submission_count)
                 VALUES ('student_mai', 'mai@student.uit.edu.vn', '22520145', 'Tran Thi Mai', $1, 'member', 1580, 1610, 0, 0)
                 ON CONFLICT (username) DO NOTHING",
                &[&demo_hash],
            )
            .await
            .map_err(|e| format!("Failed to seed secondary student user: {e}"))?;

        let admin_id: i64 = client
            .query_one("SELECT id FROM users WHERE username = 'admin'", &[])
            .await
            .map_err(|e| format!("Failed to resolve seeded admin id: {e}"))?
            .get(0);
        let subadmin_id: i64 = client
            .query_one(
                "SELECT id FROM users WHERE username = 'instructor_khanhvi'",
                &[],
            )
            .await
            .map_err(|e| format!("Failed to resolve seeded subadmin id: {e}"))?
            .get(0);
        let student_id: i64 = client
            .query_one(
                "SELECT id FROM users WHERE username = 'student_baryuh'",
                &[],
            )
            .await
            .map_err(|e| format!("Failed to resolve seeded student id: {e}"))?
            .get(0);

        // 2. Seed environments
        let hr_schema_meta = serde_json::json!({
            "environment_slug": "corporate-hr",
            "environment_name": "Corporate HR Roster",
            "tables": [
                {
                    "name": "Employees",
                    "description": "Company employee roster with department assignment",
                    "row_count_estimate": 4,
                    "columns": [
                        { "name": "id", "type": "INT", "nullable": false, "is_pk": true, "is_fk": false },
                        { "name": "name", "type": "VARCHAR(100)", "nullable": false, "is_pk": false, "is_fk": false },
                        { "name": "Department", "type": "VARCHAR(100)", "nullable": false, "is_pk": false, "is_fk": false }
                    ],
                    "sample_rows": [
                        [1, "Alice", "Engineering"],
                        [2, "Bob", "HR"]
                    ]
                }
            ]
        });

        let qlgv_schema_meta = serde_json::json!({
            "environment_slug": "quan-ly-giao-vu",
            "environment_name": "Quan Ly Giao Vu (UIT)",
            "tables": [
                {
                    "name": "LOP",
                    "description": "University classes",
                    "row_count_estimate": 2,
                    "columns": [
                        { "name": "MALOP", "type": "VARCHAR(10)", "nullable": false, "is_pk": true, "is_fk": false },
                        { "name": "TENLOP", "type": "VARCHAR(100)", "nullable": false, "is_pk": false, "is_fk": false }
                    ],
                    "sample_rows": [["K11", "Khoa 11 CNTT"], ["K12", "Khoa 12 HTTT"]]
                },
                {
                    "name": "HOCVIEN",
                    "description": "Enrolled students",
                    "row_count_estimate": 4,
                    "columns": [
                        { "name": "MAHV", "type": "VARCHAR(10)", "nullable": false, "is_pk": true, "is_fk": false },
                        { "name": "HOTEN", "type": "VARCHAR(100)", "nullable": false, "is_pk": false, "is_fk": false },
                        { "name": "MALOP", "type": "VARCHAR(10)", "nullable": false, "is_pk": false, "is_fk": true, "fk_ref": { "table": "LOP", "column": "MALOP" } },
                        { "name": "GPA", "type": "DECIMAL(4,2)", "nullable": false, "is_pk": false, "is_fk": false }
                    ],
                    "sample_rows": [
                        ["K1101", "Nguyen Van A", "K11", 8.5],
                        ["K1102", "Tran Thi B", "K11", 9.2],
                        ["K1201", "Le Van C", "K12", 7.8]
                    ]
                }
            ]
        });

        let hr_tables = vec!["Employees".to_string()];
        client
            .execute(
                "INSERT INTO db_environments (slug, name, description_md, allowed_tables, schema_metadata, created_by, is_public)
                 VALUES ('corporate-hr', 'Corporate HR Roster', 'Single-table employee directory', $1, $2, $3, TRUE)
                 ON CONFLICT (slug) DO UPDATE SET schema_metadata = EXCLUDED.schema_metadata",
                &[&hr_tables, &Json(&hr_schema_meta), &admin_id],
            )
            .await
            .map_err(|e| format!("Failed to seed corporate-hr environment: {e}"))?;

        let qlgv_tables = vec!["LOP".to_string(), "HOCVIEN".to_string()];
        client
            .execute(
                "INSERT INTO db_environments (slug, name, description_md, allowed_tables, schema_metadata, created_by, is_public)
                 VALUES ('quan-ly-giao-vu', 'Quan Ly Giao Vu (UIT)', 'Academic records database for UIT', $1, $2, $3, TRUE)
                 ON CONFLICT (slug) DO UPDATE SET schema_metadata = EXCLUDED.schema_metadata",
                &[&qlgv_tables, &Json(&qlgv_schema_meta), &admin_id],
            )
            .await
            .map_err(|e| format!("Failed to seed quan-ly-giao-vu environment: {e}"))?;

        let hr_env_id: i64 = client
            .query_one(
                "SELECT id FROM db_environments WHERE slug = 'corporate-hr'",
                &[],
            )
            .await
            .map_err(|e| format!("Failed to fetch corporate-hr env id: {e}"))?
            .get(0);
        let qlgv_env_id: i64 = client
            .query_one(
                "SELECT id FROM db_environments WHERE slug = 'quan-ly-giao-vu'",
                &[],
            )
            .await
            .map_err(|e| format!("Failed to fetch qlgv env id: {e}"))?
            .get(0);

        // 3. Seed multi-dialect datasets (Public + Hidden) for both environments
        let hr_datasets: [(&str, &str, &str, bool, i32, &str, &str); 8] = [
            (
                "sqlite",
                "Public Test #1",
                "env_hr_pub_sqlite",
                true,
                50,
                "CREATE TABLE Employees (id INTEGER PRIMARY KEY, name TEXT, Department TEXT);",
                "INSERT INTO Employees VALUES (1, 'Alice', 'Engineering'), (2, 'Bob', 'HR');",
            ),
            (
                "sqlite",
                "Hidden Test #2 (Large Roster)",
                "env_hr_hid_sqlite",
                false,
                50,
                "CREATE TABLE Employees (id INTEGER PRIMARY KEY, name TEXT, Department TEXT);",
                "INSERT INTO Employees VALUES (1, 'Alice', 'Engineering'), (2, 'Bob', 'HR'), (3, 'Chau', 'Engineering'), (4, 'Dung', 'Finance');",
            ),
            (
                "postgres",
                "Public Test #1",
                "env_hr_pub_pg",
                true,
                50,
                "CREATE TABLE Employees (id INT PRIMARY KEY, name VARCHAR(100), Department VARCHAR(100));",
                "INSERT INTO Employees VALUES (1, 'Alice', 'Engineering'), (2, 'Bob', 'HR');",
            ),
            (
                "postgres",
                "Hidden Test #2 (Large Roster)",
                "env_hr_hid_pg",
                false,
                50,
                "CREATE TABLE Employees (id INT PRIMARY KEY, name VARCHAR(100), Department VARCHAR(100));",
                "INSERT INTO Employees VALUES (1, 'Alice', 'Engineering'), (2, 'Bob', 'HR'), (3, 'Chau', 'Engineering'), (4, 'Dung', 'Finance');",
            ),
            (
                "mysql",
                "Public Test #1",
                "env_hr_pub_mysql",
                true,
                50,
                "CREATE TABLE Employees (id INT PRIMARY KEY, name VARCHAR(100), Department VARCHAR(100));",
                "INSERT INTO Employees VALUES (1, 'Alice', 'Engineering'), (2, 'Bob', 'HR');",
            ),
            (
                "mysql",
                "Hidden Test #2 (Large Roster)",
                "env_hr_hid_mysql",
                false,
                50,
                "CREATE TABLE Employees (id INT PRIMARY KEY, name VARCHAR(100), Department VARCHAR(100));",
                "INSERT INTO Employees VALUES (1, 'Alice', 'Engineering'), (2, 'Bob', 'HR'), (3, 'Chau', 'Engineering'), (4, 'Dung', 'Finance');",
            ),
            (
                "mssql",
                "Public Test #1",
                "env_hr_pub_mssql",
                true,
                50,
                "CREATE TABLE [{namespace}].[Employees] (id INT PRIMARY KEY, name NVARCHAR(100), Department NVARCHAR(100));",
                "INSERT INTO [{namespace}].[Employees] VALUES (1, N'Alice', N'Engineering'), (2, N'Bob', N'HR');",
            ),
            (
                "mssql",
                "Hidden Test #2 (Large Roster)",
                "env_hr_hid_mssql",
                false,
                50,
                "CREATE TABLE [{namespace}].[Employees] (id INT PRIMARY KEY, name NVARCHAR(100), Department NVARCHAR(100));",
                "INSERT INTO [{namespace}].[Employees] VALUES (1, N'Alice', N'Engineering'), (2, N'Bob', N'HR'), (3, N'Chau', N'Engineering'), (4, N'Dung', N'Finance');",
            ),
        ];

        for (dialect, name, ns, is_pub, weight, ddl, seed) in hr_datasets {
            client
                .execute(
                    "INSERT INTO environment_datasets (environment_id, dialect, dataset_name, schema_namespace, is_public, weight_score, ddl_script, seed_script)
                     VALUES ($1, $2::text::sql_dialect, $3, $4, $5, $6, $7, $8)
                     ON CONFLICT (dialect, schema_namespace) DO NOTHING",
                    &[&hr_env_id, &dialect, &name, &ns, &is_pub, &weight, &ddl, &seed],
                )
                .await
                .map_err(|e| format!("Failed to seed HR dataset {ns}: {e}"))?;
        }

        let qlgv_datasets: [(&str, &str, &str, bool, i32, &str, &str); 8] = [
            (
                "sqlite",
                "Public Test #1",
                "env_qlgv_pub_sqlite",
                true,
                50,
                "CREATE TABLE LOP (MALOP TEXT PRIMARY KEY, TENLOP TEXT); CREATE TABLE HOCVIEN (MAHV TEXT PRIMARY KEY, HOTEN TEXT, MALOP TEXT, GPA REAL);",
                "INSERT INTO LOP VALUES ('K11', 'Khoa 11 CNTT'), ('K12', 'Khoa 12 HTTT'); INSERT INTO HOCVIEN VALUES ('K1101', 'Nguyen Van A', 'K11', 8.5), ('K1102', 'Tran Thi B', 'K11', 9.2), ('K1201', 'Le Van C', 'K12', 7.8);",
            ),
            (
                "sqlite",
                "Hidden Test #2 (Ties & Multi-Class)",
                "env_qlgv_hid_sqlite",
                false,
                50,
                "CREATE TABLE LOP (MALOP TEXT PRIMARY KEY, TENLOP TEXT); CREATE TABLE HOCVIEN (MAHV TEXT PRIMARY KEY, HOTEN TEXT, MALOP TEXT, GPA REAL);",
                "INSERT INTO LOP VALUES ('K11', 'Khoa 11 CNTT'), ('K12', 'Khoa 12 HTTT'), ('K13', 'Khoa 13 KHMT'); INSERT INTO HOCVIEN VALUES ('K1101', 'Nguyen Van A', 'K11', 8.5), ('K1102', 'Tran Thi B', 'K11', 9.2), ('K1201', 'Le Van C', 'K12', 7.8), ('K1301', 'Pham Minh D', 'K13', 9.5), ('K1302', 'Do Ngoc E', 'K13', 8.1);",
            ),
            (
                "postgres",
                "Public Test #1",
                "env_qlgv_pub_pg",
                true,
                50,
                "CREATE TABLE LOP (MALOP VARCHAR(10) PRIMARY KEY, TENLOP VARCHAR(100)); CREATE TABLE HOCVIEN (MAHV VARCHAR(10) PRIMARY KEY, HOTEN VARCHAR(100), MALOP VARCHAR(10), GPA NUMERIC(4,2));",
                "INSERT INTO LOP VALUES ('K11', 'Khoa 11 CNTT'), ('K12', 'Khoa 12 HTTT'); INSERT INTO HOCVIEN VALUES ('K1101', 'Nguyen Van A', 'K11', 8.50), ('K1102', 'Tran Thi B', 'K11', 9.20), ('K1201', 'Le Van C', 'K12', 7.80);",
            ),
            (
                "postgres",
                "Hidden Test #2 (Ties & Multi-Class)",
                "env_qlgv_hid_pg",
                false,
                50,
                "CREATE TABLE LOP (MALOP VARCHAR(10) PRIMARY KEY, TENLOP VARCHAR(100)); CREATE TABLE HOCVIEN (MAHV VARCHAR(10) PRIMARY KEY, HOTEN VARCHAR(100), MALOP VARCHAR(10), GPA NUMERIC(4,2));",
                "INSERT INTO LOP VALUES ('K11', 'Khoa 11 CNTT'), ('K12', 'Khoa 12 HTTT'), ('K13', 'Khoa 13 KHMT'); INSERT INTO HOCVIEN VALUES ('K1101', 'Nguyen Van A', 'K11', 8.50), ('K1102', 'Tran Thi B', 'K11', 9.20), ('K1201', 'Le Van C', 'K12', 7.80), ('K1301', 'Pham Minh D', 'K13', 9.50), ('K1302', 'Do Ngoc E', 'K13', 8.10);",
            ),
            (
                "mysql",
                "Public Test #1",
                "env_qlgv_pub_mysql",
                true,
                50,
                "CREATE TABLE LOP (MALOP VARCHAR(10) PRIMARY KEY, TENLOP VARCHAR(100)); CREATE TABLE HOCVIEN (MAHV VARCHAR(10) PRIMARY KEY, HOTEN VARCHAR(100), MALOP VARCHAR(10), GPA DECIMAL(4,2));",
                "INSERT INTO LOP VALUES ('K11', 'Khoa 11 CNTT'), ('K12', 'Khoa 12 HTTT'); INSERT INTO HOCVIEN VALUES ('K1101', 'Nguyen Van A', 'K11', 8.50), ('K1102', 'Tran Thi B', 'K11', 9.20), ('K1201', 'Le Van C', 'K12', 7.80);",
            ),
            (
                "mysql",
                "Hidden Test #2 (Ties & Multi-Class)",
                "env_qlgv_hid_mysql",
                false,
                50,
                "CREATE TABLE LOP (MALOP VARCHAR(10) PRIMARY KEY, TENLOP VARCHAR(100)); CREATE TABLE HOCVIEN (MAHV VARCHAR(10) PRIMARY KEY, HOTEN VARCHAR(100), MALOP VARCHAR(10), GPA DECIMAL(4,2));",
                "INSERT INTO LOP VALUES ('K11', 'Khoa 11 CNTT'), ('K12', 'Khoa 12 HTTT'), ('K13', 'Khoa 13 KHMT'); INSERT INTO HOCVIEN VALUES ('K1101', 'Nguyen Van A', 'K11', 8.50), ('K1102', 'Tran Thi B', 'K11', 9.20), ('K1201', 'Le Van C', 'K12', 7.80), ('K1301', 'Pham Minh D', 'K13', 9.50), ('K1302', 'Do Ngoc E', 'K13', 8.10);",
            ),
            (
                "mssql",
                "Public Test #1",
                "env_qlgv_pub_mssql",
                true,
                50,
                "CREATE TABLE [{namespace}].[LOP] (MALOP VARCHAR(10) PRIMARY KEY, TENLOP NVARCHAR(100)); CREATE TABLE [{namespace}].[HOCVIEN] (MAHV VARCHAR(10) PRIMARY KEY, HOTEN NVARCHAR(100), MALOP VARCHAR(10), GPA DECIMAL(4,2));",
                "INSERT INTO [{namespace}].[LOP] VALUES ('K11', N'Khoa 11 CNTT'), ('K12', N'Khoa 12 HTTT'); INSERT INTO [{namespace}].[HOCVIEN] VALUES ('K1101', N'Nguyen Van A', 'K11', 8.50), ('K1102', N'Tran Thi B', 'K11', 9.20), ('K1201', N'Le Van C', 'K12', 7.80);",
            ),
            (
                "mssql",
                "Hidden Test #2 (Ties & Multi-Class)",
                "env_qlgv_hid_mssql",
                false,
                50,
                "CREATE TABLE [{namespace}].[LOP] (MALOP VARCHAR(10) PRIMARY KEY, TENLOP NVARCHAR(100)); CREATE TABLE [{namespace}].[HOCVIEN] (MAHV VARCHAR(10) PRIMARY KEY, HOTEN NVARCHAR(100), MALOP VARCHAR(10), GPA DECIMAL(4,2));",
                "INSERT INTO [{namespace}].[LOP] VALUES ('K11', N'Khoa 11 CNTT'), ('K12', N'Khoa 12 HTTT'), ('K13', N'Khoa 13 KHMT'); INSERT INTO [{namespace}].[HOCVIEN] VALUES ('K1101', N'Nguyen Van A', 'K11', 8.50), ('K1102', N'Tran Thi B', 'K11', 9.20), ('K1201', N'Le Van C', 'K12', 7.80), ('K1301', N'Pham Minh D', 'K13', 9.50), ('K1302', N'Do Ngoc E', 'K13', 8.10);",
            ),
        ];

        for (dialect, name, ns, is_pub, weight, ddl, seed) in qlgv_datasets {
            client
                .execute(
                    "INSERT INTO environment_datasets (environment_id, dialect, dataset_name, schema_namespace, is_public, weight_score, ddl_script, seed_script)
                     VALUES ($1, $2::text::sql_dialect, $3, $4, $5, $6, $7, $8)
                     ON CONFLICT (dialect, schema_namespace) DO NOTHING",
                    &[&qlgv_env_id, &dialect, &name, &ns, &is_pub, &weight, &ddl, &seed],
                )
                .await
                .map_err(|e| format!("Failed to seed QLGV dataset {ns}: {e}"))?;
        }

        // 4. Seed tags
        for (slug, color) in [
            ("select-basics", "#2563EB"),
            ("group-by", "#0D9488"),
            ("join", "#7C3AED"),
            ("subquery", "#EA580C"),
        ] {
            let name = tag_display_name(slug);
            client
                .execute(
                    "INSERT INTO tags (slug, name, color_hex) VALUES ($1, $2, $3)
                     ON CONFLICT (slug) DO UPDATE SET name = EXCLUDED.name, color_hex = EXCLUDED.color_hex",
                    &[&slug, &name, &color],
                )
                .await
                .map_err(|e| format!("Failed to seed tag {slug}: {e}"))?;
        }

        // 5. Seed problems
        let hr_solution = serde_json::json!({
            "default": "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering' ORDER BY id ASC;"
        });
        client
            .execute(
                "INSERT INTO problems (code, slug, title, environment_id, difficulty, mode, statement_md, hint_md, strict_order, solution_queries, total_points, accepted_count, submission_count, is_visible, created_by)
                 VALUES ('QLGV00', 'engineering-staff-roster', 'Danh sách nhân viên phòng Engineering', $1, 'easy', 'query_only',
                         'Liệt kê `id`, `name`, `Department` của tất cả nhân viên thuộc phòng `Engineering`, sắp xếp theo `id` tăng dần.',
                         'Lọc dòng bằng `WHERE Department = ''Engineering''`.',
                         TRUE, $2, 100, 0, 0, TRUE, $3)
                 ON CONFLICT (slug) DO UPDATE SET solution_queries = EXCLUDED.solution_queries,
                     title = EXCLUDED.title, statement_md = EXCLUDED.statement_md, hint_md = EXCLUDED.hint_md",
                &[&hr_env_id, &Json(&hr_solution), &admin_id],
            )
            .await
            .map_err(|e| format!("Failed to seed engineering-staff-roster problem: {e}"))?;

        let qlgv01_solution = serde_json::json!({
            "default": "SELECT h.MALOP, h.MAHV, h.HOTEN, h.GPA FROM HOCVIEN h WHERE h.GPA = (SELECT MAX(h2.GPA) FROM HOCVIEN h2 WHERE h2.MALOP = h.MALOP) ORDER BY h.MALOP ASC;"
        });
        client
            .execute(
                "INSERT INTO problems (code, slug, title, environment_id, difficulty, mode, statement_md, hint_md, strict_order, solution_queries, total_points, accepted_count, submission_count, is_visible, created_by)
                 VALUES ('QLGV01', 'student-highest-gpa-by-class', 'Học viên có GPA cao nhất mỗi lớp', $1, 'medium', 'query_only',
                         'Với mỗi lớp (`MALOP`), tìm học viên có `GPA` cao nhất. Kết quả gồm `MALOP`, `MAHV`, `HOTEN`, `GPA`, sắp xếp theo `MALOP` tăng dần.',
                         'So sánh từng dòng với `SELECT MAX(GPA)` của cùng `MALOP` (correlated subquery).',
                         TRUE, $2, 100, 0, 0, TRUE, $3)
                 ON CONFLICT (slug) DO UPDATE SET solution_queries = EXCLUDED.solution_queries,
                     title = EXCLUDED.title, statement_md = EXCLUDED.statement_md, hint_md = EXCLUDED.hint_md",
                &[&qlgv_env_id, &Json(&qlgv01_solution), &admin_id],
            )
            .await
            .map_err(|e| format!("Failed to seed student-highest-gpa-by-class problem: {e}"))?;

        let qlgv02_solution = serde_json::json!({
            "default": "SELECT h.MAHV, h.HOTEN, l.TENLOP, h.GPA FROM HOCVIEN h JOIN LOP l ON h.MALOP = l.MALOP WHERE h.GPA >= 8.0 ORDER BY h.GPA DESC, h.MAHV ASC;"
        });
        client
            .execute(
                "INSERT INTO problems (code, slug, title, environment_id, difficulty, mode, statement_md, hint_md, strict_order, solution_queries, total_points, accepted_count, submission_count, is_visible, created_by)
                 VALUES ('QLGV02', 'high-gpa-students', 'Học viên giỏi (GPA >= 8.0)', $1, 'easy', 'query_only',
                         'Liệt kê `MAHV`, `HOTEN`, `TENLOP`, `GPA` của các học viên có `GPA >= 8.0`, sắp xếp theo `GPA` giảm dần, rồi theo `MAHV` tăng dần.',
                         '`JOIN` bảng `HOCVIEN` với `LOP` theo `MALOP`.',
                         TRUE, $2, 100, 0, 0, TRUE, $3)
                 ON CONFLICT (slug) DO UPDATE SET solution_queries = EXCLUDED.solution_queries,
                     title = EXCLUDED.title, statement_md = EXCLUDED.statement_md, hint_md = EXCLUDED.hint_md",
                &[&qlgv_env_id, &Json(&qlgv02_solution), &admin_id],
            )
            .await
            .map_err(|e| format!("Failed to seed high-gpa-students problem: {e}"))?;

        // Attach tags idempotently
        client
            .execute(
                "INSERT INTO problem_tags (problem_id, tag_id)
                 SELECT p.id, t.id FROM problems p, tags t
                 WHERE (p.slug = 'engineering-staff-roster' AND t.slug = 'select-basics')
                    OR (p.slug = 'student-highest-gpa-by-class' AND t.slug IN ('group-by', 'subquery'))
                    OR (p.slug = 'high-gpa-students' AND t.slug IN ('join', 'select-basics'))
                 ON CONFLICT DO NOTHING",
                &[],
            )
            .await
            .map_err(|e| format!("Failed to seed problem_tags: {e}"))?;

        // 6. Seed class + members
        client
            .execute(
                "INSERT INTO classes (code, invite_code, name, semester, instructor_id)
                 VALUES ('IT004.O21.1', UPPER(SUBSTRING(MD5(random()::text) FROM 1 FOR 8)), 'Co So Du Lieu (Database Systems)', 'HK1-2026', $1)
                 ON CONFLICT (code) DO NOTHING",
                &[&subadmin_id],
            )
            .await
            .map_err(|e| format!("Failed to seed class: {e}"))?;

        client
            .execute(
                "INSERT INTO class_members (class_id, user_id)
                 SELECT c.id, u.id FROM classes c, users u
                 WHERE c.code = 'IT004.O21.1' AND u.username IN ('student_baryuh', 'student_mai')
                 ON CONFLICT DO NOTHING",
                &[],
            )
            .await
            .map_err(|e| format!("Failed to seed class_members: {e}"))?;

        let existing_assignments: i64 = client
            .query_one(
                "SELECT COUNT(*) FROM class_assignments ca
                 JOIN classes c ON c.id = ca.class_id
                 WHERE c.code = 'IT004.O21.1'",
                &[],
            )
            .await
            .map_err(|e| format!("Failed to check seeded class assignments: {e}"))?
            .get(0);

        if existing_assignments == 0 {
            let assignment_id: Option<i64> = client
                .query_opt(
                    "INSERT INTO class_assignments (class_id, title, description_md, deadline, allow_late, late_penalty_pct, created_by)
                     SELECT c.id, 'Lab 01 - SQL Query Foundations',
                            'Hoan thanh cac cau truy van co ban va ket noi bang.',
                            NOW() + INTERVAL '7 days', TRUE, 20, $1
                     FROM classes c WHERE c.code = 'IT004.O21.1'
                     RETURNING id",
                    &[&subadmin_id],
                )
                .await
                .map_err(|e| format!("Failed to seed class assignment: {e}"))?
                .map(|r| r.get(0));

            if let Some(aid) = assignment_id {
                client
                    .execute(
                        "INSERT INTO assignment_problems (assignment_id, problem_id, sort_order, points)
                         SELECT $1, id, ROW_NUMBER() OVER (ORDER BY id), 100
                         FROM problems
                         WHERE slug IN ('engineering-staff-roster', 'student-highest-gpa-by-class', 'high-gpa-students')
                         ON CONFLICT DO NOTHING",
                        &[&aid],
                    )
                    .await
                    .map_err(|e| format!("Failed to seed assignment problems: {e}"))?;
            }
        }

        // 7. Seed default contest + problems + standing
        client
            .execute(
                "INSERT INTO contests (slug, title, description_md, rule_type, start_time, end_time, freeze_time, penalty_minutes, is_published, created_by)
                 VALUES ('fulgor-national-sql-cup-2026', 'Fulgor National SQL Grand Prix 2026',
                         'University SQL Competition powered by Fulgor Engine',
                         'icpc', NOW() - INTERVAL '2 hours', NOW() + INTERVAL '1 hour', NOW() - INTERVAL '15 minutes',
                         20, TRUE, $1)
                 ON CONFLICT (slug) DO NOTHING",
                &[&subadmin_id],
            )
            .await
            .map_err(|e| format!("Failed to seed contest: {e}"))?;

        let contest_id: i64 = client
            .query_one(
                "SELECT id FROM contests WHERE slug = 'fulgor-national-sql-cup-2026'",
                &[],
            )
            .await
            .map_err(|e| format!("Failed to resolve contest id: {e}"))?
            .get(0);

        client
            .execute(
                "INSERT INTO contest_problems (contest_id, problem_id, display_label, points, sort_order)
                 SELECT $1, id, 'A', 100, 1 FROM problems WHERE slug = 'engineering-staff-roster'
                 ON CONFLICT DO NOTHING",
                &[&contest_id],
            )
            .await
            .map_err(|e| format!("Failed to link contest problem A: {e}"))?;

        client
            .execute(
                "INSERT INTO contest_problems (contest_id, problem_id, display_label, points, sort_order)
                 SELECT $1, id, 'B', 100, 2 FROM problems WHERE slug = 'student-highest-gpa-by-class'
                 ON CONFLICT DO NOTHING",
                &[&contest_id],
            )
            .await
            .map_err(|e| format!("Failed to link contest problem B: {e}"))?;

        let seeded_breakdown = serde_json::json!({
            "A": {
                "status": "accepted",
                "attempts": 1,
                "penalty_minutes": 15,
                "score": 100,
                "solved_time_sec": 900,
                "is_first_to_solve": true,
                "frozen_attempts": null,
                "submitted_after_freeze": false
            },
            "B": {
                "status": "accepted",
                "attempts": 2,
                "penalty_minutes": 45,
                "score": 100,
                "solved_time_sec": 2700,
                "is_first_to_solve": null,
                "frozen_attempts": 1,
                "submitted_after_freeze": true
            }
        });

        client
            .execute(
                "INSERT INTO contest_standings (contest_id, user_id, total_score, total_penalty_sec, problem_breakdown)
                 VALUES ($1, $2, 2, 3600, $3)
                 ON CONFLICT (contest_id, user_id) DO NOTHING",
                &[&contest_id, &student_id, &Json(&seeded_breakdown)],
            )
            .await
            .map_err(|e| format!("Failed to seed initial contest standing: {e}"))?;

        Ok(())
    }

    /// Upserts the environments, datasets and problems of `problem-bank/` in one transaction.
    ///
    /// Datasets dropped from the bank are deleted; problems dropped from the bank are hidden rather
    /// than deleted so their submissions stay readable. Problems that teachers wrote on a bank
    /// environment (`bank_managed = FALSE`) are left alone.
    pub async fn sync_problem_bank(&self, bank: &ProblemBank) -> Result<(), String> {
        let fail =
            |what: &str, e: tokio_postgres::Error| format!("Problem bank sync ({what}): {e}");
        let mut client = self.client().await?;
        let tx = client.transaction().await.map_err(|e| fail("begin", e))?;

        let admin_id: Option<i64> = tx
            .query_opt("SELECT id FROM users WHERE username = 'admin'", &[])
            .await
            .map_err(|e| fail("admin id", e))?
            .map(|r| r.get(0));
        let dialect = BANK_DIALECT.as_str();
        let namespace_like = format!("{BANK_NAMESPACE_PREFIX}%").replace('_', "!_");

        let mut env_ids: HashMap<&str, i64> = HashMap::new();
        for env in &bank.environments {
            let env_id: i64 = tx
                .query_one(
                    "INSERT INTO db_environments (slug, name, description_md, allowed_tables, schema_metadata, created_by, is_public)
                     VALUES ($1, $2, $3, $4, $5, $6, TRUE)
                     ON CONFLICT (slug) DO UPDATE SET
                         name = EXCLUDED.name,
                         description_md = EXCLUDED.description_md,
                         allowed_tables = EXCLUDED.allowed_tables,
                         schema_metadata = EXCLUDED.schema_metadata,
                         updated_at = NOW()
                     RETURNING id",
                    &[
                        &env.slug,
                        &env.name,
                        &env.description_md,
                        &env.tables,
                        &Json(&env.schema_metadata),
                        &admin_id,
                    ],
                )
                .await
                .map_err(|e| fail(&env.slug, e))?
                .get(0);

            let mut namespaces: Vec<String> = Vec::new();
            for ds in &env.datasets {
                tx.execute(
                    "INSERT INTO environment_datasets (environment_id, dialect, dataset_name, schema_namespace, is_public, weight_score, ddl_script, seed_script)
                     VALUES ($1, $2::text::sql_dialect, $3, $4, $5, $6, $7, $8)
                     ON CONFLICT (dialect, schema_namespace) DO UPDATE SET
                         environment_id = EXCLUDED.environment_id,
                         dataset_name = EXCLUDED.dataset_name,
                         is_public = EXCLUDED.is_public,
                         weight_score = EXCLUDED.weight_score,
                         ddl_script = EXCLUDED.ddl_script,
                         seed_script = EXCLUDED.seed_script",
                    &[
                        &env_id,
                        &dialect,
                        &ds.name,
                        &ds.schema_namespace,
                        &ds.is_public,
                        &ds.weight_score,
                        &ds.ddl_script,
                        &ds.seed_script,
                    ],
                )
                .await
                .map_err(|e| fail(&ds.schema_namespace, e))?;
                namespaces.push(ds.schema_namespace.clone());
            }
            tx.execute(
                "DELETE FROM environment_datasets
                 WHERE environment_id = $1 AND schema_namespace LIKE $2 ESCAPE '!'
                   AND NOT (schema_namespace = ANY($3))",
                &[&env_id, &namespace_like, &namespaces],
            )
            .await
            .map_err(|e| fail("prune datasets", e))?;
            env_ids.insert(env.slug.as_str(), env_id);
        }

        for problem in &bank.problems {
            let env_id = env_ids
                .get(problem.environment.as_str())
                .copied()
                .ok_or_else(|| {
                    format!(
                        "Problem bank sync: unknown environment '{}'",
                        problem.environment
                    )
                })?;
            let solution = Json(problem.solution_queries());
            let verification = problem.verification_queries().map(Json);
            let problem_id: i64 = tx
                .query_one(
                    "INSERT INTO problems (code, slug, title, environment_id, difficulty, mode, statement_md,
                                           strict_order, case_sensitive_cols, float_epsilon, time_limit_ms,
                                           forbidden_ast_keywords, solution_queries, verification_queries, is_visible, created_by, bank_managed)
                     VALUES ($1, $2, $3, $4, $5::text::problem_difficulty, $6::text::problem_mode, $7,
                             $8, FALSE, $9, $10, $11, $12, $13, TRUE, $14, TRUE)
                     ON CONFLICT (slug) DO UPDATE SET
                         code = EXCLUDED.code,
                         title = EXCLUDED.title,
                         environment_id = EXCLUDED.environment_id,
                         difficulty = EXCLUDED.difficulty,
                         mode = EXCLUDED.mode,
                         statement_md = EXCLUDED.statement_md,
                         strict_order = EXCLUDED.strict_order,
                         case_sensitive_cols = EXCLUDED.case_sensitive_cols,
                         float_epsilon = EXCLUDED.float_epsilon,
                         time_limit_ms = EXCLUDED.time_limit_ms,
                         forbidden_ast_keywords = EXCLUDED.forbidden_ast_keywords,
                         solution_queries = EXCLUDED.solution_queries,
                         verification_queries = EXCLUDED.verification_queries,
                         is_visible = TRUE,
                         bank_managed = TRUE,
                         updated_at = NOW()
                     RETURNING id",
                    &[
                        &problem.code,
                        &problem.slug,
                        &problem.title,
                        &env_id,
                        &problem.difficulty,
                        &problem.mode_db_value(),
                        &problem.statement_md,
                        &problem.strict_order,
                        &problem.float_epsilon,
                        &problem.time_limit_ms,
                        &problem.forbidden,
                        &solution,
                        &verification,
                        &admin_id,
                    ],
                )
                .await
                .map_err(|e| fail(&problem.slug, e))?
                .get(0);

            tx.execute(
                "DELETE FROM problem_tags WHERE problem_id = $1",
                &[&problem_id],
            )
            .await
            .map_err(|e| fail("clear tags", e))?;
            for tag in &problem.tags {
                let name = tag_display_name(tag);
                // Tên tag lấy từ tag_display_name, cập nhật lại mỗi lần nạp để đổi tên chỉ cần sửa một chỗ.
                tx.execute(
                    "INSERT INTO tags (slug, name) VALUES ($1, $2)
                     ON CONFLICT (slug) DO UPDATE SET name = EXCLUDED.name",
                    &[tag, &name],
                )
                .await
                .map_err(|e| fail(tag, e))?;
                tx.execute(
                    "INSERT INTO problem_tags (problem_id, tag_id)
                     SELECT $1, id FROM tags WHERE slug = $2
                     ON CONFLICT DO NOTHING",
                    &[&problem_id, tag],
                )
                .await
                .map_err(|e| fail(tag, e))?;
            }
        }

        let bank_env_ids: Vec<i64> = env_ids.values().copied().collect();
        let bank_slugs: Vec<&str> = bank.problems.iter().map(|p| p.slug.as_str()).collect();
        tx.execute(
            "UPDATE problems SET is_visible = FALSE, updated_at = NOW()
             WHERE bank_managed AND environment_id = ANY($1) AND NOT (slug = ANY($2)) AND is_visible",
            &[&bank_env_ids, &bank_slugs],
        )
        .await
        .map_err(|e| fail("hide removed problems", e))?;

        tx.commit().await.map_err(|e| fail("commit", e))
    }

    // -------------------------------------------------------------------------
    // Users & Role Audit
    // -------------------------------------------------------------------------

    pub async fn find_user_by_username(
        &self,
        username: &str,
    ) -> Result<Option<UserRecord>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id, username, email, student_code, full_name, organization, password_hash,
                        role::text, promoted_by, promoted_at, rating, max_rating, solved_count,
                        submission_count, is_active, created_at, updated_at
                 FROM users WHERE LOWER(username) = LOWER($1)",
                &[&username],
            )
            .await
            .map_err(|e| format!("Query find_user_by_username failed: {e}"))?;

        Ok(row.as_ref().map(row_to_user))
    }

    pub async fn find_user_by_id(&self, id: i64) -> Result<Option<UserRecord>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id, username, email, student_code, full_name, organization, password_hash,
                        role::text, promoted_by, promoted_at, rating, max_rating, solved_count,
                        submission_count, is_active, created_at, updated_at
                 FROM users WHERE id = $1",
                &[&id],
            )
            .await
            .map_err(|e| format!("Query find_user_by_id failed: {e}"))?;

        Ok(row.as_ref().map(row_to_user))
    }

    pub async fn create_user(
        &self,
        username: &str,
        email: &str,
        password_hash: &str,
        full_name: &str,
        student_code: Option<&str>,
    ) -> Result<UserRecord, CreateUserError> {
        let client = self.client().await.map_err(CreateUserError::Database)?;
        let row = client
            .query_one(
                "INSERT INTO users (username, email, student_code, full_name, password_hash, role)
                 VALUES ($1, $2, $3, $4, $5, 'member')
                 RETURNING id, username, email, student_code, full_name, organization, password_hash,
                           role::text, promoted_by, promoted_at, rating, max_rating, solved_count,
                           submission_count, is_active, created_at, updated_at",
                &[&username, &email, &student_code, &full_name, &password_hash],
            )
            .await
            .map_err(|e| {
                if let Some(db_error) = e.as_db_error() {
                    if db_error.code() == &tokio_postgres::error::SqlState::UNIQUE_VIOLATION {
                        match db_error.constraint() {
                            Some("users_username_key" | "users_username_lower_unique") => return CreateUserError::UsernameTaken,
                            Some("users_email_key" | "users_email_lower_unique") => return CreateUserError::EmailTaken,
                            Some("users_student_code_key") => return CreateUserError::StudentCodeTaken,
                            _ => {}
                        }
                    }
                }
                CreateUserError::Database(format!("Failed to create user: {e}"))
            })?;

        Ok(row_to_user(&row))
    }

    pub async fn list_users(
        &self,
        search: Option<&str>,
        role: Option<&str>,
    ) -> Result<Vec<UserRecord>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT id, username, email, student_code, full_name, organization, password_hash,
                        role::text, promoted_by, promoted_at, rating, max_rating, solved_count,
                        submission_count, is_active, created_at, updated_at
                 FROM users
                 WHERE ($1::text IS NULL OR LOWER(role::text) = LOWER($1))
                   AND ($2::text IS NULL OR LOWER(username) LIKE '%' || LOWER($2) || '%'
                        OR LOWER(full_name) LIKE '%' || LOWER($2) || '%'
                        OR LOWER(email) LIKE '%' || LOWER($2) || '%')
                 ORDER BY id ASC",
                &[&role, &search],
            )
            .await
            .map_err(|e| format!("Query list_users failed: {e}"))?;

        Ok(rows.iter().map(row_to_user).collect())
    }

    pub async fn update_user_role(
        &self,
        target_user_id: i64,
        actor_admin_id: i64,
        new_role: UserRole,
        reason: Option<&str>,
    ) -> Result<Option<(UserRole, UserRole)>, String> {
        let mut client = self.client().await?;
        let tx = client
            .transaction()
            .await
            .map_err(|e| format!("Failed to start role transaction: {e}"))?;

        let existing = tx
            .query_opt(
                "SELECT role::text FROM users WHERE id = $1 FOR UPDATE",
                &[&target_user_id],
            )
            .await
            .map_err(|e| format!("Failed to lock target user: {e}"))?;

        let Some(row) = existing else {
            return Ok(None);
        };
        let old_role = parse_role(row.get::<_, &str>(0));
        let new_role_str = new_role.as_str();

        tx.execute(
            "UPDATE users
             SET role = $1::text::user_role, promoted_by = $2, promoted_at = NOW(), updated_at = NOW()
             WHERE id = $3",
            &[&new_role_str, &actor_admin_id, &target_user_id],
        )
        .await
        .map_err(|e| format!("Failed to update user role: {e}"))?;

        let old_role_str = old_role.as_str();
        tx.execute(
            "INSERT INTO role_audit_logs (target_user_id, actor_admin_id, old_role, new_role, reason)
             VALUES ($1, $2, $3::text::user_role, $4::text::user_role, $5)",
            &[
                &target_user_id,
                &actor_admin_id,
                &old_role_str,
                &new_role_str,
                &reason,
            ],
        )
        .await
        .map_err(|e| format!("Failed to insert role audit log: {e}"))?;

        tx.commit()
            .await
            .map_err(|e| format!("Failed to commit role update: {e}"))?;

        Ok(Some((old_role, new_role)))
    }

    pub async fn list_audit_logs(&self) -> Result<Vec<RoleAuditLog>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT id, target_user_id, actor_admin_id, old_role::text, new_role::text, reason, created_at
                 FROM role_audit_logs ORDER BY created_at DESC LIMIT 200",
                &[],
            )
            .await
            .map_err(|e| format!("Failed to list role audit logs: {e}"))?;

        Ok(rows
            .into_iter()
            .map(|r| RoleAuditLog {
                id: r.get(0),
                target_user_id: r.get(1),
                actor_admin_id: r.get(2),
                old_role: parse_role(r.get::<_, &str>(3)),
                new_role: parse_role(r.get::<_, &str>(4)),
                reason: r.get(5),
                created_at: r.get(6),
            })
            .collect())
    }

    // -------------------------------------------------------------------------
    // Environments, Datasets & Problems
    // -------------------------------------------------------------------------

    /// `slug -> name` of every environment (used to group problems in the problem list).
    pub async fn environment_names(&self) -> Result<HashMap<String, String>, String> {
        let client = self.client().await?;
        let rows = client
            .query("SELECT slug, name FROM db_environments", &[])
            .await
            .map_err(|e| format!("Query environment_names failed: {e}"))?;
        Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
    }

    pub async fn get_environment_by_slug(
        &self,
        slug: &str,
    ) -> Result<Option<EnvironmentRecord>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id, slug, name, description_md, allowed_tables, schema_metadata,
                        created_by, schema_sql, data_sql, constraints_sql, hidden_patches
                 FROM db_environments WHERE slug = $1",
                &[&slug],
            )
            .await
            .map_err(|e| format!("Query get_environment_by_slug failed: {e}"))?;

        Ok(row.map(|r| {
            let patches_json: JsonValue = r.get(10);
            let hidden_patches =
                serde_json::from_value::<Vec<HiddenPatchDto>>(patches_json).unwrap_or_default();
            EnvironmentRecord {
                id: r.get(0),
                slug: r.get(1),
                name: r.get(2),
                description_md: r.get(3),
                allowed_tables: r.get(4),
                schema_metadata: r.get(5),
                created_by: r.get(6),
                schema_sql: r.get(7),
                data_sql: r.get(8),
                constraints_sql: r.get(9),
                hidden_patches,
            }
        }))
    }

    pub async fn get_environment_for_editor(
        &self,
        slug: &str,
    ) -> Result<Option<EnvironmentEditorDto>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT e.id, e.slug, e.name, COALESCE(e.description_md, ''),
                        COALESCE(e.schema_sql, ''), COALESCE(e.data_sql, ''),
                        e.constraints_sql, e.hidden_patches, e.created_by,
                        EXISTS (
                            SELECT 1 FROM environment_datasets ed
                            WHERE ed.environment_id = e.id
                              AND ed.schema_namespace LIKE 'bank!_%' ESCAPE '!'
                        ) AS is_bank,
                        EXISTS (
                            SELECT 1 FROM environment_datasets ed
                            WHERE ed.environment_id = e.id
                              AND ed.schema_namespace LIKE 'custom!_%' ESCAPE '!'
                        ) AS is_custom
                 FROM db_environments e
                 WHERE e.slug = $1",
                &[&slug],
            )
            .await
            .map_err(|e| format!("Query get_environment_for_editor failed: {e}"))?;

        Ok(row.map(|r| {
            let patches_json: JsonValue = r.get(7);
            let hidden_patches =
                serde_json::from_value::<Vec<HiddenPatchDto>>(patches_json).unwrap_or_default();
            EnvironmentEditorDto {
                id: r.get(0),
                slug: r.get(1),
                name: r.get(2),
                description_md: r.get(3),
                schema_sql: r.get(4),
                data_sql: r.get(5),
                constraints_sql: r.get(6),
                hidden_patches,
                created_by: r.get(8),
                is_bank: r.get(9),
                is_custom: r.get(10),
            }
        }))
    }

    pub async fn get_datasets_for_environment(
        &self,
        environment_id: i64,
        dialect: Dialect,
    ) -> Result<Vec<ProblemDatasetRecord>, String> {
        let client = self.client().await?;
        let dialect_str = dialect.as_str();
        let rows = client
            .query(
                "SELECT id, environment_id, dialect::text, dataset_name, schema_namespace,
                        is_public, weight_score, ddl_script, seed_script
                 FROM environment_datasets
                 WHERE environment_id = $1 AND dialect::text = $2
                 ORDER BY is_public DESC, id ASC",
                &[&environment_id, &dialect_str],
            )
            .await
            .map_err(|e| format!("Query get_datasets_for_environment failed: {e}"))?;

        Ok(rows
            .into_iter()
            .filter_map(|r| {
                let d_str: String = r.get(2);
                let d = d_str.parse::<Dialect>().ok()?;
                Some(ProblemDatasetRecord {
                    id: r.get(0),
                    environment_id: r.get(1),
                    dialect: d,
                    dataset_name: r.get(3),
                    schema_namespace: r.get(4),
                    is_public: r.get(5),
                    weight_score: r.get(6),
                    ddl_script: r.get(7),
                    seed_script: r.get(8),
                })
            })
            .collect())
    }

    /// `(environment_id, dialect)` pairs that have at least one dataset.
    pub async fn list_environment_dialects(&self) -> Result<Vec<(i64, Dialect)>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT DISTINCT environment_id, dialect::text FROM environment_datasets",
                &[],
            )
            .await
            .map_err(|e| format!("Query list_environment_dialects failed: {e}"))?;
        Ok(rows
            .iter()
            .filter_map(|r| {
                let dialect: String = r.get(1);
                dialect.parse::<Dialect>().ok().map(|d| (r.get(0), d))
            })
            .collect())
    }

    pub async fn list_bank_problem_ids(&self) -> Result<HashSet<i64>, String> {
        let client = self.client().await?;
        let rows = client
            .query("SELECT id FROM problems WHERE bank_managed", &[])
            .await
            .map_err(|e| format!("Query list_bank_problem_ids failed: {e}"))?;
        Ok(rows.into_iter().map(|r| r.get(0)).collect())
    }

    pub async fn list_environments(&self) -> Result<Vec<EnvironmentSummaryDto>, String> {
        let client = self.client().await?;
        let env_rows = client
            .query(
                "SELECT e.id, e.slug, e.name, e.description_md, e.allowed_tables,
                        EXISTS (
                            SELECT 1 FROM environment_datasets ed
                            WHERE ed.environment_id = e.id
                              AND ed.schema_namespace LIKE 'bank!_%' ESCAPE '!'
                        ) AS is_bank,
                        EXISTS (
                            SELECT 1 FROM environment_datasets ed
                            WHERE ed.environment_id = e.id
                              AND ed.schema_namespace LIKE 'custom!_%' ESCAPE '!'
                        ) AS is_custom,
                        e.created_by
                 FROM db_environments e
                 ORDER BY e.id ASC",
                &[],
            )
            .await
            .map_err(|e| format!("Query list_environments failed: {e}"))?;

        let ds_rows = client
            .query(
                "SELECT id, environment_id, dataset_name, is_public, weight_score
                 FROM environment_datasets
                 WHERE dialect = 'mssql'::sql_dialect
                 ORDER BY is_public DESC, id ASC",
                &[],
            )
            .await
            .map_err(|e| format!("Query list_environments datasets failed: {e}"))?;

        let mut ds_map: HashMap<i64, Vec<DatasetSummaryDto>> = HashMap::new();
        for r in ds_rows {
            let env_id: i64 = r.get(1);
            ds_map.entry(env_id).or_default().push(DatasetSummaryDto {
                id: r.get(0),
                dataset_name: r.get(2),
                is_public: r.get(3),
                weight_score: r.get(4),
            });
        }

        Ok(env_rows
            .into_iter()
            .map(|r| {
                let id: i64 = r.get(0);
                let datasets = ds_map.remove(&id).unwrap_or_default();
                let dataset_count = datasets.len();
                EnvironmentSummaryDto {
                    id,
                    slug: r.get(1),
                    name: r.get(2),
                    description_md: r.get(3),
                    allowed_tables: r.get(4),
                    is_bank: r.get(5),
                    is_custom: r.get(6),
                    created_by: r.get(7),
                    dataset_count,
                    datasets,
                    affected_problems: Vec::new(),
                }
            })
            .collect())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn save_custom_environment(
        &self,
        env: &BankEnvironment,
        schema_sql: &str,
        data_sql: &str,
        constraints_sql: Option<&str>,
        hidden_patches: &[HiddenPatchDto],
        actor_id: i64,
        actor_role: UserRole,
        allow_update: bool,
    ) -> Result<Result<EnvironmentSummaryDto, (u16, &'static str, String)>, String> {
        let mut client = self.client().await?;
        let tx = client
            .transaction()
            .await
            .map_err(|e| format!("Failed to begin environment transaction: {e}"))?;

        let existing = tx
            .query_opt(
                "SELECT e.id, e.created_by,
                        EXISTS (
                            SELECT 1 FROM environment_datasets ed
                            WHERE ed.environment_id = e.id
                              AND ed.schema_namespace LIKE 'bank!_%' ESCAPE '!'
                        ) AS is_bank
                 FROM db_environments e
                 WHERE e.slug = $1",
                &[&env.slug],
            )
            .await
            .map_err(|e| format!("Failed to check environment '{}': {e}", env.slug))?;

        if let Some(ref row) = existing {
            let is_bank: bool = row.get(2);
            if is_bank {
                return Ok(Err((
                    409,
                    "BANK_ENVIRONMENT_PROTECTED",
                    format!(
                        "Môi trường '{}' thuộc ngân hàng đề (problem-bank/); không thể chỉnh sửa từ giao diện.",
                        env.slug
                    ),
                )));
            }
            if !allow_update {
                return Ok(Err((
                    409,
                    "ENVIRONMENT_SLUG_EXISTS",
                    format!(
                        "Slug môi trường '{}' đã tồn tại; hãy chọn slug khác hoặc bấm Sửa ở môi trường đã có.",
                        env.slug
                    ),
                )));
            }
            let owner_id: Option<i64> = row.get(1);
            if !actor_role.is_admin() && owner_id != Some(actor_id) {
                return Ok(Err((
                    403,
                    "FORBIDDEN",
                    "Chỉ người tạo môi trường hoặc quản trị viên mới được sửa môi trường này."
                        .to_string(),
                )));
            }
        } else if allow_update {
            return Ok(Err((
                404,
                "ENVIRONMENT_NOT_FOUND",
                format!("Không tìm thấy môi trường '{}'.", env.slug),
            )));
        }

        let patches_json = serde_json::to_value(hidden_patches)
            .map_err(|e| format!("Failed to serialize hidden_patches: {e}"))?;

        let (env_id, owner_id): (i64, Option<i64>) = if let Some(row) = existing {
            let existing_id: i64 = row.get(0);
            let row_out = tx
                .query_one(
                    "UPDATE db_environments
                     SET name = $1,
                         description_md = $2,
                         allowed_tables = $3,
                         schema_metadata = $4,
                         schema_sql = $5,
                         data_sql = $6,
                         constraints_sql = $7,
                         hidden_patches = $8,
                         updated_at = NOW()
                     WHERE id = $9
                     RETURNING id, created_by",
                    &[
                        &env.name,
                        &env.description_md,
                        &env.tables,
                        &Json(&env.schema_metadata),
                        &schema_sql,
                        &data_sql,
                        &constraints_sql,
                        &patches_json,
                        &existing_id,
                    ],
                )
                .await
                .map_err(|e| format!("Failed to update environment '{}': {e}", env.slug))?;
            (row_out.get(0), row_out.get(1))
        } else {
            let row_out = tx
                .query_one(
                    "INSERT INTO db_environments (
                         slug, name, description_md, allowed_tables, schema_metadata,
                         created_by, is_public, schema_sql, data_sql, constraints_sql, hidden_patches
                     )
                     VALUES ($1, $2, $3, $4, $5, $6, TRUE, $7, $8, $9, $10)
                     RETURNING id, created_by",
                    &[
                        &env.slug,
                        &env.name,
                        &env.description_md,
                        &env.tables,
                        &Json(&env.schema_metadata),
                        &actor_id,
                        &schema_sql,
                        &data_sql,
                        &constraints_sql,
                        &patches_json,
                    ],
                )
                .await
                .map_err(|e| format!("Failed to save environment '{}': {e}", env.slug))?;
            (row_out.get(0), row_out.get(1))
        };

        let dialect = BANK_DIALECT.as_str();
        let mut datasets = Vec::with_capacity(env.datasets.len());
        let mut kept_namespaces = Vec::with_capacity(env.datasets.len());
        for ds in &env.datasets {
            let ds_id: i64 = tx
                .query_one(
                    "INSERT INTO environment_datasets (
                         environment_id, dialect, dataset_name, schema_namespace,
                         is_public, weight_score, ddl_script, seed_script
                     )
                     VALUES ($1, $2::text::sql_dialect, $3, $4, $5, $6, $7, $8)
                     ON CONFLICT (dialect, schema_namespace) DO UPDATE SET
                         environment_id = EXCLUDED.environment_id,
                         dataset_name = EXCLUDED.dataset_name,
                         is_public = EXCLUDED.is_public,
                         weight_score = EXCLUDED.weight_score,
                         ddl_script = EXCLUDED.ddl_script,
                         seed_script = EXCLUDED.seed_script
                     RETURNING id",
                    &[
                        &env_id,
                        &dialect,
                        &ds.name,
                        &ds.schema_namespace,
                        &ds.is_public,
                        &ds.weight_score,
                        &ds.ddl_script,
                        &ds.seed_script,
                    ],
                )
                .await
                .map_err(|e| format!("Failed to upsert dataset '{}': {e}", ds.name))?
                .get(0);
            kept_namespaces.push(ds.schema_namespace.clone());
            datasets.push(DatasetSummaryDto {
                id: ds_id,
                dataset_name: ds.name.clone(),
                is_public: ds.is_public,
                weight_score: ds.weight_score,
            });
        }

        tx.execute(
            "DELETE FROM environment_datasets
             WHERE environment_id = $1
               AND schema_namespace LIKE 'custom!_%' ESCAPE '!'
               AND NOT (schema_namespace = ANY($2))",
            &[&env_id, &kept_namespaces],
        )
        .await
        .map_err(|e| format!("Failed to prune removed custom datasets: {e}"))?;

        tx.commit()
            .await
            .map_err(|e| format!("Failed to commit environment transaction: {e}"))?;

        let dataset_count = datasets.len();
        Ok(Ok(EnvironmentSummaryDto {
            id: env_id,
            slug: env.slug.clone(),
            name: env.name.clone(),
            description_md: Some(env.description_md.clone()),
            allowed_tables: env.tables.clone(),
            is_bank: false,
            is_custom: true,
            created_by: owner_id,
            dataset_count,
            datasets,
            affected_problems: Vec::new(),
        }))
    }

    pub async fn get_problem_for_editor(
        &self,
        slug: &str,
    ) -> Result<Option<ProblemEditorDto>, String> {
        let Some(p) = self.get_problem_by_slug(slug).await? else {
            return Ok(None);
        };
        let client = self.client().await?;
        let is_bank: bool = client
            .query_one("SELECT bank_managed FROM problems WHERE id = $1", &[&p.id])
            .await
            .map_err(|e| format!("Failed to inspect problem bank status: {e}"))?
            .get(0);
        let wrong_rows = client
            .query(
                "SELECT name, sql_code FROM problem_wrong_solutions WHERE problem_id = $1 ORDER BY id ASC",
                &[&p.id],
            )
            .await
            .map_err(|e| format!("Failed to load wrong solutions: {e}"))?;
        let wrong_solutions = wrong_rows
            .into_iter()
            .map(|r| WrongSolutionDto {
                name: r.get(0),
                sql_code: r.get(1),
            })
            .collect();

        let solution_sql = p
            .solution_queries
            .get(BANK_DIALECT.as_str())
            .or_else(|| p.solution_queries.get("default"))
            .or_else(|| p.solution_queries.values().next())
            .cloned()
            .unwrap_or_default();
        let check_query = p.verification_queries.as_ref().and_then(|map| {
            map.get(BANK_DIALECT.as_str())
                .or_else(|| map.get("default"))
                .or_else(|| map.values().next())
                .cloned()
        });

        Ok(Some(ProblemEditorDto {
            id: p.id,
            code: p.code,
            slug: p.slug,
            title: p.title,
            environment_slug: p.environment_slug,
            is_bank,
            is_visible: p.is_visible,
            created_by: p.created_by,
            difficulty: p.difficulty,
            mode: p.mode,
            statement_md: p.statement_md,
            hint_md: p.hint_md,
            editorial_md: p.editorial_md,
            strict_order: p.strict_order,
            case_sensitive_cols: p.case_sensitive_cols,
            float_epsilon: p.float_epsilon,
            time_limit_ms: p.time_limit_ms,
            forbidden_ast_keywords: p.forbidden_ast_keywords,
            tags: p.tags.into_iter().map(|t| t.slug).collect(),
            solution_sql,
            check_query,
            wrong_solutions,
        }))
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn upsert_teacher_problem(
        &self,
        code: &str,
        slug: &str,
        title: &str,
        environment_slug: &str,
        difficulty: &str,
        mode: ProblemMode,
        statement_md: &str,
        hint_md: Option<&str>,
        editorial_md: Option<&str>,
        strict_order: bool,
        float_epsilon: f64,
        time_limit_ms: i32,
        forbidden_ast_keywords: &[String],
        tags: &[String],
        solution_sql: &str,
        check_query: Option<&str>,
        wrong_solutions: &[WrongSolutionDto],
        actor_id: i64,
        actor_role: UserRole,
        is_visible: Option<bool>,
        is_bank_slug: bool,
        allow_overwrite: bool,
    ) -> Result<Result<ProblemEditorDto, (u16, &'static str, String)>, String> {
        let mut client = self.client().await?;
        let tx = client
            .transaction()
            .await
            .map_err(|e| format!("Failed to begin problem transaction: {e}"))?;

        let env_row = tx
            .query_opt(
                "SELECT id FROM db_environments WHERE slug = $1",
                &[&environment_slug],
            )
            .await
            .map_err(|e| format!("Failed to lookup environment: {e}"))?;
        let Some(env_row) = env_row else {
            return Ok(Err((
                404,
                "ENVIRONMENT_NOT_FOUND",
                format!("Không tìm thấy môi trường '{environment_slug}'."),
            )));
        };
        let env_id: i64 = env_row.get(0);

        let existing_prob = tx
            .query_opt(
                "SELECT p.created_by, p.is_visible, p.bank_managed
                 FROM problems p
                 WHERE p.slug = $1",
                &[&slug],
            )
            .await
            .map_err(|e| format!("Failed to check problem slug ownership: {e}"))?;

        let (existing_owner, existing_visible, existing_bank_managed): (
            Option<i64>,
            Option<bool>,
            Option<bool>,
        ) = match existing_prob {
            Some(r) => (r.get(0), Some(r.get(1)), Some(r.get(2))),
            None => (None, None, None),
        };

        if is_bank_slug || existing_bank_managed == Some(true) {
            return Ok(Err((
                409,
                "BANK_PROBLEM_PROTECTED",
                format!(
                    "Đề '{slug}' thuộc ngân hàng đề (problem-bank/), không thể chỉnh sửa từ giao diện web."
                ),
            )));
        }
        if !allow_overwrite && existing_bank_managed.is_some() {
            return Ok(Err((
                409,
                "PROBLEM_SLUG_EXISTS",
                format!("Slug đề '{slug}' đã tồn tại; hãy chọn slug khác hoặc mở đề để sửa."),
            )));
        }
        if allow_overwrite {
            if existing_bank_managed.is_none() {
                return Ok(Err((
                    404,
                    "PROBLEM_NOT_FOUND",
                    format!("Không tìm thấy đề '{slug}'."),
                )));
            }
            if !actor_role.is_admin() && existing_owner != Some(actor_id) {
                return Ok(Err((
                    403,
                    "FORBIDDEN",
                    "Chỉ người tạo đề hoặc quản trị viên mới được chỉnh sửa đề này.".to_string(),
                )));
            }
        }

        let code_conflict = tx
            .query_opt(
                "SELECT slug FROM problems WHERE UPPER(code) = UPPER($1) AND slug <> $2",
                &[&code, &slug],
            )
            .await
            .map_err(|e| format!("Failed to check code uniqueness: {e}"))?;
        if code_conflict.is_some() {
            return Ok(Err((
                409,
                "PROBLEM_CODE_EXISTS",
                format!("Mã đề '{code}' đã tồn tại trên một đề khác."),
            )));
        }

        let effective_visible = if allow_overwrite {
            is_visible.unwrap_or_else(|| existing_visible.unwrap_or(false))
        } else {
            is_visible.unwrap_or(false)
        };

        let mode_str = match mode {
            ProblemMode::QueryOnly => "query_only",
            ProblemMode::DmlMutation => "dml_mutation",
        };
        let solution_map =
            HashMap::from([(BANK_DIALECT.as_str().to_string(), solution_sql.to_string())]);
        let verification_map = check_query
            .map(|q| HashMap::from([(BANK_DIALECT.as_str().to_string(), q.to_string())]));
        let solution_json = Json(&solution_map);
        let verification_json = verification_map.as_ref().map(Json);

        let problem_id: i64 = tx
            .query_one(
                "INSERT INTO problems (
                     code, slug, title, environment_id, difficulty, mode, statement_md,
                     hint_md, editorial_md, strict_order, case_sensitive_cols, float_epsilon,
                     time_limit_ms, forbidden_ast_keywords, solution_queries, verification_queries,
                     is_visible, created_by
                 )
                 VALUES (
                     $1, $2, $3, $4, $5::text::problem_difficulty, $6::text::problem_mode, $7,
                     $8, $9, $10, FALSE, $11,
                     $12, $13, $14, $15,
                     $16, $17
                 )
                 ON CONFLICT (slug) DO UPDATE SET
                     code = EXCLUDED.code,
                     title = EXCLUDED.title,
                     environment_id = EXCLUDED.environment_id,
                     difficulty = EXCLUDED.difficulty,
                     mode = EXCLUDED.mode,
                     statement_md = EXCLUDED.statement_md,
                     hint_md = EXCLUDED.hint_md,
                     editorial_md = EXCLUDED.editorial_md,
                     strict_order = EXCLUDED.strict_order,
                     float_epsilon = EXCLUDED.float_epsilon,
                     time_limit_ms = EXCLUDED.time_limit_ms,
                     forbidden_ast_keywords = EXCLUDED.forbidden_ast_keywords,
                     solution_queries = EXCLUDED.solution_queries,
                     verification_queries = EXCLUDED.verification_queries,
                     is_visible = EXCLUDED.is_visible,
                     updated_at = NOW()
                 RETURNING id",
                &[
                    &code,
                    &slug,
                    &title,
                    &env_id,
                    &difficulty,
                    &mode_str,
                    &statement_md,
                    &hint_md,
                    &editorial_md,
                    &strict_order,
                    &float_epsilon,
                    &time_limit_ms,
                    &forbidden_ast_keywords,
                    &solution_json,
                    &verification_json,
                    &effective_visible,
                    &actor_id,
                ],
            )
            .await
            .map_err(|e| format!("Failed to upsert problem '{slug}': {e}"))?
            .get(0);

        tx.execute(
            "DELETE FROM problem_tags WHERE problem_id = $1",
            &[&problem_id],
        )
        .await
        .map_err(|e| format!("Failed to clear problem tags: {e}"))?;

        for tag_slug in tags {
            let clean = tag_slug.trim().to_ascii_lowercase();
            if clean.is_empty() {
                continue;
            }
            let display = tag_display_name(&clean);
            tx.execute(
                "INSERT INTO tags (slug, name) VALUES ($1, $2)
                 ON CONFLICT (slug) DO NOTHING",
                &[&clean, &display],
            )
            .await
            .map_err(|e| format!("Failed to upsert tag '{clean}': {e}"))?;
            tx.execute(
                "INSERT INTO problem_tags (problem_id, tag_id)
                 SELECT $1, id FROM tags WHERE slug = $2
                 ON CONFLICT DO NOTHING",
                &[&problem_id, &clean],
            )
            .await
            .map_err(|e| format!("Failed to link tag '{clean}': {e}"))?;
        }

        tx.execute(
            "DELETE FROM problem_wrong_solutions WHERE problem_id = $1",
            &[&problem_id],
        )
        .await
        .map_err(|e| format!("Failed to clear wrong solutions: {e}"))?;

        for wrong in wrong_solutions {
            let wname = wrong.name.trim();
            if wname.is_empty() || wrong.sql_code.trim().is_empty() {
                continue;
            }
            tx.execute(
                "INSERT INTO problem_wrong_solutions (problem_id, name, sql_code)
                 VALUES ($1, $2, $3)",
                &[&problem_id, &wname, &wrong.sql_code],
            )
            .await
            .map_err(|e| format!("Failed to save wrong solution '{wname}': {e}"))?;
        }

        tx.commit()
            .await
            .map_err(|e| format!("Failed to commit problem transaction: {e}"))?;

        let dto = self
            .get_problem_for_editor(slug)
            .await?
            .ok_or_else(|| "Problem saved but failed to reload.".to_string())?;
        Ok(Ok(dto))
    }

    pub async fn set_problem_visibility(
        &self,
        slug: &str,
        is_visible: bool,
        actor_id: i64,
        actor_role: UserRole,
        is_bank_slug: bool,
    ) -> Result<Result<bool, (u16, &'static str, String)>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT p.id, p.created_by, p.bank_managed
                 FROM problems p
                 WHERE p.slug = $1",
                &[&slug],
            )
            .await
            .map_err(|e| format!("Failed to lookup problem '{slug}': {e}"))?;
        let Some(r) = row else {
            return Ok(Err((
                404,
                "PROBLEM_NOT_FOUND",
                format!("Không tìm thấy đề '{slug}'."),
            )));
        };
        let pid: i64 = r.get(0);
        let owner_id: Option<i64> = r.get(1);
        let bank_managed: bool = r.get(2);
        if is_bank_slug || bank_managed {
            return Ok(Err((
                409,
                "BANK_PROBLEM_PROTECTED",
                format!("Đề '{slug}' thuộc ngân hàng đề (problem-bank/), không thể ẩn hoặc sửa từ giao diện."),
            )));
        }
        if !actor_role.is_admin() && owner_id != Some(actor_id) {
            return Ok(Err((
                403,
                "FORBIDDEN",
                "Chỉ người tạo đề hoặc quản trị viên mới được đổi trạng thái hiển thị đề này."
                    .to_string(),
            )));
        }
        client
            .execute(
                "UPDATE problems SET is_visible = $2, updated_at = NOW() WHERE id = $1",
                &[&pid, &is_visible],
            )
            .await
            .map_err(|e| format!("Failed to update problem visibility: {e}"))?;
        Ok(Ok(is_visible))
    }

    async fn fetch_tags_for_problems(
        &self,
        client: &deadpool_postgres::Client,
        problem_ids: &[i64],
    ) -> Result<HashMap<i64, Vec<TagDto>>, String> {
        let mut map: HashMap<i64, Vec<TagDto>> = HashMap::new();
        if problem_ids.is_empty() {
            return Ok(map);
        }
        let rows = client
            .query(
                "SELECT pt.problem_id, t.id, t.slug, t.name, t.color_hex
                 FROM problem_tags pt
                 JOIN tags t ON t.id = pt.tag_id
                 WHERE pt.problem_id = ANY($1)
                 ORDER BY t.id ASC",
                &[&problem_ids],
            )
            .await
            .map_err(|e| format!("Query fetch_tags_for_problems failed: {e}"))?;

        for r in rows {
            let pid: i64 = r.get(0);
            map.entry(pid).or_default().push(TagDto {
                id: r.get(1),
                slug: r.get(2),
                name: r.get(3),
                color_hex: r.get(4),
            });
        }
        Ok(map)
    }

    fn row_to_problem(r: &Row, tags: Vec<TagDto>) -> ProblemRecord {
        let id: i64 = r.get(0);
        let override_tables: Option<Vec<String>> = r.get(14);
        let env_tables: Vec<String> = r.get(15);
        let allowed_tables = override_tables.unwrap_or(env_tables);
        let diff_str: String = r.get(6);
        let mode_str: String = r.get(7);
        let sol_json: JsonValue = r.get(17);
        let verif_json: Option<JsonValue> = r.get(18);
        let sol_map = json_string_map(Some(sol_json));
        let verif_map = verif_json.map(|v| json_string_map(Some(v)));
        let starter = format!("-- Viết câu SQL của bạn cho đề {}\n", r.get::<_, &str>(1));
        let starter_queries = ["sqlite", "postgres", "mysql", "mssql"]
            .into_iter()
            .map(|d| (d.to_string(), starter.clone()))
            .collect::<HashMap<_, _>>();

        ProblemRecord {
            id,
            code: r.get(1),
            slug: r.get(2),
            title: r.get(3),
            environment_id: r.get(4),
            environment_slug: r.get(5),
            difficulty: parse_difficulty(&diff_str),
            mode: parse_problem_mode(&mode_str),
            statement_md: r.get(8),
            hint_md: r.get(9),
            editorial_md: r.get(10),
            strict_order: r.get(11),
            case_sensitive_cols: r.get(12),
            trim_trailing_space: r.get(13),
            allowed_tables,
            forbidden_ast_keywords: r.get(16),
            solution_queries: sol_map,
            verification_queries: verif_map,
            float_epsilon: r.get(19),
            time_limit_ms: (r.get::<_, i32>(20)).max(100) as u64,
            max_rows_limit: (r.get::<_, i32>(21)).max(1) as usize,
            total_points: r.get(22),
            accepted_count: r.get(23),
            submission_count: r.get(24),
            is_visible: r.get(25),
            created_by: r.get(26),
            tags,
            starter_queries,
        }
    }

    async fn hydrate_problems(
        &self,
        client: &deadpool_postgres::Client,
        rows: &[Row],
    ) -> Result<Vec<ProblemRecord>, String> {
        let ids: Vec<i64> = rows.iter().map(|r| r.get(0)).collect();
        let mut tags_map = self.fetch_tags_for_problems(client, &ids).await?;
        Ok(rows
            .iter()
            .map(|r| {
                let id: i64 = r.get(0);
                let tags = tags_map.remove(&id).unwrap_or_default();
                Self::row_to_problem(r, tags)
            })
            .collect())
    }

    /// True if `user_id` takes/organizes a contest that has started, or belongs to/teaches a
    /// non-archived class with an assignment, using `problem_id`. An ended contest still counts,
    /// because its page keeps linking to the problems, but joining it after the end does not.
    pub async fn user_has_assigned_access_to_problem(
        &self,
        user_id: i64,
        problem_id: i64,
        now: DateTime<Utc>,
    ) -> Result<bool, String> {
        let client = self.client().await?;
        let row = client
            .query_one(
                "SELECT EXISTS (
                     SELECT 1
                     FROM contest_problems cp
                     JOIN contests c ON c.id = cp.contest_id
                     WHERE cp.problem_id = $2
                       AND c.start_time <= $3
                       AND (
                           c.created_by = $1
                           OR EXISTS (
                               SELECT 1 FROM contest_participants cpart
                               WHERE cpart.contest_id = c.id AND cpart.user_id = $1
                                 AND cpart.registered_at < c.end_time
                           )
                       )
                 ) OR EXISTS (
                     SELECT 1
                     FROM assignment_problems ap
                     JOIN class_assignments ca ON ca.id = ap.assignment_id
                     JOIN classes cl ON cl.id = ca.class_id
                     WHERE ap.problem_id = $2
                       AND cl.is_archived = FALSE
                       AND (
                           cl.instructor_id = $1
                           OR EXISTS (
                               SELECT 1 FROM class_members cm
                               WHERE cm.class_id = cl.id AND cm.user_id = $1
                           )
                       )
                 )",
                &[&user_id, &problem_id, &now],
            )
            .await
            .map_err(|e| format!("Query user_has_assigned_access_to_problem failed: {e}"))?;
        Ok(row.get(0))
    }

    /// Problems the user has submitted to, with whether any submission was Accepted
    /// (practice and contest submissions both count).
    /// `(contest_id, problem_id)` of the running hidden-result contests that concern this user:
    /// all of them, except a class's contest for people outside that class, and leaving out the
    /// contests they organize.
    pub async fn exam_problems(
        &self,
        user_id: i64,
        is_organizer_role: bool,
    ) -> Result<Vec<(i64, i64)>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT c.id, cp.problem_id
                 FROM contests c
                 JOIN contest_problems cp ON cp.contest_id = c.id
                 WHERE c.is_published AND c.hide_verdict
                   AND c.start_time <= NOW() AND NOW() < c.end_time
                   AND NOT ($2 AND COALESCE(c.created_by = $1, FALSE))
                   AND (c.class_id IS NULL
                        OR EXISTS(SELECT 1 FROM class_members m
                                  WHERE m.class_id = c.class_id AND m.user_id = $1)
                        OR EXISTS(SELECT 1 FROM contest_participants p
                                  WHERE p.contest_id = c.id AND p.user_id = $1))",
                &[&user_id, &is_organizer_role],
            )
            .await
            .map_err(|e| format!("Query exam_problems failed: {e}"))?;
        Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
    }

    /// Adds the held-back submissions of ended contests to the counters, in one statement so a
    /// restart can never count them twice.
    pub async fn release_deferred_counters(&self) -> Result<(), String> {
        let client = self.client().await?;
        client
            .execute(
                "WITH released AS (
                     UPDATE submissions s SET counters_deferred = FALSE
                     FROM contests c
                     WHERE s.contest_id = c.id AND s.counters_deferred AND NOW() >= c.end_time
                     RETURNING s.id, s.user_id, s.problem_id, s.verdict
                 ),
                 judged AS (
                     SELECT r.user_id, r.problem_id, r.verdict = 'Accepted' AS accepted,
                            EXISTS(SELECT 1 FROM submissions o
                                   WHERE o.user_id = r.user_id AND o.problem_id = r.problem_id
                                     AND o.verdict = 'Accepted' AND NOT o.counters_deferred
                                     AND o.id NOT IN (SELECT id FROM released)) AS counted
                     FROM released r
                 ),
                 problem_totals AS (
                     UPDATE problems p
                     SET submission_count = p.submission_count + x.total,
                         accepted_count = p.accepted_count + x.accepted
                     FROM (SELECT problem_id, COUNT(*)::int AS total,
                                  (COUNT(*) FILTER (WHERE accepted))::int AS accepted
                           FROM judged GROUP BY problem_id) x
                     WHERE p.id = x.problem_id
                 )
                 UPDATE users u
                 SET submission_count = u.submission_count + x.total,
                     solved_count = u.solved_count + x.solved
                 FROM (SELECT user_id, COUNT(*)::int AS total,
                              (COUNT(DISTINCT problem_id)
                                   FILTER (WHERE accepted AND NOT counted))::int AS solved
                       FROM judged GROUP BY user_id) x
                 WHERE u.id = x.user_id",
                &[],
            )
            .await
            .map_err(|e| format!("Failed to release deferred counters: {e}"))?;
        Ok(())
    }

    pub async fn user_problem_status(&self, user_id: i64) -> Result<HashMap<i64, bool>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT s.problem_id,
                        bool_or(s.verdict = 'Accepted'
                                AND NOT COALESCE(c.hide_verdict AND NOW() < c.end_time, FALSE))
                 FROM submissions s
                 LEFT JOIN contests c ON c.id = s.contest_id
                 WHERE s.user_id = $1
                 GROUP BY s.problem_id",
                &[&user_id],
            )
            .await
            .map_err(|e| format!("Query user_problem_status failed: {e}"))?;
        Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
    }

    pub async fn list_problems(&self) -> Result<Vec<ProblemRecord>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT p.id, p.code, p.slug, p.title, p.environment_id, e.slug,
                        p.difficulty::text, p.mode::text, p.statement_md, p.hint_md, p.editorial_md,
                        p.strict_order, p.case_sensitive_cols, p.trim_trailing_space,
                        p.override_allowed_tables, e.allowed_tables, p.forbidden_ast_keywords,
                        p.solution_queries, p.verification_queries, p.float_epsilon,
                        p.time_limit_ms, p.max_rows_limit, p.total_points,
                        p.accepted_count, p.submission_count, p.is_visible, p.created_by
                 FROM problems p
                 JOIN db_environments e ON e.id = p.environment_id
                 WHERE p.is_visible = TRUE
                 ORDER BY p.id ASC",
                &[],
            )
            .await
            .map_err(|e| format!("Query list_problems failed: {e}"))?;

        self.hydrate_problems(&client, &rows).await
    }

    pub async fn list_editable_problems(
        &self,
        actor_id: i64,
        is_admin: bool,
    ) -> Result<Vec<ProblemRecord>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT p.id, p.code, p.slug, p.title, p.environment_id, e.slug,
                        p.difficulty::text, p.mode::text, p.statement_md, p.hint_md, p.editorial_md,
                        p.strict_order, p.case_sensitive_cols, p.trim_trailing_space,
                        p.override_allowed_tables, e.allowed_tables, p.forbidden_ast_keywords,
                        p.solution_queries, p.verification_queries, p.float_epsilon,
                        p.time_limit_ms, p.max_rows_limit, p.total_points,
                        p.accepted_count, p.submission_count, p.is_visible, p.created_by
                 FROM problems p
                 JOIN db_environments e ON e.id = p.environment_id
                 WHERE NOT p.bank_managed
                   AND ($2 OR p.created_by = $1)
                 ORDER BY p.id DESC",
                &[&actor_id, &is_admin],
            )
            .await
            .map_err(|e| format!("Query list_editable_problems failed: {e}"))?;

        self.hydrate_problems(&client, &rows).await
    }

    pub async fn list_problems_by_environment(
        &self,
        environment_id: i64,
    ) -> Result<Vec<ProblemRecord>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT p.id, p.code, p.slug, p.title, p.environment_id, e.slug,
                        p.difficulty::text, p.mode::text, p.statement_md, p.hint_md, p.editorial_md,
                        p.strict_order, p.case_sensitive_cols, p.trim_trailing_space,
                        p.override_allowed_tables, e.allowed_tables, p.forbidden_ast_keywords,
                        p.solution_queries, p.verification_queries, p.float_epsilon,
                        p.time_limit_ms, p.max_rows_limit, p.total_points,
                        p.accepted_count, p.submission_count, p.is_visible, p.created_by
                 FROM problems p
                 JOIN db_environments e ON e.id = p.environment_id
                 WHERE p.environment_id = $1
                 ORDER BY p.id ASC",
                &[&environment_id],
            )
            .await
            .map_err(|e| format!("Query list_problems_by_environment failed: {e}"))?;

        self.hydrate_problems(&client, &rows).await
    }

    pub async fn get_problem_by_slug(&self, slug: &str) -> Result<Option<ProblemRecord>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT p.id, p.code, p.slug, p.title, p.environment_id, e.slug,
                        p.difficulty::text, p.mode::text, p.statement_md, p.hint_md, p.editorial_md,
                        p.strict_order, p.case_sensitive_cols, p.trim_trailing_space,
                        p.override_allowed_tables, e.allowed_tables, p.forbidden_ast_keywords,
                        p.solution_queries, p.verification_queries, p.float_epsilon,
                        p.time_limit_ms, p.max_rows_limit, p.total_points,
                        p.accepted_count, p.submission_count, p.is_visible, p.created_by
                 FROM problems p
                 JOIN db_environments e ON e.id = p.environment_id
                 WHERE p.slug = $1",
                &[&slug],
            )
            .await
            .map_err(|e| format!("Query get_problem_by_slug failed: {e}"))?;

        let Some(r) = row else {
            return Ok(None);
        };
        let id: i64 = r.get(0);
        let mut tags_map = self.fetch_tags_for_problems(&client, &[id]).await?;
        let tags = tags_map.remove(&id).unwrap_or_default();
        Ok(Some(Self::row_to_problem(&r, tags)))
    }

    pub async fn get_problem_by_id(&self, id: i64) -> Result<Option<ProblemRecord>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT p.id, p.code, p.slug, p.title, p.environment_id, e.slug,
                        p.difficulty::text, p.mode::text, p.statement_md, p.hint_md, p.editorial_md,
                        p.strict_order, p.case_sensitive_cols, p.trim_trailing_space,
                        p.override_allowed_tables, e.allowed_tables, p.forbidden_ast_keywords,
                        p.solution_queries, p.verification_queries, p.float_epsilon,
                        p.time_limit_ms, p.max_rows_limit, p.total_points,
                        p.accepted_count, p.submission_count, p.is_visible, p.created_by
                 FROM problems p
                 JOIN db_environments e ON e.id = p.environment_id
                 WHERE p.id = $1",
                &[&id],
            )
            .await
            .map_err(|e| format!("Query get_problem_by_id failed: {e}"))?;

        let Some(r) = row else {
            return Ok(None);
        };
        let mut tags_map = self.fetch_tags_for_problems(&client, &[id]).await?;
        let tags = tags_map.remove(&id).unwrap_or_default();
        Ok(Some(Self::row_to_problem(&r, tags)))
    }

    // -------------------------------------------------------------------------
    // Submissions & Testcase Logs
    // -------------------------------------------------------------------------
    /// Claims a queued or expired submission. The generation is a fencing token.
    pub async fn claim_submission(&self, id: Option<i64>) -> Result<Option<(i64, i64)>, String> {
        let mut client = self.client().await?;
        let tx = client
            .transaction()
            .await
            .map_err(|e| format!("Failed to begin claim: {e}"))?;
        let row = tx
            .query_opt(
                "UPDATE submissions SET verdict = 'Judging',
                 judge_generation = judge_generation + 1,
                 judge_lease_until = clock_timestamp() + interval '60 seconds'
             WHERE id = (
                 SELECT id FROM submissions
                 WHERE ($1::bigint IS NULL OR id = $1)
                   AND (verdict = 'Pending' OR (verdict = 'Judging'
                        AND (judge_lease_until IS NULL OR judge_lease_until <= clock_timestamp())))
                 ORDER BY created_at, id FOR UPDATE SKIP LOCKED LIMIT 1
             )
             RETURNING id, judge_generation",
                &[&id],
            )
            .await
            .map_err(|e| format!("Failed to claim submission: {e}"))?;
        let claim = row.map(|r| (r.get::<_, i64>(0), r.get::<_, i64>(1)));
        if let Some((submission_id, _)) = claim {
            tx.execute(
                "DELETE FROM submission_test_results WHERE submission_id = $1",
                &[&submission_id],
            )
            .await
            .map_err(|e| format!("Failed to clear interrupted test results: {e}"))?;
        }
        tx.commit()
            .await
            .map_err(|e| format!("Failed to commit claim: {e}"))?;
        Ok(claim)
    }

    /// Extends only a still-live claim; an expired worker may never revive itself.
    pub async fn renew_submission_claim(&self, id: i64, generation: i64) -> Result<bool, String> {
        let client = self.client().await?;
        let updated = client.execute(
            "UPDATE submissions SET judge_lease_until = clock_timestamp() + interval '60 seconds'
             WHERE id = $1 AND verdict = 'Judging' AND judge_generation = $2
               AND judge_lease_until > clock_timestamp()",
            &[&id, &generation],
        ).await.map_err(|e| format!("Failed to renew submission claim: {e}"))?;
        Ok(updated == 1)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create_submission(
        &self,
        user_id: i64,
        problem_id: i64,
        contest_id: Option<i64>,
        dialect: Dialect,
        source_code: &str,
        ast_fingerprint: u64,
        total_test_count: usize,
        submitter_ip: Option<&str>,
    ) -> Result<i64, String> {
        let client = self.client().await?;
        let dialect_str = dialect.as_str();
        let fp_signed = ast_fingerprint as i64;
        let total_i32 = i32::try_from(total_test_count).unwrap_or(i32::MAX);
        let row = client
            .query_one(
                "INSERT INTO submissions (user_id, problem_id, contest_id, dialect, source_code, ast_fingerprint, verdict, total_test_count, submitter_ip)
                 VALUES ($1, $2, $3, $4::text::sql_dialect, $5, $6, 'Pending', $7, NULLIF($8::text, '')::inet)
                 RETURNING id",
                &[
                    &user_id,
                    &problem_id,
                    &contest_id,
                    &dialect_str,
                    &source_code,
                    &fp_signed,
                    &total_i32,
                    &submitter_ip,
                ],
            )
            .await
            .map_err(|e| format!("Failed to insert submission: {e}"))?;

        Ok(row.get(0))
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn insert_submission_test_result(
        &self,
        submission_id: i64,
        generation: i64,
        dataset_id: i64,
        verdict: Verdict,
        execution_time_ms: u64,
        actual_row_count: Option<usize>,
        score_awarded: i32,
    ) -> Result<bool, String> {
        let mut client = self.client().await?;
        let tx = client
            .transaction()
            .await
            .map_err(|e| format!("Failed to begin test result transaction: {e}"))?;
        let owned = tx
            .query_opt(
                "SELECT id FROM submissions WHERE id = $1 AND verdict = 'Judging'
             AND judge_generation = $2 AND judge_lease_until > clock_timestamp() FOR UPDATE",
                &[&submission_id, &generation],
            )
            .await
            .map_err(|e| format!("Failed to check submission claim: {e}"))?;
        if owned.is_none() {
            return Ok(false);
        }
        let v_str = verdict_to_str(verdict);
        let exec_i32 = i32::try_from(execution_time_ms).unwrap_or(i32::MAX);
        let rows_i32 = actual_row_count.map(|n| i32::try_from(n).unwrap_or(i32::MAX));

        tx
            .execute(
                "INSERT INTO submission_test_results (submission_id, dataset_id, verdict, execution_time_ms, actual_row_count, score_awarded)
                 VALUES ($1, $2, $3::text::submission_verdict, $4, $5, $6)
                 ON CONFLICT (submission_id, dataset_id) DO UPDATE SET
                    verdict = EXCLUDED.verdict,
                    execution_time_ms = EXCLUDED.execution_time_ms,
                    actual_row_count = EXCLUDED.actual_row_count,
                    score_awarded = EXCLUDED.score_awarded",
                &[
                    &submission_id,
                    &dataset_id,
                    &v_str,
                    &exec_i32,
                    &rows_i32,
                    &score_awarded,
                ],
            )
            .await
            .map_err(|e| format!("Failed to store submission_test_result: {e}"))?;

        tx.commit()
            .await
            .map_err(|e| format!("Failed to commit test result: {e}"))?;
        Ok(true)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_submission_verdict(
        &self,
        submission_id: i64,
        generation: i64,
        verdict: Verdict,
        score: i32,
        passed_test_count: usize,
        total_test_count: usize,
        execution_time_ms: Option<u64>,
        failed_dataset_id: Option<i64>,
        error_message: Option<&str>,
        diff_payload: Option<&ResultSetDiff>,
        problem_id: i64,
        user_id: i64,
    ) -> Result<bool, String> {
        let mut client = self.client().await?;
        let tx = client
            .transaction()
            .await
            .map_err(|e| format!("Failed to begin update_submission_verdict tx: {e}"))?;
        let owned = tx
            .query_opt(
                "SELECT contest_id FROM submissions WHERE id = $1 AND verdict = 'Judging'
             AND judge_generation = $2 AND judge_lease_until > clock_timestamp() FOR UPDATE",
                &[&submission_id, &generation],
            )
            .await
            .map_err(|e| format!("Failed to check submission claim: {e}"))?;
        if owned.is_none() {
            return Ok(false);
        }
        let contest_id: Option<i64> = owned.and_then(|row| row.get(0));
        // Serialize accepted-count checks for simultaneous submissions by the same user.
        tx.query_one("SELECT id FROM users WHERE id = $1 FOR UPDATE", &[&user_id])
            .await
            .map_err(|e| format!("Failed to lock submitting user: {e}"))?;

        let v_str = verdict_to_str(verdict);
        let passed_i32 = i32::try_from(passed_test_count).unwrap_or(i32::MAX);
        let total_i32 = i32::try_from(total_test_count).unwrap_or(i32::MAX);
        let exec_i32 = execution_time_ms.map(|ms| i32::try_from(ms).unwrap_or(i32::MAX));
        let diff_json = diff_payload.and_then(|d| serde_json::to_value(d).ok());

        let is_first_ac_for_user = if verdict == Verdict::Accepted {
            let prior: i64 = tx
                .query_one(
                    "SELECT COUNT(*) FROM submissions
                     WHERE user_id = $1 AND problem_id = $2 AND verdict = 'Accepted' AND id <> $3
                       AND NOT counters_deferred",
                    &[&user_id, &problem_id, &submission_id],
                )
                .await
                .map_err(|e| format!("Failed to check prior AC: {e}"))?
                .get(0);
            prior == 0
        } else {
            false
        };

        tx.execute(
            "UPDATE submissions
             SET verdict = $1::text::submission_verdict,
                 score = $2,
                 passed_test_count = $3,
                 total_test_count = $4,
                 execution_time_ms = $5,
                 failed_dataset_id = $6,
                 error_message = $7,
                 diff_payload = $8,
                 judged_at = NOW(), judge_lease_until = NULL
             WHERE id = $9",
            &[
                &v_str,
                &score,
                &passed_i32,
                &total_i32,
                &exec_i32,
                &failed_dataset_id,
                &error_message,
                &diff_json.as_ref().map(Json),
                &submission_id,
            ],
        )
        .await
        .map_err(|e| format!("Failed to update submission verdict: {e}"))?;

        // While the contest hides verdicts, the public counters would give the result away.
        let defer_counters = match contest_id {
            Some(id) if verdict != Verdict::SystemError => tx
                .query_one(
                    "SELECT EXISTS(SELECT 1 FROM contests
                     WHERE id = $1 AND hide_verdict AND clock_timestamp() < end_time)",
                    &[&id],
                )
                .await
                .map_err(|e| format!("Failed to check hidden contest: {e}"))?
                .get::<_, bool>(0),
            _ => false,
        };
        if defer_counters {
            tx.execute(
                "UPDATE submissions SET counters_deferred = TRUE WHERE id = $1",
                &[&submission_id],
            )
            .await
            .map_err(|e| format!("Failed to defer counters: {e}"))?;
        }

        if verdict != Verdict::SystemError && !defer_counters {
            let ac_inc: i32 = i32::from(verdict == Verdict::Accepted);
            tx.execute(
                "UPDATE problems
                 SET submission_count = submission_count + 1,
                     accepted_count = accepted_count + $1
                 WHERE id = $2",
                &[&ac_inc, &problem_id],
            )
            .await
            .map_err(|e| format!("Failed to update problem counters: {e}"))?;

            let solved_inc: i32 = i32::from(is_first_ac_for_user);
            tx.execute(
                "UPDATE users
                 SET submission_count = submission_count + 1,
                     solved_count = solved_count + $1
                 WHERE id = $2",
                &[&solved_inc, &user_id],
            )
            .await
            .map_err(|e| format!("Failed to update user counters: {e}"))?;
        }
        if let Some(contest_id) = contest_id {
            Self::recompute_contest_standing_tx(&tx, contest_id, user_id).await?;
        }

        tx.commit()
            .await
            .map_err(|e| format!("Failed to commit submission verdict update: {e}"))?;

        Ok(true)
    }

    fn row_to_submission(r: &Row) -> Option<SubmissionRecord> {
        let dialect_str: String = r.get(7);
        let dialect = dialect_str.parse::<Dialect>().ok()?;
        let fp_signed: Option<i64> = r.get(9);
        let verdict_str: String = r.get(10);
        let diff_json: Option<JsonValue> = r.get(16);
        let diff_payload = diff_json.and_then(|v| serde_json::from_value::<ResultSetDiff>(v).ok());

        Some(SubmissionRecord {
            id: r.get(0),
            user_id: r.get(1),
            username: r.get(2),
            problem_id: r.get(3),
            problem_code: r.get(4),
            problem_title: r.get(5),
            contest_id: r.get(6),
            dialect,
            source_code: r.get(8),
            ast_fingerprint: fp_signed.map(|v| v as u64),
            verdict: parse_verdict(&verdict_str),
            score: r.get(11),
            passed_test_count: (r.get::<_, i32>(12)).max(0) as usize,
            total_test_count: (r.get::<_, i32>(13)).max(0) as usize,
            execution_time_ms: r.get::<_, Option<i32>>(14).map(|v| v.max(0) as u64),
            error_message: r.get(15),
            diff_payload,
            submitter_ip: r.get(17),
            created_at: r.get(18),
        })
    }

    pub async fn list_submissions(
        &self,
        limit: i64,
        only_user: Option<i64>,
        only_username: Option<&str>,
        only_problem_id: Option<i64>,
        contest_filter: SubmissionContestFilter,
    ) -> Result<Vec<SubmissionRecord>, String> {
        let client = self.client().await?;
        let capped = limit.clamp(1, 200);
        let (contest_mode, contest_id_param): (i32, Option<i64>) = match contest_filter {
            SubmissionContestFilter::All => (0, None),
            SubmissionContestFilter::PracticeOnly => (1, None),
            SubmissionContestFilter::Contest(cid) => (2, Some(cid)),
        };
        let rows = client
            .query(
                "SELECT s.id, s.user_id, u.username, s.problem_id, p.code, p.title,
                        s.contest_id, s.dialect::text, s.source_code, s.ast_fingerprint,
                        s.verdict::text, s.score, s.passed_test_count, s.total_test_count,
                        s.execution_time_ms, s.error_message, s.diff_payload,
                        host(s.submitter_ip)::text, s.created_at
                 FROM submissions s
                 JOIN users u ON u.id = s.user_id
                 JOIN problems p ON p.id = s.problem_id
                 WHERE ($2::BIGINT IS NULL OR s.user_id = $2)
                   AND ($3::TEXT IS NULL OR LOWER(u.username) = LOWER($3))
                   AND ($4::BIGINT IS NULL OR s.problem_id = $4)
                   AND (
                     $5::INT = 0
                     OR ($5::INT = 1 AND s.contest_id IS NULL)
                     OR ($5::INT = 2 AND s.contest_id = $6)
                   )
                 ORDER BY s.created_at DESC
                 LIMIT $1",
                &[
                    &capped,
                    &only_user,
                    &only_username,
                    &only_problem_id,
                    &contest_mode,
                    &contest_id_param,
                ],
            )
            .await
            .map_err(|e| format!("Query list_submissions failed: {e}"))?;

        Ok(rows.iter().filter_map(Self::row_to_submission).collect())
    }

    pub async fn get_submission_by_id(&self, id: i64) -> Result<Option<SubmissionRecord>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT s.id, s.user_id, u.username, s.problem_id, p.code, p.title,
                        s.contest_id, s.dialect::text, s.source_code, s.ast_fingerprint,
                        s.verdict::text, s.score, s.passed_test_count, s.total_test_count,
                        s.execution_time_ms, s.error_message, s.diff_payload,
                        host(s.submitter_ip)::text, s.created_at
                 FROM submissions s
                 JOIN users u ON u.id = s.user_id
                 JOIN problems p ON p.id = s.problem_id
                 WHERE s.id = $1",
                &[&id],
            )
            .await
            .map_err(|e| format!("Query get_submission_by_id failed: {e}"))?;

        Ok(row.as_ref().and_then(Self::row_to_submission))
    }

    // -------------------------------------------------------------------------
    // Contests, Standings, Plagiarism & Classes
    // -------------------------------------------------------------------------

    pub async fn list_contests(&self) -> Result<Vec<ContestRecord>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT id, slug, title, description_md, class_id, rule_type::text,
                        allowed_dialects::text[], start_time, end_time, freeze_time,
                        penalty_minutes, access_password_hash, allowed_ip_cidrs::text[],
                        is_published, created_by, created_at, enable_plagiarism_detection,
                        hide_verdict
                 FROM contests
                 ORDER BY start_time DESC",
                &[],
            )
            .await
            .map_err(|e| format!("Query list_contests failed: {e}"))?;

        Ok(rows.iter().map(row_to_contest).collect())
    }

    pub async fn get_contest_by_slug(&self, slug: &str) -> Result<Option<ContestRecord>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id, slug, title, description_md, class_id, rule_type::text,
                        allowed_dialects::text[], start_time, end_time, freeze_time,
                        penalty_minutes, access_password_hash, allowed_ip_cidrs::text[],
                        is_published, created_by, created_at, enable_plagiarism_detection,
                        hide_verdict
                 FROM contests WHERE slug = $1",
                &[&slug],
            )
            .await
            .map_err(|e| format!("Query get_contest_by_slug failed: {e}"))?;

        Ok(row.as_ref().map(row_to_contest))
    }

    pub async fn get_contest_by_id(&self, id: i64) -> Result<Option<ContestRecord>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id, slug, title, description_md, class_id, rule_type::text,
                        allowed_dialects::text[], start_time, end_time, freeze_time,
                        penalty_minutes, access_password_hash, allowed_ip_cidrs::text[],
                        is_published, created_by, created_at, enable_plagiarism_detection,
                        hide_verdict
                 FROM contests WHERE id = $1",
                &[&id],
            )
            .await
            .map_err(|e| format!("Query get_contest_by_id failed: {e}"))?;

        Ok(row.as_ref().map(row_to_contest))
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create_contest(
        &self,
        slug: &str,
        title: &str,
        description_md: Option<&str>,
        rule_type: ScoringRule,
        allowed_dialects: &[Dialect],
        start_time: DateTime<Utc>,
        end_time: DateTime<Utc>,
        freeze_time: Option<DateTime<Utc>>,
        penalty_minutes: i32,
        access_password_hash: Option<&str>,
        is_published: bool,
        created_by: i64,
        class_id: Option<i64>,
        enable_plagiarism_detection: bool,
        hide_verdict: bool,
        problems_with_labels: &[(i64, String, i32)],
    ) -> Result<i64, String> {
        let mut client = self.client().await?;
        let tx = client
            .transaction()
            .await
            .map_err(|e| format!("Failed to start create_contest tx: {e}"))?;

        let rule_str = match rule_type {
            ScoringRule::Icpc => "icpc",
            ScoringRule::Ioi => "ioi",
        };
        let dialect_strs: Vec<String> = allowed_dialects
            .iter()
            .map(|d| d.as_str().to_string())
            .collect();

        let row = tx
            .query_one(
                "INSERT INTO contests (
                    slug, title, description_md, rule_type, allowed_dialects,
                    start_time, end_time, freeze_time, penalty_minutes,
                    access_password_hash, is_published, created_by, class_id,
                    enable_plagiarism_detection, hide_verdict
                 ) VALUES (
                    $1, $2, $3, $4::text::scoring_rule,
                    COALESCE((SELECT array_agg(x::sql_dialect) FROM unnest($5::text[]) AS x), '{mssql}'::sql_dialect[]),
                    $6, $7, $8, $9, $10, $11, $12, $13, $14, $15
                 ) RETURNING id",
                &[
                    &slug,
                    &title,
                    &description_md,
                    &rule_str,
                    &dialect_strs,
                    &start_time,
                    &end_time,
                    &freeze_time,
                    &penalty_minutes,
                    &access_password_hash,
                    &is_published,
                    &created_by,
                    &class_id,
                    &enable_plagiarism_detection,
                    &hide_verdict,
                ],
            )
            .await
            .map_err(|e| {
                if e.code() == Some(&tokio_postgres::error::SqlState::UNIQUE_VIOLATION) {
                    CONTEST_SLUG_EXISTS.to_string()
                } else {
                    format!("Failed to insert contest: {e}")
                }
            })?;

        let contest_id: i64 = row.get(0);

        for (idx, (problem_id, label, points)) in problems_with_labels.iter().enumerate() {
            let sort_order = i32::try_from(idx + 1).unwrap_or(1);
            tx.execute(
                "INSERT INTO contest_problems (contest_id, problem_id, display_label, points, sort_order)
                 VALUES ($1, $2, $3, $4, $5)",
                &[&contest_id, problem_id, label, points, &sort_order],
            )
            .await
            .map_err(|e| format!("Failed to insert contest_problem {label}: {e}"))?;
        }

        tx.commit()
            .await
            .map_err(|e| format!("Failed to commit create_contest: {e}"))?;

        Ok(contest_id)
    }

    /// Saves every editable field of `contest`. With `problems`, the contest's
    /// problem list is replaced as well.
    pub async fn update_contest(
        &self,
        contest: &ContestRecord,
        problems: Option<&[(i64, String, i32)]>,
    ) -> Result<(), String> {
        let mut client = self.client().await?;
        let tx = client
            .transaction()
            .await
            .map_err(|e| format!("Failed to start update_contest tx: {e}"))?;

        let rule_str = match contest.rule_type {
            ScoringRule::Icpc => "icpc",
            ScoringRule::Ioi => "ioi",
        };
        let dialect_strs: Vec<String> = contest
            .allowed_dialects
            .iter()
            .map(|d| d.as_str().to_string())
            .collect();
        tx.execute(
            "UPDATE contests SET
                title = $2, description_md = $3, rule_type = $4::text::scoring_rule,
                allowed_dialects = COALESCE((SELECT array_agg(x::sql_dialect) FROM unnest($5::text[]) AS x), '{mssql}'::sql_dialect[]),
                start_time = $6, end_time = $7, freeze_time = $8, penalty_minutes = $9,
                access_password_hash = $10, class_id = $11, enable_plagiarism_detection = $12,
                hide_verdict = $13
             WHERE id = $1",
            &[
                &contest.id,
                &contest.title,
                &contest.description_md,
                &rule_str,
                &dialect_strs,
                &contest.start_time,
                &contest.end_time,
                &contest.freeze_time,
                &contest.penalty_minutes,
                &contest.access_password_hash,
                &contest.class_id,
                &contest.enable_plagiarism_detection,
                &contest.hide_verdict,
            ],
        )
        .await
        .map_err(|e| format!("Failed to update contest: {e}"))?;

        if let Some(list) = problems {
            tx.execute(
                "DELETE FROM contest_problems WHERE contest_id = $1",
                &[&contest.id],
            )
            .await
            .map_err(|e| format!("Failed to clear contest problems: {e}"))?;
            for (idx, (problem_id, label, points)) in list.iter().enumerate() {
                let sort_order = i32::try_from(idx + 1).unwrap_or(1);
                tx.execute(
                    "INSERT INTO contest_problems (contest_id, problem_id, display_label, points, sort_order)
                     VALUES ($1, $2, $3, $4, $5)",
                    &[&contest.id, problem_id, label, points, &sort_order],
                )
                .await
                .map_err(|e| format!("Failed to insert contest_problem {label}: {e}"))?;
            }
        }

        tx.commit()
            .await
            .map_err(|e| format!("Failed to commit update_contest: {e}"))?;
        Ok(())
    }

    /// Number of submissions made inside the contest.
    pub async fn contest_submission_count(&self, contest_id: i64) -> Result<i64, String> {
        let client = self.client().await?;
        let row = client
            .query_one(
                "SELECT COUNT(*) FROM submissions WHERE contest_id = $1",
                &[&contest_id],
            )
            .await
            .map_err(|e| format!("Query contest_submission_count failed: {e}"))?;
        Ok(row.get(0))
    }

    /// Hard delete. Only for contests without submissions: submissions,
    /// participants and standings of the contest are removed with it.
    pub async fn delete_contest(&self, contest_id: i64) -> Result<(), String> {
        let client = self.client().await?;
        client
            .execute("DELETE FROM contests WHERE id = $1", &[&contest_id])
            .await
            .map_err(|e| format!("Failed to delete contest: {e}"))?;
        Ok(())
    }

    pub async fn set_contest_published(
        &self,
        contest_id: i64,
        published: bool,
    ) -> Result<(), String> {
        let client = self.client().await?;
        client
            .execute(
                "UPDATE contests SET is_published = $2 WHERE id = $1",
                &[&contest_id, &published],
            )
            .await
            .map_err(|e| format!("Failed to update contest visibility: {e}"))?;
        Ok(())
    }

    pub async fn is_contest_participant(
        &self,
        contest_id: i64,
        user_id: i64,
    ) -> Result<bool, String> {
        let client = self.client().await?;
        let exists: bool = client
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM contest_participants WHERE contest_id = $1 AND user_id = $2)",
                &[&contest_id, &user_id],
            )
            .await
            .map_err(|e| format!("Query is_contest_participant failed: {e}"))?
            .get(0);
        Ok(exists)
    }

    pub async fn join_contest(
        &self,
        contest_id: i64,
        user_id: i64,
        ip: Option<&str>,
    ) -> Result<(), String> {
        let client = self.client().await?;
        client
            .execute(
                "INSERT INTO contest_participants (contest_id, user_id, last_active_ip)
                 VALUES ($1, $2, NULLIF($3::text, '')::inet)
                 ON CONFLICT (contest_id, user_id) DO UPDATE SET last_active_ip = COALESCE(EXCLUDED.last_active_ip, contest_participants.last_active_ip)",
                &[&contest_id, &user_id, &ip],
            )
            .await
            .map_err(|e| format!("Failed to join contest: {e}"))?;
        Ok(())
    }

    pub async fn get_contest_problems(
        &self,
        contest_id: i64,
    ) -> Result<Vec<(i64, String, String, String, i32)>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT p.id, cp.display_label, p.title, p.slug, cp.points
                 FROM contest_problems cp
                 JOIN problems p ON p.id = cp.problem_id
                 WHERE cp.contest_id = $1
                 ORDER BY cp.sort_order ASC, cp.display_label ASC",
                &[&contest_id],
            )
            .await
            .map_err(|e| format!("Query get_contest_problems failed: {e}"))?;

        Ok(rows
            .into_iter()
            .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4)))
            .collect())
    }

    /// Registered contestants as `(user_id, username, student_code, full_name)`. The contest's
    /// creator and admins are not contestants (#85).
    pub async fn list_contestants(
        &self,
        contest_id: i64,
    ) -> Result<Vec<(i64, String, Option<String>, String)>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT u.id, u.username, u.student_code, u.full_name
                 FROM contest_participants cp
                 JOIN contests c ON c.id = cp.contest_id
                 JOIN users u ON u.id = cp.user_id
                 WHERE cp.contest_id = $1
                   AND u.id <> c.created_by
                   AND u.role::text <> 'admin'
                 ORDER BY u.student_code ASC NULLS LAST, u.username ASC",
                &[&contest_id],
            )
            .await
            .map_err(|e| format!("Query list_contestants failed: {e}"))?;
        Ok(rows
            .into_iter()
            .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3)))
            .collect())
    }

    pub async fn get_contest_standings(
        &self,
        contest_id: i64,
    ) -> Result<Vec<ContestStandingRecord>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT cs.user_id, u.username, u.student_code, u.full_name,
                        cs.total_score, cs.total_penalty_sec, cs.problem_breakdown
                 FROM contest_standings cs
                 JOIN users u ON u.id = cs.user_id
                 WHERE cs.contest_id = $1
                 ORDER BY cs.total_score DESC, cs.total_penalty_sec ASC, cs.updated_at ASC",
                &[&contest_id],
            )
            .await
            .map_err(|e| format!("Query get_contest_standings failed: {e}"))?;

        Ok(rows
            .into_iter()
            .enumerate()
            .map(|(idx, r)| {
                let breakdown_json: JsonValue = r.get(6);
                let problem_breakdown: HashMap<String, ProblemScoreboardCell> =
                    serde_json::from_value(breakdown_json).unwrap_or_default();
                ContestStandingRecord {
                    rank: idx + 1,
                    user_id: r.get(0),
                    username: r.get(1),
                    student_code: r.get(2),
                    full_name: r.get(3),
                    total_score: r.get(4),
                    total_penalty_sec: r.get(5),
                    problem_breakdown,
                }
            })
            .collect())
    }

    /// Decisions on near-identical cases of a contest: case id -> "meet" | "ok".
    pub async fn list_case_decisions(
        &self,
        contest_id: i64,
    ) -> Result<HashMap<String, String>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT case_id, decision FROM contest_case_decisions WHERE contest_id = $1",
                &[&contest_id],
            )
            .await
            .map_err(|e| format!("Query list_case_decisions failed: {e}"))?;
        Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
    }

    /// Saves a decision, or removes it when `decision` is `None`.
    pub async fn set_case_decision(
        &self,
        contest_id: i64,
        case_id: &str,
        decision: Option<&str>,
        decided_by: i64,
    ) -> Result<(), String> {
        let client = self.client().await?;
        match decision {
            Some(decision) => client
                .execute(
                    "INSERT INTO contest_case_decisions (contest_id, case_id, decision, decided_by)
                     VALUES ($1, $2, $3, $4)
                     ON CONFLICT (contest_id, case_id) DO UPDATE
                     SET decision = EXCLUDED.decision, decided_by = EXCLUDED.decided_by,
                         updated_at = NOW()",
                    &[&contest_id, &case_id, &decision, &decided_by],
                )
                .await,
            None => {
                client
                    .execute(
                        "DELETE FROM contest_case_decisions WHERE contest_id = $1 AND case_id = $2",
                        &[&contest_id, &case_id],
                    )
                    .await
            }
        }
        .map(|_| ())
        .map_err(|e| format!("Failed to save case decision: {e}"))
    }

    /// Deductions of a contest as (user id, problem id, percent).
    pub async fn list_contest_deductions(
        &self,
        contest_id: i64,
    ) -> Result<Vec<(i64, i64, i32)>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT user_id, problem_id, percent FROM contest_deductions
                 WHERE contest_id = $1 ORDER BY user_id, problem_id",
                &[&contest_id],
            )
            .await
            .map_err(|e| format!("Query list_contest_deductions failed: {e}"))?;
        Ok(rows
            .iter()
            .map(|r| (r.get(0), r.get(1), r.get(2)))
            .collect())
    }

    /// Saves a deduction, or removes it when `percent` is 0.
    pub async fn set_contest_deduction(
        &self,
        contest_id: i64,
        user_id: i64,
        problem_id: i64,
        percent: i32,
        decided_by: i64,
    ) -> Result<(), String> {
        let client = self.client().await?;
        if percent == 0 {
            client
                .execute(
                    "DELETE FROM contest_deductions
                     WHERE contest_id = $1 AND user_id = $2 AND problem_id = $3",
                    &[&contest_id, &user_id, &problem_id],
                )
                .await
        } else {
            client
                .execute(
                    "INSERT INTO contest_deductions
                         (contest_id, user_id, problem_id, percent, decided_by)
                     VALUES ($1, $2, $3, $4, $5)
                     ON CONFLICT (contest_id, user_id, problem_id) DO UPDATE
                     SET percent = EXCLUDED.percent, decided_by = EXCLUDED.decided_by,
                         updated_at = NOW()",
                    &[&contest_id, &user_id, &problem_id, &percent, &decided_by],
                )
                .await
        }
        .map(|_| ())
        .map_err(|e| format!("Failed to save contest deduction: {e}"))
    }

    /// Rebuilds one contestant's row in `contest_standings` from all of their
    /// contest submissions. See [`crate::scoring`] for the rules.
    ///
    /// Called after every judged contest submission. Rebuilding from the full
    /// history makes the result independent of the order verdicts arrive in.
    pub async fn recompute_contest_standing(
        &self,
        contest_id: i64,
        user_id: i64,
    ) -> Result<(), String> {
        let mut client = self.client().await?;
        let tx = client
            .transaction()
            .await
            .map_err(|e| format!("Failed to start contest standing tx: {e}"))?;
        Self::recompute_contest_standing_tx(&tx, contest_id, user_id).await?;
        tx.commit()
            .await
            .map_err(|e| format!("Failed to commit contest standing update: {e}"))?;
        Ok(())
    }

    async fn recompute_contest_standing_tx(
        tx: &tokio_postgres::Transaction<'_>,
        contest_id: i64,
        user_id: i64,
    ) -> Result<(), String> {
        // The contest's creator and admins are not contestants, so they get no row (#85).
        let organizer = tx
            .query_opt(
                "SELECT 1 FROM contests c, users u
                 WHERE c.id = $1 AND u.id = $2
                   AND (c.created_by = u.id OR u.role::text = 'admin')",
                &[&contest_id, &user_id],
            )
            .await
            .map_err(|e| format!("Failed to check contest organizer: {e}"))?;
        if organizer.is_some() {
            return Ok(());
        }

        // Serialise recomputes of the same row (two verdicts of one student
        // can finish at the same time).
        tx.execute(
            "SELECT pg_advisory_xact_lock(($1::bigint << 32) # $2::bigint)",
            &[&contest_id, &user_id],
        )
        .await
        .map_err(|e| format!("Failed to lock contest standing: {e}"))?;

        let Some(meta) = tx
            .query_opt(
                "SELECT rule_type::text, start_time, freeze_time, penalty_minutes, hide_verdict
                 FROM contests WHERE id = $1",
                &[&contest_id],
            )
            .await
            .map_err(|e| format!("Failed to load contest metadata: {e}"))?
        else {
            return Ok(());
        };
        let rule_str: String = meta.get(0);
        let rule = parse_scoring_rule(&rule_str);
        let contest = crate::scoring::ScoringContest {
            rule,
            start_time: meta.get(1),
            freeze_time: meta.get(2),
            penalty_minutes: meta.get(3),
            last_submission_only: meta.get(4),
        };

        let problems: HashMap<i64, crate::scoring::ScoringProblem> = tx
            .query(
                "SELECT problem_id, display_label, points FROM contest_problems WHERE contest_id = $1",
                &[&contest_id],
            )
            .await
            .map_err(|e| format!("Failed to load contest problems: {e}"))?
            .iter()
            .map(|r| {
                (
                    r.get::<_, i64>(0),
                    crate::scoring::ScoringProblem {
                        label: r.get(1),
                        points: r.get(2),
                    },
                )
            })
            .collect();

        let submissions: Vec<crate::scoring::ScoredSubmission> = tx
            .query(
                "SELECT s.id, s.problem_id, s.verdict::text, s.passed_test_count, s.total_test_count, s.created_at,
                        s.score, COALESCE((SELECT p.total_points FROM problems p WHERE p.id = s.problem_id), 0)
                 FROM submissions s
                 WHERE s.contest_id = $1 AND s.user_id = $2
                 ORDER BY s.created_at ASC, s.id ASC",
                &[&contest_id, &user_id],
            )
            .await
            .map_err(|e| format!("Failed to load contest submissions: {e}"))?
            .iter()
            .map(|r| {
                let verdict: String = r.get(2);
                crate::scoring::ScoredSubmission {
                    id: r.get(0),
                    problem_id: r.get(1),
                    verdict: parse_verdict(&verdict),
                    passed_test_count: i64::from(r.get::<_, i32>(3)),
                    total_test_count: i64::from(r.get::<_, i32>(4)),
                    score: i64::from(r.get::<_, i32>(6)),
                    max_score: i64::from(r.get::<_, i32>(7)),
                    submitted_at: r.get(5),
                }
            })
            .collect();

        let breakdown = crate::scoring::build_breakdown(&contest, &problems, &submissions);
        let (total_score, total_penalty_sec) = crate::scoring::totals(rule, &breakdown, false);

        tx.execute(
            "INSERT INTO contest_standings (contest_id, user_id, total_score, total_penalty_sec, problem_breakdown, updated_at)
             VALUES ($1, $2, $3, $4, $5, NOW())
             ON CONFLICT (contest_id, user_id) DO UPDATE SET
                total_score = EXCLUDED.total_score,
                total_penalty_sec = EXCLUDED.total_penalty_sec,
                problem_breakdown = EXCLUDED.problem_breakdown,
                updated_at = NOW()",
            &[
                &contest_id,
                &user_id,
                &total_score,
                &total_penalty_sec,
                &Json(&breakdown),
            ],
        )
        .await
        .map_err(|e| format!("Failed to upsert contest_standings: {e}"))?;

        Ok(())
    }

    /// Every submission of one contest, oldest first, with each author's MSSV.
    pub async fn list_contest_submissions(
        &self,
        contest_id: i64,
    ) -> Result<Vec<(SubmissionRecord, Option<String>)>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT s.id, s.user_id, u.username, s.problem_id, p.code, p.title,
                        s.contest_id, s.dialect::text, s.source_code, s.ast_fingerprint,
                        s.verdict::text, s.score, s.passed_test_count, s.total_test_count,
                        s.execution_time_ms, s.error_message, s.diff_payload,
                        host(s.submitter_ip)::text, s.created_at, u.student_code
                 FROM submissions s
                 JOIN users u ON u.id = s.user_id
                 JOIN problems p ON p.id = s.problem_id
                 WHERE s.contest_id = $1
                 ORDER BY s.created_at ASC",
                &[&contest_id],
            )
            .await
            .map_err(|e| format!("Query list_contest_submissions failed: {e}"))?;

        Ok(rows
            .iter()
            .filter_map(|r| Self::row_to_submission(r).map(|s| (s, r.get::<_, Option<String>>(19))))
            .collect())
    }

    /// Id and instructor_id of the active class with this code, if it exists.
    pub async fn get_class_id_and_instructor_by_code(
        &self,
        code: &str,
    ) -> Result<Option<(i64, i64)>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id, instructor_id FROM classes WHERE UPPER(code) = UPPER($1) AND is_archived = FALSE",
                &[&code],
            )
            .await
            .map_err(|e| format!("Query get_class_id_and_instructor_by_code failed: {e}"))?;
        Ok(row.map(|r| (r.get(0), r.get(1))))
    }

    /// Id of the class with this code, if it exists.
    pub async fn get_class_id_by_code(&self, code: &str) -> Result<Option<i64>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id FROM classes WHERE UPPER(code) = UPPER($1)",
                &[&code],
            )
            .await
            .map_err(|e| format!("Query get_class_id_by_code failed: {e}"))?;
        Ok(row.map(|r| r.get(0)))
    }

    /// Whether the user is a student or the instructor of the class.
    pub async fn is_class_member_or_instructor(
        &self,
        class_id: i64,
        user_id: i64,
    ) -> Result<bool, String> {
        let client = self.client().await?;
        let row = client
            .query_one(
                "SELECT EXISTS (SELECT 1 FROM class_members WHERE class_id = $1 AND user_id = $2)
                     OR EXISTS (SELECT 1 FROM classes WHERE id = $1 AND instructor_id = $2)",
                &[&class_id, &user_id],
            )
            .await
            .map_err(|e| format!("Query is_class_member_or_instructor failed: {e}"))?;
        Ok(row.get(0))
    }

    async fn load_assignments_for_classes(
        client: &deadpool_postgres::Client,
        class_ids: &[i64],
        viewer_id: i64,
    ) -> Result<HashMap<i64, Vec<ClassroomAssignmentDto>>, String> {
        let mut by_class: HashMap<i64, Vec<ClassroomAssignmentDto>> = HashMap::new();
        if class_ids.is_empty() {
            return Ok(by_class);
        }

        let assignment_rows = client
            .query(
                "SELECT id, class_id, title, description_md, deadline, allow_late, late_penalty_pct, created_at
                 FROM class_assignments
                 WHERE class_id = ANY($1)
                 ORDER BY deadline ASC, id ASC",
                &[&class_ids],
            )
            .await
            .map_err(|e| format!("Query class_assignments failed: {e}"))?;

        let mut assignment_ids = Vec::with_capacity(assignment_rows.len());
        let mut assignment_class_map: HashMap<i64, i64> = HashMap::new();
        let mut assignment_dtos: HashMap<i64, (DateTime<Utc>, ClassroomAssignmentDto)> =
            HashMap::new();

        for row in assignment_rows {
            let aid: i64 = row.get(0);
            let cid: i64 = row.get(1);
            let deadline: DateTime<Utc> = row.get(4);
            let created_at: DateTime<Utc> = row.get(7);
            assignment_ids.push(aid);
            assignment_class_map.insert(aid, cid);
            assignment_dtos.insert(
                aid,
                (
                    deadline,
                    ClassroomAssignmentDto {
                        id: aid,
                        title: row.get(2),
                        description_md: row.get(3),
                        created_at: Some(created_at.to_rfc3339()),
                        deadline: deadline.to_rfc3339(),
                        problem_count: 0,
                        allow_late: row.get(5),
                        late_penalty_pct: row.get(6),
                        problems: Vec::new(),
                    },
                ),
            );
        }

        if !assignment_ids.is_empty() {
            let problem_rows = client
                .query(
                    "SELECT ap.assignment_id, p.id, p.code, p.slug, p.title, p.difficulty::text, ap.points,
                            (SELECT MIN(s.created_at)
                             FROM submissions s
                             WHERE s.user_id = $2
                               AND s.problem_id = p.id
                               AND s.verdict = 'Accepted'
                               AND s.contest_id IS NULL
                               AND s.created_at >= GREATEST(ca.created_at, COALESCE(cm.joined_at, ca.created_at))) AS first_ac
                     FROM assignment_problems ap
                     JOIN class_assignments ca ON ca.id = ap.assignment_id
                     JOIN problems p ON p.id = ap.problem_id
                     LEFT JOIN class_members cm ON cm.class_id = ca.class_id AND cm.user_id = $2
                     WHERE ap.assignment_id = ANY($1)
                     ORDER BY ap.sort_order ASC, p.id ASC",
                    &[&assignment_ids, &viewer_id],
                )
                .await
                .map_err(|e| format!("Query assignment_problems failed: {e}"))?;

            for row in problem_rows {
                let aid: i64 = row.get(0);
                if let Some((deadline, dto)) = assignment_dtos.get_mut(&aid) {
                    let points: i32 = row.get(6);
                    let first_ac: Option<DateTime<Utc>> = row.get(7);
                    let (_, is_solved, is_late_solved) = score_assignment_problem(
                        first_ac,
                        *deadline,
                        dto.allow_late,
                        dto.late_penalty_pct,
                        points,
                    );
                    dto.problems.push(AssignmentProblemDto {
                        problem_id: row.get(1),
                        code: row.get(2),
                        slug: row.get(3),
                        title: row.get(4),
                        difficulty: row.get(5),
                        points,
                        is_solved,
                        is_late_solved,
                    });
                }
            }
        }

        for aid in assignment_ids {
            if let (Some(cid), Some((_, mut dto))) =
                (assignment_class_map.get(&aid), assignment_dtos.remove(&aid))
            {
                dto.problem_count = i32::try_from(dto.problems.len()).unwrap_or(0);
                by_class.entry(*cid).or_default().push(dto);
            }
        }

        Ok(by_class)
    }

    fn distinct_problem_count(assignments: &[ClassroomAssignmentDto]) -> i32 {
        let mut seen = HashSet::new();
        for a in assignments {
            for p in &a.problems {
                seen.insert(p.problem_id);
            }
        }
        i32::try_from(seen.len()).unwrap_or(0)
    }

    pub async fn list_classes_for_user(
        &self,
        user_id: i64,
        role: UserRole,
    ) -> Result<Vec<ClassroomDto>, String> {
        let client = self.client().await?;
        let rows = match role {
            UserRole::Admin => {
                client
                    .query(
                        "SELECT c.id, c.code, c.name, c.semester, u.full_name,
                                (SELECT COUNT(*) FROM class_members cm WHERE cm.class_id = c.id)::bigint,
                                c.instructor_id, c.invite_code
                         FROM classes c
                         JOIN users u ON u.id = c.instructor_id
                         WHERE c.is_archived = FALSE
                         ORDER BY c.id ASC",
                        &[],
                    )
                    .await
                    .map_err(|e| format!("Query list_classes (admin) failed: {e}"))?
            }
            UserRole::Subadmin => {
                client
                    .query(
                        "SELECT c.id, c.code, c.name, c.semester, u.full_name,
                                (SELECT COUNT(*) FROM class_members cm WHERE cm.class_id = c.id)::bigint,
                                c.instructor_id, c.invite_code
                         FROM classes c
                         JOIN users u ON u.id = c.instructor_id
                         WHERE c.is_archived = FALSE
                           AND (c.instructor_id = $1 OR EXISTS (
                               SELECT 1 FROM class_members cm WHERE cm.class_id = c.id AND cm.user_id = $1
                           ))
                         ORDER BY c.id ASC",
                        &[&user_id],
                    )
                    .await
                    .map_err(|e| format!("Query list_classes (subadmin) failed: {e}"))?
            }
            UserRole::Member => {
                client
                    .query(
                        "SELECT c.id, c.code, c.name, c.semester, u.full_name,
                                (SELECT COUNT(*) FROM class_members cm WHERE cm.class_id = c.id)::bigint,
                                c.instructor_id, c.invite_code
                         FROM classes c
                         JOIN users u ON u.id = c.instructor_id
                         WHERE c.is_archived = FALSE
                           AND EXISTS (
                               SELECT 1 FROM class_members cm WHERE cm.class_id = c.id AND cm.user_id = $1
                           )
                         ORDER BY c.id ASC",
                        &[&user_id],
                    )
                    .await
                    .map_err(|e| format!("Query list_classes (member) failed: {e}"))?
            }
        };

        let class_ids: Vec<i64> = rows.iter().map(|r| r.get(0)).collect();
        let mut assignments_map =
            Self::load_assignments_for_classes(&client, &class_ids, user_id).await?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let cid: i64 = r.get(0);
                let instructor_id: i64 = r.get(6);
                let raw_invite: String = r.get(7);
                let is_instructor = role.is_admin() || instructor_id == user_id;
                let invite_code = if is_instructor {
                    Some(raw_invite)
                } else {
                    None
                };
                let assignments = assignments_map.remove(&cid).unwrap_or_default();
                let problem_count = Self::distinct_problem_count(&assignments);
                ClassroomDto {
                    id: cid,
                    code: r.get(1),
                    name: r.get(2),
                    semester: r.get(3),
                    instructor_name: r.get(4),
                    is_instructor,
                    invite_code,
                    student_count: i32::try_from(r.get::<_, i64>(5)).unwrap_or(0),
                    problem_count,
                    assignments,
                }
            })
            .collect())
    }

    pub async fn get_class_detail(
        &self,
        class_code: &str,
        viewer_id: i64,
        viewer_role: UserRole,
    ) -> Result<ClassAccessResult, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT c.id, c.code, c.name, c.semester, u.full_name, c.instructor_id,
                        (SELECT COUNT(*) FROM class_members cm WHERE cm.class_id = c.id)::bigint,
                        EXISTS (SELECT 1 FROM class_members cm WHERE cm.class_id = c.id AND cm.user_id = $2),
                        c.invite_code
                 FROM classes c
                 JOIN users u ON u.id = c.instructor_id
                 WHERE UPPER(c.code) = UPPER($1) AND c.is_archived = FALSE",
                &[&class_code, &viewer_id],
            )
            .await
            .map_err(|e| format!("Query get_class_detail failed: {e}"))?;

        let Some(r) = row else {
            return Ok(ClassAccessResult::NotFound);
        };

        let cid: i64 = r.get(0);
        let instructor_id: i64 = r.get(5);
        let is_member: bool = r.get(7);
        let raw_invite: String = r.get(8);
        let can_manage = viewer_role.is_admin() || instructor_id == viewer_id;
        let allowed = can_manage || is_member;
        if !allowed {
            return Ok(ClassAccessResult::Forbidden);
        }

        let mut assignments_map =
            Self::load_assignments_for_classes(&client, &[cid], viewer_id).await?;
        let assignments = assignments_map.remove(&cid).unwrap_or_default();
        let problem_count = Self::distinct_problem_count(&assignments);

        Ok(ClassAccessResult::Allowed(ClassroomDto {
            id: cid,
            code: r.get(1),
            name: r.get(2),
            semester: r.get(3),
            instructor_name: r.get(4),
            is_instructor: can_manage,
            invite_code: if can_manage { Some(raw_invite) } else { None },
            student_count: i32::try_from(r.get::<_, i64>(6)).unwrap_or(0),
            problem_count,
            assignments,
        }))
    }

    pub async fn find_instructor_id_by_username(
        &self,
        username: &str,
    ) -> Result<Option<i64>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id FROM users WHERE username = $1 AND role::text IN ('subadmin', 'admin')",
                &[&username],
            )
            .await
            .map_err(|e| format!("Failed to look up instructor '{username}': {e}"))?;
        Ok(row.map(|r| r.get(0)))
    }

    pub async fn create_class(
        &self,
        code: &str,
        name: &str,
        semester: &str,
        instructor_id: i64,
    ) -> Result<Result<ClassroomDto, ClassActionError>, String> {
        let client = self.client().await?;
        let exists: bool = client
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM classes WHERE UPPER(code) = UPPER($1))",
                &[&code],
            )
            .await
            .map_err(|e| format!("Failed to check class code uniqueness: {e}"))?
            .get(0);
        if exists {
            return Ok(Err(ClassActionError::Conflict(format!(
                "Mã lớp '{code}' đã tồn tại."
            ))));
        }

        let invite_code = generate_class_invite_code();
        let row = client
            .query_one(
                "INSERT INTO classes (code, name, semester, instructor_id, invite_code)
                 VALUES ($1, $2, $3, $4, $5)
                 RETURNING id, code, name, semester, invite_code",
                &[&code, &name, &semester, &instructor_id, &invite_code],
            )
            .await
            .map_err(|e| format!("Failed to insert class: {e}"))?;

        let instructor_name: String = client
            .query_one(
                "SELECT full_name FROM users WHERE id = $1",
                &[&instructor_id],
            )
            .await
            .map_err(|e| format!("Failed to load instructor name: {e}"))?
            .get(0);

        Ok(Ok(ClassroomDto {
            id: row.get(0),
            code: row.get(1),
            name: row.get(2),
            semester: row.get(3),
            instructor_name,
            is_instructor: true,
            invite_code: Some(row.get(4)),
            student_count: 0,
            problem_count: 0,
            assignments: Vec::new(),
        }))
    }

    pub async fn update_class(
        &self,
        class_code: &str,
        name: &str,
        semester: &str,
        actor_id: i64,
        actor_role: UserRole,
    ) -> Result<Result<ClassroomDto, ClassActionError>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id, code, instructor_id FROM classes WHERE UPPER(code) = UPPER($1) AND is_archived = FALSE",
                &[&class_code],
            )
            .await
            .map_err(|e| format!("Failed to lookup class '{class_code}': {e}"))?;
        let Some(r) = row else {
            return Ok(Err(ClassActionError::NotFound(format!(
                "Không tìm thấy lớp '{class_code}'."
            ))));
        };
        let class_id: i64 = r.get(0);
        let canonical_code: String = r.get(1);
        let instructor_id: i64 = r.get(2);
        if !actor_role.is_admin() && instructor_id != actor_id {
            return Ok(Err(ClassActionError::Forbidden(
                "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được chỉnh sửa lớp này."
                    .to_string(),
            )));
        }

        client
            .execute(
                "UPDATE classes SET name = $2, semester = $3 WHERE id = $1",
                &[&class_id, &name, &semester],
            )
            .await
            .map_err(|e| format!("Failed to update class '{canonical_code}': {e}"))?;

        match self
            .get_class_detail(&canonical_code, actor_id, actor_role)
            .await?
        {
            ClassAccessResult::Allowed(dto) => Ok(Ok(dto)),
            _ => Ok(Err(ClassActionError::NotFound(format!(
                "Không tìm thấy lớp '{canonical_code}'."
            )))),
        }
    }

    pub async fn archive_class(
        &self,
        class_code: &str,
        actor_id: i64,
        actor_role: UserRole,
    ) -> Result<Result<(), ClassActionError>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id, instructor_id FROM classes WHERE UPPER(code) = UPPER($1) AND is_archived = FALSE",
                &[&class_code],
            )
            .await
            .map_err(|e| format!("Failed to lookup class '{class_code}': {e}"))?;
        let Some(r) = row else {
            return Ok(Err(ClassActionError::NotFound(format!(
                "Không tìm thấy lớp '{class_code}'."
            ))));
        };
        let class_id: i64 = r.get(0);
        let instructor_id: i64 = r.get(1);
        if !actor_role.is_admin() && instructor_id != actor_id {
            return Ok(Err(ClassActionError::Forbidden(
                "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được xoá lớp này.".to_string(),
            )));
        }

        client
            .execute(
                "UPDATE classes SET is_archived = TRUE WHERE id = $1",
                &[&class_id],
            )
            .await
            .map_err(|e| format!("Failed to archive class '{class_code}': {e}"))?;
        Ok(Ok(()))
    }

    pub async fn regenerate_class_invite_code(
        &self,
        class_code: &str,
        actor_id: i64,
        actor_role: UserRole,
    ) -> Result<Result<String, ClassActionError>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id, instructor_id FROM classes WHERE UPPER(code) = UPPER($1) AND is_archived = FALSE",
                &[&class_code],
            )
            .await
            .map_err(|e| format!("Failed to lookup class '{class_code}': {e}"))?;
        let Some(r) = row else {
            return Ok(Err(ClassActionError::NotFound(format!(
                "Không tìm thấy lớp '{class_code}'."
            ))));
        };
        let class_id: i64 = r.get(0);
        let instructor_id: i64 = r.get(1);
        if !actor_role.is_admin() && instructor_id != actor_id {
            return Ok(Err(ClassActionError::Forbidden(
                "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được đổi mã mời.".to_string(),
            )));
        }

        let new_code = generate_class_invite_code();
        client
            .execute(
                "UPDATE classes SET invite_code = $2 WHERE id = $1",
                &[&class_id, &new_code],
            )
            .await
            .map_err(|e| format!("Failed to regenerate class invite code: {e}"))?;
        Ok(Ok(new_code))
    }

    pub async fn join_class_by_invite_code(
        &self,
        invite_code: &str,
        user_id: i64,
        user_role: UserRole,
    ) -> Result<Option<ClassroomDto>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT c.id, c.code FROM classes c WHERE UPPER(c.invite_code) = UPPER($1) AND c.is_archived = FALSE",
                &[&invite_code],
            )
            .await
            .map_err(|e| format!("Failed to locate class by invite code: {e}"))?;

        let Some(r) = row else {
            return Ok(None);
        };
        let class_id: i64 = r.get(0);
        let class_code: String = r.get(1);

        client
            .execute(
                "INSERT INTO class_members (class_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
                &[&class_id, &user_id],
            )
            .await
            .map_err(|e| format!("Failed to join class: {e}"))?;

        match self
            .get_class_detail(&class_code, user_id, user_role)
            .await?
        {
            ClassAccessResult::Allowed(dto) => Ok(Some(dto)),
            _ => Ok(None),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn create_class_assignment(
        &self,
        class_code: &str,
        actor_id: i64,
        actor_role: UserRole,
        title: &str,
        description_md: Option<&str>,
        deadline: DateTime<Utc>,
        allow_late: bool,
        late_penalty_pct: i32,
        problem_ids: &[i64],
    ) -> Result<Result<ClassroomAssignmentDto, ClassActionError>, String> {
        let mut client = self.client().await?;
        let class_row = client
            .query_opt(
                "SELECT id, instructor_id FROM classes WHERE UPPER(code) = UPPER($1) AND is_archived = FALSE",
                &[&class_code],
            )
            .await
            .map_err(|e| format!("Failed to lookup class for assignment: {e}"))?;

        let Some(cr) = class_row else {
            return Ok(Err(ClassActionError::NotFound(format!(
                "Không tìm thấy lớp '{class_code}'."
            ))));
        };
        let class_id: i64 = cr.get(0);
        let instructor_id: i64 = cr.get(1);
        if !actor_role.is_admin() && instructor_id != actor_id {
            return Ok(Err(ClassActionError::Forbidden(
                "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được giao bài tập."
                    .to_string(),
            )));
        }

        let tx = client
            .transaction()
            .await
            .map_err(|e| format!("Failed to start assignment transaction: {e}"))?;

        let valid_problems = tx
            .query(
                "SELECT id, code, slug, title, difficulty::text FROM problems
                 WHERE id = ANY($1) AND (is_visible OR $2 OR created_by = $3)",
                &[&problem_ids, &actor_role.is_admin(), &actor_id],
            )
            .await
            .map_err(|e| format!("Failed to verify problem_ids: {e}"))?;

        let mut problem_meta: HashMap<i64, (String, String, String, String)> = HashMap::new();
        for pr in valid_problems {
            problem_meta.insert(pr.get(0), (pr.get(1), pr.get(2), pr.get(3), pr.get(4)));
        }

        for pid in problem_ids {
            if !problem_meta.contains_key(pid) {
                return Ok(Err(ClassActionError::BadRequest(format!(
                    "Đề bài ID {pid} không tồn tại hoặc là đề nháp của giảng viên khác."
                ))));
            }
        }

        let penalty = late_penalty_pct.clamp(0, 100);
        let inserted_assign = tx
            .query_one(
                "INSERT INTO class_assignments (class_id, title, description_md, deadline, allow_late, late_penalty_pct, created_by)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)
                 RETURNING id, created_at",
                &[
                    &class_id,
                    &title,
                    &description_md,
                    &deadline,
                    &allow_late,
                    &penalty,
                    &actor_id,
                ],
            )
            .await
            .map_err(|e| format!("Failed to insert class_assignment: {e}"))?;
        let assignment_id: i64 = inserted_assign.get(0);
        let created_at: DateTime<Utc> = inserted_assign.get(1);

        let mut problems = Vec::with_capacity(problem_ids.len());
        let mut seen = HashSet::new();
        for (idx, pid) in problem_ids.iter().enumerate() {
            if !seen.insert(*pid) {
                continue;
            }
            let sort_order = i32::try_from(idx + 1).unwrap_or(0);
            tx.execute(
                "INSERT INTO assignment_problems (assignment_id, problem_id, sort_order, points)
                 VALUES ($1, $2, $3, 100)",
                &[&assignment_id, pid, &sort_order],
            )
            .await
            .map_err(|e| format!("Failed to attach problem {pid} to assignment: {e}"))?;

            if let Some((code, slug, p_title, difficulty)) = problem_meta.get(pid) {
                problems.push(AssignmentProblemDto {
                    problem_id: *pid,
                    code: code.clone(),
                    slug: slug.clone(),
                    title: p_title.clone(),
                    difficulty: difficulty.clone(),
                    points: 100,
                    is_solved: false,
                    is_late_solved: false,
                });
            }
        }

        tx.commit()
            .await
            .map_err(|e| format!("Failed to commit assignment transaction: {e}"))?;

        Ok(Ok(ClassroomAssignmentDto {
            id: assignment_id,
            title: title.to_string(),
            description_md: description_md.map(str::to_string),
            created_at: Some(created_at.to_rfc3339()),
            deadline: deadline.to_rfc3339(),
            problem_count: i32::try_from(problems.len()).unwrap_or(0),
            allow_late,
            late_penalty_pct: penalty,
            problems,
        }))
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_class_assignment(
        &self,
        class_code: &str,
        assignment_id: i64,
        actor_id: i64,
        actor_role: UserRole,
        title: &str,
        description_md: Option<&str>,
        deadline: DateTime<Utc>,
        allow_late: bool,
        late_penalty_pct: i32,
        problem_ids: &[i64],
    ) -> Result<Result<ClassroomAssignmentDto, ClassActionError>, String> {
        let mut client = self.client().await?;
        let class_row = client
            .query_opt(
                "SELECT id, instructor_id FROM classes WHERE UPPER(code) = UPPER($1) AND is_archived = FALSE",
                &[&class_code],
            )
            .await
            .map_err(|e| format!("Failed to lookup class for assignment update: {e}"))?;
        let Some(cr) = class_row else {
            return Ok(Err(ClassActionError::NotFound(format!(
                "Không tìm thấy lớp '{class_code}'."
            ))));
        };
        let class_id: i64 = cr.get(0);
        let instructor_id: i64 = cr.get(1);
        if !actor_role.is_admin() && instructor_id != actor_id {
            return Ok(Err(ClassActionError::Forbidden(
                "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được sửa bài tập.".to_string(),
            )));
        }

        let existing = client
            .query_opt(
                "SELECT deadline, created_at FROM class_assignments WHERE id = $1 AND class_id = $2",
                &[&assignment_id, &class_id],
            )
            .await
            .map_err(|e| format!("Failed to lookup assignment {assignment_id}: {e}"))?;
        let Some(existing_row) = existing else {
            return Ok(Err(ClassActionError::NotFound(format!(
                "Không tìm thấy bài tập #{assignment_id} trong lớp '{class_code}'."
            ))));
        };
        let current_deadline: DateTime<Utc> = existing_row.get(0);
        let created_at: DateTime<Utc> = existing_row.get(1);
        if deadline != current_deadline && deadline <= Utc::now() {
            return Ok(Err(ClassActionError::BadRequest(
                "Hạn nộp mới của bài tập phải nằm ở thời điểm trong tương lai.".to_string(),
            )));
        }

        let tx = client
            .transaction()
            .await
            .map_err(|e| format!("Failed to start assignment update transaction: {e}"))?;

        let valid_problems = tx
            .query(
                "SELECT id, code, slug, title, difficulty::text FROM problems
                 WHERE id = ANY($1)
                   AND (is_visible OR $2 OR created_by = $3
                        OR id IN (SELECT problem_id FROM assignment_problems WHERE assignment_id = $4))",
                &[&problem_ids, &actor_role.is_admin(), &actor_id, &assignment_id],
            )
            .await
            .map_err(|e| format!("Failed to verify problem_ids: {e}"))?;
        let mut problem_meta: HashMap<i64, (String, String, String, String)> = HashMap::new();
        for pr in valid_problems {
            problem_meta.insert(pr.get(0), (pr.get(1), pr.get(2), pr.get(3), pr.get(4)));
        }
        for pid in problem_ids {
            if !problem_meta.contains_key(pid) {
                return Ok(Err(ClassActionError::BadRequest(format!(
                    "Đề bài ID {pid} không tồn tại hoặc là đề nháp của giảng viên khác."
                ))));
            }
        }

        let penalty = if allow_late {
            late_penalty_pct.clamp(0, 100)
        } else {
            0
        };
        tx.execute(
            "UPDATE class_assignments
             SET title = $3, description_md = $4, deadline = $5, allow_late = $6, late_penalty_pct = $7
             WHERE id = $1 AND class_id = $2",
            &[
                &assignment_id,
                &class_id,
                &title,
                &description_md,
                &deadline,
                &allow_late,
                &penalty,
            ],
        )
        .await
        .map_err(|e| format!("Failed to update assignment {assignment_id}: {e}"))?;

        tx.execute(
            "DELETE FROM assignment_problems WHERE assignment_id = $1",
            &[&assignment_id],
        )
        .await
        .map_err(|e| format!("Failed to clear assignment problems: {e}"))?;

        let mut problems = Vec::with_capacity(problem_ids.len());
        let mut seen = HashSet::new();
        for (idx, pid) in problem_ids.iter().enumerate() {
            if !seen.insert(*pid) {
                continue;
            }
            let sort_order = i32::try_from(idx + 1).unwrap_or(0);
            tx.execute(
                "INSERT INTO assignment_problems (assignment_id, problem_id, sort_order, points)
                 VALUES ($1, $2, $3, 100)",
                &[&assignment_id, pid, &sort_order],
            )
            .await
            .map_err(|e| format!("Failed to attach problem {pid}: {e}"))?;

            if let Some((code, slug, p_title, difficulty)) = problem_meta.get(pid) {
                problems.push(AssignmentProblemDto {
                    problem_id: *pid,
                    code: code.clone(),
                    slug: slug.clone(),
                    title: p_title.clone(),
                    difficulty: difficulty.clone(),
                    points: 100,
                    is_solved: false,
                    is_late_solved: false,
                });
            }
        }

        tx.commit()
            .await
            .map_err(|e| format!("Failed to commit assignment update transaction: {e}"))?;

        Ok(Ok(ClassroomAssignmentDto {
            id: assignment_id,
            title: title.to_string(),
            description_md: description_md.map(str::to_string),
            created_at: Some(created_at.to_rfc3339()),
            deadline: deadline.to_rfc3339(),
            problem_count: i32::try_from(problems.len()).unwrap_or(0),
            allow_late,
            late_penalty_pct: penalty,
            problems,
        }))
    }

    pub async fn delete_class_assignment(
        &self,
        class_code: &str,
        assignment_id: i64,
        actor_id: i64,
        actor_role: UserRole,
    ) -> Result<Result<(), ClassActionError>, String> {
        let client = self.client().await?;
        let class_row = client
            .query_opt(
                "SELECT id, instructor_id FROM classes WHERE UPPER(code) = UPPER($1) AND is_archived = FALSE",
                &[&class_code],
            )
            .await
            .map_err(|e| format!("Failed to lookup class for assignment delete: {e}"))?;
        let Some(cr) = class_row else {
            return Ok(Err(ClassActionError::NotFound(format!(
                "Không tìm thấy lớp '{class_code}'."
            ))));
        };
        let class_id: i64 = cr.get(0);
        let instructor_id: i64 = cr.get(1);
        if !actor_role.is_admin() && instructor_id != actor_id {
            return Ok(Err(ClassActionError::Forbidden(
                "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được xoá bài tập.".to_string(),
            )));
        }

        let deleted = client
            .execute(
                "DELETE FROM class_assignments WHERE id = $1 AND class_id = $2",
                &[&assignment_id, &class_id],
            )
            .await
            .map_err(|e| format!("Failed to delete assignment {assignment_id}: {e}"))?;
        if deleted == 0 {
            return Ok(Err(ClassActionError::NotFound(format!(
                "Không tìm thấy bài tập #{assignment_id} trong lớp '{class_code}'."
            ))));
        }
        Ok(Ok(()))
    }

    /// Removes a student from a classroom (instructor/Admin removes any member; member removes self) (#88).
    pub async fn remove_class_member(
        &self,
        class_code: &str,
        target_user_id: i64,
        actor_id: i64,
        actor_role: UserRole,
    ) -> Result<Result<(), ClassActionError>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id, instructor_id FROM classes WHERE UPPER(code) = UPPER($1) AND is_archived = FALSE",
                &[&class_code],
            )
            .await
            .map_err(|e| format!("Failed to lookup class for member removal: {e}"))?;
        let Some(r) = row else {
            return Ok(Err(ClassActionError::NotFound(format!(
                "Không tìm thấy lớp '{class_code}'."
            ))));
        };
        let class_id: i64 = r.get(0);
        let instructor_id: i64 = r.get(1);
        let can_manage = actor_role.is_admin() || instructor_id == actor_id;
        if !can_manage && target_user_id != actor_id {
            return Ok(Err(ClassActionError::Forbidden(
                "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được xoá thành viên khác."
                    .to_string(),
            )));
        }

        let deleted = client
            .execute(
                "DELETE FROM class_members WHERE class_id = $1 AND user_id = $2",
                &[&class_id, &target_user_id],
            )
            .await
            .map_err(|e| format!("Failed to remove member from class: {e}"))?;
        if deleted == 0 {
            return Ok(Err(ClassActionError::NotFound(
                "Thành viên này không có trong lớp học.".to_string(),
            )));
        }
        Ok(Ok(()))
    }

    /// Determines whether the viewer is the class instructor/admin, an enrolled member, or unauthorized (#88).
    pub async fn check_class_gradebook_viewer(
        &self,
        class_code: &str,
        viewer_id: i64,
        viewer_role: UserRole,
    ) -> Result<GradebookAccess, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT c.id,
                        c.instructor_id,
                        EXISTS (SELECT 1 FROM class_members cm WHERE cm.class_id = c.id AND cm.user_id = $2)
                 FROM classes c
                 WHERE UPPER(c.code) = UPPER($1)
                   AND c.is_archived = FALSE",
                &[&class_code, &viewer_id],
            )
            .await
            .map_err(|e| format!("Failed to check class gradebook access: {e}"))?;
        let Some(r) = row else {
            return Ok(GradebookAccess::NotFound);
        };
        let class_id: i64 = r.get(0);
        let instructor_id: i64 = r.get(1);
        let is_member: bool = r.get(2);
        if viewer_role.is_admin() || instructor_id == viewer_id {
            Ok(GradebookAccess::Instructor(class_id))
        } else if is_member {
            Ok(GradebookAccess::Member(class_id))
        } else {
            Ok(GradebookAccess::Forbidden)
        }
    }

    /// Ensures the class exists and the actor is either its instructor or an administrator.
    pub async fn check_class_instructor_access(
        &self,
        target: GradebookClass<'_>,
        actor_id: i64,
        actor_role: UserRole,
    ) -> Result<Result<i64, ClassActionError>, String> {
        let client = self.client().await?;
        let row = match target {
            GradebookClass::Code(code) => client.query_opt(
                "SELECT id, instructor_id FROM classes WHERE UPPER(code) = UPPER($1) AND is_archived = FALSE",
                &[&code],
            ).await,
            GradebookClass::Id(id) => client.query_opt(
                "SELECT id, instructor_id FROM classes WHERE id = $1 AND is_archived = FALSE",
                &[&id],
            ).await,
        }
        .map_err(|e| format!("Failed to check class instructor access: {e}"))?;

        let Some(r) = row else {
            return Ok(Err(ClassActionError::NotFound(format!(
                "Không tìm thấy lớp '{target}'."
            ))));
        };
        let class_id: i64 = r.get(0);
        let instructor_id: i64 = r.get(1);
        if !actor_role.is_admin() && instructor_id != actor_id {
            return Ok(Err(ClassActionError::Forbidden(
                "Chỉ giảng viên phụ trách lớp hoặc quản trị viên mới được xem hoặc xuất bảng điểm lớp này."
                    .to_string(),
            )));
        }
        Ok(Ok(class_id))
    }

    pub async fn get_class_grades(
        &self,
        class_id: i64,
        viewer_filter_user_id: Option<i64>,
    ) -> Result<Option<Vec<StudentGradeDto>>, String> {
        let client = self.client().await?;
        let class_row = client
            .query_opt(
                "SELECT id, code FROM classes WHERE id = $1 AND is_archived = FALSE",
                &[&class_id],
            )
            .await
            .map_err(|e| format!("Query class lookup failed: {e}"))?;

        let Some(cr) = class_row else {
            return Ok(None);
        };
        let class_id: i64 = cr.get(0);
        let canonical_code: String = cr.get(1);

        let assigned_rows = client
            .query(
                "SELECT ap.problem_id, ca.deadline, ca.allow_late, ca.late_penalty_pct, ap.points,
                        ca.created_at, ca.id, ca.title, p.code
                 FROM class_assignments ca
                 JOIN assignment_problems ap ON ap.assignment_id = ca.id
                 JOIN problems p ON p.id = ap.problem_id
                 WHERE ca.class_id = $1
                 ORDER BY ca.deadline ASC, ca.id ASC, ap.sort_order ASC, p.id ASC",
                &[&class_id],
            )
            .await
            .map_err(|e| format!("Query class assignment problems failed: {e}"))?;

        struct AssignedItem {
            assignment_id: i64,
            assignment_title: String,
            problem_id: i64,
            problem_code: String,
            deadline: DateTime<Utc>,
            created_at: DateTime<Utc>,
            allow_late: bool,
            late_penalty_pct: i32,
            points: i32,
        }
        let assigned: Vec<AssignedItem> = assigned_rows
            .into_iter()
            .map(|r| AssignedItem {
                problem_id: r.get(0),
                deadline: r.get(1),
                allow_late: r.get(2),
                late_penalty_pct: r.get(3),
                points: r.get(4),
                created_at: r.get(5),
                assignment_id: r.get(6),
                assignment_title: r.get(7),
                problem_code: r.get(8),
            })
            .collect();

        let total_problems_distinct: usize = assigned
            .iter()
            .map(|a| a.problem_id)
            .collect::<HashSet<_>>()
            .len();
        let total_i32 = i32::try_from(total_problems_distinct).unwrap_or(0);
        let now = Utc::now();

        let member_rows = client
            .query(
                "SELECT u.id, COALESCE(u.student_code, u.username), u.full_name, cm.joined_at,
                        u.username
                 FROM class_members cm
                 JOIN users u ON u.id = cm.user_id
                 WHERE cm.class_id = $1
                   AND ($2::bigint IS NULL OR u.id = $2)
                 ORDER BY u.student_code ASC NULLS LAST, u.username ASC",
                &[&class_id, &viewer_filter_user_id],
            )
            .await
            .map_err(|e| format!("Query class members failed: {e}"))?;

        let member_ids: Vec<i64> = member_rows.iter().map(|r| r.get(0)).collect();
        if member_ids.is_empty() {
            return Ok(Some(Vec::new()));
        }

        let problem_ids: Vec<i64> = assigned
            .iter()
            .map(|a| a.problem_id)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();

        // Only consider non-contest submissions created on or after the earliest assignment creation (#87).
        struct SubAttempt {
            is_ac: bool,
            created_at: DateTime<Utc>,
        }
        let mut user_problem_subs: HashMap<(i64, i64), Vec<SubAttempt>> = HashMap::new();
        if let Some(earliest_assignment_at) = assigned.iter().map(|a| a.created_at).min() {
            let sub_rows = client
                .query(
                    "SELECT user_id, problem_id, (verdict = 'Accepted') AS is_ac, created_at
                     FROM submissions
                     WHERE user_id = ANY($1)
                       AND problem_id = ANY($2)
                       AND contest_id IS NULL
                       AND created_at >= $3",
                    &[&member_ids, &problem_ids, &earliest_assignment_at],
                )
                .await
                .map_err(|e| format!("Query class submissions failed: {e}"))?;

            for r in sub_rows {
                user_problem_subs
                    .entry((r.get(0), r.get(1)))
                    .or_default()
                    .push(SubAttempt {
                        is_ac: r.get(2),
                        created_at: r.get(3),
                    });
            }
        }

        let mut out = Vec::with_capacity(member_rows.len());
        for r in member_rows {
            let uid: i64 = r.get(0);
            let joined_at: DateTime<Utc> = r.get(3);
            let mut best_by_problem: HashMap<i64, (f64, f64, bool)> = HashMap::new();
            let mut best_due_by_problem: HashMap<i64, (f64, f64)> = HashMap::new();
            let mut earliest_cutoff_by_problem: HashMap<i64, DateTime<Utc>> = HashMap::new();
            let mut problem_details = Vec::with_capacity(assigned.len());

            for item in &assigned {
                let cutoff = item.created_at.max(joined_at);
                earliest_cutoff_by_problem
                    .entry(item.problem_id)
                    .and_modify(|existing| {
                        if cutoff < *existing {
                            *existing = cutoff;
                        }
                    })
                    .or_insert(cutoff);

                let first_ac = user_problem_subs
                    .get(&(uid, item.problem_id))
                    .and_then(|list| {
                        list.iter()
                            .filter(|s| s.is_ac && s.created_at >= cutoff)
                            .map(|s| s.created_at)
                            .min()
                    });
                let (earned, solved, is_late) = score_assignment_problem(
                    first_ac,
                    item.deadline,
                    item.allow_late,
                    item.late_penalty_pct,
                    item.points,
                );
                let is_due = item.deadline <= now;
                let status = if solved {
                    if is_late {
                        "late"
                    } else {
                        "solved"
                    }
                } else {
                    "unsolved"
                };
                problem_details.push(StudentProblemGradeDto {
                    assignment_id: item.assignment_id,
                    assignment_title: item.assignment_title.clone(),
                    problem_id: item.problem_id,
                    problem_code: item.problem_code.clone(),
                    status: status.to_string(),
                    earned_points: (earned * 100.0).round() / 100.0,
                    max_points: item.points,
                    is_due,
                });

                let max_pts = f64::from(item.points.max(0));
                let entry = best_by_problem
                    .entry(item.problem_id)
                    .or_insert((0.0, max_pts, false));
                if earned > entry.0 {
                    entry.0 = earned;
                }
                if max_pts > entry.1 {
                    entry.1 = max_pts;
                }
                if solved {
                    entry.2 = true;
                }

                if is_due {
                    let due_entry = best_due_by_problem
                        .entry(item.problem_id)
                        .or_insert((0.0, max_pts));
                    if earned > due_entry.0 {
                        due_entry.0 = earned;
                    }
                    if max_pts > due_entry.1 {
                        due_entry.1 = max_pts;
                    }
                }
            }

            let mut earned_sum = 0.0;
            let mut possible_sum = 0.0;
            let mut solved_count = 0i32;
            for (earned, max_pts, solved) in best_by_problem.values() {
                earned_sum += earned;
                possible_sum += max_pts;
                if *solved {
                    solved_count += 1;
                }
            }

            let grade_10 = if possible_sum > 0.0 {
                ((earned_sum / possible_sum) * 10.0 * 100.0).round() / 100.0
            } else {
                0.0
            };

            let due_total_problems = i32::try_from(best_due_by_problem.len()).unwrap_or(0);
            let mut due_earned_sum = 0.0;
            let mut due_possible_sum = 0.0;
            for (earned, max_pts) in best_due_by_problem.values() {
                due_earned_sum += earned;
                due_possible_sum += max_pts;
            }
            let due_grade_10 = if due_possible_sum > 0.0 {
                ((due_earned_sum / due_possible_sum) * 10.0 * 100.0).round() / 100.0
            } else {
                0.0
            };

            let mut submissions_count_usize = 0usize;
            let mut last_sub: Option<DateTime<Utc>> = None;
            for (pid, cutoff) in &earliest_cutoff_by_problem {
                if let Some(list) = user_problem_subs.get(&(uid, *pid)) {
                    for attempt in list.iter().filter(|s| s.created_at >= *cutoff) {
                        submissions_count_usize += 1;
                        last_sub = Some(match last_sub {
                            Some(prev) => prev.max(attempt.created_at),
                            None => attempt.created_at,
                        });
                    }
                }
            }
            let submissions_count = i32::try_from(submissions_count_usize).unwrap_or(0);
            out.push(StudentGradeDto {
                user_id: uid,
                username: r.get(4),
                student_code: r.get(1),
                full_name: r.get(2),
                class_code: canonical_code.clone(),
                solved_problems: solved_count,
                total_problems: total_i32,
                grade_10,
                due_grade_10,
                due_total_problems,
                submissions_count,
                last_submission_at: last_sub.map(|t| t.to_rfc3339()),
                problem_details,
            });
        }

        Ok(Some(out))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod submission_recovery_tests {
    use super::*;

    /// Requires an isolated PostgreSQL database supplied in TEST_DATABASE_URL.
    #[tokio::test]
    #[ignore = "requires an isolated PostgreSQL database"]
    async fn case_decisions_and_deductions_are_saved_replaced_and_removed() {
        let url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL");
        let db = Database::connect(&url).expect("database configuration");
        // Every boot runs the migrations again: the second run must not fail.
        for _ in 0..2 {
            db.ensure_schema_and_seed("recovery-test-password")
                .await
                .expect("schema");
        }
        let client = db.client().await.expect("fixture connection");
        let slug: String = client
            .query_one("SELECT 'review-' || gen_random_uuid()::text", &[])
            .await
            .expect("unique slug")
            .get(0);
        let contest: i64 = client
            .query_one(
                "INSERT INTO contests (slug, title, start_time, end_time)
             VALUES ($1, 'Review test', now() - interval '1 hour', now()) RETURNING id",
                &[&slug],
            )
            .await
            .expect("fixture contest")
            .get(0);
        let user: i64 = client
            .query_one("SELECT MIN(id) FROM users", &[])
            .await
            .expect("seeded user")
            .get(0);
        let problem: i64 = client
            .query_one("SELECT MIN(id) FROM problems", &[])
            .await
            .expect("seeded problem")
            .get(0);

        for decision in ["meet", "ok"] {
            db.set_case_decision(contest, "case-1", Some(decision), user)
                .await
                .expect("save decision");
            let saved = db.list_case_decisions(contest).await.expect("decisions");
            assert_eq!(saved.get("case-1").map(String::as_str), Some(decision));
        }
        db.set_case_decision(contest, "case-1", None, user)
            .await
            .expect("remove decision");
        assert!(db
            .list_case_decisions(contest)
            .await
            .expect("decisions")
            .is_empty());

        for percent in [25, 100] {
            db.set_contest_deduction(contest, user, problem, percent, user)
                .await
                .expect("save deduction");
            assert_eq!(
                db.list_contest_deductions(contest)
                    .await
                    .expect("deductions"),
                vec![(user, problem, percent)]
            );
        }
        db.set_contest_deduction(contest, user, problem, 0, user)
            .await
            .expect("remove deduction");
        assert!(db
            .list_contest_deductions(contest)
            .await
            .expect("deductions")
            .is_empty());
    }

    /// Requires an isolated PostgreSQL database supplied in TEST_DATABASE_URL.
    #[tokio::test]
    #[ignore = "requires an isolated PostgreSQL database"]
    async fn pending_and_expired_claims_are_recovered_and_old_workers_are_fenced() {
        let url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL");
        let db = Database::connect(&url).expect("database configuration");
        db.ensure_schema_and_seed("recovery-test-password")
            .await
            .expect("schema");
        let client = db.client().await.expect("fixture connection");
        let suffix: String = client
            .query_one("SELECT replace(gen_random_uuid()::text, '-', '')", &[])
            .await
            .expect("unique suffix")
            .get(0);
        let username = format!("recovery_{suffix}");
        let email = format!("{suffix}@recovery.test");
        let user: i64 = client
            .query_one(
                "INSERT INTO users (username, email, full_name, password_hash)
             VALUES ($1, $2, 'Recovery test', 'unused') RETURNING id",
                &[&username, &email],
            )
            .await
            .expect("fixture user")
            .get(0);
        let env_slug = format!("recovery-{suffix}");
        let environment: i64 = client
            .query_one(
                "INSERT INTO db_environments (slug, name, allowed_tables)
             VALUES ($1, 'Recovery test', '{}') RETURNING id",
                &[&env_slug],
            )
            .await
            .expect("fixture environment")
            .get(0);
        let code = &suffix[..30];
        let problem: i64 = client.query_one(
            "INSERT INTO problems (code, slug, title, environment_id, statement_md, solution_queries)
             VALUES ($1, $2, 'Recovery test', $3, '', '{}') RETURNING id",
            &[&code, &env_slug, &environment],
        ).await.expect("fixture problem").get(0);
        let dataset: i64 = client
            .query_one(
                "INSERT INTO environment_datasets
             (environment_id, dialect, dataset_name, schema_namespace, ddl_script, seed_script)
             VALUES ($1, 'sqlite', 'Recovery test', $2, '', '') RETURNING id",
                &[&environment, &env_slug],
            )
            .await
            .expect("fixture dataset")
            .get(0);
        let contest: i64 = client
            .query_one(
                "INSERT INTO contests (slug, title, start_time, end_time)
             VALUES ($1, 'Recovery test', now() - interval '1 hour', now() + interval '1 hour')
             RETURNING id",
                &[&env_slug],
            )
            .await
            .expect("fixture contest")
            .get(0);
        client
            .execute(
                "INSERT INTO contest_problems (contest_id, problem_id, display_label)
             VALUES ($1, $2, 'A')",
                &[&contest, &problem],
            )
            .await
            .expect("fixture contest problem");
        let submission = db
            .create_submission(
                user,
                problem,
                Some(contest),
                Dialect::Sqlite,
                "SELECT 1",
                0,
                1,
                None,
            )
            .await
            .expect("pending submission");

        // Competing instances may discover a row before its in-memory dispatch.
        let (left, right) = tokio::join!(
            db.claim_submission(None),
            db.claim_submission(Some(submission))
        );
        let left = left.expect("left claim");
        let right = right.expect("right claim");
        assert_ne!(left.is_some(), right.is_some());
        let old = left.or(right).expect("one winner").1;
        assert!(db
            .renew_submission_claim(submission, old)
            .await
            .expect("renew"));
        assert!(db
            .insert_submission_test_result(
                submission,
                old,
                dataset,
                Verdict::WrongAnswer,
                1,
                None,
                0
            )
            .await
            .expect("initial test result"));

        // Advance database time deterministically without sleeping.
        client.execute("UPDATE submissions SET judge_lease_until = clock_timestamp() - interval '1 second' WHERE id = $1", &[&submission])
            .await.expect("expire claim");
        assert!(!db
            .renew_submission_claim(submission, old)
            .await
            .expect("expired renewal"));
        let new = db
            .claim_submission(Some(submission))
            .await
            .expect("recovery claim")
            .expect("recovered")
            .1;
        assert!(new > old);
        assert!(!db
            .insert_submission_test_result(
                submission,
                old,
                dataset,
                Verdict::Accepted,
                1,
                None,
                100
            )
            .await
            .expect("stale test result"));
        assert!(!db
            .update_submission_verdict(
                submission,
                old,
                Verdict::Accepted,
                100,
                1,
                1,
                None,
                None,
                None,
                None,
                problem,
                user
            )
            .await
            .expect("stale verdict"));
        let count: i64 = client
            .query_one(
                "SELECT count(*) FROM submission_test_results WHERE submission_id = $1",
                &[&submission],
            )
            .await
            .expect("result count")
            .get(0);
        assert_eq!(count, 0);
        assert!(db
            .insert_submission_test_result(
                submission,
                new,
                dataset,
                Verdict::Accepted,
                1,
                None,
                100
            )
            .await
            .expect("recovered test result"));
        assert!(db
            .update_submission_verdict(
                submission,
                new,
                Verdict::Accepted,
                100,
                1,
                1,
                None,
                None,
                None,
                None,
                problem,
                user
            )
            .await
            .expect("recovered verdict"));
        assert!(!db
            .update_submission_verdict(
                submission,
                new,
                Verdict::Accepted,
                100,
                1,
                1,
                None,
                None,
                None,
                None,
                problem,
                user
            )
            .await
            .expect("duplicate verdict"));
        let row = client.query_one(
            "SELECT s.verdict::text, p.submission_count, p.accepted_count, u.submission_count, u.solved_count
             FROM submissions s JOIN problems p ON p.id = s.problem_id JOIN users u ON u.id = s.user_id
             WHERE s.id = $1", &[&submission],
        ).await.expect("final state");
        assert_eq!(row.get::<_, String>(0), "Accepted");
        for index in 1..5 {
            assert_eq!(row.get::<_, i32>(index), 1);
        }
        let repeated = db
            .create_submission(user, problem, None, Dialect::Sqlite, "SELECT 1", 0, 1, None)
            .await
            .expect("repeated submission");
        let system_error = db
            .create_submission(user, problem, None, Dialect::Sqlite, "SELECT 1", 0, 1, None)
            .await
            .expect("system-error submission");
        let (_, repeated_generation) = db
            .claim_submission(Some(repeated))
            .await
            .expect("claim repeated")
            .expect("repeated claim");
        let (_, error_generation) = db
            .claim_submission(Some(system_error))
            .await
            .expect("claim error")
            .expect("error claim");
        let (ac_result, error_result) = tokio::join!(
            db.update_submission_verdict(
                repeated,
                repeated_generation,
                Verdict::Accepted,
                100,
                1,
                1,
                None,
                None,
                None,
                None,
                problem,
                user
            ),
            db.update_submission_verdict(
                system_error,
                error_generation,
                Verdict::SystemError,
                0,
                0,
                1,
                None,
                None,
                None,
                None,
                problem,
                user
            ),
        );
        assert!(ac_result.expect("repeated verdict"));
        assert!(error_result.expect("system-error verdict"));
        let counts = client
            .query_one(
                "SELECT u.submission_count, u.solved_count, p.submission_count, p.accepted_count
             FROM users u CROSS JOIN problems p WHERE u.id = $1 AND p.id = $2",
                &[&user, &problem],
            )
            .await
            .expect("counts");
        assert_eq!(
            (
                counts.get::<_, i32>(0),
                counts.get::<_, i32>(1),
                counts.get::<_, i32>(2),
                counts.get::<_, i32>(3)
            ),
            (2, 1, 2, 2)
        );
        client
            .execute(
                "UPDATE users SET submission_count = 42, solved_count = 60 WHERE id = $1",
                &[&user],
            )
            .await
            .expect("corrupt user counters");
        client
            .execute(
                "UPDATE problems SET submission_count = 42, accepted_count = 60 WHERE id = $1",
                &[&problem],
            )
            .await
            .expect("corrupt problem counters");
        client
            .execute(
                "DELETE FROM sqljudge_migrations WHERE name = '0009_reconcile_submission_counters'",
                &[],
            )
            .await
            .expect("reset migration marker in isolated database");
        let second_client = db.client().await.expect("second migration connection");
        let (first, second) = tokio::join!(
            client.batch_execute(RECONCILE_SUBMISSION_COUNTERS_SQL),
            second_client.batch_execute(RECONCILE_SUBMISSION_COUNTERS_SQL),
        );
        first.expect("first reconciliation");
        second.expect("concurrent reconciliation");
        drop(second_client);
        db.ensure_schema_and_seed("recovery-test-password")
            .await
            .expect("repeated startup");
        let counts = client
            .query_one(
                "SELECT u.submission_count, u.solved_count, p.submission_count, p.accepted_count
             FROM users u CROSS JOIN problems p WHERE u.id = $1 AND p.id = $2",
                &[&user, &problem],
            )
            .await
            .expect("reconciled counts");
        assert_eq!(
            (
                counts.get::<_, i32>(0),
                counts.get::<_, i32>(1),
                counts.get::<_, i32>(2),
                counts.get::<_, i32>(3)
            ),
            (2, 1, 2, 2)
        );
        client
            .execute("UPDATE users SET solved_count = 60 WHERE id = $1", &[&user])
            .await
            .expect("change after repair");
        client
            .batch_execute(RECONCILE_SUBMISSION_COUNTERS_SQL)
            .await
            .expect("repeat migration");
        let solved: i32 = client
            .query_one("SELECT solved_count FROM users WHERE id = $1", &[&user])
            .await
            .expect("one-time marker")
            .get(0);
        assert_eq!(solved, 60);
        let standing_count: i64 = client
            .query_one(
                "SELECT count(*) FROM contest_standings WHERE contest_id = $1 AND user_id = $2",
                &[&contest, &user],
            )
            .await
            .expect("contest standing")
            .get(0);
        assert_eq!(standing_count, 1);
        client
            .execute("DELETE FROM contests WHERE id = $1", &[&contest])
            .await
            .expect("delete contest");
        client
            .execute("DELETE FROM users WHERE id = $1", &[&user])
            .await
            .expect("delete user");
        client
            .execute("DELETE FROM problems WHERE id = $1", &[&problem])
            .await
            .expect("delete problem");
        client
            .execute("DELETE FROM db_environments WHERE id = $1", &[&environment])
            .await
            .expect("delete environment");
    }
}
