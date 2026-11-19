//! Application shared state, in-memory repositories, and queue dispatchers.

use chrono::Utc;
use fulgor_core::{
    Dialect, ProblemMode, ProblemSpec, ReferenceOutput, ScoringRule, UserRole, Verdict,
    VerificationOutput,
};
use fulgor_judge::{RefKey, SandboxEndpoints};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};
use tokio::sync::{broadcast, Semaphore};

use crate::auth::hash_password;
use crate::models::{
    ContestRecord, ContestStandingRecord, ProblemRecord, ProblemScoreboardCell, RoleAuditLog,
    SubmissionRecord, UserRecord,
};
use crate::security::RateLimiter;

/// Acquires a read lock on an RwLock without unwrapping, recovering from poisoning if necessary.
pub fn read_lock<T>(lock: &RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(|p| p.into_inner())
}

/// Acquires a write lock on an RwLock without unwrapping, recovering from poisoning if necessary.
pub fn write_lock<T>(lock: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(|p| p.into_inner())
}

/// Real-time submission event broadcast to clients via SSE.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionEvent {
    pub submission_id: i64,
    pub verdict: Verdict,
    pub current_dataset: usize,
    pub total_datasets: usize,
    pub output: Option<VerificationOutput>,
}

/// Job descriptor queued to judge workers.
#[derive(Debug, Clone)]
pub struct SubmissionJob {
    pub id: i64,
    pub user_id: i64,
    pub problem: ProblemSpec,
    pub dialect: Dialect,
    pub source_code: String,
}

/// Shared application state across Axum handlers.
#[derive(Clone, Debug)]
pub struct AppState {
    pub job_sender: flume::Sender<SubmissionJob>,
    pub event_broadcaster: broadcast::Sender<SubmissionEvent>,
    pub rate_limiter: RateLimiter,
    /// Shared single-slot limit for all Azure SQL executions in this process.
    pub mssql_semaphore: Arc<Semaphore>,
    pub endpoints: Arc<SandboxEndpoints>,
    pub reference_cache: Arc<RwLock<HashMap<RefKey, ReferenceOutput>>>,

    // Thread-safe in-memory entity stores
    pub users: Arc<RwLock<HashMap<i64, UserRecord>>>,
    pub users_by_username: Arc<RwLock<HashMap<String, i64>>>,
    pub audit_logs: Arc<RwLock<Vec<RoleAuditLog>>>,
    pub contests: Arc<RwLock<HashMap<String, ContestRecord>>>,
    pub contest_participants: Arc<RwLock<HashSet<(i64, i64)>>>, // (contest_id, user_id)
    pub contest_standings: Arc<RwLock<HashMap<String, Vec<ContestStandingRecord>>>>,
    pub problems: Arc<RwLock<HashMap<String, ProblemRecord>>>,
    pub submissions: Arc<RwLock<Vec<SubmissionRecord>>>,
}

impl AppState {
    pub fn new(
        job_sender: flume::Sender<SubmissionJob>,
        event_broadcaster: broadcast::Sender<SubmissionEvent>,
    ) -> Self {
        let mssql_concurrency = std::env::var("MSSQL_MAX_CONCURRENCY")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(4)
            .clamp(1, 32);

        let endpoints = Arc::new(SandboxEndpoints::from_env().unwrap_or_default());
        let reference_cache = Arc::new(RwLock::new(HashMap::new()));

        let state = Self {
            job_sender,
            event_broadcaster,
            rate_limiter: RateLimiter::new(),
            mssql_semaphore: Arc::new(Semaphore::new(mssql_concurrency)),
            endpoints,
            reference_cache,
            users: Arc::new(RwLock::new(HashMap::new())),
            users_by_username: Arc::new(RwLock::new(HashMap::new())),
            audit_logs: Arc::new(RwLock::new(Vec::new())),
            contests: Arc::new(RwLock::new(HashMap::new())),
            contest_participants: Arc::new(RwLock::new(HashSet::new())),
            contest_standings: Arc::new(RwLock::new(HashMap::new())),
            problems: Arc::new(RwLock::new(HashMap::new())),
            submissions: Arc::new(RwLock::new(Vec::new())),
        };

        state.seed_initial_data();
        state
    }

    fn seed_initial_data(&self) {
        let now = Utc::now();
        let admin_password =
            std::env::var("INITIAL_ADMIN_PASSWORD").unwrap_or_else(|_| default_seed_password());
        let demo_password = default_seed_password();
        let admin_pw_hash = hash_password(&admin_password).unwrap_or_default();
        let default_pw_hash = hash_password(&demo_password).unwrap_or_default();
        let mut users = write_lock(&self.users);
        let mut users_by_name = write_lock(&self.users_by_username);

        let admin_user = UserRecord {
            id: 1,
            username: "admin".to_string(),
            email: "admin@sqljudge.uit.edu.vn".to_string(),
            student_code: None,
            full_name: "Super Administrator".to_string(),
            organization: "University of Information Technology (UIT)".to_string(),
            password_hash: admin_pw_hash,
            role: UserRole::Admin,
            promoted_by: None,
            promoted_at: None,
            rating: 2400,
            max_rating: 2400,
            solved_count: 50,
            submission_count: 120,
            is_active: true,
            created_at: now,
            updated_at: now,
        };
        users_by_name.insert("admin".to_string(), 1);
        users.insert(1, admin_user);

        let subadmin_user = UserRecord {
            id: 2,
            username: "instructor_khanhvi".to_string(),
            email: "khanhvi@uit.edu.vn".to_string(),
            student_code: Some("GV202401".to_string()),
            full_name: "Dr. Khanh Vi".to_string(),
            organization: "University of Information Technology (UIT)".to_string(),
            password_hash: default_pw_hash.clone(),
            role: UserRole::Subadmin,
            promoted_by: Some(1),
            promoted_at: Some(now),
            rating: 2100,
            max_rating: 2100,
            solved_count: 40,
            submission_count: 85,
            is_active: true,
            created_at: now,
            updated_at: now,
        };
        users_by_name.insert("instructor_khanhvi".to_string(), 2);
        users.insert(2, subadmin_user);

        let member_user = UserRecord {
            id: 3,
            username: "student_baryuh".to_string(),
            email: "baryuh@student.uit.edu.vn".to_string(),
            student_code: Some("22520001".to_string()),
            full_name: "Nguyen Gia Huy".to_string(),
            organization: "University of Information Technology (UIT)".to_string(),
            password_hash: default_pw_hash.clone(),
            role: UserRole::Member,
            promoted_by: None,
            promoted_at: None,
            rating: 1650,
            max_rating: 1680,
            solved_count: 15,
            submission_count: 32,
            is_active: true,
            created_at: now,
            updated_at: now,
        };
        users_by_name.insert("student_baryuh".to_string(), 3);
        users.insert(3, member_user);

        // 2. Seed default contest
        let mut contests = write_lock(&self.contests);
        let contest_slug = "fulgor-national-sql-cup-2026".to_string();
        let contest = ContestRecord {
            id: 101,
            slug: contest_slug.clone(),
            title: "Fulgor National SQL Grand Prix 2026".to_string(),
            description_md: Some("University SQL Competition powered by Fulgor Engine".to_string()),
            class_id: None,
            rule_type: ScoringRule::Icpc,
            allowed_dialects: vec![
                Dialect::Mssql,
                Dialect::Postgres,
                Dialect::Mysql,
                Dialect::Sqlite,
            ],
            start_time: now - chrono::Duration::hours(2),
            end_time: now + chrono::Duration::hours(1),
            freeze_time: Some(now - chrono::Duration::minutes(15)), // Currently in freeze window!
            penalty_minutes: 20,
            access_password_hash: None,
            allowed_ip_cidrs: None,
            is_published: true,
            created_by: 2,
            created_at: now - chrono::Duration::days(1),
        };
        contests.insert(contest_slug.clone(), contest);

        // 3. Seed initial standings
        let mut standings_map = write_lock(&self.contest_standings);
        let mut breakdown_1 = HashMap::new();
        breakdown_1.insert(
            "A".to_string(),
            ProblemScoreboardCell {
                status: "accepted".to_string(),
                attempts: 1,
                penalty_minutes: 15,
                score: 100,
                solved_time_sec: Some(900),
                is_first_to_solve: Some(true),
                frozen_attempts: None,
                submitted_after_freeze: Some(false),
            },
        );
        breakdown_1.insert(
            "B".to_string(),
            ProblemScoreboardCell {
                status: "accepted".to_string(),
                attempts: 2,
                penalty_minutes: 45,
                score: 100,
                solved_time_sec: Some(2700),
                is_first_to_solve: None,
                frozen_attempts: Some(1),
                submitted_after_freeze: Some(true), // Submitted in freeze window!
            },
        );

        let row1 = ContestStandingRecord {
            rank: 1,
            user_id: 3,
            username: "student_baryuh".to_string(),
            student_code: Some("22520001".to_string()),
            full_name: "Nguyen Gia Huy".to_string(),
            total_score: 2,
            total_penalty_sec: 3600,
            problem_breakdown: breakdown_1,
        };
        standings_map.insert(contest_slug, vec![row1]);

        // 4. Seed sample problems
        let mut problems = write_lock(&self.problems);
        let mut starter = HashMap::new();
        starter.insert(
            "sqlite".to_string(),
            "SELECT * FROM Employees WHERE Department = 'Engineering';".to_string(),
        );

        let problem = ProblemRecord {
            id: 1,
            code: "QLGV01".to_string(),
            slug: "engineering-staff-roster".to_string(),
            title: "Engineering Staff Roster".to_string(),
            difficulty: "easy".to_string(),
            mode: ProblemMode::QueryOnly,
            statement_md: "Find all employees working in the Engineering department.".to_string(),
            allowed_tables: vec!["Employees".to_string()],
            forbidden_ast_keywords: vec![],
            time_limit_ms: 2000,
            total_points: 100,
            accepted_count: 15,
            submission_count: 22,
            starter_queries: starter,
        };
        problems.insert("engineering-staff-roster".to_string(), problem);
    }
}
#[cfg(debug_assertions)]
fn default_seed_password() -> String {
    "Password123!".to_string()
}

#[cfg(not(debug_assertions))]
fn default_seed_password() -> String {
    uuid::Uuid::new_v4().to_string()
}
