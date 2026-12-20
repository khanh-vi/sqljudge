//! Contest scoring rules (ICPC and IOI), shared by the Postgres and in-memory paths.
//!
//! A contestant's standing row is always rebuilt from **all** of their contest
//! submissions, sorted by submission time. Judging runs several submissions at
//! once, so the order in which verdicts arrive is not the order students
//! submitted; rebuilding from the full history keeps the result independent of
//! judging order.
//!
//! Rules:
//! - Pending/Judging submissions are skipped until they have a verdict.
//! - `SyntaxError` (the SQL equivalent of a compile error) and `SystemError`
//!   (a judge or sandbox failure) are not counted: no attempt, no penalty.
//! - **ICPC:** a problem is solved at its first Accepted submission. Penalty =
//!   minutes from contest start to that submission + `penalty_minutes` for each
//!   counted attempt before it. Submissions after the first Accepted are ignored.
//!   Total = number of solved problems; ties broken by total penalty.
//! - **IOI:** each submission scores `points * passed / total` (rounded down;
//!   Accepted = full points). The problem keeps the best score. Submissions after
//!   full points are ignored. Total = sum of best scores; no penalty.
//! - **Freeze:** a cell with a counted submission at or after the freeze time is
//!   marked `submitted_after_freeze`, and `pre_freeze_score` keeps the best score
//!   reached before the freeze, so the student view can hide new results without
//!   dropping points earned earlier.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use fulgor_core::{ScoringRule, Verdict};

use crate::models::{ContestStandingRecord, ProblemScoreboardCell};

/// Contest settings that affect scoring.
#[derive(Debug, Clone)]
pub struct ScoringContest {
    pub rule: ScoringRule,
    pub start_time: DateTime<Utc>,
    pub freeze_time: Option<DateTime<Utc>>,
    pub penalty_minutes: i32,
    /// Only the last submission of each problem counts (contests that hide verdicts, #105).
    pub last_submission_only: bool,
}

/// A problem in the contest: its display label and its points (IOI).
#[derive(Debug, Clone)]
pub struct ScoringProblem {
    pub label: String,
    pub points: i32,
}

/// One contest submission, as needed for scoring.
#[derive(Debug, Clone)]
pub struct ScoredSubmission {
    pub id: i64,
    pub problem_id: i64,
    pub verdict: Verdict,
    pub passed_test_count: i64,
    pub total_test_count: i64,
    /// Points the judge awarded: the sum of `weight_score` of the passed tests.
    pub score: i64,
    /// Points the problem is worth on its own (its `total_points`), the scale of `score`.
    pub max_score: i64,
    pub submitted_at: DateTime<Utc>,
}

/// Whether a finished verdict counts as an attempt (and can earn penalty).
pub fn counts_as_attempt(verdict: Verdict) -> bool {
    !matches!(
        verdict,
        Verdict::Pending | Verdict::Judging | Verdict::SyntaxError | Verdict::SystemError
    )
}

fn empty_cell() -> ProblemScoreboardCell {
    ProblemScoreboardCell {
        status: "unattempted".to_string(),
        attempts: 0,
        penalty_minutes: 0,
        score: 0,
        solved_time_sec: None,
        is_first_to_solve: None,
        frozen_attempts: None,
        submitted_after_freeze: None,
        pre_freeze_score: None,
        deducted_percent: None,
    }
}

fn keep_percent(score: i32, percent: i32) -> i32 {
    i32::try_from(i64::from(score) * i64::from(percent) / 100).unwrap_or(0)
}

/// Takes `percent` off one answer and updates the row's totals.
///
/// ICPC only knows solved or not, so any deduction voids the solve. IOI keeps the rest of the
/// points, rounded down.
pub fn apply_deduction(
    rule: ScoringRule,
    row: &mut ContestStandingRecord,
    label: &str,
    percent: i32,
) {
    let Some(cell) = row.problem_breakdown.get_mut(label) else {
        return;
    };
    let percent = percent.clamp(0, 100);
    if percent == 0 {
        return;
    }
    cell.deducted_percent = Some(percent);
    match rule {
        ScoringRule::Icpc => {
            if cell.status == "accepted" {
                cell.status = "rejected".to_string();
            }
            cell.score = 0;
            cell.pre_freeze_score = cell.pre_freeze_score.map(|_| 0);
            cell.solved_time_sec = None;
            cell.penalty_minutes = 0;
        }
        ScoringRule::Ioi => {
            cell.score = keep_percent(cell.score, 100 - percent);
            cell.pre_freeze_score = cell
                .pre_freeze_score
                .map(|score| keep_percent(score, 100 - percent));
            if cell.status == "accepted" {
                cell.status = "rejected".to_string();
            }
        }
    }
    let (score, penalty) = totals(rule, &row.problem_breakdown, false);
    row.total_score = score;
    row.total_penalty_sec = penalty;
}

/// IOI score of one submission for a problem worth `points`.
pub fn ioi_submission_score(sub: &ScoredSubmission, points: i32) -> i32 {
    if sub.verdict == Verdict::Accepted {
        return points;
    }
    if sub.max_score <= 0 || sub.score <= 0 {
        return 0;
    }
    let earned = sub.score.min(sub.max_score);
    let score = i64::from(points) * earned / sub.max_score;
    i32::try_from(score).unwrap_or(points)
}

/// Builds the per-problem cells for one contestant from their submissions.
///
/// Submissions to problems that are not in `problems` are ignored.
pub fn build_breakdown(
    contest: &ScoringContest,
    problems: &HashMap<i64, ScoringProblem>,
    submissions: &[ScoredSubmission],
) -> HashMap<String, ProblemScoreboardCell> {
    let mut ordered: Vec<&ScoredSubmission> = submissions
        .iter()
        .filter(|s| counts_as_attempt(s.verdict) && problems.contains_key(&s.problem_id))
        .collect();
    ordered.sort_by(|a, b| a.submitted_at.cmp(&b.submitted_at).then(a.id.cmp(&b.id)));
    if contest.last_submission_only {
        // Like a paper exam: only the final answer to each problem is marked (#105).
        let mut last: HashMap<i64, &ScoredSubmission> = HashMap::new();
        for sub in &ordered {
            last.insert(sub.problem_id, sub);
        }
        ordered.retain(|sub| last.get(&sub.problem_id).is_some_and(|l| l.id == sub.id));
    }

    let mut breakdown: HashMap<String, ProblemScoreboardCell> = HashMap::new();
    for sub in ordered {
        let Some(problem) = problems.get(&sub.problem_id) else {
            continue;
        };
        let cell = breakdown
            .entry(problem.label.clone())
            .or_insert_with(empty_cell);

        let finished = match contest.rule {
            ScoringRule::Icpc => cell.status == "accepted",
            ScoringRule::Ioi => cell.score >= problem.points && cell.attempts > 0,
        };
        if finished {
            continue;
        }

        let after_freeze = contest.freeze_time.is_some_and(|ft| sub.submitted_at >= ft);
        let elapsed_sec = (sub.submitted_at - contest.start_time).num_seconds().max(0);

        cell.attempts += 1;
        if after_freeze {
            if cell.submitted_after_freeze != Some(true) {
                // Snapshot what was visible before the freeze.
                cell.pre_freeze_score = Some(cell.score);
            }
            cell.submitted_after_freeze = Some(true);
            cell.frozen_attempts = Some(cell.frozen_attempts.unwrap_or(0) + 1);
        }

        match contest.rule {
            ScoringRule::Icpc => {
                if sub.verdict == Verdict::Accepted {
                    cell.status = "accepted".to_string();
                    cell.score = problem.points;
                    cell.solved_time_sec = Some(elapsed_sec);
                    let minutes = i32::try_from(elapsed_sec / 60).unwrap_or(i32::MAX);
                    cell.penalty_minutes = minutes.saturating_add(
                        (cell.attempts - 1).saturating_mul(contest.penalty_minutes),
                    );
                } else {
                    cell.status = "rejected".to_string();
                }
            }
            ScoringRule::Ioi => {
                let score = ioi_submission_score(sub, problem.points);
                if score > cell.score {
                    cell.score = score;
                    cell.solved_time_sec = Some(elapsed_sec);
                }
                cell.penalty_minutes = 0;
                cell.status = if cell.score >= problem.points {
                    "accepted".to_string()
                } else {
                    "rejected".to_string()
                };
            }
        }
    }
    breakdown
}

/// Total score and penalty (seconds) of a row.
///
/// With `pre_freeze_only`, cells that changed after the freeze count only what
/// was earned before it (the student view during a freeze).
pub fn totals(
    rule: ScoringRule,
    breakdown: &HashMap<String, ProblemScoreboardCell>,
    pre_freeze_only: bool,
) -> (i32, i64) {
    let mut score = 0i32;
    let mut penalty_sec = 0i64;
    for cell in breakdown.values() {
        let hidden = pre_freeze_only && cell.submitted_after_freeze == Some(true);
        match rule {
            ScoringRule::Icpc => {
                // A frozen ICPC cell was not solved before the freeze: an
                // accepted cell stops taking submissions.
                if !hidden && cell.status == "accepted" {
                    score += 1;
                    penalty_sec += i64::from(cell.penalty_minutes) * 60;
                }
            }
            ScoringRule::Ioi => {
                score += if hidden {
                    cell.pre_freeze_score.unwrap_or(0)
                } else {
                    cell.score
                };
            }
        }
    }
    (score, penalty_sec)
}

/// Hides results submitted after the freeze, for the student view.
pub fn mask_frozen_row(rule: ScoringRule, row: &mut ContestStandingRecord) {
    let (score, penalty) = totals(rule, &row.problem_breakdown, true);
    for cell in row.problem_breakdown.values_mut() {
        if cell.submitted_after_freeze == Some(true) {
            cell.status = "frozen".to_string();
            cell.frozen_attempts = Some(cell.attempts);
            cell.score = cell.pre_freeze_score.unwrap_or(0);
            cell.penalty_minutes = 0;
            cell.solved_time_sec = None;
            cell.is_first_to_solve = None;
        }
    }
    row.total_score = score;
    row.total_penalty_sec = penalty;
}

/// Time (seconds from the start) of the row's last solving submission. With
/// equal points, whoever finished earlier ranks higher.
fn last_solve_sec(row: &ContestStandingRecord) -> i64 {
    row.problem_breakdown
        .values()
        .filter(|cell| cell.score > 0)
        .filter_map(|cell| cell.solved_time_sec)
        .max()
        .unwrap_or(0)
}

/// Sorts rows (score desc, penalty asc, last solve time asc) and assigns ranks.
///
/// Rows equal on all three share a rank ("1, 1, 1, 4"). The account id only
/// decides the display order inside a tied group.
pub fn sort_and_rank(rows: &mut [ContestStandingRecord]) {
    let key = |r: &ContestStandingRecord| {
        (
            std::cmp::Reverse(r.total_score),
            r.total_penalty_sec,
            last_solve_sec(r),
        )
    };
    rows.sort_by(|a, b| key(a).cmp(&key(b)).then_with(|| a.user_id.cmp(&b.user_id)));
    let mut rank = 0;
    let mut prev = None;
    for (idx, r) in rows.iter_mut().enumerate() {
        let k = key(r);
        if prev != Some(k) {
            rank = idx + 1;
            prev = Some(k);
        }
        r.rank = rank;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn t0() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-01T08:00:00Z")
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_default()
    }

    fn contest(rule: ScoringRule, freeze_min: Option<i64>) -> ScoringContest {
        ScoringContest {
            rule,
            start_time: t0(),
            freeze_time: freeze_min.map(|m| t0() + Duration::minutes(m)),
            penalty_minutes: 20,
            last_submission_only: false,
        }
    }

    fn problems() -> HashMap<i64, ScoringProblem> {
        let mut m = HashMap::new();
        m.insert(
            1,
            ScoringProblem {
                label: "A".into(),
                points: 100,
            },
        );
        m.insert(
            2,
            ScoringProblem {
                label: "B".into(),
                points: 200,
            },
        );
        m.insert(
            3,
            ScoringProblem {
                label: "C".into(),
                points: 300,
            },
        );
        m
    }

    #[test]
    fn deduction_voids_an_icpc_solve_and_scales_ioi_points() {
        for (rule, percent, score, penalty) in [
            (ScoringRule::Icpc, 100, 1, 10 * 60),
            (ScoringRule::Ioi, 50, 250, 0),
            (ScoringRule::Ioi, 100, 200, 0),
        ] {
            let subs = [
                sub(1, 1, Verdict::Accepted, 5),
                sub(2, 2, Verdict::Accepted, 10),
            ];
            let breakdown = build_breakdown(&contest(rule, None), &problems(), &subs);
            let (total_score, total_penalty_sec) = totals(rule, &breakdown, false);
            let mut row = ContestStandingRecord {
                rank: 1,
                user_id: 7,
                username: "sv".into(),
                student_code: None,
                full_name: "SV".into(),
                total_score,
                total_penalty_sec,
                problem_breakdown: breakdown,
            };
            let before = row.total_score;
            apply_deduction(rule, &mut row, "A", 0);
            apply_deduction(rule, &mut row, "khong-co", 100);
            assert_eq!(row.total_score, before);

            apply_deduction(rule, &mut row, "A", percent);
            assert_eq!((row.total_score, row.total_penalty_sec), (score, penalty));
            assert_eq!(row.problem_breakdown["A"].status, "rejected");
            assert_eq!(row.problem_breakdown["A"].deducted_percent, Some(percent));
            assert_eq!(row.problem_breakdown["B"].deducted_percent, None);
        }
    }

    fn sub(id: i64, problem_id: i64, verdict: Verdict, minute: i64) -> ScoredSubmission {
        let (passed, total) = if verdict == Verdict::Accepted {
            (3, 3)
        } else {
            (0, 3)
        };
        ScoredSubmission {
            id,
            problem_id,
            verdict,
            passed_test_count: passed,
            total_test_count: total,
            score: passed,
            max_score: total,
            submitted_at: t0() + Duration::minutes(minute),
        }
    }

    #[test]
    fn hidden_verdict_contest_counts_only_the_last_submission() {
        let c = ScoringContest {
            last_submission_only: true,
            ..contest(ScoringRule::Icpc, None)
        };
        // Right, then wrong: the final answer is wrong, so the problem is not solved (#105).
        let subs = vec![
            sub(1, 1, Verdict::Accepted, 10),
            sub(2, 1, Verdict::WrongAnswer, 20),
        ];
        let b = build_breakdown(&c, &problems(), &subs);
        assert_eq!(b["A"].status, "rejected");
        assert_eq!(b["A"].attempts, 1);
        assert_eq!(totals(ScoringRule::Icpc, &b, false).0, 0);

        // Wrong, then right: solved, with no penalty for the earlier try.
        let subs = vec![
            sub(1, 1, Verdict::WrongAnswer, 10),
            sub(2, 1, Verdict::Accepted, 20),
        ];
        let b = build_breakdown(&c, &problems(), &subs);
        assert_eq!(b["A"].status, "accepted");
        assert_eq!(b["A"].attempts, 1);
        assert_eq!(b["A"].penalty_minutes, 20);

        // Each problem keeps its own last submission, whatever order they arrive in.
        let subs = vec![
            sub(4, 2, Verdict::Accepted, 30),
            sub(1, 1, Verdict::Accepted, 10),
            sub(3, 2, Verdict::WrongAnswer, 15),
        ];
        let b = build_breakdown(&c, &problems(), &subs);
        assert_eq!(b["A"].status, "accepted");
        assert_eq!(b["B"].status, "accepted");
        assert_eq!(b["B"].attempts, 1);
    }

    #[test]
    fn normal_contest_still_counts_the_best_submission() {
        let c = contest(ScoringRule::Icpc, None);
        let subs = vec![
            sub(1, 1, Verdict::Accepted, 10),
            sub(2, 1, Verdict::WrongAnswer, 20),
        ];
        let b = build_breakdown(&c, &problems(), &subs);
        assert_eq!(b["A"].status, "accepted");
    }

    #[test]
    fn icpc_wrong_then_accepted_adds_penalty() {
        let c = contest(ScoringRule::Icpc, None);
        let subs = vec![
            sub(1, 1, Verdict::WrongAnswer, 10),
            sub(2, 1, Verdict::Accepted, 15),
            sub(3, 1, Verdict::WrongAnswer, 30), // after AC: ignored
        ];
        let b = build_breakdown(&c, &problems(), &subs);
        let a = &b["A"];
        assert_eq!(a.status, "accepted");
        assert_eq!(a.attempts, 2);
        assert_eq!(a.penalty_minutes, 15 + 20);
        assert_eq!(totals(ScoringRule::Icpc, &b, false), (1, 35 * 60));
    }

    #[test]
    fn icpc_result_does_not_depend_on_judging_order() {
        let c = contest(ScoringRule::Icpc, None);
        let in_order = vec![
            sub(1, 1, Verdict::WrongAnswer, 10),
            sub(2, 1, Verdict::Accepted, 11),
        ];
        let reversed: Vec<_> = in_order.iter().rev().cloned().collect();
        let a = build_breakdown(&c, &problems(), &in_order);
        let b = build_breakdown(&c, &problems(), &reversed);
        assert_eq!(a["A"].penalty_minutes, 31);
        assert_eq!(b["A"].penalty_minutes, 31);
        assert_eq!(b["A"].attempts, 2);
    }

    #[test]
    fn syntax_and_system_errors_are_not_attempts() {
        let c = contest(ScoringRule::Icpc, None);
        let subs = vec![
            sub(1, 1, Verdict::SyntaxError, 5),
            sub(2, 1, Verdict::SystemError, 6),
            sub(3, 1, Verdict::Pending, 7),
            sub(4, 1, Verdict::Accepted, 8),
        ];
        let b = build_breakdown(&c, &problems(), &subs);
        assert_eq!(b["A"].attempts, 1);
        assert_eq!(b["A"].penalty_minutes, 8);
    }

    #[test]
    fn submissions_outside_contest_problems_are_ignored() {
        let c = contest(ScoringRule::Icpc, None);
        let b = build_breakdown(&c, &problems(), &[sub(1, 99, Verdict::Accepted, 5)]);
        assert!(b.is_empty());
    }

    #[test]
    fn ioi_total_is_sum_of_points_without_penalty() {
        let c = contest(ScoringRule::Ioi, None);
        let subs = vec![
            sub(1, 1, Verdict::WrongAnswer, 3),
            sub(2, 1, Verdict::Accepted, 5),
            sub(3, 3, Verdict::Accepted, 50),
        ];
        let b = build_breakdown(&c, &problems(), &subs);
        assert_eq!(totals(ScoringRule::Ioi, &b, false), (400, 0));
        assert_eq!(b["A"].penalty_minutes, 0);
    }

    #[test]
    fn ioi_partial_score_follows_test_weights_not_test_count() {
        let c = contest(ScoringRule::Ioi, None);
        // 1 of 3 tests passed, but that test is worth 70 of the problem's 100 points.
        let mut s = sub(1, 2, Verdict::WrongAnswer, 5);
        s.score = 70;
        s.max_score = 100;
        let b = build_breakdown(&c, &problems(), &[s]);
        assert_eq!(b["B"].score, 140); // 70% of the 200 points the contest gives problem B
    }

    #[test]
    fn ioi_partial_score_keeps_best() {
        let c = contest(ScoringRule::Ioi, None);
        let mut s1 = sub(1, 2, Verdict::WrongAnswer, 5);
        s1.score = 2; // 2/3 of 200
        let mut s2 = sub(2, 2, Verdict::WrongAnswer, 6);
        s2.score = 1; // worse, ignored
        let b = build_breakdown(&c, &problems(), &[s1, s2]);
        assert_eq!(b["B"].score, 133);
        assert_eq!(b["B"].status, "rejected");
        assert_eq!(totals(ScoringRule::Ioi, &b, false).0, 133);
    }

    #[test]
    fn ioi_ranks_by_points_not_by_problem_count() {
        let c = contest(ScoringRule::Ioi, None);
        let x = build_breakdown(&c, &problems(), &[sub(1, 3, Verdict::Accepted, 50)]);
        let y = build_breakdown(&c, &problems(), &[sub(2, 1, Verdict::Accepted, 1)]);
        let mut rows = vec![row(2, y, ScoringRule::Ioi), row(1, x, ScoringRule::Ioi)];
        sort_and_rank(&mut rows);
        assert_eq!(rows[0].user_id, 1);
        assert_eq!(rows[0].total_score, 300);
    }

    #[test]
    fn freeze_hides_new_results_but_keeps_earlier_points() {
        let c = contest(ScoringRule::Ioi, Some(60));
        let mut early = sub(1, 2, Verdict::WrongAnswer, 30);
        early.score = 1; // 66 of 200 before the freeze
        let late = sub(2, 2, Verdict::Accepted, 70);
        let solved_early = sub(3, 1, Verdict::Accepted, 10);
        let b = build_breakdown(&c, &problems(), &[early, late, solved_early]);
        let mut r = row(1, b, ScoringRule::Ioi);
        assert_eq!(r.total_score, 300);
        mask_frozen_row(ScoringRule::Ioi, &mut r);
        assert_eq!(r.total_score, 166);
        assert_eq!(r.problem_breakdown["B"].status, "frozen");
        assert_eq!(r.problem_breakdown["A"].status, "accepted");
    }

    #[test]
    fn icpc_freeze_hides_accepted_after_freeze() {
        let c = contest(ScoringRule::Icpc, Some(60));
        let subs = vec![
            sub(1, 1, Verdict::Accepted, 10),
            sub(2, 2, Verdict::WrongAnswer, 50),
            sub(3, 2, Verdict::Accepted, 70),
        ];
        let b = build_breakdown(&c, &problems(), &subs);
        let mut r = row(1, b, ScoringRule::Icpc);
        assert_eq!(
            (r.total_score, r.total_penalty_sec),
            (2, (10 + 70 + 20) * 60)
        );
        mask_frozen_row(ScoringRule::Icpc, &mut r);
        assert_eq!((r.total_score, r.total_penalty_sec), (1, 10 * 60));
        assert_eq!(r.problem_breakdown["B"].status, "frozen");
        assert_eq!(r.problem_breakdown["B"].frozen_attempts, Some(2));
    }

    #[test]
    fn icpc_ties_share_a_rank() {
        let c = contest(ScoringRule::Icpc, None);
        // Same score (1 solved) and same penalty (30 min) for 1, 2, 3.
        let same = |id: i64| {
            let b = build_breakdown(&c, &problems(), &[sub(id, 1, Verdict::Accepted, 30)]);
            row(id, b, ScoringRule::Icpc)
        };
        // 4: one solve but more penalty; 5: two solves.
        let slower = row(
            4,
            build_breakdown(&c, &problems(), &[sub(9, 1, Verdict::Accepted, 50)]),
            ScoringRule::Icpc,
        );
        let two = row(
            5,
            build_breakdown(
                &c,
                &problems(),
                &[
                    sub(10, 1, Verdict::Accepted, 10),
                    sub(11, 2, Verdict::Accepted, 20),
                ],
            ),
            ScoringRule::Icpc,
        );
        let mut rows = vec![same(3), slower, same(1), two, same(2)];
        sort_and_rank(&mut rows);
        let ranks: Vec<(i64, usize)> = rows.iter().map(|r| (r.user_id, r.rank)).collect();
        assert_eq!(ranks, vec![(5, 1), (1, 2), (2, 2), (3, 2), (4, 5)]);
    }

    #[test]
    fn equal_points_are_ranked_by_the_earlier_last_solve() {
        let c = contest(ScoringRule::Icpc, None);
        // Both have 2 solves and 60 minutes of penalty: A solved at 10+50, B at 30+30.
        let a = build_breakdown(
            &c,
            &problems(),
            &[
                sub(1, 1, Verdict::Accepted, 10),
                sub(2, 2, Verdict::Accepted, 50),
            ],
        );
        let b = build_breakdown(
            &c,
            &problems(),
            &[
                sub(3, 1, Verdict::Accepted, 30),
                sub(4, 2, Verdict::Accepted, 30),
            ],
        );
        let mut rows = vec![row(1, a, ScoringRule::Icpc), row(2, b, ScoringRule::Icpc)];
        sort_and_rank(&mut rows);
        // B finished everything earlier (minute 30 against minute 50).
        assert_eq!((rows[0].user_id, rows[0].rank), (2, 1));
        assert_eq!((rows[1].user_id, rows[1].rank), (1, 2));
    }

    #[test]
    fn ioi_equal_points_are_ranked_by_the_earlier_last_improvement() {
        let c = contest(ScoringRule::Ioi, None);
        let early = build_breakdown(&c, &problems(), &[sub(1, 1, Verdict::Accepted, 10)]);
        let late = build_breakdown(&c, &problems(), &[sub(2, 1, Verdict::Accepted, 40)]);
        let mut rows = vec![
            row(1, late, ScoringRule::Ioi),
            row(2, early, ScoringRule::Ioi),
        ];
        sort_and_rank(&mut rows);
        assert_eq!((rows[0].user_id, rows[0].rank), (2, 1));
        assert_eq!((rows[1].user_id, rows[1].rank), (1, 2));
    }

    fn row(
        user_id: i64,
        breakdown: HashMap<String, ProblemScoreboardCell>,
        rule: ScoringRule,
    ) -> ContestStandingRecord {
        let (total_score, total_penalty_sec) = totals(rule, &breakdown, false);
        ContestStandingRecord {
            rank: 0,
            user_id,
            username: format!("u{user_id}"),
            student_code: None,
            full_name: String::new(),
            total_score,
            total_penalty_sec,
            problem_breakdown: breakdown,
        }
    }
}
