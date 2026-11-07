//! Domain models and database entity representations for SQL Judge.

use chrono::{DateTime, Utc};
use fulgor_core::{Dialect, ProblemMode, ScoringRule, UserRole, Verdict};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// User database entity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRecord {
    pub id: i64,
    pub username: String,
    pub email: String,
    pub student_code: Option<String>,
    pub full_name: String,
    pub organization: String,
    pub password_hash: String,
    pub role: UserRole,
    pub promoted_by: Option<i64>,
    pub promoted_at: Option<DateTime<Utc>>,
    pub rating: i32,
    pub max_rating: i32,
    pub solved_count: i32,
    pub submission_count: i32,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Audit log entry when an Admin alters a user's role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleAuditLog {
    pub id: i64,
    pub target_user_id: i64,
    pub actor_admin_id: i64,
    pub old_role: UserRole,
    pub new_role: UserRole,
    pub reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Contest database entity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContestRecord {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub description_md: Option<String>,
    pub class_id: Option<i64>,
    pub rule_type: ScoringRule,
    pub allowed_dialects: Vec<Dialect>,
    pub start_time: DateTime<Utc>,
    pub end_time: DateTime<Utc>,
    pub freeze_time: Option<DateTime<Utc>>,
    pub penalty_minutes: i32,
    pub access_password_hash: Option<String>,
    pub allowed_ip_cidrs: Option<Vec<String>>,
    pub is_published: bool,
    pub created_by: i64,
    pub created_at: DateTime<Utc>,
}

/// Participant registration gate record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContestParticipant {
    pub contest_id: i64,
    pub user_id: i64,
    pub is_official: bool,
    pub registered_at: DateTime<Utc>,
    pub last_active_ip: Option<String>,
}

/// Standing entry for an individual problem.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProblemScoreboardCell {
    pub status: String, // "accepted" | "rejected" | "frozen" | "unattempted"
    pub attempts: i32,
    pub penalty_minutes: i32,
    pub score: i32,
    pub solved_time_sec: Option<i64>,
    pub is_first_to_solve: Option<bool>,
    pub frozen_attempts: Option<i32>,
    pub submitted_after_freeze: Option<bool>,
}

/// User contest standing record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContestStandingRecord {
    pub rank: usize,
    pub user_id: i64,
    pub username: String,
    pub student_code: Option<String>,
    pub full_name: String,
    pub total_score: i32,
    pub total_penalty_sec: i64,
    pub problem_breakdown: HashMap<String, ProblemScoreboardCell>,
}

/// Problem entity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProblemRecord {
    pub id: i64,
    pub code: String,
    pub slug: String,
    pub title: String,
    pub difficulty: String,
    pub mode: ProblemMode,
    pub statement_md: String,
    pub allowed_tables: Vec<String>,
    pub forbidden_ast_keywords: Vec<String>,
    pub time_limit_ms: u64,
    pub total_points: i32,
    pub accepted_count: i32,
    pub submission_count: i32,
    pub starter_queries: HashMap<String, String>,
}

/// Submission database record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmissionRecord {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub problem_id: i64,
    pub problem_code: String,
    pub problem_title: String,
    pub contest_id: Option<i64>,
    pub dialect: Dialect,
    pub source_code: String,
    pub ast_fingerprint: Option<u64>,
    pub verdict: Verdict,
    pub score: i32,
    pub passed_test_count: usize,
    pub total_test_count: usize,
    pub execution_time_ms: Option<u64>,
    pub submitter_ip: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Anti-cheating candidate pair report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlagiarismCluster {
    pub problem_code: String,
    pub similarity_score: f64,
    pub match_type: String, // "EXACT_AST_MATCH" | "WINNOWING_FUZZY"
    pub user_a: PlagiarismUserInfo,
    pub user_b: PlagiarismUserInfo,
    pub time_delta_sec: i64,
    pub shared_ip: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlagiarismUserInfo {
    pub id: i64,
    pub username: String,
    pub student_code: Option<String>,
    pub submitted_at: DateTime<Utc>,
    pub ip: Option<String>,
}
