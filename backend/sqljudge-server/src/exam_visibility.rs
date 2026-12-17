//! What a running contest with hidden results must not give away outside its own endpoints:
//! the "solved" mark and editorial of its problems, and the public counters.

use std::collections::HashSet;

use chrono::Utc;
use fulgor_core::Verdict;

use crate::auth::AuthUser;
use crate::state::{read_lock, write_lock, AppState};

impl AppState {
    /// Contests that hide verdicts and have not ended yet (in-memory mode).
    pub(crate) fn hidden_contest_ids_in_memory(&self) -> HashSet<i64> {
        let now = Utc::now();
        read_lock(&self.contests)
            .values()
            .filter(|c| c.hide_verdict && now < c.end_time)
            .map(|c| c.id)
            .collect()
    }

    /// `(contest_id, problem_id)` for every running hidden-result contest, for everyone but
    /// admins and the organizer: not registering must not be a way to try the problems. The exam
    /// of a class concerns only that class (in-memory mode has no classes, so it concerns all).
    /// Upcoming contests are left out, so that nothing tells their problems apart before they
    /// start.
    async fn exam_problems(&self, user: &AuthUser) -> Result<Vec<(i64, i64)>, String> {
        if user.role.is_admin() {
            return Ok(Vec::new());
        }
        if let Some(ref db) = self.db {
            return db
                .exam_problems(user.id, user.role.is_subadmin_or_higher())
                .await;
        }
        let now = Utc::now();
        let contest_ids: Vec<i64> = read_lock(&self.contests)
            .values()
            .filter(|c| c.is_published && c.hide_verdict)
            .filter(|c| c.start_time <= now && now < c.end_time)
            .filter(|c| !(user.role.is_subadmin_or_higher() && c.created_by == user.id))
            .map(|c| c.id)
            .collect();
        let problems = read_lock(&self.contest_problems);
        Ok(contest_ids
            .iter()
            .flat_map(|id| {
                problems
                    .get(id)
                    .into_iter()
                    .flatten()
                    .map(|entry| (*id, entry.0))
            })
            .collect())
    }

    /// Problems whose "solved" state and editorial are withheld from this viewer.
    pub async fn hidden_problem_ids(&self, user: &AuthUser) -> Result<HashSet<i64>, String> {
        Ok(self
            .exam_problems(user)
            .await?
            .into_iter()
            .map(|(_, problem_id)| problem_id)
            .collect())
    }

    /// Whether running or submitting this problem under `contest_id` would reveal an exam answer:
    /// the viewer is sitting an exam with it and the request is not made inside that exam.
    pub async fn locked_for_exam(
        &self,
        user: &AuthUser,
        problem_id: i64,
        contest_id: Option<i64>,
    ) -> Result<bool, String> {
        let exams: Vec<i64> = self
            .exam_problems(user)
            .await?
            .into_iter()
            .filter(|(_, problem)| *problem == problem_id)
            .map(|(contest, _)| contest)
            .collect();
        Ok(!exams.is_empty() && !contest_id.is_some_and(|id| exams.contains(&id)))
    }

    /// Adds a freshly graded submission to the problem and user counters (in-memory mode), or
    /// holds it back while its contest hides results.
    pub fn count_graded_in_memory(&self, submission_id: i64) {
        let hidden = self.hidden_contest_ids_in_memory();
        let mut deferred = write_lock(&self.deferred_counters);
        let is_hidden = read_lock(&self.submissions)
            .iter()
            .any(|s| s.id == submission_id && s.contest_id.is_some_and(|id| hidden.contains(&id)));
        if is_hidden {
            deferred.insert(submission_id);
            return;
        }
        self.add_to_counters(submission_id, &deferred);
    }

    /// Counts the submissions held back for contests that are now over.
    pub async fn release_deferred_counters(&self) -> Result<(), String> {
        if let Some(ref db) = self.db {
            return db.release_deferred_counters().await;
        }
        let hidden = self.hidden_contest_ids_in_memory();
        let mut deferred = write_lock(&self.deferred_counters);
        let mut ready: Vec<i64> = read_lock(&self.submissions)
            .iter()
            .filter(|s| deferred.contains(&s.id))
            .filter(|s| !s.contest_id.is_some_and(|id| hidden.contains(&id)))
            .map(|s| s.id)
            .collect();
        ready.sort_unstable();
        for id in ready {
            deferred.remove(&id);
            self.add_to_counters(id, &deferred);
        }
        Ok(())
    }

    fn add_to_counters(&self, submission_id: i64, deferred: &HashSet<i64>) {
        let (user_id, problem_id, accepted, first_ac) = {
            let subs = read_lock(&self.submissions);
            let Some(sub) = subs.iter().find(|s| s.id == submission_id) else {
                return;
            };
            if sub.verdict == Verdict::SystemError {
                return;
            }
            let accepted = sub.verdict == Verdict::Accepted;
            let first_ac = accepted
                && !subs.iter().any(|s| {
                    s.id != sub.id
                        && s.user_id == sub.user_id
                        && s.problem_id == sub.problem_id
                        && s.verdict == Verdict::Accepted
                        && !deferred.contains(&s.id)
                });
            (sub.user_id, sub.problem_id, accepted, first_ac)
        };
        if let Some(user) = write_lock(&self.users).get_mut(&user_id) {
            user.submission_count += 1;
            user.solved_count += i32::from(first_ac);
        }
        if let Some(problem) = write_lock(&self.problems)
            .values_mut()
            .find(|p| p.id == problem_id)
        {
            problem.submission_count += 1;
            problem.accepted_count += i32::from(accepted);
        }
    }
}
