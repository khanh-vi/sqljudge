//! Application shared state, repository dispatchers, and queue wiring.

use chrono::{DateTime, Utc};
use fulgor_core::{
    DatasetSpec, Dialect, ProblemMode, ProblemSpec, ReferenceOutput, ResultSetDiff, ScoringRule,
    UserRole, Verdict, VerificationOutput,
};
use fulgor_judge::{DatasetScripts, Namespace, RefKey, SandboxEndpoints};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};
use tokio::sync::broadcast;

use crate::auth::{hash_password, AuthUser};
use crate::db::Database;
use crate::models::{
    AssignmentProblemDto, ClassroomAssignmentDto, ClassroomDto, ContestRecord,
    ContestStandingRecord, EnvironmentRecord, ProblemDatasetRecord, ProblemRecord,
    ProblemScoreboardCell, RoleAuditLog, SubmissionRecord, TagDto, UserRecord, WrongSolutionDto,
};
use crate::sandbox_gate::SandboxGate;
use crate::security::RateLimiter;
use crate::warmup::WarmupState;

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
    /// Contest the submission belongs to (None for practice), so live scoreboards
    /// only refresh for events of their own contest.
    pub contest_id: Option<i64>,
    pub verdict: Verdict,
    pub current_dataset: usize,
    pub total_datasets: usize,
    pub score: Option<i32>,
    pub output: Option<VerificationOutput>,
    pub diff: Option<ResultSetDiff>,
    pub message: Option<String>,
    /// The contest hides verdicts until it ends: this event only says "submitted" (#105).
    #[serde(default)]
    pub result_hidden: bool,
}

/// Job descriptor queued to judge workers.
#[derive(Debug, Clone)]
pub struct SubmissionJob {
    pub id: i64,
    pub user_id: i64,
    pub contest_id: Option<i64>,
    pub problem_record: ProblemRecord,
    pub problem: ProblemSpec,
    pub dialect: Dialect,
    pub source_code: String,
    pub submitted_at: DateTime<Utc>,
}

/// Tuple representation `(problem_id, display_label, title, slug, points)` for contest problems.
pub type ContestProblemEntry = (i64, String, String, String, i32);

/// Map from `(class_id, user_id)` to enrollment timestamp for in-memory classroom grading.
pub type ClassMemberJoinTimes = HashMap<(i64, i64), DateTime<Utc>>;
/// Percent taken off an answer: (contest, user, problem) -> 1..=100.
pub type ContestDeductions = HashMap<(i64, i64, i64), i32>;

/// Shared application state across Axum handlers.
#[derive(Clone, Debug)]
pub struct AppState {
    pub db: Option<Database>,
    pub job_sender: flume::Sender<SubmissionJob>,
    pub event_broadcaster: broadcast::Sender<SubmissionEvent>,
    pub rate_limiter: RateLimiter,
    /// Bounded FIFO admission gate for Azure SQL sandbox executions.
    pub sandbox_gate: Arc<SandboxGate>,
    /// Background warm-up status for Neon PostgreSQL and Azure SQL.
    pub warmup_state: Arc<WarmupState>,
    pub endpoints: Arc<SandboxEndpoints>,
    pub reference_cache: Arc<RwLock<HashMap<RefKey, ReferenceOutput>>>,

    // Thread-safe in-memory fallback stores (used when DATABASE_URL is unset, e.g. unit tests)
    pub users: Arc<RwLock<HashMap<i64, UserRecord>>>,
    pub users_by_username: Arc<RwLock<HashMap<String, i64>>>,
    pub audit_logs: Arc<RwLock<Vec<RoleAuditLog>>>,
    pub environments: Arc<RwLock<HashMap<String, EnvironmentRecord>>>,
    pub datasets: Arc<RwLock<Vec<ProblemDatasetRecord>>>,
    pub contests: Arc<RwLock<HashMap<String, ContestRecord>>>,
    pub contest_problems: Arc<RwLock<HashMap<i64, Vec<ContestProblemEntry>>>>,
    pub contest_participants: Arc<RwLock<HashSet<(i64, i64)>>>,
    pub contest_standings: Arc<RwLock<HashMap<String, Vec<ContestStandingRecord>>>>,
    /// Teacher's decision per near-identical case: (contest, case) -> "meet" | "ok".
    pub contest_case_decisions: Arc<RwLock<HashMap<(i64, String), String>>>,
    pub contest_deductions: Arc<RwLock<ContestDeductions>>,
    pub problems: Arc<RwLock<HashMap<String, ProblemRecord>>>,
    pub problem_wrong_solutions: Arc<RwLock<HashMap<i64, Vec<WrongSolutionDto>>>>,
    pub bank_problem_slugs: Arc<RwLock<HashSet<String>>>,
    pub er_problems: Arc<RwLock<HashMap<String, crate::er_problems::ErProblem>>>,
    pub er_attempts: Arc<RwLock<HashSet<(i64, String)>>>,
    pub practice_results: Arc<RwLock<Vec<crate::practice::PracticeRecord>>>,
    pub practice_sets: Arc<RwLock<Vec<crate::practice::PracticeSet>>>,
    pub classes: Arc<RwLock<Vec<ClassroomDto>>>,
    pub class_members: Arc<RwLock<HashSet<(i64, i64)>>>,
    pub class_member_joined_at: Arc<RwLock<ClassMemberJoinTimes>>,
    pub class_instructors: Arc<RwLock<HashMap<i64, i64>>>,
    pub class_invite_codes: Arc<RwLock<HashMap<i64, String>>>,
    pub submissions: Arc<RwLock<Vec<SubmissionRecord>>>,
    /// Graded submissions not yet in the public counters (in-memory mode).
    pub deferred_counters: Arc<RwLock<HashSet<i64>>>,
}

impl AppState {
    pub fn new(
        job_sender: flume::Sender<SubmissionJob>,
        event_broadcaster: broadcast::Sender<SubmissionEvent>,
    ) -> Self {
        Self::with_database(job_sender, event_broadcaster, None)
    }

    pub fn with_database(
        job_sender: flume::Sender<SubmissionJob>,
        event_broadcaster: broadcast::Sender<SubmissionEvent>,
        db: Option<Database>,
    ) -> Self {
        let sandbox_gate = Arc::new(SandboxGate::from_env());
        let azure_enabled = crate::mssql_judge_enabled()
            && std::env::var("MSSQL_CONNECTION_STRING").is_ok_and(|value| !value.trim().is_empty());
        let warmup_state = Arc::new(WarmupState::new(db.is_some(), azure_enabled));

        let endpoints = Arc::new(SandboxEndpoints::from_env().unwrap_or_default());
        let reference_cache = Arc::new(RwLock::new(HashMap::new()));

        let state = Self {
            db,
            job_sender,
            event_broadcaster,
            rate_limiter: RateLimiter::new(),
            sandbox_gate,
            warmup_state,
            endpoints,
            reference_cache,
            users: Arc::new(RwLock::new(HashMap::new())),
            users_by_username: Arc::new(RwLock::new(HashMap::new())),
            audit_logs: Arc::new(RwLock::new(Vec::new())),
            environments: Arc::new(RwLock::new(HashMap::new())),
            datasets: Arc::new(RwLock::new(Vec::new())),
            contests: Arc::new(RwLock::new(HashMap::new())),
            contest_problems: Arc::new(RwLock::new(HashMap::new())),
            contest_participants: Arc::new(RwLock::new(HashSet::new())),
            contest_standings: Arc::new(RwLock::new(HashMap::new())),
            contest_case_decisions: Arc::new(RwLock::new(HashMap::new())),
            contest_deductions: Arc::new(RwLock::new(HashMap::new())),
            problems: Arc::new(RwLock::new(HashMap::new())),
            problem_wrong_solutions: Arc::new(RwLock::new(HashMap::new())),
            bank_problem_slugs: Arc::new(RwLock::new(HashSet::new())),
            er_problems: Arc::new(RwLock::new(HashMap::new())),
            er_attempts: Arc::new(RwLock::new(HashSet::new())),
            practice_results: Arc::new(RwLock::new(Vec::new())),
            practice_sets: Arc::new(RwLock::new(Vec::new())),
            classes: Arc::new(RwLock::new(Vec::new())),
            class_members: Arc::new(RwLock::new(HashSet::new())),
            class_member_joined_at: Arc::new(RwLock::new(HashMap::new())),
            class_instructors: Arc::new(RwLock::new(HashMap::new())),
            class_invite_codes: Arc::new(RwLock::new(HashMap::new())),
            submissions: Arc::new(RwLock::new(Vec::new())),
            deferred_counters: Arc::new(RwLock::new(HashSet::new())),
        };

        if state.db.is_none() {
            state.seed_initial_data();
        }
        state
    }

    pub fn invalidate_problem_reference_cache(&self, problem_id: i64) {
        let mut cache = write_lock(&self.reference_cache);
        cache.retain(|k, _| k.problem_id != problem_id);
    }

    pub async fn load_problem_by_slug(&self, slug: &str) -> Result<Option<ProblemRecord>, String> {
        if let Some(ref db) = self.db {
            return db.get_problem_by_slug(slug).await;
        }
        let problems = read_lock(&self.problems);
        Ok(problems.get(slug).cloned())
    }

    pub async fn load_problem_by_id(&self, id: i64) -> Result<Option<ProblemRecord>, String> {
        if let Some(ref db) = self.db {
            return db.get_problem_by_id(id).await;
        }
        let problems = read_lock(&self.problems);
        Ok(problems.values().find(|p| p.id == id).cloned())
    }

    /// IDs of the problems loaded from `problem-bank/`, which the web UI must not edit. Teachers may
    /// write their own problems on the same environments; those are not included.
    pub async fn bank_problem_ids(&self) -> Result<HashSet<i64>, String> {
        if let Some(ref db) = self.db {
            return db.list_bank_problem_ids().await;
        }
        let slugs = read_lock(&self.bank_problem_slugs);
        Ok(read_lock(&self.problems)
            .values()
            .filter(|p| slugs.contains(&p.slug))
            .map(|p| p.id)
            .collect())
    }

    /// Finds a listed problem that `actor` may not put in a contest or an assignment: it does not
    /// exist, or it is another teacher's draft. Problems in `already_attached` are always allowed, so
    /// an assignment stays editable after its author hides a problem.
    pub async fn first_unusable_problem(
        &self,
        problem_ids: &[i64],
        actor: &AuthUser,
        already_attached: &HashSet<i64>,
    ) -> Result<Option<i64>, String> {
        for id in problem_ids {
            let usable = self.load_problem_by_id(*id).await?.is_some_and(|p| {
                p.is_visible
                    || actor.role.is_admin()
                    || p.created_by == Some(actor.id)
                    || already_attached.contains(id)
            });
            if !usable {
                return Ok(Some(*id));
            }
        }
        Ok(None)
    }

    /// True if `slug` matches a problem loaded from `problem-bank/`.
    pub fn is_bank_problem_slug(&self, slug: &str) -> bool {
        read_lock(&self.bank_problem_slugs).contains(slug)
    }

    /// True once `problem-bank/` has been installed (it has at least one problem).
    pub fn has_problem_bank(&self) -> bool {
        !read_lock(&self.bank_problem_slugs).is_empty()
    }

    pub async fn load_datasets_for_problem(
        &self,
        environment_id: i64,
        dialect: Dialect,
    ) -> Result<Vec<ProblemDatasetRecord>, String> {
        if let Some(ref db) = self.db {
            return db
                .get_datasets_for_environment(environment_id, dialect)
                .await;
        }
        let all = read_lock(&self.datasets);
        Ok(all
            .iter()
            .filter(|d| d.environment_id == environment_id && d.dialect == dialect)
            .cloned()
            .collect())
    }

    /// Problems shown on the practice page, sorted by id. Once `problem-bank/` is loaded the
    /// built-in sample problems are left out; they stay reachable by slug.
    pub async fn visible_problems(&self) -> Result<Vec<ProblemRecord>, String> {
        let mut records = if let Some(ref db) = self.db {
            db.list_problems().await?
        } else {
            read_lock(&self.problems)
                .values()
                .filter(|p| p.is_visible)
                .cloned()
                .collect()
        };
        if self.has_problem_bank() {
            records.retain(|p| !crate::fixtures::SAMPLE_PROBLEM_SLUGS.contains(&p.slug.as_str()));
        }
        records.sort_by_key(|p| p.id);
        Ok(records)
    }

    /// True when the user is a student of the class or teaches it.
    pub async fn is_in_class(&self, class_id: i64, user_id: i64) -> Result<bool, String> {
        if let Some(ref db) = self.db {
            return db.is_class_member_or_instructor(class_id, user_id).await;
        }
        Ok(
            read_lock(&self.class_members).contains(&(class_id, user_id))
                || read_lock(&self.class_instructors).get(&class_id) == Some(&user_id),
        )
    }

    /// True if `viewer` may read/dry-run/submit `problem` (public, author/admin, or assigned in a started contest/class).
    pub async fn can_access_problem(
        &self,
        problem: &ProblemRecord,
        viewer: Option<&AuthUser>,
        explicit_contest_id: Option<i64>,
    ) -> Result<bool, String> {
        if problem.is_visible {
            return Ok(true);
        }
        let Some(user) = viewer else {
            return Ok(false);
        };
        if user.role.is_admin() || problem.created_by == Some(user.id) {
            return Ok(true);
        }
        if explicit_contest_id.is_some() {
            return Ok(true);
        }
        let now = Utc::now();
        if let Some(ref db) = self.db {
            return db
                .user_has_assigned_access_to_problem(user.id, problem.id, now)
                .await;
        }

        // An ended contest still counts, as in the query above. Memory mode does not record when
        // someone joined, so it cannot leave out people who joined after the end.
        let started_contests: Vec<i64> = {
            let contests = read_lock(&self.contests);
            let participants = read_lock(&self.contest_participants);
            contests
                .values()
                .filter(|c| {
                    c.start_time <= now
                        && (c.created_by == user.id || participants.contains(&(c.id, user.id)))
                })
                .map(|c| c.id)
                .collect()
        };
        if !started_contests.is_empty() {
            let cp = read_lock(&self.contest_problems);
            for cid in started_contests {
                if cp
                    .get(&cid)
                    .is_some_and(|list| list.iter().any(|(pid, _, _, _, _)| *pid == problem.id))
                {
                    return Ok(true);
                }
            }
        }

        let classes = read_lock(&self.classes);
        let members = read_lock(&self.class_members);
        let instructors = read_lock(&self.class_instructors);
        for cls in classes.iter() {
            let in_class =
                members.contains(&(cls.id, user.id)) || instructors.get(&cls.id) == Some(&user.id);
            if in_class
                && cls
                    .assignments
                    .iter()
                    .any(|a| a.problems.iter().any(|p| p.problem_id == problem.id))
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `slug -> name` of every environment.
    pub async fn environment_names(&self) -> Result<HashMap<String, String>, String> {
        if let Some(ref db) = self.db {
            return db.environment_names().await;
        }
        Ok(read_lock(&self.environments)
            .values()
            .map(|e| (e.slug.clone(), e.name.clone()))
            .collect())
    }

    /// `problem_id -> solved` for every problem the user has submitted to.
    pub async fn user_problem_status(&self, user_id: i64) -> Result<HashMap<i64, bool>, String> {
        if let Some(ref db) = self.db {
            return db.user_problem_status(user_id).await;
        }
        // A submission to a running hidden-result contest counts as tried, never as solved.
        let hidden = self.hidden_contest_ids_in_memory();
        let mut map: HashMap<i64, bool> = HashMap::new();
        for s in read_lock(&self.submissions)
            .iter()
            .filter(|s| s.user_id == user_id)
        {
            let concealed = s.contest_id.is_some_and(|id| hidden.contains(&id));
            *map.entry(s.problem_id).or_insert(false) |=
                s.verdict == Verdict::Accepted && !concealed;
        }
        Ok(map)
    }

    /// Dialects with at least one dataset, per environment, in a stable display order.
    /// MySQL is left out because it is disabled on the platform.
    pub async fn dialects_by_environment(&self) -> Result<HashMap<i64, Vec<Dialect>>, String> {
        let pairs: Vec<(i64, Dialect)> = if let Some(ref db) = self.db {
            db.list_environment_dialects().await?
        } else {
            read_lock(&self.datasets)
                .iter()
                .map(|d| (d.environment_id, d.dialect))
                .collect()
        };
        let mut map: HashMap<i64, Vec<Dialect>> = HashMap::new();
        for (environment_id, dialect) in pairs {
            if dialect == Dialect::Mysql {
                continue;
            }
            let list = map.entry(environment_id).or_default();
            if !list.contains(&dialect) {
                list.push(dialect);
            }
        }
        for list in map.values_mut() {
            list.sort_by_key(|d| match d {
                Dialect::Sqlite => 0,
                Dialect::Postgres => 1,
                Dialect::Mssql => 2,
                Dialect::Mysql => 3,
            });
        }
        Ok(map)
    }

    pub async fn dialects_for_environment(
        &self,
        environment_id: i64,
    ) -> Result<Vec<Dialect>, String> {
        Ok(self
            .dialects_by_environment()
            .await?
            .remove(&environment_id)
            .unwrap_or_default())
    }

    pub async fn prepare_dataset_spec(
        &self,
        problem: &ProblemSpec,
        ds: &ProblemDatasetRecord,
        runtime_namespace: &str,
    ) -> Result<DatasetSpec, fulgor_core::FulgorError> {
        let scripts = DatasetScripts::new(&ds.ddl_script, &ds.seed_script);
        let ref_key = RefKey::new(problem, ds.dialect, ds.id, &scripts);

        let cached_ref = {
            let cache = read_lock(&self.reference_cache);
            cache.get(&ref_key).cloned()
        };

        let ref_output = match cached_ref {
            Some(ro) => ro,
            None => {
                let ro = fulgor_judge::generate_reference(
                    problem,
                    ds.dialect,
                    &scripts,
                    ds.id,
                    &self.endpoints,
                )
                .await?;
                let mut cache = write_lock(&self.reference_cache);
                cache.insert(ref_key, ro.clone());
                ro
            }
        };

        let ns = Namespace::parse(runtime_namespace).unwrap_or_else(|_| Namespace::new());
        let mut spec = DatasetSpec {
            id: ds.id,
            problem_id: problem.id,
            dialect: ds.dialect,
            schema_namespace: ns.as_str().to_string(),
            is_public: ds.is_public,
            weight_score: ds.weight_score,
            ddl_script: scripts.ddl.render(&ns, ds.dialect),
            seed_script: scripts.seed.render(&ns, ds.dialect),
            expected_columns: Vec::new(),
            expected_row_count: 0,
            expected_hashes: Vec::new(),
            expected_preview: None,
        };

        spec.expected_columns = ref_output.columns;
        spec.expected_row_count = ref_output.row_count;
        spec.expected_hashes = ref_output.hashes;
        spec.expected_preview = ref_output.preview;

        Ok(spec)
    }

    /// Rebuilds one contestant's standing row from all of their contest
    /// submissions (in-memory mode). See [`crate::scoring`] for the rules.
    pub async fn record_contest_standing_in_memory(&self, contest_id: i64, user_id: i64) {
        let contest_opt = {
            let contests = read_lock(&self.contests);
            contests.values().find(|c| c.id == contest_id).cloned()
        };
        let Some(contest) = contest_opt else {
            return;
        };
        let problems: HashMap<i64, crate::scoring::ScoringProblem> = {
            let cp = read_lock(&self.contest_problems);
            cp.get(&contest_id)
                .map(|list| {
                    list.iter()
                        .map(|(pid, lbl, _, _, pts)| {
                            (
                                *pid,
                                crate::scoring::ScoringProblem {
                                    label: lbl.clone(),
                                    points: *pts,
                                },
                            )
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        let subs: Vec<crate::scoring::ScoredSubmission> = {
            let all = read_lock(&self.submissions);
            let base_points: HashMap<i64, i64> = read_lock(&self.problems)
                .values()
                .map(|p| (p.id, i64::from(p.total_points)))
                .collect();
            all.iter()
                .filter(|s| s.contest_id == Some(contest_id) && s.user_id == user_id)
                .map(|s| crate::scoring::ScoredSubmission {
                    id: s.id,
                    problem_id: s.problem_id,
                    verdict: s.verdict,
                    passed_test_count: i64::try_from(s.passed_test_count).unwrap_or(0),
                    total_test_count: i64::try_from(s.total_test_count).unwrap_or(0),
                    score: i64::from(s.score),
                    max_score: base_points.get(&s.problem_id).copied().unwrap_or(0),
                    submitted_at: s.created_at,
                })
                .collect()
        };
        let scoring_contest = crate::scoring::ScoringContest {
            rule: contest.rule_type,
            start_time: contest.start_time,
            freeze_time: contest.freeze_time,
            penalty_minutes: contest.penalty_minutes,
            last_submission_only: contest.hide_verdict,
        };
        let breakdown = crate::scoring::build_breakdown(&scoring_contest, &problems, &subs);
        let (total_score, total_penalty_sec) =
            crate::scoring::totals(contest.rule_type, &breakdown, false);

        let user_opt = {
            let users = read_lock(&self.users);
            users.get(&user_id).cloned()
        };
        let (username, student_code, full_name) = match user_opt {
            Some(u) => (u.username, u.student_code, u.full_name),
            None => (format!("user_{user_id}"), None, format!("User {user_id}")),
        };

        let mut standings_map = write_lock(&self.contest_standings);
        let rows = standings_map.entry(contest.slug.clone()).or_default();
        let new_row = ContestStandingRecord {
            rank: 0,
            user_id,
            username,
            student_code,
            full_name,
            total_score,
            total_penalty_sec,
            problem_breakdown: breakdown,
        };
        match rows.iter().position(|r| r.user_id == user_id) {
            Some(i) => rows[i] = new_row,
            None => rows.push(new_row),
        }
        crate::scoring::sort_and_rank(rows);
    }

    fn seed_initial_data(&self) {
        let now = Utc::now();
        let admin_password =
            std::env::var("INITIAL_ADMIN_PASSWORD").unwrap_or_else(|_| default_seed_password());
        let demo_password = default_seed_password();
        let admin_pw_hash = hash_password(&admin_password).unwrap_or_default();
        let default_pw_hash = hash_password(&demo_password).unwrap_or_default();

        {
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
                solved_count: 0,
                submission_count: 0,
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
                solved_count: 0,
                submission_count: 0,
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
                solved_count: 0,
                submission_count: 0,
                is_active: true,
                created_at: now,
                updated_at: now,
            };
            users_by_name.insert("student_baryuh".to_string(), 3);
            users.insert(3, member_user);

            let member_user_2 = UserRecord {
                id: 4,
                username: "student_mai".to_string(),
                email: "mai@student.uit.edu.vn".to_string(),
                student_code: Some("22520145".to_string()),
                full_name: "Tran Thi Mai".to_string(),
                organization: "University of Information Technology (UIT)".to_string(),
                password_hash: default_pw_hash,
                role: UserRole::Member,
                promoted_by: None,
                promoted_at: None,
                rating: 1580,
                max_rating: 1610,
                solved_count: 0,
                submission_count: 0,
                is_active: true,
                created_at: now,
                updated_at: now,
            };
            users_by_name.insert("student_mai".to_string(), 4);
            users.insert(4, member_user_2);
        }

        // Seed Environments
        {
            let mut envs = write_lock(&self.environments);
            envs.insert(
                "corporate-hr".to_string(),
                EnvironmentRecord {
                    id: 1,
                    slug: "corporate-hr".to_string(),
                    name: "Corporate HR Roster".to_string(),
                    description_md: Some("Single-table employee directory".to_string()),
                    allowed_tables: vec!["Employees".to_string()],
                    schema_metadata: serde_json::json!({
                        "environment_slug": "corporate-hr",
                        "environment_name": "Corporate HR Roster",
                        "tables": [{
                            "name": "Employees",
                            "description": "Company employee roster with department assignment",
                            "row_count_estimate": 4,
                            "columns": [
                                { "name": "id", "type": "INT", "nullable": false, "is_pk": true, "is_fk": false },
                                { "name": "name", "type": "VARCHAR(100)", "nullable": false, "is_pk": false, "is_fk": false },
                                { "name": "Department", "type": "VARCHAR(100)", "nullable": false, "is_pk": false, "is_fk": false }
                            ],
                            "sample_rows": [[1, "Alice", "Engineering"], [2, "Bob", "HR"]]
                        }]
                    }),
                    created_by: Some(1),
                    schema_sql: None,
                    data_sql: None,
                    constraints_sql: None,
                    hidden_patches: Vec::new(),
                },
            );
            envs.insert(
                "quan-ly-giao-vu".to_string(),
                EnvironmentRecord {
                    id: 2,
                    slug: "quan-ly-giao-vu".to_string(),
                    name: "Quan Ly Giao Vu (UIT)".to_string(),
                    description_md: Some("Academic records database for UIT".to_string()),
                    allowed_tables: vec!["LOP".to_string(), "HOCVIEN".to_string()],
                    schema_metadata: serde_json::json!({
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
                    }),
                    created_by: Some(1),
                    schema_sql: None,
                    data_sql: None,
                    constraints_sql: None,
                    hidden_patches: Vec::new(),
                },
            );
        }

        // Seed multi-dialect Datasets (Public + Hidden)
        {
            let mut ds = write_lock(&self.datasets);
            let mut next_id = 1i64;
            for dialect in [
                Dialect::Sqlite,
                Dialect::Postgres,
                Dialect::Mysql,
                Dialect::Mssql,
            ] {
                let (hr_ddl, hr_pub_seed, hr_hid_seed) = match dialect {
                    Dialect::Mssql => (
                        "CREATE TABLE [{namespace}].[Employees] (id INT PRIMARY KEY, name NVARCHAR(100), Department NVARCHAR(100));",
                        "INSERT INTO [{namespace}].[Employees] VALUES (1, N'Alice', N'Engineering'), (2, N'Bob', N'HR');",
                        "INSERT INTO [{namespace}].[Employees] VALUES (1, N'Alice', N'Engineering'), (2, N'Bob', N'HR'), (3, N'Chau', N'Engineering'), (4, N'Dung', N'Finance');",
                    ),
                    Dialect::Sqlite => (
                        "CREATE TABLE Employees (id INTEGER PRIMARY KEY, name TEXT, Department TEXT);",
                        "INSERT INTO Employees VALUES (1, 'Alice', 'Engineering'), (2, 'Bob', 'HR');",
                        "INSERT INTO Employees VALUES (1, 'Alice', 'Engineering'), (2, 'Bob', 'HR'), (3, 'Chau', 'Engineering'), (4, 'Dung', 'Finance');",
                    ),
                    _ => (
                        "CREATE TABLE Employees (id INT PRIMARY KEY, name VARCHAR(100), Department VARCHAR(100));",
                        "INSERT INTO Employees VALUES (1, 'Alice', 'Engineering'), (2, 'Bob', 'HR');",
                        "INSERT INTO Employees VALUES (1, 'Alice', 'Engineering'), (2, 'Bob', 'HR'), (3, 'Chau', 'Engineering'), (4, 'Dung', 'Finance');",
                    ),
                };
                ds.push(ProblemDatasetRecord {
                    id: next_id,
                    environment_id: 1,
                    dialect,
                    dataset_name: "Public Test #1".to_string(),
                    schema_namespace: format!("env_hr_pub_{}", dialect.as_str()),
                    is_public: true,
                    weight_score: 50,
                    ddl_script: hr_ddl.to_string(),
                    seed_script: hr_pub_seed.to_string(),
                });
                next_id += 1;
                ds.push(ProblemDatasetRecord {
                    id: next_id,
                    environment_id: 1,
                    dialect,
                    dataset_name: "Hidden Test #2 (Large Roster)".to_string(),
                    schema_namespace: format!("env_hr_hid_{}", dialect.as_str()),
                    is_public: false,
                    weight_score: 50,
                    ddl_script: hr_ddl.to_string(),
                    seed_script: hr_hid_seed.to_string(),
                });
                next_id += 1;

                let (ql_ddl, ql_pub_seed, ql_hid_seed) = match dialect {
                    Dialect::Mssql => (
                        "CREATE TABLE [{namespace}].[LOP] (MALOP VARCHAR(10) PRIMARY KEY, TENLOP NVARCHAR(100)); CREATE TABLE [{namespace}].[HOCVIEN] (MAHV VARCHAR(10) PRIMARY KEY, HOTEN NVARCHAR(100), MALOP VARCHAR(10), GPA DECIMAL(4,2));",
                        "INSERT INTO [{namespace}].[LOP] VALUES ('K11', N'Khoa 11 CNTT'), ('K12', N'Khoa 12 HTTT'); INSERT INTO [{namespace}].[HOCVIEN] VALUES ('K1101', N'Nguyen Van A', 'K11', 8.50), ('K1102', N'Tran Thi B', 'K11', 9.20), ('K1201', N'Le Van C', 'K12', 7.80);",
                        "INSERT INTO [{namespace}].[LOP] VALUES ('K11', N'Khoa 11 CNTT'), ('K12', N'Khoa 12 HTTT'), ('K13', N'Khoa 13 KHMT'); INSERT INTO [{namespace}].[HOCVIEN] VALUES ('K1101', N'Nguyen Van A', 'K11', 8.50), ('K1102', N'Tran Thi B', 'K11', 9.20), ('K1201', N'Le Van C', 'K12', 7.80), ('K1301', N'Pham Minh D', 'K13', 9.50), ('K1302', N'Do Ngoc E', 'K13', 8.10);",
                    ),
                    Dialect::Sqlite => (
                        "CREATE TABLE LOP (MALOP TEXT PRIMARY KEY, TENLOP TEXT); CREATE TABLE HOCVIEN (MAHV TEXT PRIMARY KEY, HOTEN TEXT, MALOP TEXT, GPA REAL);",
                        "INSERT INTO LOP VALUES ('K11', 'Khoa 11 CNTT'), ('K12', 'Khoa 12 HTTT'); INSERT INTO HOCVIEN VALUES ('K1101', 'Nguyen Van A', 'K11', 8.5), ('K1102', 'Tran Thi B', 'K11', 9.2), ('K1201', 'Le Van C', 'K12', 7.8);",
                        "INSERT INTO LOP VALUES ('K11', 'Khoa 11 CNTT'), ('K12', 'Khoa 12 HTTT'), ('K13', 'Khoa 13 KHMT'); INSERT INTO HOCVIEN VALUES ('K1101', 'Nguyen Van A', 'K11', 8.5), ('K1102', 'Tran Thi B', 'K11', 9.2), ('K1201', 'Le Van C', 'K12', 7.8), ('K1301', 'Pham Minh D', 'K13', 9.5), ('K1302', 'Do Ngoc E', 'K13', 8.1);",
                    ),
                    _ => (
                        "CREATE TABLE LOP (MALOP VARCHAR(10) PRIMARY KEY, TENLOP VARCHAR(100)); CREATE TABLE HOCVIEN (MAHV VARCHAR(10) PRIMARY KEY, HOTEN VARCHAR(100), MALOP VARCHAR(10), GPA DECIMAL(4,2));",
                        "INSERT INTO LOP VALUES ('K11', 'Khoa 11 CNTT'), ('K12', 'Khoa 12 HTTT'); INSERT INTO HOCVIEN VALUES ('K1101', 'Nguyen Van A', 'K11', 8.50), ('K1102', 'Tran Thi B', 'K11', 9.20), ('K1201', 'Le Van C', 'K12', 7.80);",
                        "INSERT INTO LOP VALUES ('K11', 'Khoa 11 CNTT'), ('K12', 'Khoa 12 HTTT'), ('K13', 'Khoa 13 KHMT'); INSERT INTO HOCVIEN VALUES ('K1101', 'Nguyen Van A', 'K11', 8.50), ('K1102', 'Tran Thi B', 'K11', 9.20), ('K1201', 'Le Van C', 'K12', 7.80), ('K1301', 'Pham Minh D', 'K13', 9.50), ('K1302', 'Do Ngoc E', 'K13', 8.10);",
                    ),
                };
                ds.push(ProblemDatasetRecord {
                    id: next_id,
                    environment_id: 2,
                    dialect,
                    dataset_name: "Public Test #1".to_string(),
                    schema_namespace: format!("env_qlgv_pub_{}", dialect.as_str()),
                    is_public: true,
                    weight_score: 50,
                    ddl_script: ql_ddl.to_string(),
                    seed_script: ql_pub_seed.to_string(),
                });
                next_id += 1;
                ds.push(ProblemDatasetRecord {
                    id: next_id,
                    environment_id: 2,
                    dialect,
                    dataset_name: "Hidden Test #2 (Ties & Multi-Class)".to_string(),
                    schema_namespace: format!("env_qlgv_hid_{}", dialect.as_str()),
                    is_public: false,
                    weight_score: 50,
                    ddl_script: ql_ddl.to_string(),
                    seed_script: ql_hid_seed.to_string(),
                });
                next_id += 1;
            }
        }

        // Seed Problems
        {
            let mut problems = write_lock(&self.problems);

            let hr_sol = HashMap::from([(
                "default".to_string(),
                "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering' ORDER BY id ASC;"
                    .to_string(),
            )]);
            let hr_comment = "-- Viết câu SQL của bạn cho đề QLGV00\n";
            let hr_starter: HashMap<String, String> = ["sqlite", "postgres", "mysql", "mssql"]
                .into_iter()
                .map(|d| (d.to_string(), hr_comment.to_string()))
                .collect();
            problems.insert(
                "engineering-staff-roster".to_string(),
                ProblemRecord {
                    id: 1,
                    code: "QLGV00".to_string(),
                    slug: "engineering-staff-roster".to_string(),
                    title: "Danh sách nhân viên phòng Engineering".to_string(),
                    environment_id: 1,
                    environment_slug: "corporate-hr".to_string(),
                    difficulty: "easy".to_string(),
                    mode: ProblemMode::QueryOnly,
                    statement_md: "Liệt kê `id`, `name`, `Department` của tất cả nhân viên thuộc phòng `Engineering`, sắp xếp theo `id` tăng dần.".to_string(),
                    hint_md: Some("Lọc dòng bằng `WHERE Department = 'Engineering'`.".to_string()),
                    editorial_md: None,
                    strict_order: true,
                    case_sensitive_cols: false,
                    trim_trailing_space: true,
                    float_epsilon: 1e-6,
                    time_limit_ms: 2000,
                    max_rows_limit: 100_000,
                    allowed_tables: vec!["Employees".to_string()],
                    forbidden_ast_keywords: vec![],
                    solution_queries: hr_sol,
                    verification_queries: None,
                    total_points: 100,
                    accepted_count: 0,
                    submission_count: 0,
                    is_visible: true,
                    created_by: Some(2),
                    tags: vec![TagDto {
                        id: 1,
                        slug: "select-basics".to_string(),
                        name: "SELECT Basics".to_string(),
                        color_hex: "#2563EB".to_string(),
                    }],
                    starter_queries: hr_starter,
                },
            );

            let qlgv01_sol = HashMap::from([(
                "default".to_string(),
                "SELECT h.MALOP, h.MAHV, h.HOTEN, h.GPA FROM HOCVIEN h WHERE h.GPA = (SELECT MAX(h2.GPA) FROM HOCVIEN h2 WHERE h2.MALOP = h.MALOP) ORDER BY h.MALOP ASC;"
                    .to_string(),
            )]);
            let qlgv01_starter = HashMap::from([
                (
                    "sqlite".to_string(),
                    "SELECT MALOP, MAHV, HOTEN, GPA FROM HOCVIEN;".to_string(),
                ),
                (
                    "postgres".to_string(),
                    "SELECT MALOP, MAHV, HOTEN, GPA FROM HOCVIEN;".to_string(),
                ),
                (
                    "mysql".to_string(),
                    "SELECT MALOP, MAHV, HOTEN, GPA FROM HOCVIEN;".to_string(),
                ),
                (
                    "mssql".to_string(),
                    "SELECT MALOP, MAHV, HOTEN, GPA FROM HOCVIEN;".to_string(),
                ),
            ]);
            problems.insert(
                "student-highest-gpa-by-class".to_string(),
                ProblemRecord {
                    id: 2,
                    code: "QLGV01".to_string(),
                    slug: "student-highest-gpa-by-class".to_string(),
                    title: "Học viên có GPA cao nhất mỗi lớp".to_string(),
                    environment_id: 2,
                    environment_slug: "quan-ly-giao-vu".to_string(),
                    difficulty: "medium".to_string(),
                    mode: ProblemMode::QueryOnly,
                    statement_md: "Với mỗi lớp (`MALOP`), tìm học viên có `GPA` cao nhất. Kết quả gồm `MALOP`, `MAHV`, `HOTEN`, `GPA`, sắp xếp theo `MALOP` tăng dần.".to_string(),
                    hint_md: Some("So sánh từng dòng với `SELECT MAX(GPA)` của cùng `MALOP` (correlated subquery).".to_string()),
                    editorial_md: None,
                    strict_order: true,
                    case_sensitive_cols: false,
                    trim_trailing_space: true,
                    float_epsilon: 1e-6,
                    time_limit_ms: 2000,
                    max_rows_limit: 100_000,
                    allowed_tables: vec!["LOP".to_string(), "HOCVIEN".to_string()],
                    forbidden_ast_keywords: vec![],
                    solution_queries: qlgv01_sol,
                    verification_queries: None,
                    total_points: 100,
                    accepted_count: 0,
                    submission_count: 0,
                    is_visible: true,
                    created_by: Some(2),
                    tags: vec![
                        TagDto {
                            id: 2,
                            slug: "group-by".to_string(),
                            name: "GROUP BY & Aggregation".to_string(),
                            color_hex: "#0D9488".to_string(),
                        },
                        TagDto {
                            id: 4,
                            slug: "subquery".to_string(),
                            name: "Subquery & CTE".to_string(),
                            color_hex: "#EA580C".to_string(),
                        },
                    ],
                    starter_queries: qlgv01_starter,
                },
            );

            let qlgv02_sol = HashMap::from([(
                "default".to_string(),
                "SELECT h.MAHV, h.HOTEN, l.TENLOP, h.GPA FROM HOCVIEN h JOIN LOP l ON h.MALOP = l.MALOP WHERE h.GPA >= 8.0 ORDER BY h.GPA DESC, h.MAHV ASC;"
                    .to_string(),
            )]);
            let qlgv02_starter = HashMap::from([
                (
                    "sqlite".to_string(),
                    "SELECT h.MAHV, h.HOTEN, l.TENLOP, h.GPA FROM HOCVIEN h JOIN LOP l ON h.MALOP = l.MALOP;"
                        .to_string(),
                ),
                (
                    "postgres".to_string(),
                    "SELECT h.MAHV, h.HOTEN, l.TENLOP, h.GPA FROM HOCVIEN h JOIN LOP l ON h.MALOP = l.MALOP;"
                        .to_string(),
                ),
                (
                    "mysql".to_string(),
                    "SELECT h.MAHV, h.HOTEN, l.TENLOP, h.GPA FROM HOCVIEN h JOIN LOP l ON h.MALOP = l.MALOP;"
                        .to_string(),
                ),
                (
                    "mssql".to_string(),
                    "SELECT h.MAHV, h.HOTEN, l.TENLOP, h.GPA FROM HOCVIEN h JOIN LOP l ON h.MALOP = l.MALOP;"
                        .to_string(),
                ),
            ]);
            problems.insert(
                "high-gpa-students".to_string(),
                ProblemRecord {
                    id: 3,
                    code: "QLGV02".to_string(),
                    slug: "high-gpa-students".to_string(),
                    title: "Học viên giỏi (GPA >= 8.0)".to_string(),
                    environment_id: 2,
                    environment_slug: "quan-ly-giao-vu".to_string(),
                    difficulty: "easy".to_string(),
                    mode: ProblemMode::QueryOnly,
                    statement_md: "Liệt kê `MAHV`, `HOTEN`, `TENLOP`, `GPA` của các học viên có `GPA >= 8.0`, sắp xếp theo `GPA` giảm dần, rồi theo `MAHV` tăng dần.".to_string(),
                    hint_md: Some("`JOIN` bảng `HOCVIEN` với `LOP` theo `MALOP`.".to_string()),
                    editorial_md: None,
                    strict_order: true,
                    case_sensitive_cols: false,
                    trim_trailing_space: true,
                    float_epsilon: 1e-6,
                    time_limit_ms: 2000,
                    max_rows_limit: 100_000,
                    allowed_tables: vec!["LOP".to_string(), "HOCVIEN".to_string()],
                    forbidden_ast_keywords: vec![],
                    solution_queries: qlgv02_sol,
                    verification_queries: None,
                    total_points: 100,
                    accepted_count: 0,
                    submission_count: 0,
                    is_visible: true,
                    created_by: Some(2),
                    tags: vec![TagDto {
                        id: 3,
                        slug: "join".to_string(),
                        name: "JOIN".to_string(),
                        color_hex: "#7C3AED".to_string(),
                    }],
                    starter_queries: qlgv02_starter,
                },
            );
        }

        // Seed default contest
        let contest_slug = "fulgor-national-sql-cup-2026".to_string();
        {
            let mut contests = write_lock(&self.contests);
            contests.insert(
                contest_slug.clone(),
                ContestRecord {
                    id: 101,
                    slug: contest_slug.clone(),
                    title: "Fulgor National SQL Grand Prix 2026".to_string(),
                    description_md: Some(
                        "University SQL Competition powered by Fulgor Engine".to_string(),
                    ),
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
                    freeze_time: Some(now - chrono::Duration::minutes(15)),
                    penalty_minutes: 20,
                    access_password_hash: None,
                    allowed_ip_cidrs: None,
                    is_published: true,
                    created_by: 2,
                    created_at: now - chrono::Duration::days(1),
                    enable_plagiarism_detection: true,
                    hide_verdict: false,
                },
            );
        }

        {
            let mut cp = write_lock(&self.contest_problems);
            cp.insert(
                101,
                vec![
                    (
                        1,
                        "A".to_string(),
                        "Danh sách nhân viên phòng Engineering".to_string(),
                        "engineering-staff-roster".to_string(),
                        100,
                    ),
                    (
                        2,
                        "B".to_string(),
                        "Học viên có GPA cao nhất mỗi lớp".to_string(),
                        "student-highest-gpa-by-class".to_string(),
                        100,
                    ),
                ],
            );
        }

        {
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
                    pre_freeze_score: None,
                    deducted_percent: None,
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
                    submitted_after_freeze: Some(true),
                    pre_freeze_score: Some(0),
                    deducted_percent: None,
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
        }

        // Seed classroom
        {
            let mut classes = write_lock(&self.classes);
            classes.push(ClassroomDto {
                id: 101,
                code: "IT004.O21.1".to_string(),
                name: "Co So Du Lieu (Database Systems)".to_string(),
                semester: "HK1-2026".to_string(),
                instructor_name: "Dr. Khanh Vi".to_string(),
                is_instructor: false,
                invite_code: None,
                student_count: 2,
                problem_count: 3,
                assignments: vec![ClassroomAssignmentDto {
                    id: 1011,
                    title: "Lab 01 - SQL Query Foundations".to_string(),
                    description_md: Some(
                        "Hoan thanh cac cau truy van co ban va ket noi bang.".to_string(),
                    ),
                    created_at: Some((now - chrono::Duration::days(1)).to_rfc3339()),
                    deadline: (now + chrono::Duration::days(7)).to_rfc3339(),
                    problem_count: 3,
                    allow_late: true,
                    late_penalty_pct: 20,
                    problems: vec![
                        AssignmentProblemDto {
                            problem_id: 1,
                            code: "QLGV00".to_string(),
                            slug: "engineering-staff-roster".to_string(),
                            title: "Engineering Staff Roster".to_string(),
                            difficulty: "easy".to_string(),
                            points: 100,
                            is_solved: false,
                            is_late_solved: false,
                        },
                        AssignmentProblemDto {
                            problem_id: 2,
                            code: "QLGV01".to_string(),
                            slug: "student-highest-gpa-by-class".to_string(),
                            title: "Top GPA Student Per Class".to_string(),
                            difficulty: "medium".to_string(),
                            points: 100,
                            is_solved: false,
                            is_late_solved: false,
                        },
                        AssignmentProblemDto {
                            problem_id: 3,
                            code: "QLGV02".to_string(),
                            slug: "high-gpa-students".to_string(),
                            title: "Honors Roll Students (GPA >= 8.0)".to_string(),
                            difficulty: "easy".to_string(),
                            points: 100,
                            is_solved: false,
                            is_late_solved: false,
                        },
                    ],
                }],
            });
            let mut members = write_lock(&self.class_members);
            members.insert((101, 3));
            members.insert((101, 4));
            let mut joined_at = write_lock(&self.class_member_joined_at);
            joined_at.insert((101, 3), now - chrono::Duration::days(1));
            joined_at.insert((101, 4), now - chrono::Duration::days(1));
            let mut instructors = write_lock(&self.class_instructors);
            instructors.insert(101, 2);
            let mut invite_codes = write_lock(&self.class_invite_codes);
            invite_codes.insert(101, "IT004INV".to_string());
        }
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

#[cfg(test)]
mod reference_tests {
    use super::*;

    #[tokio::test]
    async fn reference_errors_are_not_replaced_with_empty_results_or_stale_cache() {
        let (jobs, _) = flume::bounded(1);
        let (events, _) = broadcast::channel(1);
        let state = AppState::new(jobs, events);
        let mut problem = ProblemSpec {
            allowed_tables: vec!["Employees".to_string()],
            ..ProblemSpec::default()
        };
        problem.solution_queries.insert(
            "default".to_string(),
            "SELECT id FROM Employees WHERE id < 0".to_string(),
        );
        let dataset = ProblemDatasetRecord {
            id: 1,
            environment_id: 1,
            dialect: Dialect::Sqlite,
            dataset_name: "test".to_string(),
            schema_namespace: "test".to_string(),
            is_public: true,
            weight_score: 100,
            ddl_script: "CREATE TABLE Employees (id INT);".to_string(),
            seed_script: "INSERT INTO Employees VALUES (1);".to_string(),
        };

        let valid = state.prepare_dataset_spec(&problem, &dataset, "test").await;
        assert!(valid.is_ok());
        assert_eq!(valid.ok().map(|spec| spec.expected_row_count), Some(0));

        problem.solution_queries.insert(
            "default".to_string(),
            "SELECT missing FROM Employees".to_string(),
        );
        assert!(state
            .prepare_dataset_spec(&problem, &dataset, "test")
            .await
            .is_err());
    }
}
