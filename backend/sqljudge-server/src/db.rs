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
    ClassroomAssignmentDto, ClassroomDto, ContestRecord, ContestStandingRecord, DatasetSummaryDto,
    EnvironmentRecord, EnvironmentSummaryDto, PlagiarismCluster, PlagiarismUserInfo,
    ProblemDatasetRecord, ProblemEditorDto, ProblemRecord, ProblemScoreboardCell, RoleAuditLog,
    StudentGradeDto, SubmissionRecord, TagDto, UserRecord, WrongSolutionDto,
};
use crate::problem_bank::{BankEnvironment, ProblemBank, BANK_DIALECT, BANK_NAMESPACE_PREFIX};

const GENESIS_SQL: &str = include_str!("../../../migrations/0001_sqljudge_genesis.sql");
const PROBLEM_WRONG_SOLUTIONS_SQL: &str =
    include_str!("../../../migrations/0003_problem_wrong_solutions.sql");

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

    async fn client(&self) -> Result<deadpool_postgres::Client, String> {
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
            .batch_execute(PROBLEM_WRONG_SOLUTIONS_SQL)
            .await
            .map_err(|e| format!("Failed to apply problem_wrong_solutions migration: {e}"))?;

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
                 VALUES ('admin', 'admin@sqljudge.uit.edu.vn', NULL, 'Super Administrator', $1, 'admin', 2400, 2400, 50, 120)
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
                 VALUES ('instructor_khanhvi', 'khanhvi@uit.edu.vn', 'GV202401', 'Dr. Khanh Vi', $1, 'subadmin', 1, NOW(), 2100, 2100, 40, 85)
                 ON CONFLICT (username) DO NOTHING",
                &[&demo_hash],
            )
            .await
            .map_err(|e| format!("Failed to seed subadmin user: {e}"))?;

        client
            .execute(
                "INSERT INTO users (username, email, student_code, full_name, password_hash, role, rating, max_rating, solved_count, submission_count)
                 VALUES ('student_baryuh', 'baryuh@student.uit.edu.vn', '22520001', 'Nguyen Gia Huy', $1, 'member', 1650, 1680, 15, 32)
                 ON CONFLICT (username) DO NOTHING",
                &[&demo_hash],
            )
            .await
            .map_err(|e| format!("Failed to seed student user: {e}"))?;

        client
            .execute(
                "INSERT INTO users (username, email, student_code, full_name, password_hash, role, rating, max_rating, solved_count, submission_count)
                 VALUES ('student_mai', 'mai@student.uit.edu.vn', '22520145', 'Tran Thi Mai', $1, 'member', 1580, 1610, 14, 28)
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
                         TRUE, $2, 100, 15, 22, TRUE, $3)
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
                         TRUE, $2, 100, 28, 45, TRUE, $3)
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
                         TRUE, $2, 100, 41, 58, TRUE, $3)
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
                "INSERT INTO classes (code, name, semester, instructor_id)
                 VALUES ('IT004.O21.1', 'Co So Du Lieu (Database Systems)', 'HK1-2026', $1)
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
    /// Datasets dropped from the bank are deleted; problems dropped from a bank environment are
    /// hidden rather than deleted so their submissions stay readable.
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
                                           forbidden_ast_keywords, solution_queries, verification_queries, is_visible, created_by)
                     VALUES ($1, $2, $3, $4, $5::text::problem_difficulty, $6::text::problem_mode, $7,
                             $8, FALSE, $9, $10, $11, $12, $13, TRUE, $14)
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
             WHERE environment_id = ANY($1) AND NOT (slug = ANY($2)) AND is_visible",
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
    ) -> Result<UserRecord, String> {
        let client = self.client().await?;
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
            .map_err(|e| format!("Failed to create user '{username}': {e}"))?;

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

    pub async fn get_environment_by_slug(
        &self,
        slug: &str,
    ) -> Result<Option<EnvironmentRecord>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id, slug, name, description_md, allowed_tables, schema_metadata
                 FROM db_environments WHERE slug = $1",
                &[&slug],
            )
            .await
            .map_err(|e| format!("Query get_environment_by_slug failed: {e}"))?;

        Ok(row.map(|r| EnvironmentRecord {
            id: r.get(0),
            slug: r.get(1),
            name: r.get(2),
            description_md: r.get(3),
            allowed_tables: r.get(4),
            schema_metadata: r.get(5),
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

    pub async fn list_bank_environment_ids(&self) -> Result<HashSet<i64>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT DISTINCT environment_id
                 FROM environment_datasets
                 WHERE schema_namespace LIKE 'bank!_%' ESCAPE '!'",
                &[],
            )
            .await
            .map_err(|e| format!("Query list_bank_environment_ids failed: {e}"))?;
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
                        ) AS is_custom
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
                    dataset_count,
                    datasets,
                }
            })
            .collect())
    }

    pub async fn upsert_custom_environment(
        &self,
        env: &BankEnvironment,
        created_by: i64,
    ) -> Result<Result<EnvironmentSummaryDto, String>, String> {
        let mut client = self.client().await?;
        let tx = client
            .transaction()
            .await
            .map_err(|e| format!("Failed to begin environment transaction: {e}"))?;

        let existing = tx
            .query_opt(
                "SELECT e.id,
                        EXISTS (
                            SELECT 1 FROM environment_datasets ed
                            WHERE ed.environment_id = e.id
                              AND ed.schema_namespace LIKE 'bank!_%' ESCAPE '!'
                        )
                 FROM db_environments e
                 WHERE e.slug = $1",
                &[&env.slug],
            )
            .await
            .map_err(|e| format!("Failed to check environment '{}': {e}", env.slug))?;

        if let Some(row) = existing {
            let is_bank: bool = row.get(1);
            if is_bank {
                return Ok(Err(format!(
                    "Environment '{}' is managed by problem-bank/ files; create a new slug instead.",
                    env.slug
                )));
            }
        }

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
                    &created_by,
                ],
            )
            .await
            .map_err(|e| format!("Failed to save environment '{}': {e}", env.slug))?
            .get(0);

        tx.execute(
            "DELETE FROM environment_datasets
             WHERE environment_id = $1 AND schema_namespace LIKE 'custom!_%' ESCAPE '!'",
            &[&env_id],
        )
        .await
        .map_err(|e| format!("Failed to replace custom datasets: {e}"))?;

        let dialect = BANK_DIALECT.as_str();
        let mut datasets = Vec::with_capacity(env.datasets.len());
        for ds in &env.datasets {
            let ds_id: i64 = tx
                .query_one(
                    "INSERT INTO environment_datasets (environment_id, dialect, dataset_name, schema_namespace, is_public, weight_score, ddl_script, seed_script)
                     VALUES ($1, $2::text::sql_dialect, $3, $4, $5, $6, $7, $8)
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
                .map_err(|e| format!("Failed to insert dataset '{}': {e}", ds.name))?
                .get(0);
            datasets.push(DatasetSummaryDto {
                id: ds_id,
                dataset_name: ds.name.clone(),
                is_public: ds.is_public,
                weight_score: ds.weight_score,
            });
        }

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
            dataset_count,
            datasets,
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
            .query_one(
                "SELECT EXISTS (
                     SELECT 1 FROM environment_datasets
                     WHERE environment_id = $1
                       AND schema_namespace LIKE 'bank!_%' ESCAPE '!'
                 )",
                &[&p.environment_id],
            )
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
        created_by: i64,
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
                "SELECT e.id,
                        EXISTS (
                            SELECT 1 FROM environment_datasets ed
                            WHERE ed.environment_id = e.id
                              AND ed.schema_namespace LIKE 'bank!_%' ESCAPE '!'
                        ) AS is_bank
                 FROM db_environments e
                 WHERE e.slug = $1",
                &[&environment_slug],
            )
            .await
            .map_err(|e| format!("Failed to lookup environment: {e}"))?;
        let Some(env_row) = env_row else {
            return Ok(Err((
                404,
                "ENVIRONMENT_NOT_FOUND",
                format!("Environment '{environment_slug}' not found."),
            )));
        };
        let env_id: i64 = env_row.get(0);
        let env_is_bank: bool = env_row.get(1);
        if env_is_bank {
            return Ok(Err((
                409,
                "BANK_PROBLEM_PROTECTED",
                format!(
                    "Environment '{environment_slug}' belongs to problem-bank/; create and select a custom environment instead."
                ),
            )));
        }

        let existing_prob = tx
            .query_opt(
                "SELECT EXISTS (
                     SELECT 1 FROM environment_datasets ed
                     WHERE ed.environment_id = p.environment_id
                       AND ed.schema_namespace LIKE 'bank!_%' ESCAPE '!'
                 ) AS in_bank_env
                 FROM problems p
                 WHERE p.slug = $1",
                &[&slug],
            )
            .await
            .map_err(|e| format!("Failed to check problem slug ownership: {e}"))?;
        let existing_in_bank: Option<bool> = existing_prob.map(|r| r.get(0));
        if is_bank_slug || existing_in_bank == Some(true) {
            return Ok(Err((
                409,
                "BANK_PROBLEM_PROTECTED",
                format!(
                    "Problem '{slug}' belongs to problem-bank/ and cannot be modified from the web editor."
                ),
            )));
        }
        if !allow_overwrite && existing_in_bank.is_some() {
            return Ok(Err((
                409,
                "PROBLEM_SLUG_EXISTS",
                format!(
                    "Problem slug '{slug}' already exists; use PUT /api/v1/subadmin/problems/{slug} to update it."
                ),
            )));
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
                format!("Problem code '{code}' already exists on another problem."),
            )));
        }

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
                     TRUE, $16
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
                     is_visible = TRUE,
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
                    &created_by,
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
                 ON CONFLICT (slug) DO UPDATE SET name = EXCLUDED.name",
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
            tags,
            starter_queries,
        }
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
                        p.accepted_count, p.submission_count
                 FROM problems p
                 JOIN db_environments e ON e.id = p.environment_id
                 WHERE p.is_visible = TRUE
                 ORDER BY p.id ASC",
                &[],
            )
            .await
            .map_err(|e| format!("Query list_problems failed: {e}"))?;

        let ids: Vec<i64> = rows.iter().map(|r| r.get(0)).collect();
        let mut tags_map = self.fetch_tags_for_problems(&client, &ids).await?;

        Ok(rows
            .iter()
            .map(|r| {
                let id: i64 = r.get(0);
                let tags = tags_map.remove(&id).unwrap_or_default();
                Self::row_to_problem(r, tags)
            })
            .collect())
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
                        p.accepted_count, p.submission_count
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
                        p.accepted_count, p.submission_count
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

    pub async fn insert_submission_test_result(
        &self,
        submission_id: i64,
        dataset_id: i64,
        verdict: Verdict,
        execution_time_ms: u64,
        actual_row_count: Option<usize>,
        score_awarded: i32,
    ) -> Result<(), String> {
        let client = self.client().await?;
        let v_str = verdict_to_str(verdict);
        let exec_i32 = i32::try_from(execution_time_ms).unwrap_or(i32::MAX);
        let rows_i32 = actual_row_count.map(|n| i32::try_from(n).unwrap_or(i32::MAX));

        client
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

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn update_submission_verdict(
        &self,
        submission_id: i64,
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
    ) -> Result<(), String> {
        let mut client = self.client().await?;
        let tx = client
            .transaction()
            .await
            .map_err(|e| format!("Failed to begin update_submission_verdict tx: {e}"))?;

        let v_str = verdict_to_str(verdict);
        let passed_i32 = i32::try_from(passed_test_count).unwrap_or(i32::MAX);
        let total_i32 = i32::try_from(total_test_count).unwrap_or(i32::MAX);
        let exec_i32 = execution_time_ms.map(|ms| i32::try_from(ms).unwrap_or(i32::MAX));
        let diff_json = diff_payload.and_then(|d| serde_json::to_value(d).ok());

        let is_first_ac_for_user = if verdict == Verdict::Accepted {
            let prior: i64 = tx
                .query_one(
                    "SELECT COUNT(*) FROM submissions
                     WHERE user_id = $1 AND problem_id = $2 AND verdict = 'Accepted' AND id <> $3",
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
                 judged_at = NOW()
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

        tx.commit()
            .await
            .map_err(|e| format!("Failed to commit submission verdict update: {e}"))?;

        Ok(())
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

    pub async fn list_submissions(&self, limit: i64) -> Result<Vec<SubmissionRecord>, String> {
        let client = self.client().await?;
        let capped = limit.clamp(1, 200);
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
                 ORDER BY s.created_at DESC
                 LIMIT $1",
                &[&capped],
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
                        is_published, created_by, created_at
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
                        is_published, created_by, created_at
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
                        is_published, created_by, created_at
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
                    access_password_hash, is_published, created_by, class_id
                 ) VALUES (
                    $1, $2, $3, $4::text::scoring_rule,
                    COALESCE((SELECT array_agg(x::sql_dialect) FROM unnest($5::text[]) AS x), '{mssql}'::sql_dialect[]),
                    $6, $7, $8, $9, $10, $11, $12, $13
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
                "SELECT rule_type::text, start_time, freeze_time, penalty_minutes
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
                "SELECT id, problem_id, verdict::text, passed_test_count, total_test_count, created_at
                 FROM submissions
                 WHERE contest_id = $1 AND user_id = $2
                 ORDER BY created_at ASC, id ASC",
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

        tx.commit()
            .await
            .map_err(|e| format!("Failed to commit contest standing update: {e}"))?;
        Ok(())
    }

    pub async fn get_plagiarism_clusters(
        &self,
        contest_id: i64,
    ) -> Result<Vec<PlagiarismCluster>, String> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT p.code,
                        a.user_id, ua.username, ua.student_code, a.created_at, host(a.submitter_ip)::text,
                        b.user_id, ub.username, ub.student_code, b.created_at, host(b.submitter_ip)::text,
                        ABS(EXTRACT(EPOCH FROM (a.created_at - b.created_at)))::bigint AS delta_sec
                 FROM submissions a
                 JOIN submissions b ON a.contest_id = b.contest_id
                                    AND a.problem_id = b.problem_id
                                    AND a.ast_fingerprint IS NOT NULL
                                    AND a.ast_fingerprint = b.ast_fingerprint
                                    AND a.user_id < b.user_id
                 JOIN problems p ON p.id = a.problem_id
                 JOIN users ua ON ua.id = a.user_id
                 JOIN users ub ON ub.id = b.user_id
                 WHERE a.contest_id = $1
                 ORDER BY a.created_at DESC
                 LIMIT 50",
                &[&contest_id],
            )
            .await
            .map_err(|e| format!("Query get_plagiarism_clusters failed: {e}"))?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let ip_a: Option<String> = r.get(5);
                let ip_b: Option<String> = r.get(10);
                let shared_ip = ip_a.is_some() && ip_a == ip_b;
                PlagiarismCluster {
                    problem_code: r.get(0),
                    similarity_score: 1.0,
                    match_type: "EXACT_AST_MATCH".to_string(),
                    user_a: PlagiarismUserInfo {
                        id: r.get(1),
                        username: r.get(2),
                        student_code: r.get(3),
                        submitted_at: r.get(4),
                        ip: ip_a,
                    },
                    user_b: PlagiarismUserInfo {
                        id: r.get(6),
                        username: r.get(7),
                        student_code: r.get(8),
                        submitted_at: r.get(9),
                        ip: ip_b,
                    },
                    time_delta_sec: r.get(11),
                    shared_ip,
                }
            })
            .collect())
    }

    /// Id of the class with this code, if it exists.
    pub async fn get_class_id_by_code(&self, code: &str) -> Result<Option<i64>, String> {
        let client = self.client().await?;
        let row = client
            .query_opt("SELECT id FROM classes WHERE code = $1", &[&code])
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

    pub async fn list_classes(&self) -> Result<Vec<ClassroomDto>, String> {
        let client = self.client().await?;
        let problem_count: i64 = client
            .query_one("SELECT COUNT(*) FROM problems WHERE is_visible = TRUE", &[])
            .await
            .map_err(|e| format!("Failed to count visible problems: {e}"))?
            .get(0);

        let rows = client
            .query(
                "SELECT c.id, c.code, c.name, c.semester, u.full_name,
                        (SELECT COUNT(*) FROM class_members cm WHERE cm.class_id = c.id)::bigint
                 FROM classes c
                 JOIN users u ON u.id = c.instructor_id
                 WHERE c.is_archived = FALSE
                 ORDER BY c.id ASC",
                &[],
            )
            .await
            .map_err(|e| format!("Query list_classes failed: {e}"))?;

        let total_p = i32::try_from(problem_count).unwrap_or(0);
        Ok(rows
            .into_iter()
            .map(|r| {
                let cid: i64 = r.get(0);
                ClassroomDto {
                    id: cid,
                    code: r.get(1),
                    name: r.get(2),
                    semester: r.get(3),
                    instructor_name: r.get(4),
                    student_count: i32::try_from(r.get::<_, i64>(5)).unwrap_or(0),
                    problem_count: total_p,
                    assignments: vec![ClassroomAssignmentDto {
                        id: cid * 10 + 1,
                        title: "Lab 01 - SQL Query Foundations".to_string(),
                        deadline: (Utc::now() + chrono::Duration::days(7)).to_rfc3339(),
                        problem_count: total_p,
                    }],
                }
            })
            .collect())
    }

    pub async fn get_class_grades(&self, class_code: &str) -> Result<Vec<StudentGradeDto>, String> {
        let client = self.client().await?;
        let total_problems: i64 = client
            .query_one("SELECT COUNT(*) FROM problems WHERE is_visible = TRUE", &[])
            .await
            .map_err(|e| format!("Failed to count visible problems: {e}"))?
            .get(0);
        let total_i32 = i32::try_from(total_problems.max(1)).unwrap_or(1);

        let rows = client
            .query(
                "SELECT COALESCE(u.student_code, u.username), u.full_name, c.code,
                        (SELECT COUNT(DISTINCT s.problem_id)
                         FROM submissions s
                         WHERE s.user_id = u.id AND s.verdict = 'Accepted')::bigint AS solved,
                        u.submission_count,
                        (SELECT MAX(s.created_at) FROM submissions s WHERE s.user_id = u.id) AS last_sub
                 FROM classes c
                 JOIN class_members cm ON cm.class_id = c.id
                 JOIN users u ON u.id = cm.user_id
                 WHERE c.code = $1 OR c.id::text = $1
                 ORDER BY u.student_code ASC NULLS LAST, u.username ASC",
                &[&class_code],
            )
            .await
            .map_err(|e| format!("Query get_class_grades failed: {e}"))?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let solved = i32::try_from(r.get::<_, i64>(3)).unwrap_or(0);
                let grade_10 =
                    ((f64::from(solved) / f64::from(total_i32)) * 10.0 * 100.0).round() / 100.0;
                let last_sub: Option<DateTime<Utc>> = r.get(5);
                StudentGradeDto {
                    student_code: r.get(0),
                    full_name: r.get(1),
                    class_code: r.get(2),
                    solved_problems: solved,
                    total_problems: total_i32,
                    grade_10,
                    submissions_count: r.get(4),
                    last_submission_at: last_sub.map(|t| t.to_rfc3339()),
                }
            })
            .collect())
    }
}
