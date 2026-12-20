//! "Bài làm giống nhau": finds accepted contest submissions that are the same query
//! (after removing whitespace, comments, letter case and alias names) and weighs the
//! evidence that one was copied from another.
//!
//! Only answers that earned points are cases: copying a wrong answer gains nothing.
//! Evidence, strongest first:
//! - few of the students who solved the problem wrote it this way (a rare form),
//! - the same comment text kept, which nobody else on the problem wrote,
//! - a sudden change of approach: earlier attempts looked nothing like the final answer,
//!   which matches what another student had already got accepted,
//! - a long query (hard to match by chance), or a very short one (easy to match),
//! - the same machine (IP) or an identical wrong attempt along the way.

use chrono::{DateTime, Utc};
use fulgor_ast::{shingle_similarity, sql_shape, SqlShape};
use fulgor_core::Verdict;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::models::SubmissionRecord;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlagiarismReportDto {
    pub contest_slug: String,
    pub contest_title: String,
    /// Distinct users with at least one judged submission.
    pub participants: usize,
    /// Judged submissions that earned points, all compared with each other.
    pub accepted_checked: usize,
    pub cases: Vec<PlagiarismCaseDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlagiarismCaseDto {
    pub id: String,
    pub problem_id: i64,
    pub problem_code: String,
    pub problem_title: String,
    /// "high" | "medium" | "low"
    pub level: String,
    pub score: i32,
    /// Distinct users who solved the problem in this contest.
    pub solvers: usize,
    /// Distinct accepted ways of writing it.
    pub forms: usize,
    pub token_count: usize,
    pub subqueries: usize,
    pub common_solution: bool,
    /// Same query as the problem's reference solution.
    pub matches_reference: bool,
    pub evidence: Vec<EvidenceDto>,
    pub members: Vec<CaseMemberDto>,
    pub window_start: DateTime<Utc>,
    pub window_end: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceDto {
    /// rare | common | reference | long | short | comment | verbatim | jump | ip | wrong_together
    pub kind: String,
    /// Points added to (or removed from) the case score.
    pub weight: i32,
    pub text: String,
    /// Comment texts kept verbatim, for kind "comment".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quotes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseMemberDto {
    pub user_id: i64,
    pub username: String,
    pub student_code: Option<String>,
    pub submission_id: i64,
    pub submitted_at: DateTime<Utc>,
    pub ip: Option<String>,
    pub source_code: String,
    /// Got this answer accepted before anyone else in the case.
    pub first: bool,
    /// Attempts before this answer looked nothing like it.
    pub changed_approach: bool,
    pub attempts: Vec<AttemptDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttemptDto {
    pub submission_id: i64,
    pub submitted_at: DateTime<Utc>,
    pub verdict: Verdict,
    /// Same query as the case.
    pub in_case: bool,
    /// Token similarity to the case query, 0..1.
    pub similarity: f64,
}

/// Earlier attempts below this similarity count as a different approach.
const DIFFERENT_APPROACH: f64 = 0.5;

fn is_finished(v: Verdict) -> bool {
    !matches!(v, Verdict::Pending | Verdict::Judging)
}

fn earned_points(s: &SubmissionRecord) -> bool {
    s.verdict == Verdict::Accepted || (s.verdict == Verdict::PartialAccepted && s.score > 0)
}

pub fn format_gap(sec: i64) -> String {
    let sec = sec.max(0);
    if sec < 60 {
        format!("{sec} giây")
    } else if sec < 3600 {
        format!("{} phút", sec / 60)
    } else {
        format!("{} giờ {} phút", sec / 3600, (sec % 3600) / 60)
    }
}

fn trimmed_lines(src: &str) -> String {
    src.trim()
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

fn ev(kind: &str, weight: i32, text: String) -> EvidenceDto {
    EvidenceDto {
        kind: kind.to_string(),
        weight,
        text,
        quotes: Vec::new(),
    }
}

/// Normalised forms of a problem's reference solutions, keyed by dialect name.
pub fn reference_forms(solution_queries: &HashMap<String, String>) -> HashSet<String> {
    solution_queries
        .iter()
        .map(|(dialect, sql)| {
            let d = dialect.parse().unwrap_or(fulgor_core::Dialect::Mssql);
            sql_shape(sql, d).tokens.join(" ")
        })
        .collect()
}

/// Build the report from every submission of one contest.
/// `student_codes` maps user id to MSSV when known; `references` maps problem id to
/// the normalised forms of its reference solutions.
pub fn build_report(
    contest_slug: &str,
    contest_title: &str,
    submissions: &[SubmissionRecord],
    student_codes: &HashMap<i64, Option<String>>,
    references: &HashMap<i64, HashSet<String>>,
) -> PlagiarismReportDto {
    let finished: Vec<&SubmissionRecord> = submissions
        .iter()
        .filter(|s| is_finished(s.verdict))
        .collect();
    let shapes: HashMap<i64, SqlShape> = finished
        .iter()
        .map(|s| (s.id, sql_shape(&s.source_code, s.dialect)))
        .collect();
    let participants: HashSet<i64> = finished.iter().map(|s| s.user_id).collect();

    let mut ip_users: HashMap<&str, HashSet<i64>> = HashMap::new();
    for s in &finished {
        if let Some(ip) = s.submitter_ip.as_deref() {
            ip_users.entry(ip).or_default().insert(s.user_id);
        }
    }
    // An address shared by many people is a lab NAT or proxy, not evidence.
    let ip_limit = 2.max(participants.len() / 3);
    let telling_ip = |ip: &str| ip_users.get(ip).map(|u| u.len()).unwrap_or(0) <= ip_limit;

    let mut by_problem: BTreeMap<i64, Vec<&SubmissionRecord>> = BTreeMap::new();
    for s in &finished {
        by_problem.entry(s.problem_id).or_default().push(s);
    }

    let mut accepted_checked = 0;
    let mut cases = Vec::new();
    let no_refs = HashSet::new();
    for (problem_id, subs) in by_problem.iter_mut() {
        let refs = references.get(problem_id).unwrap_or(&no_refs);
        subs.sort_by_key(|s| (s.created_at, s.id));
        let key = |s: &SubmissionRecord| shapes[&s.id].tokens.join(" ");

        // Accepted forms: normalised query -> user -> earliest accepted submission.
        let mut forms: BTreeMap<String, BTreeMap<i64, &SubmissionRecord>> = BTreeMap::new();
        let mut solvers: HashSet<i64> = HashSet::new();
        for s in subs.iter().filter(|s| earned_points(s)) {
            accepted_checked += 1;
            solvers.insert(s.user_id);
            forms
                .entry(key(s))
                .or_default()
                .entry(s.user_id)
                .or_insert(s);
        }
        let n_forms = forms.len();
        let n_solvers = solvers.len();

        for (form, by_user) in &forms {
            if by_user.len() < 2 {
                continue;
            }
            cases.push(build_case(
                form,
                by_user,
                subs,
                &shapes,
                n_solvers,
                n_forms,
                refs.contains(form),
                &telling_ip,
                student_codes,
            ));
        }
    }

    let rank = |l: &str| match l {
        "high" => 0,
        "medium" => 1,
        _ => 2,
    };
    cases.sort_by(|a, b| {
        rank(&a.level)
            .cmp(&rank(&b.level))
            .then(b.score.cmp(&a.score))
            .then(a.problem_code.cmp(&b.problem_code))
    });

    PlagiarismReportDto {
        contest_slug: contest_slug.to_string(),
        contest_title: contest_title.to_string(),
        participants: participants.len(),
        accepted_checked,
        cases,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_case(
    form: &str,
    by_user: &BTreeMap<i64, &SubmissionRecord>,
    problem_subs: &[&SubmissionRecord],
    shapes: &HashMap<i64, SqlShape>,
    n_solvers: usize,
    n_forms: usize,
    is_reference: bool,
    telling_ip: &dyn Fn(&str) -> bool,
    student_codes: &HashMap<i64, Option<String>>,
) -> PlagiarismCaseDto {
    let mut reps: Vec<&SubmissionRecord> = by_user.values().copied().collect();
    reps.sort_by_key(|s| (s.created_at, s.id));
    let first = reps[0];
    let case_tokens = &shapes[&first.id].tokens;
    let k = reps.len();
    let members_set: HashSet<i64> = reps.iter().map(|s| s.user_id).collect();
    let mut evidence: Vec<EvidenceDto> = Vec::new();

    // 1. How rare is this way of writing it among the students who solved the problem?
    // With fewer than four solvers the share says nothing either way.
    let common_solution = n_solvers >= 4 && k * 2 > n_solvers;
    if common_solution {
        evidence.push(ev(
            "common",
            -3,
            format!("{k}/{n_solvers} bạn giải đúng viết như vậy: nhiều khả năng đây là lời giải chuẩn của bài"),
        ));
    } else if n_solvers >= 4 {
        let weight = if k * 4 <= n_solvers { 2 } else { 1 };
        evidence.push(ev(
            "rare",
            weight,
            format!("Cách viết hiếm: chỉ {k}/{n_solvers} bạn giải đúng viết như vậy"),
        ));
    }

    if is_reference {
        evidence.push(ev(
            "reference",
            -2,
            "Trùng với lời giải mẫu của đề: có thể cùng học theo bài giảng".to_string(),
        ));
    }
    // A sudden switch only means something when it lands on an unusual answer.
    let distinctive = !common_solution && !is_reference;

    // 2. Length: long queries rarely match by chance, very short ones often do.
    let token_count = case_tokens.len();
    let subqueries = case_tokens
        .iter()
        .filter(|t| t.as_str() == "SELECT")
        .count()
        .saturating_sub(1);
    let sub_text = if subqueries > 0 {
        format!(", có {subqueries} truy vấn con")
    } else {
        String::new()
    };
    if token_count >= 80 {
        evidence.push(ev(
            "long",
            2,
            format!("Câu lệnh dài{sub_text}: rất khó viết trùng tình cờ"),
        ));
    } else if token_count >= 40 {
        evidence.push(ev("long", 1, format!("Câu lệnh khá dài{sub_text}")));
    } else if token_count < 15 {
        evidence.push(ev(
            "short",
            -2,
            "Câu lệnh rất ngắn, ai viết cũng dễ giống nhau".to_string(),
        ));
    }

    // 3. Comments kept word for word that nobody outside the case wrote.
    let outside_comments: HashSet<&String> = problem_subs
        .iter()
        .filter(|s| !members_set.contains(&s.user_id))
        .flat_map(|s| shapes[&s.id].comments.iter())
        .collect();
    let mut comment_users: BTreeMap<&String, HashSet<i64>> = BTreeMap::new();
    for s in &reps {
        for c in &shapes[&s.id].comments {
            comment_users.entry(c).or_default().insert(s.user_id);
        }
    }
    let quotes: Vec<String> = comment_users
        .into_iter()
        .filter(|(c, users)| {
            users.len() >= 2 && c.chars().count() >= 6 && !outside_comments.contains(c)
        })
        .map(|(c, _)| c.clone())
        .collect();
    if !quotes.is_empty() {
        let mut e = ev(
            "comment",
            2,
            "Giữ nguyên chú thích mà không ai khác làm bài này viết".to_string(),
        );
        e.quotes = quotes;
        evidence.push(e);
    }

    // 4. Same characters, same line breaks.
    let mut verbatim: HashMap<String, usize> = HashMap::new();
    for s in &reps {
        *verbatim.entry(trimmed_lines(&s.source_code)).or_default() += 1;
    }
    if let Some((text, n)) = verbatim.iter().max_by_key(|(_, n)| **n) {
        if *n >= 2 && text.lines().count() >= 3 && distinctive {
            evidence.push(ev(
                "verbatim",
                1,
                format!("{n} bài giống nhau tới từng ký tự, kể cả cách xuống dòng"),
            ));
        }
    }

    // 5. Attempts of every member on this problem, and sudden changes of approach.
    let mut members = Vec::new();
    let mut jumps = Vec::new();
    let mut window_start = first.created_at;
    let mut window_end = first.created_at;
    for s in &reps {
        let attempts: Vec<AttemptDto> = problem_subs
            .iter()
            .filter(|a| a.user_id == s.user_id)
            .map(|a| {
                let tokens = &shapes[&a.id].tokens;
                AttemptDto {
                    submission_id: a.id,
                    submitted_at: a.created_at,
                    verdict: a.verdict,
                    in_case: tokens.join(" ") == form,
                    similarity: (shingle_similarity(tokens, case_tokens) * 100.0).round() / 100.0,
                }
            })
            .collect();
        for a in &attempts {
            window_start = window_start.min(a.submitted_at);
            window_end = window_end.max(a.submitted_at);
        }
        let before: Vec<&AttemptDto> = attempts
            .iter()
            .filter(|a| a.submitted_at < s.created_at && !a.in_case)
            .collect();
        let best_before = before.iter().map(|a| a.similarity).fold(0.0_f64, f64::max);
        let changed_approach = distinctive
            && s.id != first.id
            && !before.is_empty()
            && best_before < DIFFERENT_APPROACH;
        if changed_approach {
            jumps.push(format!(
                "{} nộp {} lần theo hướng khác (giống nhiều nhất {}%), rồi nộp đúng bài này {} sau khi {} đã được chấm đúng",
                s.username,
                before.len(),
                (best_before * 100.0).round() as i64,
                format_gap((s.created_at - first.created_at).num_seconds()),
                first.username,
            ));
        }
        members.push(CaseMemberDto {
            user_id: s.user_id,
            username: s.username.clone(),
            student_code: student_codes.get(&s.user_id).cloned().flatten(),
            submission_id: s.id,
            submitted_at: s.created_at,
            ip: s.submitter_ip.clone(),
            source_code: s.source_code.clone(),
            first: s.id == first.id,
            changed_approach,
            attempts,
        });
    }
    for (i, text) in jumps.into_iter().enumerate() {
        evidence.push(ev("jump", if i == 0 { 2 } else { 1 }, text));
    }

    // 6. Supporting signs: same machine, an identical wrong attempt on the way.
    let mut ip_seen: HashMap<&str, usize> = HashMap::new();
    for s in &reps {
        if let Some(ip) = s.submitter_ip.as_deref() {
            *ip_seen.entry(ip).or_default() += 1;
        }
    }
    if let Some(ip) = ip_seen
        .iter()
        .filter(|(ip, n)| **n >= 2 && telling_ip(ip))
        .map(|(ip, _)| *ip)
        .min()
    {
        evidence.push(ev("ip", 1, format!("Nộp từ cùng một máy (IP {ip})")));
    }
    let mut wrong_forms: HashMap<String, HashSet<i64>> = HashMap::new();
    for a in problem_subs
        .iter()
        .filter(|a| members_set.contains(&a.user_id) && !earned_points(a))
    {
        wrong_forms
            .entry(shapes[&a.id].tokens.join(" "))
            .or_default()
            .insert(a.user_id);
    }
    if wrong_forms.values().any(|u| u.len() >= 2) {
        evidence.push(ev(
            "wrong_together",
            1,
            "Trên đường làm bài cũng từng nộp một câu sai giống hệt nhau".to_string(),
        ));
    }

    let score: i32 = evidence.iter().map(|e| e.weight).sum();
    let level = if score >= 4 {
        "high"
    } else if score >= 2 {
        "medium"
    } else {
        "low"
    };
    evidence.sort_by_key(|e| std::cmp::Reverse(e.weight));

    let fingerprint = short_id(form);
    PlagiarismCaseDto {
        id: format!("{}-{fingerprint}", first.problem_code),
        problem_id: first.problem_id,
        problem_code: first.problem_code.clone(),
        problem_title: first.problem_title.clone(),
        level: level.to_string(),
        score,
        solvers: n_solvers,
        forms: n_forms,
        token_count,
        subqueries,
        common_solution,
        matches_reference: is_reference,
        evidence,
        members,
        window_start,
        window_end,
    }
}

/// Short stable id for a normalised query (FNV-1a, no extra dependency).
fn short_id(text: &str) -> String {
    let mut h: u32 = 0x811c_9dc5;
    for b in text.bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use fulgor_core::Dialect;

    struct Sub<'a>(i64, i64, &'a str, Verdict, i64);

    fn build(subs: &[Sub]) -> PlagiarismReportDto {
        let records: Vec<SubmissionRecord> = subs
            .iter()
            .map(|Sub(id, user, sql, verdict, minute)| SubmissionRecord {
                id: *id,
                user_id: *user,
                username: format!("sv{user}"),
                problem_id: 10,
                problem_code: "P10".to_string(),
                problem_title: "Bài 10".to_string(),
                contest_id: Some(1),
                dialect: Dialect::Mssql,
                source_code: sql.to_string(),
                ast_fingerprint: None,
                verdict: *verdict,
                score: 0,
                passed_test_count: 0,
                total_test_count: 1,
                execution_time_ms: None,
                error_message: None,
                diff_payload: None,
                submitter_ip: Some(format!("10.0.0.{user}")),
                created_at: DateTime::<Utc>::from_timestamp(1_800_000_000 + minute * 60, 0)
                    .unwrap(),
            })
            .collect();
        let mut refs = HashMap::new();
        refs.insert(
            10,
            [sql_shape(STANDARD, Dialect::Mssql).tokens.join(" ")].into(),
        );
        build_report("c", "C", &records, &HashMap::new(), &refs)
    }

    const STANDARD: &str =
        "SELECT HV.MAHV, KQ.DIEM FROM HOCVIEN HV JOIN KETQUATHI KQ ON KQ.MAHV = HV.MAHV \
        WHERE KQ.LANTHI = (SELECT MAX(K2.LANTHI) FROM KETQUATHI K2 WHERE K2.MAHV = KQ.MAHV)";
    const RARE: &str = "-- lay lan thi cuoi bang not exists\nSELECT A.MAHV, B.DIEM FROM HOCVIEN A, KETQUATHI B \
        WHERE A.MAHV = B.MAHV AND NOT EXISTS (SELECT * FROM KETQUATHI C WHERE C.MAHV = B.MAHV AND C.LANTHI > B.LANTHI)";
    const RARE_COPY: &str = "-- lay lan thi cuoi bang not exists\nselect x.mahv, y.diem\nfrom hocvien x, ketquathi y \
        where x.mahv = y.mahv and not exists (select * from ketquathi z where z.mahv = y.mahv and z.lanthi > y.lanthi)";

    #[test]
    fn rare_copied_answer_after_a_change_of_approach_is_high() {
        let report = build(&[
            Sub(1, 1, STANDARD, Verdict::Accepted, 0),
            Sub(2, 2, STANDARD, Verdict::Accepted, 3),
            Sub(3, 3, STANDARD, Verdict::Accepted, 5),
            Sub(4, 4, STANDARD, Verdict::Accepted, 6),
            Sub(5, 5, RARE, Verdict::Accepted, 10),
            Sub(
                6,
                6,
                "SELECT MAHV, MAX(DIEM) FROM KETQUATHI GROUP BY MAHV",
                Verdict::WrongAnswer,
                12,
            ),
            Sub(7, 6, RARE_COPY, Verdict::Accepted, 20),
        ]);
        let high: Vec<_> = report.cases.iter().filter(|c| c.level == "high").collect();
        assert_eq!(high.len(), 1, "{:#?}", report.cases);
        let case = high[0];
        assert_eq!(case.members.len(), 2);
        assert!(case.members[0].first);
        assert!(case.members[1].changed_approach);
        let kinds: Vec<&str> = case.evidence.iter().map(|e| e.kind.as_str()).collect();
        assert!(kinds.contains(&"rare") && kinds.contains(&"comment") && kinds.contains(&"jump"));
        assert_eq!(case.members[1].attempts.len(), 2);
        // Four people wrote the reference answer: that case is just the textbook solution.
        let common = report.cases.iter().find(|c| c.common_solution).unwrap();
        assert_eq!(common.level, "low");
        assert!(common.matches_reference);
    }

    #[test]
    fn switching_to_the_reference_answer_is_not_a_jump() {
        let report = build(&[
            Sub(1, 1, STANDARD, Verdict::Accepted, 0),
            Sub(
                2,
                2,
                "SELECT MAHV, MAX(DIEM) FROM KETQUATHI GROUP BY MAHV",
                Verdict::WrongAnswer,
                2,
            ),
            Sub(3, 2, STANDARD, Verdict::Accepted, 4),
        ]);
        assert_eq!(report.cases.len(), 1);
        assert!(!report.cases[0].members[1].changed_approach);
        assert_eq!(report.cases[0].level, "low");
    }

    #[test]
    fn identical_wrong_answers_are_not_cases() {
        let report = build(&[
            Sub(1, 1, STANDARD, Verdict::WrongAnswer, 0),
            Sub(2, 2, STANDARD, Verdict::WrongAnswer, 1),
        ]);
        assert!(report.cases.is_empty());
        assert_eq!(report.accepted_checked, 0);
    }

    #[test]
    fn short_answers_shared_by_two_of_two_stay_low() {
        let report = build(&[
            Sub(1, 1, "SELECT COUNT(*) FROM HOADON", Verdict::Accepted, 0),
            Sub(2, 2, "select count(*) from hoadon", Verdict::Accepted, 1),
        ]);
        assert_eq!(report.cases.len(), 1);
        assert_eq!(report.cases[0].level, "low");
    }
}
