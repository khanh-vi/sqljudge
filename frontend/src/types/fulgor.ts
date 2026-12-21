/**
 * Fulgor (輝煌) Core Type Definitions
 * Unified domain models matching 0001_fulgor_genesis.sql & SPEC.md
 */

export type SqlDialect = 'mssql' | 'postgres' | 'mysql' | 'sqlite';
export type ProblemDifficulty = 'easy' | 'medium' | 'hard';
export type ProblemMode = 'query_only' | 'dml_mutation';
export type ScoringRule = 'icpc' | 'ioi';
export type UserRole = 'member' | 'subadmin' | 'admin' | 'student' | 'instructor';

export type SubmissionVerdict =
  | 'Pending'
  | 'Judging'
  | 'Accepted'
  | 'PartialAccepted'
  | 'WrongAnswer'
  | 'TimeLimitExceeded'
  | 'MemoryLimitExceeded'
  | 'RuntimeError'
  | 'SyntaxError'
  | 'SecurityViolation'
  | 'SystemError';

// ---------------------------------------------------------------------------
// 1. Schema Metadata & ERD Models
// ---------------------------------------------------------------------------
export interface ColumnMetadata {
  name: string;
  type: string; // NVARCHAR(50), INT, DECIMAL(18,2), DATETIME, ...
  nullable: boolean;
  default_value?: string;
  is_pk: boolean;
  is_fk: boolean;
  fk_ref?: {
    table: string;
    column: string;
  };
}

export interface TableMetadata {
  name: string;
  description?: string;
  row_count_estimate?: number;
  columns: ColumnMetadata[];
  // 3-5 sample rows for instant DataLemur-like preview
  sample_rows?: (string | number | boolean | null)[][];
}

export interface SchemaMetadata {
  environment_slug: string;
  environment_name: string;
  tables: TableMetadata[];
}

// ---------------------------------------------------------------------------
// 2. Visual ResultSet Diff Models (Cell-Level Precision)
// ---------------------------------------------------------------------------
export type DiffStatus =
  | 'AC'
  | 'WA_ROW_COUNT_MISMATCH'
  | 'WA_COLUMN_MISMATCH'
  | 'WA_ORDER_MISMATCH'
  | 'WA_VALUE_MISMATCH';

export interface CellMismatch {
  row_index: number;
  col_index: number;
  reason: 'WRONG_VALUE' | 'FLOAT_EPSILON_EXCEEDED' | 'NULL_MISMATCH' | 'WHITESPACE_OR_CASE';
  actual_value?: string | number | boolean | null;
  expected_value?: string | number | boolean | null;
}

export interface ResultSetDiff {
  dataset_name: string;
  is_public: boolean;
  strict_order: boolean;
  actual: {
    columns: string[];
    rows: (string | number | boolean | null)[][];
    total_rows: number;
  };
  expected: {
    columns: string[];
    rows: (string | number | boolean | null)[][];
    total_rows: number;
  };
  diff_summary: {
    status: DiffStatus;
    mismatched_row_indices: number[];
    mismatched_cells: CellMismatch[];
    missing_row_count: number;
    extra_row_count: number;
    hint_message?: string;
  };
  /** Chạy thử trong kỳ thi ẩn kết quả: chỉ có bảng kết quả của bạn, không có đúng/sai. */
  result_hidden?: boolean;
}

// ---------------------------------------------------------------------------
// 3. AST Analysis & Web Worker Contracts
// ---------------------------------------------------------------------------
export interface AstMarker {
  startLineNumber: number;
  startColumn: number;
  endLineNumber: number;
  endColumn: number;
  message: string;
  severity: 'error' | 'warning' | 'info';
}

export interface AstAnalysisSummary {
  isValid: boolean;
  statementType: string; // SELECT, INSERT, UPDATE, DELETE, UNKNOWN
  referencedTables: string[];
  forbiddenKeywordsUsed: string[];
  dialect: SqlDialect;
  mode: ProblemMode;
  error?: string;
}

export interface WorkerValidateRequest {
  requestId: number;
  sql: string;
  dialect: SqlDialect;
  mode: ProblemMode;
  allowedTables: string[];
  forbiddenKeywords: string[];
}

export interface WorkerValidateResponse {
  requestId: number;
  isValid: boolean;
  markers: AstMarker[];
  summary: AstAnalysisSummary;
}

// ---------------------------------------------------------------------------
// 4. Problem & Category Tags
// ---------------------------------------------------------------------------
export interface Tag {
  id: number;
  slug: string;
  name: string;
  color_hex: string;
}

export interface Problem {
  id: number;
  code: string; // e.g. QLGV01, NW_TOP10
  slug: string;
  title: string;
  environment_slug: string;
  difficulty: ProblemDifficulty;
  mode: ProblemMode;
  statement_md: string;
  hint_md?: string;
  editorial_md?: string;
  strict_order: boolean;
  case_sensitive_cols: boolean;
  time_limit_ms: number;
  allowed_tables: string[];
  forbidden_ast_keywords: string[];
  starter_queries: Record<SqlDialect, string>;
  tags: Tag[];
  accepted_count: number;
  submission_count: number;
  /** Tên môi trường dữ liệu ("Quản lý bán hàng"); trang Luyện tập gộp đề theo môi trường. */
  environment_name?: string;
  /** Chỉ có khi đã đăng nhập: người xem đã có bài Accepted cho đề này. */
  is_solved?: boolean;
  /** Chỉ có khi đã đăng nhập: người xem đã nộp đề này ít nhất một lần. */
  is_attempted?: boolean;
  /** True when the problem comes from `problem-bank/` and is read-only from the web editor. */
  is_bank?: boolean;
  /** Loại SQL đề có dữ liệu chấm. Không có (dữ liệu mẫu, server cũ) thì coi như làm được mọi loại. */
  supported_dialects?: SqlDialect[];
}

// ---------------------------------------------------------------------------
// 5. Contest & Real-Time Standings
// ---------------------------------------------------------------------------
export interface ContestProblem {
  problem_id: number;
  display_label: string; // 'A', 'B', 'C'
  title: string;
  slug: string;
  points: number;
  sort_order: number;
}

export interface Contest {
  id: number;
  slug: string;
  title: string;
  description_md?: string;
  rule_type: ScoringRule;
  allowed_dialects: SqlDialect[];
  start_time: string; // ISO
  end_time: string;   // ISO
  freeze_time?: string; // ISO (e.g. 30m before end)
  penalty_minutes: number;
  is_published: boolean;
  is_joined?: boolean;
  is_freeze_enabled?: boolean;
  freeze_minutes_before_end?: number;
  auto_unfreeze?: boolean;
  privacy_mode?: 'public' | 'password' | 'classroom';
  enable_plagiarism_detection?: boolean;
  /** Ẩn kết quả chấm và bảng xếp hạng với sinh viên đến khi kỳ thi kết thúc; chỉ tính lần nộp cuối. */
  hide_verdict?: boolean;
  enable_clarifications?: boolean;
  created_by_user_id?: number;
  /** Người xem là người tạo kỳ thi hoặc admin: được sửa và xoá. */
  can_manage?: boolean;
  /** Lớp được tham gia (kỳ thi theo lớp). */
  class_id?: number | null;
  requires_password?: boolean;
  problems: ContestProblem[];
}

export interface ProblemStanding {
  problem_label: string;
  status: 'accepted' | 'rejected' | 'frozen' | 'unattempted';
  attempts: number;
  penalty_minutes: number; // for ICPC
  score: number;           // for IOI
  solved_time_sec?: number;
  is_first_to_solve?: boolean; // First Blood (VNOI green star)
  /** Phần trăm giảng viên đã trừ; chỉ ban tổ chức và chính sinh viên đó nhận được. */
  deducted_percent?: number;
}

export type PlagiarismLevel = 'high' | 'medium' | 'low';

export type EvidenceKind =
  | 'rare' | 'common' | 'reference' | 'long' | 'short' | 'comment' | 'verbatim' | 'jump' | 'ip' | 'wrong_together';

/** One reason for (or against) suspicion, with the points it adds to the case score. */
export interface PlagiarismEvidence {
  kind: EvidenceKind;
  weight: number;
  text: string;
  quotes?: string[];
}

export interface PlagiarismAttempt {
  submission_id: number;
  submitted_at: string;
  verdict: SubmissionVerdict;
  /** Same query as the case. */
  in_case: boolean;
  /** Token similarity to the case query, 0..1. */
  similarity: number;
}

export interface PlagiarismMember {
  user_id: number;
  username: string;
  student_code?: string | null;
  submission_id: number;
  submitted_at: string;
  ip?: string | null;
  source_code: string;
  /** Got this answer accepted before anyone else in the case. */
  first: boolean;
  /** Earlier attempts looked nothing like this answer. */
  changed_approach: boolean;
  attempts: PlagiarismAttempt[];
}

/** Accepted answers to one problem that are the same query once spacing, comments, case and aliases are ignored. */
export interface PlagiarismCase {
  id: string;
  problem_id?: number;
  problem_code: string;
  problem_title: string;
  level: PlagiarismLevel;
  score: number;
  solvers: number;
  forms: number;
  token_count: number;
  subqueries: number;
  common_solution: boolean;
  matches_reference: boolean;
  evidence: PlagiarismEvidence[];
  members: PlagiarismMember[];
  window_start: string;
  window_end: string;
}

export interface PlagiarismReport {
  contest_slug: string;
  contest_title: string;
  participants: number;
  accepted_checked: number;
  cases: PlagiarismCase[];
  /** Ba trường dưới không có khi backend chưa cập nhật migration 0016. */
  rule_type?: ScoringRule;
  decisions?: Record<string, CaseDecision>;
  deductions?: ContestDeduction[];
}

/** Kết luận của giảng viên: 'meet' = cần gặp sinh viên, 'ok' = không vấn đề. */
export type CaseDecision = 'meet' | 'ok';

export interface ContestDeduction {
  user_id: number;
  problem_id: number;
  percent: number;
}

export interface ContestStanding {
  rank: number;
  user_id: number;
  username: string;
  student_code?: string;
  full_name: string;
  total_score: number;       // Problems solved (ICPC) or Total points (IOI)
  total_penalty_min: number; // Time + penalty (ICPC)
  problem_breakdown: Record<string, ProblemStanding>;
}

// ---------------------------------------------------------------------------
// 6. University Classroom & Assignment Models
// ---------------------------------------------------------------------------
export interface StudentProblemGrade {
  assignment_id: number;
  assignment_title: string;
  problem_id: number;
  problem_code: string;
  status: 'solved' | 'late' | 'unsolved';
  earned_points: number;
  max_points: number;
  is_due: boolean;
}

export interface StudentGrade {
  user_id?: number;
  username?: string; // để giảng viên mở bài làm của sinh viên
  student_code: string;
  full_name: string;
  class_code: string;
  solved_problems: number;
  total_problems: number;
  grade_10: number; // Điểm thang 10 (tất cả bài đã giao)
  due_grade_10?: number; // Điểm thang 10 (các bài đã đến hạn)
  due_total_problems?: number;
  submissions_count: number;
  last_submission_at?: string;
  problem_details?: StudentProblemGrade[];
}

export interface AssignmentProblem {
  problem_id: number;
  code: string;
  slug: string;
  title: string;
  difficulty: string;
  points: number;
  is_solved?: boolean;
  is_late_solved?: boolean;
}

export interface ClassroomAssignment {
  id: number;
  title: string;
  description_md?: string;
  created_at?: string;
  deadline: string;
  problem_count: number;
  allow_late?: boolean;
  late_penalty_pct?: number;
  problems?: AssignmentProblem[];
}

export interface Classroom {
  id: number;
  code: string; // e.g. IT004.O21.1
  name: string; // Hệ thống thông tin & Cơ sở dữ liệu
  semester: string; // HK1-2026
  instructor_name: string;
  is_instructor?: boolean;
  invite_code?: string;
  student_count: number;
  problem_count: number;
  assignments: ClassroomAssignment[];
}

export interface CreateClassInput {
  code: string;
  name: string;
  semester: string;
}

export interface UpdateClassInput {
  name: string;
  semester: string;
}

export interface JoinClassResult {
  success: boolean;
  message: string;
  classroom?: Classroom;
}

export interface CreateAssignmentInput {
  title: string;
  description_md?: string;
  deadline: string;
  allow_late: boolean;
  late_penalty_pct: number;
  problem_ids: number[];
}

// ---------------------------------------------------------------------------
// 7. Submissions & Real-Time SSE Events
// ---------------------------------------------------------------------------
export interface Submission {
  id: number;
  user_id: number;
  username: string;
  problem_id: number;
  problem_code: string;
  problem_title: string;
  contest_id?: number;
  dialect: SqlDialect;
  source_code: string;
  verdict: SubmissionVerdict;
  score: number;
  passed_test_count: number;
  total_test_count: number;
  execution_time_ms?: number;
  created_at: string;
  diff_payload?: ResultSetDiff;
  error_message?: string;
  /** Kỳ thi đang ẩn kết quả: chỉ biết "đã nộp", verdict và điểm là giá trị trống. */
  result_hidden?: boolean;
}

export interface SubmissionProgressEvent {
  submission_id: number;
  verdict: SubmissionVerdict;
  current_dataset: number;
  total_datasets: number;
  score?: number | null;
  message?: string;
  diff?: ResultSetDiff;
  /** Kỳ thi đang ẩn kết quả: sự kiện này chỉ báo "đã nộp". */
  result_hidden?: boolean;
}

// ---------------------------------------------------------------------------
// 8. User Profile & Community Rankings Models (VNOI / LQDOJ Style)
// ---------------------------------------------------------------------------
export interface UserProfile {
  id: number;
  username: string;
  full_name: string;
  student_code?: string;
  organization: string;
  rating: number;
  max_rating: number;
  rank_title: string;
  solved_count: number;
  submission_count: number;
  role: UserRole;
  join_date: string;
  /** Solved problems per difficulty; `*_total` is how many problems of that difficulty exist
   *  on the practice page (absent in mock data). */
  solved_breakdown: {
    easy: number;
    medium: number;
    hard: number;
    easy_total?: number;
    medium_total?: number;
    hard_total?: number;
  };
  /** One entry per topic of the tag catalog, in catalog order. */
  skill_competencies: {
    slug?: string;
    skill: string;
    color_hex?: string;
    solved: number;
    total: number;
    percentage: number;
  }[];
}

export interface RoleAuditEntry {
  id: number;
  target_user_id: number;
  actor_admin_id: number;
  old_role: UserRole;
  new_role: UserRole;
  reason?: string;
  created_at: string;
}

export interface DatasetSummary {
  id: number;
  dataset_name: string;
  is_public: boolean;
  weight_score: number;
}

export interface AffectedProblemCheck {
  slug: string;
  code: string;
  title: string;
  ok: boolean;
  error?: string;
}

export interface EnvironmentSummary {
  id: number;
  slug: string;
  name: string;
  description_md?: string;
  allowed_tables: string[];
  is_bank?: boolean;
  is_custom?: boolean;
  created_by?: number | null;
  dataset_count: number;
  datasets: DatasetSummary[];
  affected_problems?: AffectedProblemCheck[];
}

export interface HiddenPatchInput {
  name: string;
  sql: string;
}

export interface EnvironmentEditorDetail {
  id: number;
  slug: string;
  name: string;
  description_md: string;
  schema_sql: string;
  data_sql: string;
  constraints_sql?: string;
  hidden_patches: HiddenPatchInput[];
  is_bank?: boolean;
  is_custom?: boolean;
  created_by?: number | null;
}

export interface SaveEnvironmentInput {
  slug: string;
  name: string;
  description_md?: string;
  schema_sql: string;
  data_sql: string;
  constraints_sql?: string;
  hidden_patches: HiddenPatchInput[];
}

export interface WrongSolutionItem {
  name: string;
  sql_code: string;
}

export interface EditableProblemSummary {
  id: number;
  code: string;
  slug: string;
  title: string;
  environment_slug: string;
  is_bank?: boolean;
  is_visible: boolean;
  created_by?: number | null;
  difficulty: ProblemDifficulty;
  mode: ProblemMode;
}

export interface ProblemDraftInput {
  code: string;
  slug: string;
  title: string;
  environment_slug: string;
  difficulty: ProblemDifficulty;
  mode: ProblemMode;
  statement_md: string;
  hint_md?: string;
  editorial_md?: string;
  strict_order: boolean;
  float_epsilon: number;
  time_limit_ms: number;
  forbidden_ast_keywords: string[];
  tags: string[];
  solution_sql: string;
  check_query?: string;
  wrong_solutions: WrongSolutionItem[];
  is_visible?: boolean;
}

export interface ProblemEditorDetail {
  id: number;
  code: string;
  slug: string;
  title: string;
  environment_slug: string;
  is_bank?: boolean;
  is_visible?: boolean;
  created_by?: number | null;
  difficulty: ProblemDifficulty;
  mode: ProblemMode;
  statement_md: string;
  hint_md?: string;
  editorial_md?: string;
  strict_order: boolean;
  case_sensitive_cols: boolean;
  float_epsilon: number;
  time_limit_ms: number;
  forbidden_ast_keywords: string[];
  tags: string[];
  solution_sql: string;
  check_query?: string;
  wrong_solutions: WrongSolutionItem[];
}

export interface DatasetVerifyResult {
  dataset_id: number;
  dataset_name: string;
  is_public: boolean;
  row_count: number;
  columns: string[];
  preview: string[][];
  execution_time_ms: number;
}

export interface WrongVerifyResult {
  name: string;
  caught: boolean;
  verdict: string;
  caught_on?: string;
  error?: string;
}

export interface ProblemVerifyResult {
  valid: boolean;
  sandbox_executed: boolean;
  warnings: string[];
  datasets: DatasetVerifyResult[];
  wrong_results: WrongVerifyResult[];
}

export interface ErProblemDraftInput {
  code: string;
  slug: string;
  title: string;
  difficulty: ProblemDifficulty;
  tags: string[];
  statement_md: string;
  key_text: string;
}

export interface ErProblemSummary {
  slug: string;
  code: string;
  title: string;
  difficulty: ProblemDifficulty;
  tags: string[];
  statement_md: string;
  is_bank?: boolean;
}

export interface ErProblemEditorDetail extends ErProblemSummary {
  key_text: string;
}

export interface CreateContestInput {
  title: string;
  slug: string;
  description_md: string;
  rule_type: ScoringRule;
  allowed_dialects: SqlDialect[];
  start_time: string;
  end_time: string;
  freeze_time?: string;
  penalty_minutes: number;
  problem_ids: number[];
  is_freeze_enabled?: boolean;
  freeze_minutes_before_end?: number;
  auto_unfreeze?: boolean;
  privacy_mode?: 'public' | 'password' | 'classroom';
  access_password?: string;
  class_code?: string;
  enable_plagiarism_detection?: boolean;
  hide_verdict?: boolean;
  enable_clarifications?: boolean;
  problem_customizations?: Record<number, { label: string; points: number }>;
}

/** Các trường có thể sửa của một kỳ thi; chỉ gửi những trường được phép sửa ở trạng thái hiện tại. */
export interface UpdateContestInput {
  title?: string;
  description_md?: string;
  rule_type?: ScoringRule;
  allowed_dialects?: SqlDialect[];
  start_time?: string;
  end_time?: string;
  /** Chuỗi rỗng để bỏ đóng băng. */
  freeze_time?: string;
  penalty_minutes?: number;
  problem_ids?: number[];
  problem_customizations?: Record<number, { label: string; points: number }>;
  privacy_mode?: 'public' | 'password' | 'classroom';
  access_password?: string;
  class_code?: string;
  enable_plagiarism_detection?: boolean;
  /** Chỉ đổi được trước giờ bắt đầu. */
  hide_verdict?: boolean;
}

/** Thống kê sau kỳ thi (chỉ ban tổ chức xem). */
export interface ContestVerdictCount {
  verdict: string;
  count: number;
}

export interface ContestProblemStats {
  problem_id: number;
  label: string;
  title: string;
  points: number;
  submissions: number;
  accepted_submissions: number;
  attempted_by: number;
  solvers: number;
  /** 0 đến 1, trên số thí sinh đã đăng ký. */
  solve_rate: number;
  avg_attempts_to_solve: number | null;
  fastest_solve_minutes: number | null;
  median_solve_minutes: number | null;
  verdicts: ContestVerdictCount[];
}

export interface ContestStats {
  contest_slug: string;
  /** UPCOMING, RUNNING, FROZEN hoặc ENDED. */
  status: string;
  participants: number;
  active_participants: number;
  total_submissions: number;
  accepted_submissions: number;
  problems: ContestProblemStats[];
  verdicts: ContestVerdictCount[];
  solved_distribution: { solved: number; students: number }[];
  hardest_label: string | null;
  easiest_label: string | null;
}
