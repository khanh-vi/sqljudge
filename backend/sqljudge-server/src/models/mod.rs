//! Domain models and database entity representations for SQL Judge.

use chrono::{DateTime, Utc};
use fulgor_core::{
    ColumnNameMode, Dialect, ProblemMode, ProblemSpec, ResultSetDiff, ScoringRule, UserRole,
    Verdict,
};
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
    /// When false, the "similar submissions" report is switched off for this contest.
    #[serde(default = "crate::models::default_true")]
    pub enable_plagiarism_detection: bool,
    /// When true, students do not see verdicts, scores or the scoreboard until the contest ends,
    /// and only their last submission per problem counts (#105).
    #[serde(default)]
    pub hide_verdict: bool,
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
    /// Best score reached before the freeze (used to mask the student view).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_freeze_score: Option<i32>,
    /// Percent the teacher took off this answer (100 = the result is voided). Never stored here:
    /// it is filled in when the scoreboard is read, for the organizer and the student concerned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deducted_percent: Option<i32>,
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

/// Skill or category tag attached to problems.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagDto {
    pub id: i32,
    pub slug: String,
    pub name: String,
    pub color_hex: String,
}

/// Hidden dataset patch script (`hidden/*.sql`) attached to a custom environment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HiddenPatchDto {
    pub name: String,
    pub sql: String,
}

/// Reusable SQL environment & schema metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvironmentRecord {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description_md: Option<String>,
    pub allowed_tables: Vec<String>,
    pub schema_metadata: serde_json::Value,
    pub created_by: Option<i64>,
    pub schema_sql: Option<String>,
    pub data_sql: Option<String>,
    pub constraints_sql: Option<String>,
    pub hidden_patches: Vec<HiddenPatchDto>,
}

/// Physical DDL/seed testcase dataset tied to an environment & dialect.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProblemDatasetRecord {
    pub id: i64,
    pub environment_id: i64,
    pub dialect: Dialect,
    pub dataset_name: String,
    pub schema_namespace: String,
    pub is_public: bool,
    pub weight_score: i32,
    pub ddl_script: String,
    pub seed_script: String,
}

/// Problem entity.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProblemRecord {
    pub id: i64,
    pub code: String,
    pub slug: String,
    pub title: String,
    pub environment_id: i64,
    pub environment_slug: String,
    pub difficulty: String,
    pub mode: ProblemMode,
    pub statement_md: String,
    pub hint_md: Option<String>,
    pub editorial_md: Option<String>,
    pub strict_order: bool,
    pub case_sensitive_cols: bool,
    pub trim_trailing_space: bool,
    pub float_epsilon: f64,
    pub time_limit_ms: u64,
    pub max_rows_limit: usize,
    pub allowed_tables: Vec<String>,
    pub forbidden_ast_keywords: Vec<String>,
    pub solution_queries: HashMap<String, String>,
    pub verification_queries: Option<HashMap<String, String>>,
    pub total_points: i32,
    pub accepted_count: i32,
    pub submission_count: i32,
    pub is_visible: bool,
    pub created_by: Option<i64>,
    pub tags: Vec<TagDto>,
    pub starter_queries: HashMap<String, String>,
}

impl ProblemRecord {
    /// Converts this database problem record into a `fulgor_core::ProblemSpec` for evaluation.
    #[must_use]
    pub fn to_problem_spec(&self) -> ProblemSpec {
        let column_name_mode = if self.case_sensitive_cols {
            ColumnNameMode::CaseSensitive
        } else {
            ColumnNameMode::Ignore
        };
        ProblemSpec {
            id: self.id,
            slug: self.slug.clone(),
            title: self.title.clone(),
            mode: self.mode,
            strict_order: self.strict_order,
            case_sensitive_cols: self.case_sensitive_cols,
            column_name_mode,
            trim_trailing_space: self.trim_trailing_space,
            float_epsilon: self.float_epsilon,
            time_limit_ms: self.time_limit_ms,
            max_rows_limit: self.max_rows_limit,
            allowed_tables: self.allowed_tables.clone(),
            forbidden_ast_keywords: self.forbidden_ast_keywords.clone(),
            solution_queries: self.solution_queries.clone(),
            verification_queries: self.verification_queries.clone(),
        }
    }
}

/// Problem item nested under a classroom assignment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssignmentProblemDto {
    pub problem_id: i64,
    pub code: String,
    pub slug: String,
    pub title: String,
    pub difficulty: String,
    pub points: i32,
    #[serde(default)]
    pub is_solved: bool,
    #[serde(default)]
    pub is_late_solved: bool,
}

/// Assignment summary item nested under `ClassroomDto`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassroomAssignmentDto {
    pub id: i64,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_md: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    pub deadline: String,
    pub problem_count: i32,
    #[serde(default)]
    pub allow_late: bool,
    #[serde(default)]
    pub late_penalty_pct: i32,
    #[serde(default)]
    pub problems: Vec<AssignmentProblemDto>,
}

/// Dataset summary exposed by environment listing endpoints.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetSummaryDto {
    pub id: i64,
    pub dataset_name: String,
    pub is_public: bool,
    pub weight_score: i32,
}

/// Re-validation result for an existing problem after its environment was edited.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AffectedProblemCheckDto {
    pub slug: String,
    pub code: String,
    pub title: String,
    pub ok: bool,
    pub error: Option<String>,
}

/// Environment summary exposed to the problem editor and catalog.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvironmentSummaryDto {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description_md: Option<String>,
    pub allowed_tables: Vec<String>,
    pub is_bank: bool,
    pub is_custom: bool,
    pub created_by: Option<i64>,
    pub dataset_count: usize,
    pub datasets: Vec<DatasetSummaryDto>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub affected_problems: Vec<AffectedProblemCheckDto>,
}

/// Full editable custom environment sources returned to teachers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvironmentEditorDto {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description_md: String,
    pub schema_sql: String,
    pub data_sql: String,
    pub constraints_sql: Option<String>,
    pub hidden_patches: Vec<HiddenPatchDto>,
    pub is_bank: bool,
    pub is_custom: bool,
    pub created_by: Option<i64>,
}

/// Sample wrong solution query (`wrong/*.sql`) attached to a problem.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WrongSolutionDto {
    pub name: String,
    pub sql_code: String,
}

/// Full editable problem record returned to subadmins/teachers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProblemEditorDto {
    pub id: i64,
    pub code: String,
    pub slug: String,
    pub title: String,
    pub environment_slug: String,
    pub is_bank: bool,
    pub is_visible: bool,
    pub created_by: Option<i64>,
    pub difficulty: String,
    pub mode: ProblemMode,
    pub statement_md: String,
    pub hint_md: Option<String>,
    pub editorial_md: Option<String>,
    pub strict_order: bool,
    pub case_sensitive_cols: bool,
    pub float_epsilon: f64,
    pub time_limit_ms: u64,
    pub forbidden_ast_keywords: Vec<String>,
    pub tags: Vec<String>,
    pub solution_sql: String,
    pub check_query: Option<String>,
    pub wrong_solutions: Vec<WrongSolutionDto>,
}

/// University classroom/course section DTO matching frontend contract.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassroomDto {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub semester: String,
    pub instructor_name: String,
    #[serde(default)]
    pub is_instructor: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invite_code: Option<String>,
    pub student_count: i32,
    pub problem_count: i32,
    pub assignments: Vec<ClassroomAssignmentDto>,
}

/// Per-problem grade status for a student in a classroom (#88).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentProblemGradeDto {
    pub assignment_id: i64,
    pub assignment_title: String,
    pub problem_id: i64,
    pub problem_code: String,
    /// `"solved"` | `"late"` | `"unsolved"`
    pub status: String,
    pub earned_points: f64,
    pub max_points: i32,
    pub is_due: bool,
}

/// University student grade row matching frontend contract.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudentGradeDto {
    #[serde(default)]
    pub user_id: i64,
    /// Lets the teacher open this student's submissions from the gradebook.
    #[serde(default)]
    pub username: String,
    pub student_code: String,
    pub full_name: String,
    pub class_code: String,
    pub solved_problems: i32,
    pub total_problems: i32,
    pub grade_10: f64,
    #[serde(default)]
    pub due_grade_10: f64,
    #[serde(default)]
    pub due_total_problems: i32,
    pub submissions_count: i32,
    pub last_submission_at: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problem_details: Vec<StudentProblemGradeDto>,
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
    pub error_message: Option<String>,
    pub diff_payload: Option<ResultSetDiff>,
    pub submitter_ip: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Serde default for flags that are on unless said otherwise.
#[must_use]
pub fn default_true() -> bool {
    true
}
