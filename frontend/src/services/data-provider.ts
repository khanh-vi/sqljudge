/**
 * Fulgor (輝煌) Data Provider Adapter Architecture
 * Strict abstraction layer decoupling React components from backend / mock data
 * Configured via NEXT_PUBLIC_API_MODE = 'mock' | 'live'
 */

import {
  Problem,
  SchemaMetadata,
  ResultSetDiff,
  SqlDialect,
  Contest,
  ContestStanding,
  PlagiarismReport,
  ContestStats,
  CaseDecision,
  ContestDeduction,
  Classroom,
  ClassroomAssignment,
  CreateAssignmentInput,
  CreateClassInput,
  UpdateClassInput,
  JoinClassResult,
  StudentGrade,
  Submission,
  SubmissionProgressEvent,
  SubmissionVerdict,
  UserProfile,
  UserRole,
  RoleAuditEntry,
  CreateContestInput,
  UpdateContestInput,
  EditableProblemSummary,
  EnvironmentEditorDetail,
  EnvironmentSummary,
  SaveEnvironmentInput,
  ProblemDraftInput,
  ProblemEditorDetail,
  ProblemVerifyResult,
  ErProblemDraftInput,
  Tag,
} from '../types/fulgor';
import { mockUsers } from '../fixtures/users.fixture';
import { mockProblems } from '../fixtures/problems.fixture';
import { environmentsMap, quanLyGiaoVuSchema } from '../fixtures/environments.fixture';
import {
  diffAccepted,
  diffWaRowCount,
  diffWaColumn,
  diffWaOrder,
  diffWaValue,
} from '../fixtures/diffs.fixture';
import { mockContests, mockIcpcStandings } from '../fixtures/contests.fixture';
import { mockClassrooms, mockStudentGrades } from '../fixtures/classes.fixture';
import { mockSubmissions } from '../fixtures/submissions.fixture';
import { sleep } from '../lib/utils';
import { apiFetch } from './api-fetch';
import { getStoredUserRole } from './auth-role';
import { getApiBaseUrl, getAuthSession, getAuthToken } from './auth-session';
import { gradeEr, parseEr, type ErGrade, type ErModel } from '../lib/er';

export interface ErProblem {
  slug: string;
  code: string;
  title: string;
  difficulty: string;
  tags: string[];
  statement: string;
}

export class ApiHttpError extends Error {
  status: number;
  code?: string;

  constructor(message: string, status: number, code?: string) {
    super(message);
    this.name = 'ApiHttpError';
    this.status = status;
    this.code = code;
  }
}

export interface DataProvider {
  getErProblems(): Promise<ErProblem[]>;
  gradeErProblem(slug: string, model: ErModel): Promise<ErGrade>;
  getErProblemKey(slug: string): Promise<string>;

  getProblems(filters?: {
    difficulty?: string;
    dialect?: string;
    tag?: string;
    search?: string;
    solvedOnly?: boolean;
  }): Promise<Problem[]>;

  getProblemBySlug(slug: string): Promise<Problem | null>;

  getSchemaMetadata(environmentSlug: string): Promise<SchemaMetadata | null>;

  /** `contestId`: chạy thử từ trong kỳ thi; kỳ thi ẩn kết quả thì server không trả đúng/sai. */
  runQuery(slug: string, dialect: SqlDialect, sql: string, contestId?: number): Promise<ResultSetDiff>;

  submitQuery(
    problemId: number,
    dialect: SqlDialect,
    sql: string,
    contestId?: number
  ): Promise<{ submissionId: number }>;

  subscribeSubmissionProgress(
    submissionId: number,
    onProgress: (event: SubmissionProgressEvent) => void
  ): () => void;

  getContests(): Promise<Contest[]>;

  getContestBySlug(slug: string): Promise<Contest | null>;

  joinContest(slug: string, password?: string): Promise<{ success: boolean; message: string }>;

  getContestStandings(slug: string): Promise<ContestStanding[]>;

  /** Kết quả kỳ thi dạng CSV mở bằng Excel; chỉ giảng viên tạo kỳ thi và admin. */
  exportContestStandingsCsv(slug: string): Promise<{ filename: string; blob: Blob }>;

  /** Organizer only: groups of near-identical submissions in a contest. */
  getPlagiarismReport(slug: string): Promise<PlagiarismReport>;

  /** Organizer only: statistics of a contest (solvers per problem, times, verdicts). */
  getContestStats(slug: string): Promise<ContestStats>;

  /** Kết luận của giảng viên cho một ca giống nhau; null để bỏ kết luận. */
  setCaseDecision(slug: string, caseId: string, decision: CaseDecision | null): Promise<void>;

  /** Trừ điểm một sinh viên ở một đề của kỳ thi; 0 để bỏ trừ. Điểm gốc vẫn được giữ. */
  setContestDeduction(slug: string, deduction: ContestDeduction): Promise<void>;

  subscribeContestStandings(
    slug: string,
    onUpdate: (standings: ContestStanding[]) => void
  ): () => void;

  getClassrooms(): Promise<Classroom[]>;

  getClassroomByCode(code: string): Promise<Classroom | null>;

  createClassroom(input: CreateClassInput): Promise<Classroom>;

  updateClassroom(classCode: string, input: UpdateClassInput): Promise<Classroom>;

  deleteClassroom(classCode: string): Promise<{ success: boolean; message: string }>;

  regenerateClassInviteCode(classCode: string): Promise<{ invite_code: string }>;

  joinClassroom(inviteCode: string): Promise<JoinClassResult>;

  removeClassMember(
    classCode: string,
    memberId: number | 'me'
  ): Promise<{ success: boolean; message: string }>;

  createAssignment(classCode: string, input: CreateAssignmentInput): Promise<ClassroomAssignment>;

  updateAssignment(
    classCode: string,
    assignmentId: number,
    input: CreateAssignmentInput
  ): Promise<ClassroomAssignment>;

  deleteAssignment(
    classCode: string,
    assignmentId: number
  ): Promise<{ success: boolean; message: string }>;

  getStudentGrades(classCode: string): Promise<StudentGrade[]>;

  exportClassroomGradebookCsv(classId: number): Promise<{ filename: string; blob: Blob }>;

  /**
   * Server lọc, không giới hạn trong 200 bài mới nhất của cả hệ thống.
   * `mine`: bài của người đang đăng nhập. `user`: bài của một tài khoản (trang cá nhân).
   * `problem`: slug đề; `contest`: slug kỳ thi (bỏ trống cùng `problem` chỉ lấy bài luyện tập).
   */
  getSubmissions(
    limit?: number,
    opts?: { mine?: boolean; user?: string; problem?: string; contest?: string }
  ): Promise<Submission[]>;

  getSubmissionById(id: number): Promise<Submission | null>;

  getUsers(search?: string): Promise<UserProfile[]>;

  getUserByUsername(username: string): Promise<UserProfile | null>;

  updateUserRole(
    userId: number,
    newRole: UserRole,
    reason?: string
  ): Promise<{ success: boolean; previousRole: string; newRole: string }>;

  getRoleAuditLogs(): Promise<RoleAuditEntry[]>;

  createContest(input: CreateContestInput): Promise<{ contestId: number; slug: string }>;
  updateContest(slug: string, input: UpdateContestInput): Promise<void>;
  /** "deleted": đã xoá hẳn; "hidden": kỳ thi đã có bài nộp nên chỉ bị ẩn. */
  deleteContest(slug: string): Promise<{ action: 'deleted' | 'hidden' }>;

  getTags(): Promise<Tag[]>;

  getEnvironments(): Promise<EnvironmentSummary[]>;

  getEnvironmentForEditor(slug: string): Promise<EnvironmentEditorDetail | null>;

  saveEnvironment(input: SaveEnvironmentInput): Promise<EnvironmentSummary>;

  updateEnvironment(slug: string, input: SaveEnvironmentInput): Promise<EnvironmentSummary>;

  getEditableProblems(): Promise<EditableProblemSummary[]>;

  getProblemForEditor(slug: string): Promise<ProblemEditorDetail | null>;

  verifyProblemDraft(input: ProblemDraftInput): Promise<ProblemVerifyResult>;

  createProblem(input: ProblemDraftInput): Promise<ProblemEditorDetail>;

  updateProblem(slug: string, input: ProblemDraftInput): Promise<ProblemEditorDetail>;

  setProblemVisibility(
    slug: string,
    isVisible: boolean
  ): Promise<{ slug: string; is_visible: boolean }>;

  createErProblem(input: ErProblemDraftInput): Promise<ErProblem>;
}
// ---------------------------------------------------------------------------
// 1. Mock Data Provider (Deterministic In-Memory Grader & Simulator)
// ---------------------------------------------------------------------------
export class MockDataProvider implements DataProvider {
  private submissionsHistory: Submission[] = [...mockSubmissions];
  private erAttempts = new Set<string>();
  private customErProblems: Array<ErProblem & { key: string }> = [];

  // The mock-only chunk contains answer keys and must not be included in live builds.
  async getErProblems(): Promise<ErProblem[]> {
    if (process.env.NEXT_PUBLIC_API_MODE === 'live') throw new Error('Mock ER data is unavailable in live mode');
    const { ER_EXERCISES } = await import('../lib/er-exercises');
    const bank: ErProblem[] = ER_EXERCISES.map(({ slug, code, title, statement }) => ({
      slug,
      code,
      title,
      statement,
      difficulty: 'medium',
      tags: ['ER'],
    }));
    const custom: ErProblem[] = this.customErProblems.map(({ key: _ignored, ...rest }) => {
      void _ignored;
      return rest;
    });
    return [...bank, ...custom];
  }

  // Keep mock answers in a separate chunk excluded from live builds.
  async gradeErProblem(slug: string, model: ErModel): Promise<ErGrade> {
    if (process.env.NEXT_PUBLIC_API_MODE === 'live') throw new Error('Mock ER data is unavailable in live mode');
    const custom = this.customErProblems.find((item) => item.slug === slug);
    let key = custom?.key;
    if (!key) {
      const { ER_EXERCISES } = await import('../lib/er-exercises');
      key = ER_EXERCISES.find((item) => item.slug === slug)?.key;
    }
    if (!key) throw new Error('ER problem not found');
    const result = gradeEr(model, parseEr(key));
    this.erAttempts.add(slug);
    return result;
  }

  // Keep mock answers in a separate chunk excluded from live builds.
  async getErProblemKey(slug: string): Promise<string> {
    if (process.env.NEXT_PUBLIC_API_MODE === 'live') throw new Error('Mock ER data is unavailable in live mode');
    if (!this.erAttempts.has(slug)) throw new Error('Grade a diagram before viewing the answer');
    const custom = this.customErProblems.find((item) => item.slug === slug);
    if (custom) return custom.key;
    const { ER_EXERCISES } = await import('../lib/er-exercises');
    const exercise = ER_EXERCISES.find((item) => item.slug === slug);
    if (!exercise) throw new Error('ER problem not found');
    return exercise.key;
  }

  async createErProblem(input: ErProblemDraftInput): Promise<ErProblem> {
    if (process.env.NEXT_PUBLIC_API_MODE === 'live') throw new Error('Mock ER data is unavailable in live mode');
    await sleep(60);
    const existing = await this.getErProblems();
    const slug = input.slug.trim();
    const code = input.code.trim();
    if (existing.some((p) => p.slug === slug)) {
      throw new ApiHttpError(`Slug đề ER '${slug}' đã tồn tại.`, 409, 'ER_PROBLEM_SLUG_EXISTS');
    }
    if (existing.some((p) => p.code.toUpperCase() === code.toUpperCase())) {
      throw new ApiHttpError(`Mã đề ER '${code}' đã tồn tại.`, 409, 'ER_PROBLEM_CODE_EXISTS');
    }
    const created: ErProblem & { key: string } = {
      slug,
      code,
      title: input.title.trim(),
      difficulty: input.difficulty,
      tags: [...input.tags],
      statement: input.statement_md,
      key: input.key_text,
    };
    this.customErProblems.push(created);
    const { key: _ignored, ...summary } = created;
    void _ignored;
    return summary;
  }

  async getProblems(filters?: {
    difficulty?: string;
    dialect?: string;
    tag?: string;
    search?: string;
    solvedOnly?: boolean;
  }): Promise<Problem[]> {
    await sleep(60);
    let list = [...mockProblems];

    if (filters?.difficulty && filters.difficulty !== 'all') {
      list = list.filter((p) => p.difficulty === filters.difficulty);
    }
    if (filters?.tag && filters.tag !== 'all') {
      list = list.filter((p) => p.tags.some((t) => t.slug === filters.tag));
    }
    if (filters?.search && filters.search.trim()) {
      const q = filters.search.toLowerCase();
      list = list.filter(
        (p) =>
          p.title.toLowerCase().includes(q) ||
          p.code.toLowerCase().includes(q) ||
          p.slug.toLowerCase().includes(q)
      );
    }
    if (filters?.solvedOnly) {
      list = list.filter((p) => p.is_solved);
    }

    return list;
  }

  async getProblemBySlug(slug: string): Promise<Problem | null> {
    await sleep(40);
    const problem = mockProblems.find((p) => p.slug === slug || p.code.toLowerCase() === slug.toLowerCase());
    return problem ?? null;
  }

  async getSchemaMetadata(environmentSlug: string): Promise<SchemaMetadata | null> {
    await sleep(30);
    return environmentsMap[environmentSlug] ?? quanLyGiaoVuSchema;
  }

  async runQuery(_slug: string, _dialect: SqlDialect, sql: string, _contestId?: number): Promise<ResultSetDiff> {
    await sleep(350);
    return this.diffFor(sql);
  }

  /** Kết quả giả lập theo nội dung câu SQL; Chạy thử và Nộp bài dùng chung để kết quả nhất quán. */
  private diffFor(sql: string): ResultSetDiff {
    const upper = sql.toUpperCase();

    // Deterministic preview matching logic for instant educational feedback
    if (upper.includes('WRONG_COL') || upper.includes('SELECT MAHV, DIEM')) {
      return diffWaColumn;
    }
    if (upper.includes('WRONG_VAL') || upper.includes('DIEM_TB + 1')) {
      return diffWaValue;
    }
    if (upper.includes('WHERE 1=0') || upper.includes('LIMIT 2')) {
      return diffWaRowCount;
    }
    if (upper.includes('NO_ORDER') || (!upper.includes('ORDER BY') && !upper.includes('UPDATE'))) {
      return diffWaOrder;
    }
    return diffAccepted;
  }

  async submitQuery(
    problemId: number,
    dialect: SqlDialect,
    sql: string,
    contestId?: number
  ): Promise<{ submissionId: number }> {
    await sleep(120);
    const submissionId = Math.floor(10000 + Math.random() * 90000);
    const prob = mockProblems.find((p) => p.id === problemId) ?? mockProblems[0];

    this.submissionsHistory.unshift({
      id: submissionId,
      user_id: getAuthSession()?.user.id ?? 1001,
      username: getAuthSession()?.user.username ?? 'sql_ninja',
      problem_id: problemId,
      problem_code: prob.code,
      problem_title: prob.title,
      contest_id: contestId,
      dialect,
      source_code: sql,
      verdict: 'Judging',
      score: 0,
      passed_test_count: 0,
      total_test_count: 4,
      execution_time_ms: 18,
      created_at: new Date().toISOString(),
    });

    return { submissionId };
  }

  subscribeSubmissionProgress(
    submissionId: number,
    onProgress: (event: SubmissionProgressEvent) => void
  ): () => void {
    let cancelled = false;

    const pending = this.submissionsHistory.find((s) => s.id === submissionId);
    const finalDiff = this.diffFor(pending?.source_code ?? '');
    const accepted = finalDiff.diff_summary.status === 'AC';

    type Step = { delay: number; current: number; total: number; verdict: SubmissionVerdict; diff?: ResultSetDiff };
    const timeline: Step[] = accepted
      ? [
          { delay: 300, current: 1, total: 4, verdict: 'Judging' },
          { delay: 700, current: 2, total: 4, verdict: 'Judging' },
          { delay: 1100, current: 3, total: 4, verdict: 'Judging' },
          { delay: 1500, current: 4, total: 4, verdict: 'Accepted', diff: finalDiff },
        ]
      : [
          // Sai ở test thứ 2 → dừng chấm, 1/4 test đúng.
          { delay: 300, current: 1, total: 4, verdict: 'Judging' },
          { delay: 700, current: 2, total: 4, verdict: 'Judging' },
          { delay: 1000, current: 1, total: 4, verdict: 'WrongAnswer', diff: finalDiff },
        ];

    const timeouts = timeline.map((step) =>
      setTimeout(() => {
        if (!cancelled) {
          onProgress({
            submission_id: submissionId,
            verdict: step.verdict,
            current_dataset: step.current,
            total_datasets: step.total,
            score: step.verdict === 'Judging' ? null : Math.round((step.current / step.total) * 100),
            diff: step.diff,
          });

          // Update local history
          const sub = this.submissionsHistory.find((s) => s.id === submissionId);
          if (sub) {
            const done = step.verdict !== 'Judging';
            const passed = step.verdict === 'Accepted' ? step.total : step.current;
            sub.verdict = step.verdict;
            sub.passed_test_count = passed;
            sub.score = done ? Math.round((passed / step.total) * 100) : 0;
            sub.diff_payload = step.diff;
          }
        }
      }, step.delay)
    );

    return () => {
      cancelled = true;
      timeouts.forEach(clearTimeout);
    };
  }

  async getContests(): Promise<Contest[]> {
    await sleep(60);
    return mockContests;
  }

  async getContestBySlug(slug: string): Promise<Contest | null> {
    await sleep(40);
    const contest = mockContests.find((c) => c.slug === slug);
    if (!contest) return null;
    const role = getAuthSession()?.user.role ?? getStoredUserRole();
    return { ...contest, can_manage: role === 'admin' || role === 'subadmin' || role === 'instructor' };
  }

  async joinContest(slug: string, _password?: string): Promise<{ success: boolean; message: string }> {
    await sleep(40);
    const contest = mockContests.find((c) => c.slug === slug);
    if (contest) {
      contest.is_joined = true;
    }
    return { success: true, message: 'Đã đăng ký kỳ thi.' };
  }

  async updateUserRole(
    userId: number,
    newRole: UserRole,
    _reason?: string
  ): Promise<{ success: boolean; previousRole: string; newRole: string }> {
    await sleep(40);
    const user = mockUsers.find((u) => u.id === userId);
    const previousRole = user?.role ?? 'member';
    if (user) {
      user.role = newRole;
    }
    return { success: true, previousRole, newRole };
  }

  async getRoleAuditLogs(): Promise<RoleAuditEntry[]> {
    await sleep(40);
    return [];
  }

  async getContestStandings(_slug: string): Promise<ContestStanding[]> {
    await sleep(60);
    return mockIcpcStandings;
  }

  async exportContestStandingsCsv(slug: string): Promise<{ filename: string; blob: Blob }> {
    const esc = (v: string | number) => `"${String(v).replace(/"/g, '""')}"`;
    const rows = mockIcpcStandings.map((r) => [
      r.rank, r.student_code ?? '', r.username, r.full_name, r.total_score, r.total_penalty_min,
    ]);
    const head = ['Hạng', 'MSSV', 'Tên đăng nhập', 'Họ và tên', 'Số bài đúng', 'Penalty (phút)'];
    const csv = '\uFEFF' + [head, ...rows].map((r) => r.map(esc).join(',')).join('\r\n');
    return { filename: `KetQua_${slug}.csv`, blob: new Blob([csv], { type: 'text/csv;charset=utf-8' }) };
  }

  private mockCaseDecisions: Record<string, CaseDecision> = {};
  private mockDeductions: ContestDeduction[] = [];

  async setCaseDecision(_slug: string, caseId: string, decision: CaseDecision | null): Promise<void> {
    await sleep(60);
    if (decision) this.mockCaseDecisions[caseId] = decision;
    else delete this.mockCaseDecisions[caseId];
  }

  async setContestDeduction(_slug: string, { user_id, problem_id, percent }: ContestDeduction): Promise<void> {
    await sleep(60);
    this.mockDeductions = this.mockDeductions.filter((d) => d.user_id !== user_id || d.problem_id !== problem_id);
    if (percent > 0) this.mockDeductions.push({ user_id, problem_id, percent });
  }

  async getContestStats(slug: string): Promise<ContestStats> {
    await sleep(60);
    const row = (
      problem_id: number, label: string, title: string, solvers: number, attempted_by: number,
      submissions: number, accepted_submissions: number, avg: number | null, fastest: number | null, median: number | null,
      wrong: number,
    ) => ({
      problem_id, label, title, points: 100, submissions, accepted_submissions, attempted_by, solvers,
      solve_rate: solvers / 30, avg_attempts_to_solve: avg, fastest_solve_minutes: fastest, median_solve_minutes: median,
      verdicts: [
        { verdict: 'Accepted', count: accepted_submissions },
        { verdict: 'WrongAnswer', count: wrong },
        { verdict: 'SyntaxError', count: submissions - accepted_submissions - wrong },
      ].filter((v) => v.count > 0),
    });
    const problems = [
      row(1, 'A', 'Sản phẩm Trung Quốc', 28, 29, 41, 33, 1.3, 6, 18, 6),
      row(2, 'B', 'Hóa đơn vãng lai', 21, 26, 52, 27, 1.9, 14, 39, 20),
      row(3, 'C', 'Nước có 3 mức giá', 12, 22, 61, 17, 2.8, 25, 61, 36),
      row(4, 'D', 'Giáo viên không phân công', 17, 24, 47, 22, 2.2, 19, 50, 22),
      row(5, 'E', 'Điểm lần thi sau cùng', 4, 15, 58, 6, 4.5, 41, 78, 45),
    ];
    return {
      contest_slug: slug,
      status: 'ENDED',
      participants: 30,
      active_participants: 29,
      total_submissions: problems.reduce((n, p) => n + p.submissions, 0),
      accepted_submissions: problems.reduce((n, p) => n + p.accepted_submissions, 0),
      problems,
      verdicts: [
        { verdict: 'WrongAnswer', count: 129 },
        { verdict: 'Accepted', count: 105 },
        { verdict: 'SyntaxError', count: 25 },
      ],
      solved_distribution: [
        { solved: 0, students: 1 }, { solved: 1, students: 4 }, { solved: 2, students: 7 },
        { solved: 3, students: 10 }, { solved: 4, students: 6 }, { solved: 5, students: 2 },
      ],
      hardest_label: 'E',
      easiest_label: 'A',
    };
  }

  async getPlagiarismReport(slug: string): Promise<PlagiarismReport> {
    await sleep(60);
    const at = (min: number, sec = 0) => new Date(Date.UTC(2026, 11, 10, 8, min, sec)).toISOString();
    const original = [
      '-- danh so lan thi tu moi nhat ve cu, lay dong so 1',
      'WITH XEP AS (',
      '    SELECT MAHV, DIEM,',
      '           ROW_NUMBER() OVER (PARTITION BY MAHV ORDER BY LANTHI DESC) AS STT',
      '    FROM KETQUATHI',
      "    WHERE MAMH = 'CSDL'",
      ')',
      'SELECT H.MAHV, H.HO, H.TEN, X.DIEM',
      'FROM XEP X',
      'JOIN HOCVIEN H ON H.MAHV = X.MAHV',
      'WHERE X.STT = 1',
    ].join('\n');
    const copy = [
      '-- danh so lan thi tu moi nhat ve cu, lay dong so 1',
      'with XEP as (select mahv, diem, row_number() over (partition by mahv order by lanthi desc) as thutu',
      "  from ketquathi where mamh = 'CSDL')",
      'select hv.mahv, hv.ho, hv.ten, x.diem',
      'from XEP x join hocvien hv on hv.mahv = x.mahv',
      'where x.thutu = 1;',
    ].join('\n');
    const standard = "SELECT MASP, TENSP\nFROM SANPHAM\nWHERE NUOCSX = 'Trung Quoc'";
    return {
      contest_slug: slug,
      contest_title: 'Kiểm tra thực hành IT004',
      participants: 24,
      accepted_checked: 87,
      rule_type: mockContests.find((c) => c.slug === slug)?.rule_type ?? 'icpc',
      decisions: { ...this.mockCaseDecisions },
      deductions: [...this.mockDeductions],
      cases: [
        {
          id: 'QLGV-05-1a2b3c4d',
          problem_id: 5,
          problem_code: 'QLGV-05',
          problem_title: 'Điểm thi CSDL ở lần thi sau cùng',
          level: 'high',
          score: 6,
          solvers: 6,
          forms: 2,
          token_count: 67,
          subqueries: 1,
          common_solution: false,
          matches_reference: false,
          evidence: [
            { kind: 'comment', weight: 2, text: 'Giữ nguyên chú thích mà không ai khác làm bài này viết', quotes: ['danh so lan thi tu moi nhat ve cu, lay dong so 1'] },
            { kind: 'jump', weight: 2, text: 'sv_demo_03 nộp 2 lần theo hướng khác (giống nhiều nhất 12%), rồi nộp đúng bài này 41 giây sau khi sv_demo_06 đã được chấm đúng' },
            { kind: 'rare', weight: 1, text: 'Cách viết hiếm: chỉ 2/6 bạn giải đúng viết như vậy' },
            { kind: 'long', weight: 1, text: 'Câu lệnh khá dài, có 1 truy vấn con' },
          ],
          members: [
            {
              user_id: 34, username: 'sv_demo_06', student_code: '23520006', submission_id: 64, submitted_at: at(30),
              ip: '10.0.4.21', source_code: original, first: true, changed_approach: false,
              attempts: [{ submission_id: 64, submitted_at: at(30), verdict: 'Accepted', in_case: true, similarity: 1 }],
            },
            {
              user_id: 31, username: 'sv_demo_03', student_code: '23520003', submission_id: 66, submitted_at: at(30, 41),
              ip: '10.0.4.22', source_code: copy, first: false, changed_approach: true,
              attempts: [
                { submission_id: 17, submitted_at: at(2), verdict: 'WrongAnswer', in_case: false, similarity: 0.12 },
                { submission_id: 65, submitted_at: at(30, 20), verdict: 'WrongAnswer', in_case: false, similarity: 0.08 },
                { submission_id: 66, submitted_at: at(30, 41), verdict: 'Accepted', in_case: true, similarity: 1 },
              ],
            },
          ],
          window_start: at(2),
          window_end: at(30, 41),
        },
        {
          id: 'QLBH-01-9f8e7d6c',
          problem_id: 1,
          problem_code: 'QLBH-01',
          problem_title: 'Sản phẩm do Trung Quốc sản xuất',
          level: 'low',
          score: -7,
          solvers: 5,
          forms: 1,
          token_count: 10,
          subqueries: 0,
          common_solution: true,
          matches_reference: true,
          evidence: [
            { kind: 'reference', weight: -2, text: 'Trùng với lời giải mẫu của đề: có thể cùng học theo bài giảng' },
            { kind: 'short', weight: -2, text: 'Câu lệnh rất ngắn, ai viết cũng dễ giống nhau' },
            { kind: 'common', weight: -3, text: '5/5 bạn giải đúng viết như vậy: nhiều khả năng đây là lời giải chuẩn của bài' },
          ],
          members: [1, 2, 3, 4, 5].map((i) => ({
            user_id: 28 + i, username: `sv_demo_0${i}`, student_code: `2352000${i}`, submission_id: i, submitted_at: at(i),
            ip: `10.0.4.${i}`, source_code: standard, first: i === 1, changed_approach: false,
            attempts: [{ submission_id: i, submitted_at: at(i), verdict: 'Accepted' as const, in_case: true, similarity: 1 }],
          })),
          window_start: at(1),
          window_end: at(5),
        },
      ],
    };
  }

  subscribeContestStandings(
    _slug: string,
    onUpdate: (standings: ContestStanding[]) => void
  ): () => void {
    let tickCount = 0;
    const interval = setInterval(() => {
      tickCount++;
      // Deep clone and simulate rank changes or attempts
      const updated = mockIcpcStandings.map((team, idx) => {
        if (idx === 1 && tickCount % 2 === 1) {
          return {
            ...team,
            total_penalty_min: team.total_penalty_min + 1,
          };
        }
        return team;
      });
      onUpdate(updated);
    }, 10000);

    return () => clearInterval(interval);
  }

  async getClassrooms(): Promise<Classroom[]> {
    await sleep(50);
    return mockClassrooms;
  }

  async getClassroomByCode(code: string): Promise<Classroom | null> {
    await sleep(40);
    const upper = code.trim().toUpperCase();
    return mockClassrooms.find((c) => c.code.toUpperCase() === upper) ?? null;
  }

  async createClassroom(input: CreateClassInput): Promise<Classroom> {
    await sleep(60);
    const code = input.code.trim();
    if (mockClassrooms.some((c) => c.code.toUpperCase() === code.toUpperCase())) {
      throw new ApiHttpError(`Mã lớp '${code}' đã tồn tại.`, 409, 'CLASS_CODE_EXISTS');
    }
    const created: Classroom = {
      id: mockClassrooms.reduce((m, c) => Math.max(m, c.id), 100) + 1,
      code,
      name: input.name.trim(),
      semester: input.semester.trim(),
      instructor_name: 'Giảng viên (Mock)',
      is_instructor: true,
      invite_code: Math.random().toString(36).slice(2, 10).toUpperCase().padEnd(8, 'X'),
      student_count: 0,
      problem_count: 0,
      assignments: [],
    };
    mockClassrooms.unshift(created);
    return created;
  }

  async updateClassroom(classCode: string, input: UpdateClassInput): Promise<Classroom> {
    await sleep(50);
    const cls = mockClassrooms.find((c) => c.code.toUpperCase() === classCode.trim().toUpperCase());
    if (!cls) {
      throw new ApiHttpError(`Không tìm thấy lớp '${classCode}'.`, 404, 'CLASS_NOT_FOUND');
    }
    cls.name = input.name.trim();
    cls.semester = input.semester.trim();
    return { ...cls };
  }

  async deleteClassroom(classCode: string): Promise<{ success: boolean; message: string }> {
    await sleep(50);
    const idx = mockClassrooms.findIndex((c) => c.code.toUpperCase() === classCode.trim().toUpperCase());
    if (idx === -1) {
      throw new ApiHttpError(`Không tìm thấy lớp '${classCode}'.`, 404, 'CLASS_NOT_FOUND');
    }
    mockClassrooms.splice(idx, 1);
    return { success: true, message: `Đã xoá lớp '${classCode}'.` };
  }

  async regenerateClassInviteCode(classCode: string): Promise<{ invite_code: string }> {
    await sleep(40);
    const cls = mockClassrooms.find((c) => c.code.toUpperCase() === classCode.trim().toUpperCase());
    if (!cls) {
      throw new ApiHttpError(`Không tìm thấy lớp '${classCode}'.`, 404, 'CLASS_NOT_FOUND');
    }
    const next = Math.random().toString(36).slice(2, 10).toUpperCase().padEnd(8, 'Z');
    cls.invite_code = next;
    return { invite_code: next };
  }

  async joinClassroom(inviteCode: string): Promise<JoinClassResult> {
    await sleep(50);
    const upper = inviteCode.trim().toUpperCase();
    const found = mockClassrooms.find(
      (c) => (c.invite_code ?? '').toUpperCase() === upper
    );
    if (!found) {
      throw new ApiHttpError('Mã mời lớp học không hợp lệ hoặc không tồn tại.', 404, 'CLASS_NOT_FOUND');
    }
    return {
      success: true,
      message: `Đã tham gia lớp ${found.code}.`,
      classroom: found,
    };
  }

  async removeClassMember(
    classCode: string,
    memberId: number | 'me'
  ): Promise<{ success: boolean; message: string }> {
    await sleep(50);
    const upper = classCode.trim().toUpperCase();
    const cls = mockClassrooms.find((c) => c.code.toUpperCase() === upper);
    if (!cls) {
      throw new ApiHttpError(`Không tìm thấy lớp '${classCode}'.`, 404, 'CLASS_NOT_FOUND');
    }
    if (memberId !== 'me') {
      const idx = mockStudentGrades.findIndex(
        (g) => g.class_code.toUpperCase() === upper && g.user_id === memberId
      );
      if (idx !== -1) {
        mockStudentGrades.splice(idx, 1);
        cls.student_count = Math.max(0, cls.student_count - 1);
      }
      return { success: true, message: 'Đã xoá thành viên khỏi lớp học.' };
    }
    return { success: true, message: 'Đã rời khỏi lớp học.' };
  }

  async createAssignment(classCode: string, input: CreateAssignmentInput): Promise<ClassroomAssignment> {
    await sleep(60);
    const cls = mockClassrooms.find((c) => c.code.toUpperCase() === classCode.trim().toUpperCase());
    if (!cls) {
      throw new ApiHttpError(`Không tìm thấy lớp '${classCode}'.`, 404, 'CLASS_NOT_FOUND');
    }
    const problems = input.problem_ids.map((pid) => {
      const p = mockProblems.find((item) => item.id === pid);
      return {
        problem_id: pid,
        code: p?.code ?? `SQL-${pid}`,
        slug: p?.slug ?? `problem-${pid}`,
        title: p?.title ?? `Bài #${pid}`,
        difficulty: p?.difficulty ?? 'easy',
        points: 100,
        is_solved: false,
        is_late_solved: false,
      };
    });
    const created: ClassroomAssignment = {
      id: Date.now(),
      title: input.title.trim(),
      description_md: input.description_md?.trim() || undefined,
      deadline: input.deadline,
      problem_count: problems.length,
      allow_late: input.allow_late,
      late_penalty_pct: input.allow_late ? input.late_penalty_pct : 0,
      problems,
    };
    cls.assignments.push(created);
    cls.problem_count = new Set(cls.assignments.flatMap((a) => (a.problems ?? []).map((p) => p.problem_id))).size;
    return created;
  }

  async updateAssignment(
    classCode: string,
    assignmentId: number,
    input: CreateAssignmentInput
  ): Promise<ClassroomAssignment> {
    await sleep(60);
    const cls = mockClassrooms.find((c) => c.code.toUpperCase() === classCode.trim().toUpperCase());
    if (!cls) {
      throw new ApiHttpError(`Không tìm thấy lớp '${classCode}'.`, 404, 'CLASS_NOT_FOUND');
    }
    const target = cls.assignments.find((a) => a.id === assignmentId);
    if (!target) {
      throw new ApiHttpError('Không tìm thấy bài tập cần sửa.', 404, 'ASSIGNMENT_NOT_FOUND');
    }
    const problems = input.problem_ids.map((pid) => {
      const p = mockProblems.find((item) => item.id === pid);
      return {
        problem_id: pid,
        code: p?.code ?? `SQL-${pid}`,
        slug: p?.slug ?? `problem-${pid}`,
        title: p?.title ?? `Bài #${pid}`,
        difficulty: p?.difficulty ?? 'easy',
        points: 100,
        is_solved: false,
        is_late_solved: false,
      };
    });
    target.title = input.title.trim();
    target.description_md = input.description_md?.trim() || undefined;
    target.deadline = input.deadline;
    target.allow_late = input.allow_late;
    target.late_penalty_pct = input.allow_late ? input.late_penalty_pct : 0;
    target.problems = problems;
    target.problem_count = problems.length;
    cls.problem_count = new Set(cls.assignments.flatMap((a) => (a.problems ?? []).map((p) => p.problem_id))).size;
    return { ...target };
  }

  async deleteAssignment(
    classCode: string,
    assignmentId: number
  ): Promise<{ success: boolean; message: string }> {
    await sleep(50);
    const cls = mockClassrooms.find((c) => c.code.toUpperCase() === classCode.trim().toUpperCase());
    if (!cls) {
      throw new ApiHttpError(`Không tìm thấy lớp '${classCode}'.`, 404, 'CLASS_NOT_FOUND');
    }
    const idx = cls.assignments.findIndex((a) => a.id === assignmentId);
    if (idx === -1) {
      throw new ApiHttpError('Không tìm thấy bài tập cần xoá.', 404, 'ASSIGNMENT_NOT_FOUND');
    }
    cls.assignments.splice(idx, 1);
    cls.problem_count = new Set(cls.assignments.flatMap((a) => (a.problems ?? []).map((p) => p.problem_id))).size;
    return { success: true, message: 'Đã xoá bài tập.' };
  }

  async getStudentGrades(classCode: string): Promise<StudentGrade[]> {
    await sleep(60);
    return mockStudentGrades.filter((g) => g.class_code.toUpperCase() === classCode.trim().toUpperCase());
  }

  async exportClassroomGradebookCsv(classId: number): Promise<{ filename: string; blob: Blob }> {
    const cls = mockClassrooms.find((c) => c.id === classId);
    if (!cls) throw new Error('Không tìm thấy lớp học');
    const classCode = cls.code;
    const grades = await this.getStudentGrades(classCode);
    const esc = (v: string | number) => {
      const s = String(v);
      return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
    };
    const header = ['STT', 'MSSV', 'Họ và tên', 'Lớp', 'Số bài giải', 'Tổng số bài', 'Điểm hệ 10', 'Số lần nộp', 'Nộp gần nhất'];
    const rows = grades.map((g, i) => [
      i + 1,
      g.student_code,
      g.full_name,
      g.class_code,
      g.solved_problems,
      g.total_problems,
      g.grade_10.toFixed(2),
      g.submissions_count,
      g.last_submission_at ?? '',
    ]);
    const csv = '\uFEFF' + [header, ...rows].map((r) => r.map(esc).join(',')).join('\r\n');
    return {
      filename: `bang-diem-${classCode.replace(/\./g, '_')}.csv`,
      blob: new Blob([csv], { type: 'text/csv;charset=utf-8' }),
    };
  }

  async getSubmissions(
    limit = 20,
    opts?: { mine?: boolean; user?: string; problem?: string; contest?: string }
  ): Promise<Submission[]> {
    await sleep(50);
    const me = getAuthSession()?.user.username ?? 'sql_ninja';
    const who = opts?.user?.toLowerCase();
    const targetProblem = opts?.problem
      ? mockProblems.find((p) => p.slug === opts.problem)
      : undefined;
    if (opts?.problem && !targetProblem) return [];
    const targetContest = opts?.contest
      ? mockContests.find((c) => c.slug === opts.contest)
      : undefined;
    if (opts?.contest && !targetContest) return [];

    const list = this.submissionsHistory
      .filter((s) => (!opts?.mine || s.username === me) && (!who || s.username.toLowerCase() === who))
      .filter((s) => !targetProblem || s.problem_id === targetProblem.id)
      .filter((s) => {
        if (targetContest) return s.contest_id === targetContest.id;
        if (targetProblem) return s.contest_id == null;
        return true;
      })
      .sort((a, b) => Date.parse(b.created_at) - Date.parse(a.created_at));
    return list.slice(0, limit);
  }

  async getSubmissionById(id: number): Promise<Submission | null> {
    await sleep(25);
    return this.submissionsHistory.find((s) => s.id === id) ?? null;
  }

  async getUsers(search?: string): Promise<UserProfile[]> {
    await sleep(40);
    if (!search?.trim()) return mockUsers;
    const q = search.toLowerCase();
    return mockUsers.filter(
      (u) =>
        u.username.toLowerCase().includes(q) ||
        u.full_name.toLowerCase().includes(q) ||
        u.student_code?.toLowerCase().includes(q)
    );
  }

  async getUserByUsername(username: string): Promise<UserProfile | null> {
    await sleep(30);
    const user = mockUsers.find((u) => u.username.toLowerCase() === username.toLowerCase());
    return user ?? null;
  }

  async createContest(input: CreateContestInput): Promise<{ contestId: number; slug: string }> {
    await sleep(120);
    const id = 300 + Math.floor(Math.random() * 500);
    const problems = input.problem_ids.map((pid, idx) => {
      const prob = mockProblems.find((p) => p.id === pid) ?? mockProblems[0];
      const custom = input.problem_customizations?.[pid];
      return {
        problem_id: prob.id,
        display_label: custom?.label || String.fromCharCode(65 + idx),
        title: prob.title,
        slug: prob.slug,
        points: custom?.points || (input.rule_type === 'icpc' ? 100 : 100),
        sort_order: idx + 1,
      };
    });

    const newContest: Contest = {
      id,
      slug: input.slug,
      title: input.title,
      description_md: input.description_md,
      rule_type: input.rule_type,
      allowed_dialects: input.allowed_dialects,
      start_time: input.start_time,
      end_time: input.end_time,
      freeze_time: input.freeze_time,
      penalty_minutes: input.penalty_minutes,
      is_published: true,
      is_freeze_enabled: input.is_freeze_enabled ?? Boolean(input.freeze_time),
      freeze_minutes_before_end: input.freeze_minutes_before_end ?? (input.freeze_time ? 30 : undefined),
      auto_unfreeze: input.auto_unfreeze ?? true,
      privacy_mode: input.privacy_mode ?? 'public',
      enable_plagiarism_detection: input.enable_plagiarism_detection ?? true,
      enable_clarifications: input.enable_clarifications ?? true,
      created_by_user_id: 1001,
      problems,
    };

    mockContests.unshift(newContest);
    return { contestId: id, slug: input.slug };
  }

  async updateContest(slug: string, input: UpdateContestInput): Promise<void> {
    await sleep(80);
    const c = mockContests.find((x) => x.slug === slug);
    if (!c) throw new Error('Không tìm thấy kỳ thi.');
    if (input.title !== undefined) c.title = input.title;
    if (input.description_md !== undefined) c.description_md = input.description_md;
    if (input.start_time !== undefined) c.start_time = input.start_time;
    if (input.end_time !== undefined) c.end_time = input.end_time;
    if (input.freeze_time !== undefined) c.freeze_time = input.freeze_time || undefined;
  }

  async deleteContest(slug: string): Promise<{ action: 'deleted' | 'hidden' }> {
    await sleep(80);
    const i = mockContests.findIndex((x) => x.slug === slug);
    if (i >= 0) mockContests.splice(i, 1);
    return { action: 'deleted' };
  }

  private mockEnvs: EnvironmentSummary[] = Object.entries(environmentsMap).map(([slug, meta], i) => ({
    id: i + 1,
    slug,
    name: meta.environment_name,
    description_md: '',
    allowed_tables: meta.tables.map((t) => t.name),
    is_bank: false,
    is_custom: false,
    dataset_count: 2,
    datasets: [
      { id: i * 10 + 1, dataset_name: 'Bộ công khai', is_public: true, weight_score: 50 },
      { id: i * 10 + 2, dataset_name: 'Bộ ẩn 1', is_public: false, weight_score: 50 },
    ],
  }));

  private mockEnvSources: Record<string, SaveEnvironmentInput> = {};

  private mockEditorMeta: Record<
    string,
    {
      float_epsilon: number;
      solution_sql: string;
      check_query?: string;
      is_visible?: boolean;
      wrong_solutions: ProblemEditorDetail['wrong_solutions'];
    }
  > = {};

  async getTags(): Promise<Tag[]> {
    await sleep(20);
    return [
      { id: 1, slug: 'select', name: 'SELECT & WHERE', color_hex: '#2563EB' },
      { id: 2, slug: 'join', name: 'JOIN', color_hex: '#7C3AED' },
      { id: 3, slug: 'group-by', name: 'GROUP BY & HAVING', color_hex: '#0D9488' },
      { id: 4, slug: 'subquery', name: 'Subquery', color_hex: '#EA580C' },
      { id: 5, slug: 'division', name: 'Relational Division', color_hex: '#DB2777' },
      { id: 6, slug: 'null', name: 'NULL', color_hex: '#64748B' },
      { id: 7, slug: 'date', name: 'Date & Time', color_hex: '#CA8A04' },
      { id: 8, slug: 'dml', name: 'INSERT / UPDATE / DELETE', color_hex: '#DC2626' },
    ];
  }

  async getEnvironments(): Promise<EnvironmentSummary[]> {
    await sleep(40);
    return this.mockEnvs;
  }

  async getEnvironmentForEditor(slug: string): Promise<EnvironmentEditorDetail | null> {
    await sleep(30);
    const summary = this.mockEnvs.find((e) => e.slug === slug);
    const src = this.mockEnvSources[slug];
    if (!summary || !src) return null;
    return {
      id: summary.id,
      slug: summary.slug,
      name: summary.name,
      description_md: src.description_md ?? '',
      schema_sql: src.schema_sql,
      data_sql: src.data_sql,
      constraints_sql: src.constraints_sql,
      hidden_patches: src.hidden_patches,
      is_bank: Boolean(summary.is_bank),
      is_custom: Boolean(summary.is_custom),
      created_by: summary.created_by ?? 2,
    };
  }

  async saveEnvironment(input: SaveEnvironmentInput): Promise<EnvironmentSummary> {
    await sleep(60);
    const slug = input.slug.trim();
    if (this.mockEnvs.some((e) => e.slug === slug)) {
      throw new Error(`Slug môi trường '${slug}' đã tồn tại.`);
    }
    this.mockEnvSources[slug] = { ...input, slug };
    const next: EnvironmentSummary = {
      id: this.mockEnvs.length + 1,
      slug,
      name: input.name.trim(),
      description_md: input.description_md ?? '',
      allowed_tables: ['CUSTOM_TABLE'],
      is_bank: false,
      is_custom: true,
      created_by: 2,
      dataset_count: 1 + input.hidden_patches.filter((h) => h.sql.trim()).length,
      datasets: [
        { id: 1, dataset_name: 'Bộ công khai', is_public: true, weight_score: 100 },
      ],
    };
    this.mockEnvs.push(next);
    return next;
  }

  async updateEnvironment(slug: string, input: SaveEnvironmentInput): Promise<EnvironmentSummary> {
    await sleep(60);
    const existingIdx = this.mockEnvs.findIndex((e) => e.slug === slug);
    if (existingIdx < 0) {
      throw new Error(`Không tìm thấy môi trường '${slug}'.`);
    }
    this.mockEnvSources[slug] = { ...input, slug };
    const next: EnvironmentSummary = {
      ...this.mockEnvs[existingIdx],
      name: input.name.trim(),
      description_md: input.description_md ?? '',
      is_bank: false,
      is_custom: true,
      dataset_count: 1 + input.hidden_patches.filter((h) => h.sql.trim()).length,
      affected_problems: [],
    };
    this.mockEnvs[existingIdx] = next;
    return next;
  }

  async getEditableProblems(): Promise<EditableProblemSummary[]> {
    await sleep(30);
    return mockProblems.map((p) => ({
      id: p.id,
      code: p.code,
      slug: p.slug,
      title: p.title,
      environment_slug: p.environment_slug,
      is_bank: Boolean(p.is_bank),
      is_visible: this.mockEditorMeta[p.slug]?.is_visible ?? true,
      created_by: 2,
      difficulty: p.difficulty,
      mode: p.mode,
    }));
  }

  async getProblemForEditor(slug: string): Promise<ProblemEditorDetail | null> {
    await sleep(40);
    const p = mockProblems.find((x) => x.slug === slug);
    if (!p) return null;
    const meta = this.mockEditorMeta[slug];
    return {
      id: p.id,
      code: p.code,
      slug: p.slug,
      title: p.title,
      environment_slug: p.environment_slug,
      is_bank: Boolean(p.is_bank),
      is_visible: meta?.is_visible ?? true,
      created_by: 2,
      difficulty: p.difficulty,
      mode: p.mode,
      statement_md: p.statement_md,
      hint_md: p.hint_md,
      editorial_md: p.editorial_md,
      strict_order: p.strict_order,
      case_sensitive_cols: p.case_sensitive_cols,
      float_epsilon: meta?.float_epsilon ?? 1e-6,
      time_limit_ms: p.time_limit_ms,
      forbidden_ast_keywords: p.forbidden_ast_keywords,
      tags: p.tags.map((t) => t.slug),
      solution_sql: meta?.solution_sql ?? p.starter_queries?.mssql ?? 'SELECT 1;',
      check_query: meta?.check_query,
      wrong_solutions: meta?.wrong_solutions ?? [],
    };
  }

  async verifyProblemDraft(input: ProblemDraftInput): Promise<ProblemVerifyResult> {
    await sleep(80);
    return {
      valid: input.wrong_solutions.every((w) => w.sql_code.trim().length > 0),
      sandbox_executed: false,
      warnings: ['Mock mode: chưa kết nối SQL Server thật để sinh đáp án.'],
      datasets: [],
      wrong_results: input.wrong_solutions.map((w) => ({
        name: w.name,
        caught: true,
        verdict: 'WrongAnswer',
        caught_on: 'Mock',
      })),
    };
  }

  private async upsertMockProblem(input: ProblemDraftInput, isCreate: boolean): Promise<ProblemEditorDetail> {
    const id = mockProblems.reduce((m, p) => Math.max(m, p.id), 0) + 1;
    const prevMeta = this.mockEditorMeta[input.slug];
    this.mockEditorMeta[input.slug] = {
      float_epsilon: input.float_epsilon,
      solution_sql: input.solution_sql,
      check_query: input.check_query,
      is_visible: input.is_visible ?? (isCreate ? false : (prevMeta?.is_visible ?? false)),
      wrong_solutions: input.wrong_solutions,
    };
    const p: Problem = {
      id,
      code: input.code,
      slug: input.slug,
      title: input.title,
      environment_slug: input.environment_slug,
      difficulty: input.difficulty,
      mode: input.mode,
      statement_md: input.statement_md,
      hint_md: input.hint_md,
      editorial_md: input.editorial_md,
      strict_order: input.strict_order,
      case_sensitive_cols: false,
      time_limit_ms: input.time_limit_ms,
      allowed_tables: [],
      forbidden_ast_keywords: input.forbidden_ast_keywords,
      starter_queries: { sqlite: '', postgres: '', mssql: '', mysql: '' },
      accepted_count: 0,
      submission_count: 0,
      tags: input.tags.map((slug, idx) => ({ id: idx + 1, slug, name: slug, color_hex: '#3B82F6' })),
      supported_dialects: ['mssql'],
    };
    const existing = mockProblems.findIndex((x) => x.slug === input.slug);
    if (existing >= 0) mockProblems[existing] = { ...mockProblems[existing], ...p, id: mockProblems[existing].id };
    else mockProblems.push(p);
    return (await this.getProblemForEditor(input.slug)) as ProblemEditorDetail;
  }

  async createProblem(input: ProblemDraftInput): Promise<ProblemEditorDetail> {
    await sleep(60);
    if (mockProblems.some((x) => x.slug === input.slug)) {
      throw new Error(`Problem slug '${input.slug}' already exists.`);
    }
    return this.upsertMockProblem(input, true);
  }

  async updateProblem(slug: string, input: ProblemDraftInput): Promise<ProblemEditorDetail> {
    await sleep(60);
    if (!mockProblems.some((x) => x.slug === slug)) {
      throw new Error(`Không tìm thấy đề '${slug}'.`);
    }
    return this.upsertMockProblem({ ...input, slug }, false);
  }

  async setProblemVisibility(
    slug: string,
    isVisible: boolean
  ): Promise<{ slug: string; is_visible: boolean }> {
    await sleep(40);
    if (!mockProblems.some((x) => x.slug === slug)) {
      throw new Error(`Không tìm thấy đề '${slug}'.`);
    }
    this.mockEditorMeta[slug] = {
      ...(this.mockEditorMeta[slug] ?? {
        float_epsilon: 1e-6,
        solution_sql: 'SELECT 1;',
        wrong_solutions: [],
      }),
      is_visible: isVisible,
    };
    return { slug, is_visible: isVisible };
  }
}

// ---------------------------------------------------------------------------
// 2. Production Axum API Data Provider (Targeting fulgor-server :8080)
// ---------------------------------------------------------------------------
type WireStanding = Omit<ContestStanding, 'total_penalty_min'> & { total_penalty_sec: number };

function normalizeStanding(row: WireStanding | ContestStanding): ContestStanding {
  if ('total_penalty_min' in row) return row;
  const { total_penalty_sec, ...standing } = row;
  return { ...standing, total_penalty_min: Math.round(total_penalty_sec / 60) };
}

export class AxumApiDataProvider implements DataProvider {
  private baseUrl: string;
  async getErProblems(): Promise<ErProblem[]> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/er-problems`);
    if (!res.ok) throw await this.extractError(res, 'Không tải được danh sách đề sơ đồ ER');
    return res.json();
  }

  async gradeErProblem(slug: string, model: ErModel): Promise<ErGrade> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/er-problems/${encodeURIComponent(slug)}/grade`, {
      method: 'POST', headers: this.authHeaders(true), body: JSON.stringify(model),
    });
    if (!res.ok) throw await this.extractError(res, 'Không chấm được sơ đồ ER');
    return res.json();
  }

  async getErProblemKey(slug: string): Promise<string> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/er-problems/${encodeURIComponent(slug)}/key`, { headers: this.authHeaders() });
    if (!res.ok) throw await this.extractError(res, 'Không tải được đáp án sơ đồ ER');
    const result: { key: string } = await res.json();
    return result.key;
  }

  constructor(baseUrl = getApiBaseUrl()) {
    this.baseUrl = baseUrl.replace(/\/$/, '');
  }

  private authHeaders(withJson = false): Record<string, string> {
    const headers: Record<string, string> = {};
    if (withJson) {
      headers['Content-Type'] = 'application/json';
    }
    const token = getAuthToken();
    if (token) {
      headers['Authorization'] = `Bearer ${token}`;
    }
    return headers;
  }

  private async extractError(res: Response, fallback: string): Promise<Error> {
    try {
      const payload = (await res.json()) as {
        error_code?: string;
        message?: string;
        retry_after_secs?: number;
      };
      if (
        payload?.error_code === 'SANDBOX_QUEUE_FULL' ||
        payload?.error_code === 'SANDBOX_WAIT_TIMEOUT'
      ) {
        const retrySecs =
          payload.retry_after_secs ??
          Number.parseInt(res.headers.get('Retry-After') ?? '3', 10);
        const secs = Number.isFinite(retrySecs) && retrySecs > 0 ? retrySecs : 3;
        return new ApiHttpError(
          `Máy chấm đang bận, vui lòng thử lại sau ${secs} giây.`,
          res.status,
          payload.error_code
        );
      }
      if (
        res.status === 401 ||
        payload?.error_code === 'MISSING_CREDENTIALS' ||
        payload?.error_code === 'UNAUTHORIZED'
      ) {
        return new ApiHttpError(
          'Bạn cần đăng nhập hoặc phiên đăng nhập đã hết hạn.',
          401,
          payload?.error_code ?? 'UNAUTHORIZED'
        );
      }
      if (payload?.message) return new ApiHttpError(payload.message, res.status, payload.error_code);
    } catch {
      /* ignore non-JSON errors */
    }
    if (res.status === 401) {
      return new ApiHttpError('Bạn cần đăng nhập hoặc phiên đăng nhập đã hết hạn.', 401, 'UNAUTHORIZED');
    }
    return new ApiHttpError(`${fallback}: ${res.statusText || res.status}`, res.status);
  }

  private normalizeProblem(raw: Partial<Problem> & { id: number; code: string; slug: string; title: string }): Problem {
    return {
      id: raw.id,
      code: raw.code,
      slug: raw.slug,
      title: raw.title,
      environment_slug: raw.environment_slug ?? 'corporate-hr',
      environment_name: raw.environment_name,
      difficulty: raw.difficulty ?? 'easy',
      mode: raw.mode ?? 'query_only',
      statement_md: raw.statement_md ?? '',
      hint_md: raw.hint_md,
      editorial_md: raw.editorial_md,
      strict_order: raw.strict_order ?? false,
      case_sensitive_cols: raw.case_sensitive_cols ?? false,
      time_limit_ms: raw.time_limit_ms ?? 2000,
      allowed_tables: raw.allowed_tables ?? [],
      forbidden_ast_keywords: raw.forbidden_ast_keywords ?? [],
      starter_queries: raw.starter_queries ?? ({} as Record<SqlDialect, string>),
      supported_dialects: raw.supported_dialects,
      tags: raw.tags ?? [],
      accepted_count: raw.accepted_count ?? 0,
      submission_count: raw.submission_count ?? 0,
      is_solved: raw.is_solved,
      is_attempted: raw.is_attempted,
      is_bank: raw.is_bank,
    };
  }

  private normalizeContest(raw: Partial<Contest> & { id: number; slug: string; title: string; start_time: string; end_time: string }): Contest {
    return {
      id: raw.id,
      slug: raw.slug,
      title: raw.title,
      description_md: raw.description_md,
      rule_type: raw.rule_type ?? 'icpc',
      allowed_dialects: raw.allowed_dialects ?? ['sqlite', 'postgres', 'mssql'],
      start_time: raw.start_time,
      end_time: raw.end_time,
      freeze_time: raw.freeze_time,
      penalty_minutes: raw.penalty_minutes ?? 20,
      is_published: raw.is_published ?? true,
      privacy_mode: raw.privacy_mode,
      is_joined: raw.is_joined,
      enable_plagiarism_detection: raw.enable_plagiarism_detection ?? true,
      hide_verdict: raw.hide_verdict ?? false,
      can_manage: raw.can_manage,
      class_id: raw.class_id,
      requires_password: raw.requires_password,
      problems: raw.problems ?? [],
    };
  }

  async getProblems(filters?: {
    difficulty?: string;
    dialect?: string;
    tag?: string;
    search?: string;
    solvedOnly?: boolean;
  }): Promise<Problem[]> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/problems`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) throw await this.extractError(res, 'Không tải được danh sách đề');
    const rawList = (await res.json()) as Array<Partial<Problem> & { id: number; code: string; slug: string; title: string }>;
    let list = rawList.map((p) => this.normalizeProblem(p));
    if (filters?.difficulty) {
      list = list.filter((p) => p.difficulty === filters.difficulty);
    }
    if (filters?.tag) {
      list = list.filter((p) => p.tags.some((t) => t.slug === filters.tag));
    }
    if (filters?.search) {
      const needle = filters.search.toLowerCase();
      list = list.filter(
        (p) =>
          p.title.toLowerCase().includes(needle) ||
          p.code.toLowerCase().includes(needle) ||
          p.slug.toLowerCase().includes(needle)
      );
    }
    if (filters?.solvedOnly) {
      list = list.filter((p) => p.is_solved);
    }
    return list;
  }

  async getProblemBySlug(slug: string): Promise<Problem | null> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/problems/${slug}`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) return null;
    const raw = (await res.json()) as Partial<Problem> & { id: number; code: string; slug: string; title: string };
    return this.normalizeProblem(raw);
  }

  async getSchemaMetadata(environmentSlug: string): Promise<SchemaMetadata | null> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/environments/${environmentSlug}/schema`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) return null;
    return res.json();
  }

  async runQuery(slug: string, dialect: SqlDialect, sql: string, contestId?: number): Promise<ResultSetDiff> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/problems/${slug}/run`, {
      method: 'POST',
      headers: this.authHeaders(true),
      body: JSON.stringify({ dialect, source_code: sql, contest_id: contestId }),
    });
    if (!res.ok) throw await this.extractError(res, 'Dry run failed');
    const data = (await res.json()) as {
      verdict: SubmissionVerdict;
      actual_row_count: number;
      actual_columns: string[];
      actual_preview?: string[][];
      message?: string;
      diff?: ResultSetDiff;
      result_hidden?: boolean;
    };
    if (data.diff && !data.result_hidden) return data.diff;

    const previewRows = (data.actual_preview ?? []).map((row) =>
      row.map((cell) => (cell === 'NULL' ? null : cell))
    );
    return {
      dataset_name: 'Public Test #1',
      is_public: true,
      strict_order: false,
      actual: {
        columns: data.actual_columns ?? [],
        rows: previewRows,
        total_rows: data.actual_row_count ?? 0,
      },
      expected: {
        columns: [],
        rows: [],
        total_rows: 0,
      },
      diff_summary: {
        status: data.verdict === 'Accepted' ? 'AC' : 'WA_VALUE_MISMATCH',
        mismatched_row_indices: [],
        mismatched_cells: [],
        missing_row_count: 0,
        extra_row_count: 0,
        hint_message: data.message,
      },
      result_hidden: data.result_hidden || undefined,
    };
  }

  async submitQuery(
    problemId: number,
    dialect: SqlDialect,
    sql: string,
    contestId?: number
  ): Promise<{ submissionId: number }> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/submissions`, {
      method: 'POST',
      headers: this.authHeaders(true),
      body: JSON.stringify({
        problem_id: problemId,
        dialect,
        source_code: sql,
        contest_id: contestId ?? null,
      }),
    });
    if (!res.ok) throw await this.extractError(res, 'Submission failed');
    const data = (await res.json()) as { submission_id: number };
    return { submissionId: data.submission_id };
  }

  subscribeSubmissionProgress(
    submissionId: number,
    onProgress: (event: SubmissionProgressEvent) => void
  ): () => void {
    if (typeof window === 'undefined') return () => {};
    const controller = new AbortController();
    const streamController = new AbortController();
    let stopped = false;
    let polling = false;
    let timer: number | undefined;
    const stop = () => {
      stopped = true;
      controller.abort();
      streamController.abort();
      clearTimeout(timer);
    };
    const deliver = (event: SubmissionProgressEvent) => {
      if (stopped) return;
      // Kỳ thi ẩn kết quả: server chỉ báo "đã nộp", không có verdict để chờ.
      if (event.result_hidden) {
        onProgress(event);
        stop();
        return;
      }
      if (event.verdict !== 'Pending' && event.verdict !== 'Judging' && event.score == null) {
        startPolling();
        return;
      }
      onProgress(event);
      if (event.verdict !== 'Pending' && event.verdict !== 'Judging') stop();
    };
    const poll = async () => {
      if (stopped) return;
      try {
        const response = await apiFetch(`${this.baseUrl}/api/v1/submissions/${submissionId}`, {
          headers: this.authHeaders(),
          signal: controller.signal,
        });
        if (response.ok) {
          const sub = await response.json() as Submission;
          deliver({
            submission_id: sub.id,
            verdict: sub.verdict,
            current_dataset: sub.passed_test_count,
            total_datasets: sub.total_test_count,
            score: sub.score,
            diff: sub.diff_payload,
            message: sub.error_message,
            result_hidden: sub.result_hidden,
          });
        }
      } catch {
        // Retry transient network failures until unsubscribed.
      }
      if (!stopped) timer = window.setTimeout(poll, 2500);
    };
    const startPolling = () => {
      if (stopped || polling) return;
      polling = true;
      streamController.abort();
      clearTimeout(timer);
      void poll();
    };
    const resetTimeout = () => {
      clearTimeout(timer);
      timer = window.setTimeout(startPolling, 20000);
    };
    resetTimeout();
    void (async () => {
      try {
        const response = await apiFetch(`${this.baseUrl}/api/v1/submissions/${submissionId}/stream`, {
          headers: this.authHeaders(),
          signal: streamController.signal,
        });
        if (!response.ok || !response.body) throw new Error('Stream unavailable');
        const reader = response.body.getReader();
        const decoder = new TextDecoder();
        let buffer = '';
        while (!stopped && !polling) {
          const { value, done } = await reader.read();
          if (done) break;
          buffer += decoder.decode(value, { stream: true });
          let boundary: number;
          while ((boundary = buffer.search(/\r?\n\r?\n/)) !== -1) {
            const frame = buffer.slice(0, boundary);
            const separator = buffer.slice(boundary).match(/^\r?\n\r?\n/);
            buffer = buffer.slice(boundary + (separator?.[0].length ?? 2));
            const data = frame.split(/\r?\n/).filter((line) => line.startsWith('data:'))
              .map((line) => line.slice(5).replace(/^ /, '')).join('\n');
            if (!data) continue;
            try {
              const event = JSON.parse(data) as SubmissionProgressEvent;
              resetTimeout();
              deliver(event);
            } catch {
              startPolling();
            }
          }
        }
      } catch {
        // Polling also handles connection and stream failures.
      }
      startPolling();
    })();
    return stop;
  }

  async getContests(): Promise<Contest[]> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/contests`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) throw await this.extractError(res, 'Không tải được danh sách kỳ thi');
    const rawList = (await res.json()) as Array<Partial<Contest> & { id: number; slug: string; title: string; start_time: string; end_time: string }>;
    return rawList.map((c) => this.normalizeContest(c));
  }

  async getContestBySlug(slug: string): Promise<Contest | null> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/contests/${slug}`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) return null;
    const raw = (await res.json()) as Partial<Contest> & { id: number; slug: string; title: string; start_time: string; end_time: string };
    return this.normalizeContest(raw);
  }

  async joinContest(slug: string, password?: string): Promise<{ success: boolean; message: string }> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/contests/${slug}/join`, {
      method: 'POST',
      headers: this.authHeaders(true),
      body: JSON.stringify({ access_password: password || undefined }),
    });
    if (!res.ok) throw await this.extractError(res, 'Không đăng ký được kỳ thi');
    return res.json();
  }

  async getContestStats(slug: string): Promise<ContestStats> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/subadmin/contests/${encodeURIComponent(slug)}/stats`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) throw await this.extractError(res, 'Không tải được thống kê kỳ thi');
    return res.json();
  }

  async getPlagiarismReport(slug: string): Promise<PlagiarismReport> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/subadmin/contests/${encodeURIComponent(slug)}/plagiarism`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) throw await this.extractError(res, 'Không tải được báo cáo bài làm giống nhau');
    return res.json();
  }

  async setCaseDecision(slug: string, caseId: string, decision: CaseDecision | null): Promise<void> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/subadmin/contests/${encodeURIComponent(slug)}/case-decisions`, {
      method: 'PUT',
      headers: this.authHeaders(true),
      body: JSON.stringify({ case_id: caseId, decision }),
    });
    if (!res.ok) throw await this.extractError(res, 'Không lưu được kết luận');
  }

  async setContestDeduction(slug: string, deduction: ContestDeduction): Promise<void> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/subadmin/contests/${encodeURIComponent(slug)}/deductions`, {
      method: 'PUT',
      headers: this.authHeaders(true),
      body: JSON.stringify(deduction),
    });
    if (!res.ok) throw await this.extractError(res, 'Không lưu được điểm trừ');
  }

  async getContestStandings(slug: string): Promise<ContestStanding[]> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/contests/${slug}/standings`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) throw await this.extractError(res, 'Không tải được bảng xếp hạng');
    const raw: WireStanding[] | { standings: WireStanding[] } = await res.json();
    return (Array.isArray(raw) ? raw : raw.standings).map(normalizeStanding);
  }

  async exportContestStandingsCsv(slug: string): Promise<{ filename: string; blob: Blob }> {
    const res = await apiFetch(
      `${this.baseUrl}/api/v1/contests/${encodeURIComponent(slug)}/standings/export`,
      { headers: this.authHeaders() }
    );
    if (!res.ok) throw await this.extractError(res, 'Không thể tải kết quả kỳ thi');
    const match = /filename="?([^";]+)"?/i.exec(res.headers.get('Content-Disposition') ?? '');
    return { filename: match?.[1] ?? `KetQua_${slug}.csv`, blob: await res.blob() };
  }

  subscribeContestStandings(
    slug: string,
    onUpdate: (standings: ContestStanding[]) => void
  ): () => void {
    if (typeof window === 'undefined') return () => {};
    // fetch (not EventSource) so the token travels in the Authorization header, never in the URL.
    const controller = new AbortController();
    let retryTimer: ReturnType<typeof setTimeout> | undefined;

    const handleFrame = (data: string) => {
      try {
        const parsed = JSON.parse(data) as unknown;
        if (Array.isArray(parsed)) onUpdate((parsed as WireStanding[]).map(normalizeStanding));
      } catch (err) {
        console.error('Contest SSE parsing error', err);
      }
    };

    const connect = async (): Promise<void> => {
      let retry = true;
      try {
        const response = await apiFetch(`${this.baseUrl}/api/v1/contests/${encodeURIComponent(slug)}/stream`, {
          headers: this.authHeaders(),
          signal: controller.signal,
        });
        // Not signed in, not allowed or no such contest: reconnecting would not help.
        if (response.status === 401 || response.status === 403 || response.status === 404) retry = false;
        if (!response.ok || !response.body) throw new Error('Stream unavailable');
        const reader = response.body.getReader();
        const decoder = new TextDecoder();
        let buffer = '';
        for (;;) {
          const { value, done } = await reader.read();
          if (done) break;
          buffer += decoder.decode(value, { stream: true });
          let boundary: number;
          while ((boundary = buffer.search(/\r?\n\r?\n/)) !== -1) {
            const frame = buffer.slice(0, boundary);
            const separator = buffer.slice(boundary).match(/^\r?\n\r?\n/);
            buffer = buffer.slice(boundary + (separator?.[0].length ?? 2));
            const data = frame.split(/\r?\n/).filter((line) => line.startsWith('data:'))
              .map((line) => line.slice(5).replace(/^ /, '')).join('\n');
            if (data) handleFrame(data);
          }
        }
      } catch {
        // Dropped connection: retry below unless the caller stopped.
      }
      if (retry && !controller.signal.aborted) retryTimer = setTimeout(() => void connect(), 3000);
    };
    void connect();

    return () => {
      controller.abort();
      clearTimeout(retryTimer);
    };
  }

  async getClassrooms(): Promise<Classroom[]> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/classes`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) throw await this.extractError(res, 'Không thể tải danh sách lớp');
    return res.json();
  }

  async getClassroomByCode(code: string): Promise<Classroom | null> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/classes/${encodeURIComponent(code)}`, {
      headers: this.authHeaders(),
    });
    if (res.status === 404) return null;
    if (!res.ok) throw await this.extractError(res, 'Không thể tải thông tin lớp học');
    return res.json();
  }

  async createClassroom(input: CreateClassInput): Promise<Classroom> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/classes`, {
      method: 'POST',
      headers: this.authHeaders(true),
      body: JSON.stringify(input),
    });
    if (!res.ok) throw await this.extractError(res, 'Không thể tạo lớp học');
    return res.json();
  }

  async updateClassroom(classCode: string, input: UpdateClassInput): Promise<Classroom> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/classes/${encodeURIComponent(classCode)}`, {
      method: 'PUT',
      headers: this.authHeaders(true),
      body: JSON.stringify(input),
    });
    if (!res.ok) throw await this.extractError(res, 'Không thể cập nhật thông tin lớp học');
    return res.json();
  }

  async deleteClassroom(classCode: string): Promise<{ success: boolean; message: string }> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/classes/${encodeURIComponent(classCode)}`, {
      method: 'DELETE',
      headers: this.authHeaders(),
    });
    if (!res.ok) throw await this.extractError(res, 'Không thể xoá lớp học');
    return res.json();
  }

  async regenerateClassInviteCode(classCode: string): Promise<{ invite_code: string }> {
    const res = await apiFetch(
      `${this.baseUrl}/api/v1/classes/${encodeURIComponent(classCode)}/invite-code/regenerate`,
      {
        method: 'POST',
        headers: this.authHeaders(true),
      }
    );
    if (!res.ok) throw await this.extractError(res, 'Không thể tạo lại mã mời lớp');
    return res.json();
  }

  async joinClassroom(inviteCode: string): Promise<JoinClassResult> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/classes/join`, {
      method: 'POST',
      headers: this.authHeaders(true),
      body: JSON.stringify({ code: inviteCode }),
    });
    if (!res.ok) throw await this.extractError(res, 'Không thể tham gia lớp học');
    return res.json();
  }

  async removeClassMember(
    classCode: string,
    memberId: number | 'me'
  ): Promise<{ success: boolean; message: string }> {
    const res = await apiFetch(
      `${this.baseUrl}/api/v1/classes/${encodeURIComponent(classCode)}/members/${encodeURIComponent(String(memberId))}`,
      {
        method: 'DELETE',
        headers: this.authHeaders(),
      }
    );
    if (!res.ok) throw await this.extractError(res, 'Không thể xoá thành viên khỏi lớp');
    return res.json();
  }

  async createAssignment(classCode: string, input: CreateAssignmentInput): Promise<ClassroomAssignment> {
    const res = await apiFetch(
      `${this.baseUrl}/api/v1/classes/${encodeURIComponent(classCode)}/assignments`,
      {
        method: 'POST',
        headers: this.authHeaders(true),
        body: JSON.stringify(input),
      }
    );
    if (!res.ok) throw await this.extractError(res, 'Không thể giao bài tập');
    return res.json();
  }

  async updateAssignment(
    classCode: string,
    assignmentId: number,
    input: CreateAssignmentInput
  ): Promise<ClassroomAssignment> {
    const res = await apiFetch(
      `${this.baseUrl}/api/v1/classes/${encodeURIComponent(classCode)}/assignments/${assignmentId}`,
      {
        method: 'PUT',
        headers: this.authHeaders(true),
        body: JSON.stringify(input),
      }
    );
    if (!res.ok) throw await this.extractError(res, 'Không thể cập nhật bài tập');
    return res.json();
  }

  async deleteAssignment(
    classCode: string,
    assignmentId: number
  ): Promise<{ success: boolean; message: string }> {
    const res = await apiFetch(
      `${this.baseUrl}/api/v1/classes/${encodeURIComponent(classCode)}/assignments/${assignmentId}`,
      {
        method: 'DELETE',
        headers: this.authHeaders(),
      }
    );
    if (!res.ok) throw await this.extractError(res, 'Không thể xoá bài tập');
    return res.json();
  }

  async getStudentGrades(classCode: string): Promise<StudentGrade[]> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/classes/${encodeURIComponent(classCode)}/grades`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) throw await this.extractError(res, 'Không thể tải bảng điểm');
    return res.json();
  }

  async exportClassroomGradebookCsv(classId: number): Promise<{ filename: string; blob: Blob }> {
    const res = await apiFetch(
      `${this.baseUrl}/api/v1/subadmin/classes/${classId}/gradebook/export`,
      { headers: this.authHeaders() }
    );
    if (!res.ok) throw await this.extractError(res, 'Không thể xuất bảng điểm CSV');
    const disp = res.headers.get('Content-Disposition') ?? '';
    const match = /filename="?([^";]+)"?/i.exec(disp);
    const filename = match?.[1] ?? `bang-diem-${classId}.csv`;
    return { filename, blob: await res.blob() };
  }

  async getSubmissions(
    limit = 20,
    opts?: { mine?: boolean; user?: string; problem?: string; contest?: string }
  ): Promise<Submission[]> {
    const params = new URLSearchParams({ limit: String(limit) });
    if (opts?.mine) params.set('mine', 'true');
    if (opts?.user) params.set('user', opts.user);
    if (opts?.problem) params.set('problem', opts.problem);
    if (opts?.contest) params.set('contest', opts.contest);
    const res = await apiFetch(`${this.baseUrl}/api/v1/submissions?${params.toString()}`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) throw await this.extractError(res, 'Không tải được danh sách bài nộp');
    return res.json();
  }

  async getSubmissionById(id: number): Promise<Submission | null> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/submissions/${id}`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) return null;
    return res.json();
  }

  async getUsers(search?: string): Promise<UserProfile[]> {
    const params = search ? `?search=${encodeURIComponent(search)}` : '';
    const res = await apiFetch(`${this.baseUrl}/api/v1/users${params}`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) throw await this.extractError(res, 'Không tải được danh sách thành viên');
    return res.json();
  }

  async getUserByUsername(username: string): Promise<UserProfile | null> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/users/${username}`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) return null;
    return res.json();
  }

  async updateUserRole(
    userId: number,
    newRole: UserRole,
    reason?: string
  ): Promise<{ success: boolean; previousRole: string; newRole: string }> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/admin/users/${userId}/role`, {
      method: 'PATCH',
      headers: this.authHeaders(true),
      body: JSON.stringify({ new_role: newRole, reason }),
    });
    if (!res.ok) throw await this.extractError(res, 'Không đổi được vai trò');
    const data = (await res.json()) as { success: boolean; previous_role: string; new_role: string };
    return {
      success: data.success,
      previousRole: data.previous_role,
      newRole: data.new_role,
    };
  }

  async getRoleAuditLogs(): Promise<RoleAuditEntry[]> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/admin/audit-logs`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) throw await this.extractError(res, 'Không tải được nhật ký thay đổi vai trò');
    return res.json();
  }

  async createContest(input: CreateContestInput): Promise<{ contestId: number; slug: string }> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/contests`, {
      method: 'POST',
      headers: this.authHeaders(true),
      body: JSON.stringify(input),
    });
    if (!res.ok) throw await this.extractError(res, 'Không tạo được kỳ thi');
    return res.json();
  }

  async updateContest(slug: string, input: UpdateContestInput): Promise<void> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/contests/${encodeURIComponent(slug)}`, {
      method: 'PUT',
      headers: this.authHeaders(true),
      body: JSON.stringify(input),
    });
    if (!res.ok) throw await this.extractError(res, 'Không lưu được kỳ thi');
  }

  async deleteContest(slug: string): Promise<{ action: 'deleted' | 'hidden' }> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/contests/${encodeURIComponent(slug)}`, {
      method: 'DELETE',
      headers: this.authHeaders(),
    });
    if (!res.ok) throw await this.extractError(res, 'Không xoá được kỳ thi');
    return res.json();
  }

  async getTags(): Promise<Tag[]> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/tags`);
    if (!res.ok) throw await this.extractError(res, 'Không tải được danh mục chủ đề');
    return res.json();
  }

  async getEnvironments(): Promise<EnvironmentSummary[]> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/environments`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) throw await this.extractError(res, 'Không tải được danh sách môi trường CSDL');
    return res.json();
  }

  async getEnvironmentForEditor(slug: string): Promise<EnvironmentEditorDetail | null> {
    const res = await apiFetch(
      `${this.baseUrl}/api/v1/subadmin/environments/${encodeURIComponent(slug)}`,
      { headers: this.authHeaders() }
    );
    if (res.status === 404) return null;
    if (!res.ok) throw await this.extractError(res, 'Không tải được môi trường CSDL để sửa');
    return res.json();
  }

  async saveEnvironment(input: SaveEnvironmentInput): Promise<EnvironmentSummary> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/subadmin/environments`, {
      method: 'POST',
      headers: this.authHeaders(true),
      body: JSON.stringify(input),
    });
    if (!res.ok) throw await this.extractError(res, 'Không lưu được môi trường CSDL');
    return res.json();
  }

  async updateEnvironment(slug: string, input: SaveEnvironmentInput): Promise<EnvironmentSummary> {
    const res = await apiFetch(
      `${this.baseUrl}/api/v1/subadmin/environments/${encodeURIComponent(slug)}`,
      {
        method: 'PUT',
        headers: this.authHeaders(true),
        body: JSON.stringify(input),
      }
    );
    if (!res.ok) throw await this.extractError(res, 'Cập nhật môi trường thất bại');
    return res.json();
  }

  async getEditableProblems(): Promise<EditableProblemSummary[]> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/subadmin/problems`, {
      headers: this.authHeaders(),
    });
    if (!res.ok) throw await this.extractError(res, 'Không tải được danh sách đề của giảng viên');
    return res.json();
  }

  async getProblemForEditor(slug: string): Promise<ProblemEditorDetail | null> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/subadmin/problems/${encodeURIComponent(slug)}`, {
      headers: this.authHeaders(),
    });
    if (res.status === 404) return null;
    if (!res.ok) throw await this.extractError(res, 'Không mở được đề để sửa');
    return res.json();
  }

  async verifyProblemDraft(input: ProblemDraftInput): Promise<ProblemVerifyResult> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/subadmin/problems/verify`, {
      method: 'POST',
      headers: this.authHeaders(true),
      body: JSON.stringify(input),
    });
    if (!res.ok) throw await this.extractError(res, 'Không kiểm tra được đề');
    return res.json();
  }

  async createProblem(input: ProblemDraftInput): Promise<ProblemEditorDetail> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/subadmin/problems`, {
      method: 'POST',
      headers: this.authHeaders(true),
      body: JSON.stringify(input),
    });
    if (!res.ok) throw await this.extractError(res, 'Không tạo được đề');
    return res.json();
  }

  async updateProblem(slug: string, input: ProblemDraftInput): Promise<ProblemEditorDetail> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/subadmin/problems/${encodeURIComponent(slug)}`, {
      method: 'PUT',
      headers: this.authHeaders(true),
      body: JSON.stringify(input),
    });
    if (!res.ok) throw await this.extractError(res, 'Không lưu được đề');
    return res.json();
  }

  async setProblemVisibility(
    slug: string,
    isVisible: boolean
  ): Promise<{ slug: string; is_visible: boolean }> {
    const res = await apiFetch(
      `${this.baseUrl}/api/v1/subadmin/problems/${encodeURIComponent(slug)}/visibility`,
      {
        method: 'PATCH',
        headers: this.authHeaders(true),
        body: JSON.stringify({ is_visible: isVisible }),
      }
    );
    if (!res.ok) throw await this.extractError(res, 'Không đổi được trạng thái hiển thị đề');
    return res.json();
  }

  async createErProblem(input: ErProblemDraftInput): Promise<ErProblem> {
    const res = await apiFetch(`${this.baseUrl}/api/v1/subadmin/er-problems`, {
      method: 'POST',
      headers: this.authHeaders(true),
      body: JSON.stringify({
        slug: input.slug,
        code: input.code,
        title: input.title,
        difficulty: input.difficulty,
        tags: input.tags,
        statement: input.statement_md,
        answer_key: input.key_text,
      }),
    });
    if (!res.ok) throw await this.extractError(res, 'Không thể tạo đề ER');
    return res.json();
  }
}

// ---------------------------------------------------------------------------
// 3. Factory Singleton Instance
// ---------------------------------------------------------------------------
let instance: DataProvider | null = null;

export function getDataProvider(): DataProvider {
  if (!instance) {
    const mode = process.env.NEXT_PUBLIC_API_MODE;
    if (mode === 'live') {
      instance = new AxumApiDataProvider();
    } else {
      instance = new MockDataProvider();
    }
  }
  return instance;
}
