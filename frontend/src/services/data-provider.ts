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
  Classroom,
  StudentGrade,
  Submission,
  SubmissionProgressEvent,
  SubmissionVerdict,
  UserProfile,
  CreateContestInput,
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

export interface DataProvider {
  getProblems(filters?: {
    difficulty?: string;
    dialect?: string;
    tag?: string;
    search?: string;
    solvedOnly?: boolean;
  }): Promise<Problem[]>;

  getProblemBySlug(slug: string): Promise<Problem | null>;

  getSchemaMetadata(environmentSlug: string): Promise<SchemaMetadata | null>;

  runQuery(slug: string, dialect: SqlDialect, sql: string): Promise<ResultSetDiff>;

  submitQuery(problemId: number, dialect: SqlDialect, sql: string): Promise<{ submissionId: number }>;

  subscribeSubmissionProgress(
    submissionId: number,
    onProgress: (event: SubmissionProgressEvent) => void
  ): () => void;

  getContests(): Promise<Contest[]>;

  getContestBySlug(slug: string): Promise<Contest | null>;

  getContestStandings(slug: string): Promise<ContestStanding[]>;

  subscribeContestStandings(
    slug: string,
    onUpdate: (standings: ContestStanding[]) => void
  ): () => void;

  getClassrooms(): Promise<Classroom[]>;

  getStudentGrades(classCode: string): Promise<StudentGrade[]>;

  getSubmissions(limit?: number): Promise<Submission[]>;

  getUsers(search?: string): Promise<UserProfile[]>;

  getUserByUsername(username: string): Promise<UserProfile | null>;

  createContest(input: CreateContestInput): Promise<{ contestId: number; slug: string }>;
}
// ---------------------------------------------------------------------------
// 1. Mock Data Provider (Deterministic In-Memory Grader & Simulator)
// ---------------------------------------------------------------------------
export class MockDataProvider implements DataProvider {
  private submissionsHistory: Submission[] = [...mockSubmissions];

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

  async runQuery(_slug: string, _dialect: SqlDialect, sql: string): Promise<ResultSetDiff> {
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

  async submitQuery(problemId: number, dialect: SqlDialect, sql: string): Promise<{ submissionId: number }> {
    await sleep(120);
    const submissionId = Math.floor(10000 + Math.random() * 90000);
    const prob = mockProblems.find((p) => p.id === problemId) ?? mockProblems[0];

    this.submissionsHistory.unshift({
      id: submissionId,
      user_id: 1001,
      username: 'sql_ninja',
      problem_id: problemId,
      problem_code: prob.code,
      problem_title: prob.title,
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
          { delay: 1000, current: 2, total: 4, verdict: 'WrongAnswer', diff: finalDiff },
        ];

    const timeouts = timeline.map((step) =>
      setTimeout(() => {
        if (!cancelled) {
          onProgress({
            submission_id: submissionId,
            verdict: step.verdict,
            current_dataset: step.current,
            total_datasets: step.total,
            diff: step.diff,
          });

          // Update local history
          const sub = this.submissionsHistory.find((s) => s.id === submissionId);
          if (sub) {
            const done = step.verdict !== 'Judging';
            const passed = step.verdict === 'Accepted' ? step.total : step.current - 1;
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
    return mockContests.find((c) => c.slug === slug) ?? null;
  }

  async getContestStandings(_slug: string): Promise<ContestStanding[]> {
    await sleep(60);
    return mockIcpcStandings;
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

  async getStudentGrades(classCode: string): Promise<StudentGrade[]> {
    await sleep(60);
    return mockStudentGrades.filter((g) => g.class_code === classCode);
  }

  async getSubmissions(limit = 20): Promise<Submission[]> {
    await sleep(50);
    return this.submissionsHistory.slice(0, limit);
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
}

// ---------------------------------------------------------------------------
// 2. Production Axum API Data Provider (Targeting fulgor-server :8080)
// ---------------------------------------------------------------------------
export class AxumApiDataProvider implements DataProvider {
  private baseUrl: string;

  constructor(baseUrl = process.env.NEXT_PUBLIC_AXUM_URL || 'http://localhost:8080') {
    this.baseUrl = baseUrl.replace(/\/$/, '');
  }

  async getProblems(filters?: {
    difficulty?: string;
    dialect?: string;
    tag?: string;
    search?: string;
    solvedOnly?: boolean;
  }): Promise<Problem[]> {
    const params = new URLSearchParams();
    if (filters?.difficulty) params.set('difficulty', filters.difficulty);
    if (filters?.dialect) params.set('dialect', filters.dialect);
    if (filters?.tag) params.set('tag', filters.tag);
    if (filters?.search) params.set('search', filters.search);

    const res = await fetch(`${this.baseUrl}/api/v1/problems?${params.toString()}`);
    if (!res.ok) throw new Error(`Failed to fetch problems: ${res.statusText}`);
    return res.json();
  }

  async getProblemBySlug(slug: string): Promise<Problem | null> {
    const res = await fetch(`${this.baseUrl}/api/v1/problems/${slug}`);
    if (!res.ok) return null;
    return res.json();
  }

  async getSchemaMetadata(environmentSlug: string): Promise<SchemaMetadata | null> {
    const res = await fetch(`${this.baseUrl}/api/v1/environments/${environmentSlug}/schema`);
    if (!res.ok) return null;
    return res.json();
  }

  async runQuery(slug: string, dialect: SqlDialect, sql: string): Promise<ResultSetDiff> {
    const res = await fetch(`${this.baseUrl}/api/v1/problems/${slug}/run`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ dialect, source_code: sql }),
    });
    if (!res.ok) throw new Error(`Dry run failed: ${res.statusText}`);
    return res.json();
  }

  async submitQuery(problemId: number, dialect: SqlDialect, sql: string): Promise<{ submissionId: number }> {
    const res = await fetch(`${this.baseUrl}/api/v1/submissions`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ problem_id: problemId, dialect, source_code: sql }),
    });
    if (!res.ok) throw new Error(`Submission failed: ${res.statusText}`);
    const data = await res.json();
    return { submissionId: data.submission_id };
  }

  subscribeSubmissionProgress(
    submissionId: number,
    onProgress: (event: SubmissionProgressEvent) => void
  ): () => void {
    if (typeof window === 'undefined') return () => {};
    const es = new EventSource(`${this.baseUrl}/api/v1/submissions/${submissionId}/stream`);

    es.onmessage = (e) => {
      try {
        const parsed = JSON.parse(e.data);
        onProgress(parsed);
      } catch (err) {
        console.error('SSE parsing error', err);
      }
    };

    es.onerror = () => {
      es.close();
    };

    return () => es.close();
  }

  async getContests(): Promise<Contest[]> {
    const res = await fetch(`${this.baseUrl}/api/v1/contests`);
    if (!res.ok) throw new Error('Failed to fetch contests');
    return res.json();
  }

  async getContestBySlug(slug: string): Promise<Contest | null> {
    const res = await fetch(`${this.baseUrl}/api/v1/contests/${slug}`);
    if (!res.ok) return null;
    return res.json();
  }

  async getContestStandings(slug: string): Promise<ContestStanding[]> {
    const res = await fetch(`${this.baseUrl}/api/v1/contests/${slug}/standings`);
    if (!res.ok) throw new Error('Failed to fetch standings');
    return res.json();
  }

  subscribeContestStandings(
    slug: string,
    onUpdate: (standings: ContestStanding[]) => void
  ): () => void {
    if (typeof window === 'undefined') return () => {};
    const es = new EventSource(`${this.baseUrl}/api/v1/contests/${slug}/stream`);

    es.onmessage = (e) => {
      try {
        const parsed = JSON.parse(e.data);
        if (Array.isArray(parsed)) onUpdate(parsed);
      } catch (err) {
        console.error('Contest SSE parsing error', err);
      }
    };

    return () => es.close();
  }

  async getClassrooms(): Promise<Classroom[]> {
    const res = await fetch(`${this.baseUrl}/api/v1/classes`);
    if (!res.ok) throw new Error('Failed to fetch classes');
    return res.json();
  }

  async getStudentGrades(classCode: string): Promise<StudentGrade[]> {
    const res = await fetch(`${this.baseUrl}/api/v1/classes/${classCode}/grades`);
    if (!res.ok) throw new Error('Failed to fetch grades');
    return res.json();
  }

  async getSubmissions(limit = 20): Promise<Submission[]> {
    const res = await fetch(`${this.baseUrl}/api/v1/submissions?limit=${limit}`);
    if (!res.ok) throw new Error('Failed to fetch submissions');
    return res.json();
  }

  async getUsers(search?: string): Promise<UserProfile[]> {
    const params = search ? `?search=${encodeURIComponent(search)}` : '';
    const res = await fetch(`${this.baseUrl}/api/v1/users${params}`);
    if (!res.ok) throw new Error('Failed to fetch users');
    return res.json();
  }

  async getUserByUsername(username: string): Promise<UserProfile | null> {
    const res = await fetch(`${this.baseUrl}/api/v1/users/${username}`);
    if (!res.ok) return null;
    return res.json();
  }

  async createContest(input: CreateContestInput): Promise<{ contestId: number; slug: string }> {
    const res = await fetch(`${this.baseUrl}/api/v1/contests`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(input),
    });
    if (!res.ok) throw new Error('Failed to create contest');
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
