//! Thống kê sau kỳ thi: mỗi đề được giải bởi bao nhiêu thí sinh, mất bao lâu, sai kiểu gì.
//!
//! Chỉ tính bài nộp của thí sinh đã đăng ký (người tạo kỳ thi và quản trị viên không phải thí sinh).
//! Hàm `compute_stats` thuần túy, không đụng tới cơ sở dữ liệu nên kiểm thử được trực tiếp.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Utc};
use fulgor_core::Verdict;
use serde::Serialize;

use crate::models::SubmissionRecord;

/// Một đề trong kỳ thi, theo thứ tự hiển thị.
#[derive(Debug, Clone)]
pub struct StatsProblem {
    pub problem_id: i64,
    pub label: String,
    pub title: String,
    pub points: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VerdictCount {
    pub verdict: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProblemStats {
    pub problem_id: i64,
    pub label: String,
    pub title: String,
    pub points: i32,
    /// Số bài nộp của thí sinh cho đề này.
    pub submissions: usize,
    pub accepted_submissions: usize,
    /// Số thí sinh đã nộp đề này ít nhất một lần.
    pub attempted_by: usize,
    /// Số thí sinh có bài Accepted.
    pub solvers: usize,
    /// `solvers` chia cho số thí sinh đã đăng ký (0.0 đến 1.0).
    pub solve_rate: f64,
    /// Số lần nộp trung bình tính đến bài đúng đầu tiên, trên các thí sinh đã giải được.
    pub avg_attempts_to_solve: Option<f64>,
    /// Phút kể từ lúc bắt đầu kỳ thi đến bài đúng đầu tiên của cả đề.
    pub fastest_solve_minutes: Option<i64>,
    /// Trung vị số phút từ lúc bắt đầu đến bài đúng đầu tiên của mỗi thí sinh.
    pub median_solve_minutes: Option<i64>,
    pub verdicts: Vec<VerdictCount>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SolvedBucket {
    /// Số đề đã giải.
    pub solved: usize,
    /// Số thí sinh giải đúng chừng đó đề.
    pub students: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContestStats {
    pub contest_slug: String,
    pub status: String,
    /// Thí sinh đã đăng ký.
    pub participants: usize,
    /// Thí sinh đã nộp ít nhất một bài.
    pub active_participants: usize,
    pub total_submissions: usize,
    pub accepted_submissions: usize,
    pub problems: Vec<ProblemStats>,
    /// Phân bố kết quả chấm trên toàn kỳ thi, nhiều nhất trước.
    pub verdicts: Vec<VerdictCount>,
    /// Số thí sinh theo số đề giải được, từ 0 đến số đề.
    pub solved_distribution: Vec<SolvedBucket>,
    /// Đề được giải ít nhất (nhãn), chỉ có khi có ít nhất hai đề và có người nộp.
    pub hardest_label: Option<String>,
    pub easiest_label: Option<String>,
}

fn verdict_counts(counts: HashMap<String, usize>) -> Vec<VerdictCount> {
    let mut out: Vec<VerdictCount> = counts
        .into_iter()
        .map(|(verdict, count)| VerdictCount { verdict, count })
        .collect();
    out.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.verdict.cmp(&b.verdict))
    });
    out
}

fn median(values: &mut [i64]) -> Option<i64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let mid = values.len() / 2;
    Some(if values.len() % 2 == 1 {
        values[mid]
    } else {
        (values[mid - 1] + values[mid]) / 2
    })
}

fn is_accepted(v: Verdict) -> bool {
    v == Verdict::Accepted
}

/// Tính thống kê. `submissions` đã gồm mọi bài nộp của kỳ thi, hàm tự lọc theo `participants`.
#[must_use]
pub fn compute_stats(
    contest_slug: &str,
    status: &str,
    start_time: DateTime<Utc>,
    problems: &[StatsProblem],
    participants: &HashSet<i64>,
    submissions: &[SubmissionRecord],
) -> ContestStats {
    let mut subs: Vec<&SubmissionRecord> = submissions
        .iter()
        .filter(|s| participants.contains(&s.user_id))
        .collect();
    subs.sort_by_key(|s| (s.created_at, s.id));

    let mut by_problem: HashMap<i64, Vec<&SubmissionRecord>> = HashMap::new();
    for s in &subs {
        by_problem.entry(s.problem_id).or_default().push(s);
    }

    let mut overall: HashMap<String, usize> = HashMap::new();
    let mut solved_per_user: HashMap<i64, usize> = HashMap::new();
    let mut problem_stats = Vec::with_capacity(problems.len());

    for p in problems {
        let list = by_problem.get(&p.problem_id).map_or(&[][..], Vec::as_slice);
        let mut verdicts: HashMap<String, usize> = HashMap::new();
        // Mỗi thí sinh: số bài đã nộp, và (số lần nộp, phút) tại bài đúng đầu tiên.
        let mut tries: HashMap<i64, usize> = HashMap::new();
        let mut first_ac: HashMap<i64, (usize, i64)> = HashMap::new();
        let mut accepted_submissions = 0;

        for s in list {
            let name = s.verdict.to_string();
            *verdicts.entry(name.clone()).or_default() += 1;
            *overall.entry(name).or_default() += 1;
            let n = tries.entry(s.user_id).or_default();
            *n += 1;
            if is_accepted(s.verdict) {
                accepted_submissions += 1;
                let minutes = (s.created_at - start_time).num_minutes().max(0);
                first_ac.entry(s.user_id).or_insert((*n, minutes));
            }
        }
        for user in first_ac.keys() {
            *solved_per_user.entry(*user).or_default() += 1;
        }

        let solvers = first_ac.len();
        let avg_attempts_to_solve = (solvers > 0).then(|| {
            let total: usize = first_ac.values().map(|(n, _)| *n).sum();
            total as f64 / solvers as f64
        });
        let mut minutes: Vec<i64> = first_ac.values().map(|(_, m)| *m).collect();
        let fastest_solve_minutes = minutes.iter().copied().min();
        let median_solve_minutes = median(&mut minutes);

        problem_stats.push(ProblemStats {
            problem_id: p.problem_id,
            label: p.label.clone(),
            title: p.title.clone(),
            points: p.points,
            submissions: list.len(),
            accepted_submissions,
            attempted_by: tries.len(),
            solvers,
            solve_rate: if participants.is_empty() {
                0.0
            } else {
                solvers as f64 / participants.len() as f64
            },
            avg_attempts_to_solve,
            fastest_solve_minutes,
            median_solve_minutes,
            verdicts: verdict_counts(verdicts),
        });
    }

    let active: HashSet<i64> = subs.iter().map(|s| s.user_id).collect();
    let mut buckets: BTreeMap<usize, usize> = (0..=problems.len()).map(|n| (n, 0)).collect();
    for user in participants {
        let n = solved_per_user.get(user).copied().unwrap_or(0);
        *buckets.entry(n).or_default() += 1;
    }

    // Chỉ so sánh độ khó khi có ít nhất hai đề đã có người nộp.
    let attempted: Vec<&ProblemStats> =
        problem_stats.iter().filter(|p| p.submissions > 0).collect();
    let (hardest_label, easiest_label) = if attempted.len() >= 2 {
        let hardest = attempted.iter().min_by(|a, b| {
            a.solve_rate
                .partial_cmp(&b.solve_rate)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let easiest = attempted.iter().max_by(|a, b| {
            a.solve_rate
                .partial_cmp(&b.solve_rate)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        (
            hardest.map(|p| p.label.clone()),
            easiest.map(|p| p.label.clone()),
        )
    } else {
        (None, None)
    };

    ContestStats {
        contest_slug: contest_slug.to_string(),
        status: status.to_string(),
        participants: participants.len(),
        active_participants: active.len(),
        total_submissions: subs.len(),
        accepted_submissions: problem_stats.iter().map(|p| p.accepted_submissions).sum(),
        problems: problem_stats,
        verdicts: verdict_counts(overall),
        solved_distribution: buckets
            .into_iter()
            .map(|(solved, students)| SolvedBucket { solved, students })
            .collect(),
        hardest_label,
        easiest_label,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use fulgor_core::Dialect;

    fn start() -> DateTime<Utc> {
        DateTime::from_timestamp(1_796_112_000, 0).unwrap_or_default()
    }

    fn sub(id: i64, user: i64, problem: i64, minute: i64, verdict: Verdict) -> SubmissionRecord {
        SubmissionRecord {
            id,
            user_id: user,
            username: format!("u{user}"),
            problem_id: problem,
            problem_code: format!("P{problem}"),
            problem_title: format!("Đề {problem}"),
            contest_id: Some(1),
            dialect: Dialect::Mssql,
            source_code: String::new(),
            ast_fingerprint: None,
            verdict,
            score: 0,
            passed_test_count: 0,
            total_test_count: 0,
            execution_time_ms: None,
            error_message: None,
            diff_payload: None,
            submitter_ip: None,
            created_at: start() + Duration::minutes(minute),
        }
    }

    fn problems() -> Vec<StatsProblem> {
        vec![
            StatsProblem {
                problem_id: 10,
                label: "A".into(),
                title: "Dễ".into(),
                points: 100,
            },
            StatsProblem {
                problem_id: 20,
                label: "B".into(),
                title: "Khó".into(),
                points: 100,
            },
        ]
    }

    #[test]
    fn counts_solvers_attempts_and_times() {
        let participants: HashSet<i64> = [1, 2, 3, 4].into_iter().collect();
        let subs = vec![
            sub(1, 1, 10, 5, Verdict::Accepted),
            sub(2, 2, 10, 8, Verdict::WrongAnswer),
            sub(3, 2, 10, 20, Verdict::Accepted),
            sub(4, 3, 10, 30, Verdict::Accepted),
            sub(5, 3, 10, 31, Verdict::Accepted), // bài đúng thứ hai không đổi số lần nộp
            sub(6, 1, 20, 40, Verdict::WrongAnswer),
        ];
        let stats = compute_stats("demo", "ENDED", start(), &problems(), &participants, &subs);

        let a = &stats.problems[0];
        assert_eq!((a.submissions, a.accepted_submissions), (5, 4));
        assert_eq!((a.attempted_by, a.solvers), (3, 3));
        assert!((a.solve_rate - 0.75).abs() < 1e-9);
        // Thí sinh 1 đúng ngay lần 1, thí sinh 2 đúng lần 2, thí sinh 3 đúng lần 1.
        assert!((a.avg_attempts_to_solve.unwrap_or_default() - 4.0 / 3.0).abs() < 1e-9);
        assert_eq!(a.fastest_solve_minutes, Some(5));
        assert_eq!(a.median_solve_minutes, Some(20));

        let b = &stats.problems[1];
        assert_eq!((b.submissions, b.solvers), (1, 0));
        assert_eq!(b.avg_attempts_to_solve, None);
        assert_eq!(b.median_solve_minutes, None);

        assert_eq!(stats.participants, 4);
        assert_eq!(stats.active_participants, 3);
        assert_eq!(stats.total_submissions, 6);
        assert_eq!(stats.accepted_submissions, 4);
        assert_eq!(stats.hardest_label.as_deref(), Some("B"));
        assert_eq!(stats.easiest_label.as_deref(), Some("A"));
    }

    #[test]
    fn ignores_non_participants_and_builds_distribution() {
        let participants: HashSet<i64> = [1, 2].into_iter().collect();
        let subs = vec![
            sub(1, 1, 10, 5, Verdict::Accepted),
            sub(2, 1, 20, 6, Verdict::Accepted),
            sub(3, 99, 10, 7, Verdict::Accepted), // giảng viên thử đề, không tính
        ];
        let stats = compute_stats("demo", "ENDED", start(), &problems(), &participants, &subs);
        assert_eq!(stats.total_submissions, 2);
        assert_eq!(
            stats.solved_distribution,
            vec![
                SolvedBucket {
                    solved: 0,
                    students: 1
                },
                SolvedBucket {
                    solved: 1,
                    students: 0
                },
                SolvedBucket {
                    solved: 2,
                    students: 1
                },
            ]
        );
        assert_eq!(
            stats.verdicts,
            vec![VerdictCount {
                verdict: "Accepted".into(),
                count: 2
            }]
        );
    }

    #[test]
    fn empty_contest_has_no_comparisons() {
        let stats = compute_stats("demo", "ENDED", start(), &problems(), &HashSet::new(), &[]);
        assert_eq!(stats.total_submissions, 0);
        assert!(stats.hardest_label.is_none());
        assert_eq!(stats.problems[0].solve_rate, 0.0);
        assert_eq!(stats.solved_distribution.len(), 3);
    }

    #[test]
    fn median_of_even_count_is_the_mean_of_the_middle_two() {
        let mut v = vec![10, 2, 4, 8];
        assert_eq!(median(&mut v), Some(6));
    }
}
