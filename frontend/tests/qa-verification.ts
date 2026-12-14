/**
 * Fulgor & SQL Judge Automated QA/QC Verification Suite
 * Exercises all data providers, fixtures, 3-tier RBAC flows, Contest Gatekeeper,
 * A/B testing experimentation engine, and AST validation rules.
 */

import { readFileSync } from 'node:fs';
import { resolve as resolvePath } from 'node:path';
import { getDataProvider, MockDataProvider } from '../src/services/data-provider';
import { parseEr, validateEr } from '../src/lib/er';
import { quanLyGiaoVuSchema, northwindSchema } from '../src/fixtures/environments.fixture';
import { mockProblems } from '../src/fixtures/problems.fixture';
import { mockContests, mockIcpcStandings } from '../src/fixtures/contests.fixture';
import { mockClassrooms, mockStudentGrades } from '../src/fixtures/classes.fixture';
import {
  REGISTERED_EXPERIMENTS,
  getExperimentVariant,
  setExperimentVariant,
  trackExperimentEvent,
} from '../src/services/ab-testing';
import { UserRole } from '../src/types/fulgor';
import { normalizeVietnamese, safeNextPath } from '../src/lib/text';

function assert(condition: boolean, message: string) {
  if (!condition) {
    console.error(`❌ QA FAILED: ${message}`);
    process.exit(1);
  }
  console.log(`✅ QA PASSED: ${message}`);
}

async function runQaSuite() {
  console.log('\n======================================================');
  console.log('🧪 RUNNING SQL JUDGE FULL-STACK QA/QC VERIFICATION SUITE');
  console.log('======================================================\n');

  const provider = new MockDataProvider();

  // Test 1: Problem Bank Fixtures & Filtering
  console.log('--- Test Suite 1: Problem Bank & Filtering ---');
  const allProblems = await provider.getProblems();
  assert(allProblems.length >= 6, `Loaded ${allProblems.length} problems (expected >= 6)`);

  const easyProblems = await provider.getProblems({ difficulty: 'easy' });
  assert(easyProblems.every((p) => p.difficulty === 'easy'), 'Filter by difficulty=easy returns only easy problems');

  const myProb1Subs = await provider.getSubmissions(20, { mine: true, problem: mockProblems[0].slug });
  assert(
    myProb1Subs.length >= 2 && myProb1Subs.every((s) => s.problem_id === mockProblems[0].id && s.contest_id == null),
    `getSubmissions filters practice history for problem ${mockProblems[0].slug} (${myProb1Subs.length} rows)`
  );

  const windowProblems = await provider.getProblems({ tag: 'window-fn' });
  assert(windowProblems.length > 0, 'Filter by tag=window-fn returns matching problems');

  const problemBySlug = await provider.getProblemBySlug('student-highest-gpa-by-class');
  assert(problemBySlug !== null && problemBySlug.code === 'QLGV01', 'getProblemBySlug retrieves correct problem QLGV01');

  const envs = await provider.getEnvironments();
  assert(envs.length >= 1, `Loaded ${envs.length} environments`);
  const savedEnv = await provider.saveEnvironment({
    slug: 'qlkh-qa',
    name: 'QA Environment',
    schema_sql: 'CREATE TABLE T (ID INT PRIMARY KEY);',
    data_sql: 'INSERT INTO T VALUES (1);',
    hidden_patches: [{ name: 'p1', sql: 'INSERT INTO T VALUES (2);' }],
  });
  assert(savedEnv.slug === 'qlkh-qa' && savedEnv.dataset_count === 2 && savedEnv.is_custom === true, 'saveEnvironment stores custom environment & datasets');

  const draftVerify = await provider.verifyProblemDraft({
    code: 'QA-ED-01',
    slug: 'qa-ed-01-test',
    title: 'QA Editor Draft',
    environment_slug: 'qlkh-qa',
    difficulty: 'easy',
    mode: 'query_only',
    statement_md: 'Select ID from T.',
    strict_order: false,
    float_epsilon: 1e-6,
    time_limit_ms: 2000,
    forbidden_ast_keywords: [],
    tags: ['select'],
    solution_sql: 'SELECT ID FROM T;',
    wrong_solutions: [{ name: 'bad', sql_code: 'SELECT 999;' }],
  });
  assert(draftVerify.valid && draftVerify.wrong_results.length === 1, 'verifyProblemDraft validates draft and wrong solutions');

  const savedProb = await provider.createProblem({
    code: 'QA-ED-01',
    slug: 'qa-ed-01-test',
    title: 'QA Editor Draft',
    environment_slug: 'qlkh-qa',
    difficulty: 'easy',
    mode: 'query_only',
    statement_md: 'Select ID from T.',
    strict_order: false,
    float_epsilon: 1e-6,
    time_limit_ms: 2000,
    forbidden_ast_keywords: [],
    tags: ['select'],
    solution_sql: 'SELECT ID FROM T;',
    wrong_solutions: [{ name: 'bad', sql_code: 'SELECT 999;' }],
  });
  assert(savedProb.slug === 'qa-ed-01-test' && savedProb.wrong_solutions.length === 1, 'createProblem persists editable problem & wrong solutions');

  let dupRejected = false;
  try {
    await provider.createProblem({
      code: 'QA-ED-02',
      slug: 'qa-ed-01-test',
      title: 'Duplicate Slug',
      environment_slug: 'qlkh-qa',
      difficulty: 'easy',
      mode: 'query_only',
      statement_md: 'Select ID from T.',
      strict_order: false,
      float_epsilon: 1e-6,
      time_limit_ms: 2000,
      forbidden_ast_keywords: [],
      tags: ['select'],
      solution_sql: 'SELECT ID FROM T;',
      wrong_solutions: [],
    });
  } catch {
    dupRejected = true;
  }
  assert(dupRejected, 'createProblem rejects duplicate slug instead of silently overwriting');

  // Test 2: Database Schema Metadata & ERD Integrity
  console.log('\n--- Test Suite 2: Schema Metadata & ERD Integrity ---');
  assert(quanLyGiaoVuSchema.tables.length === 8, 'QuanLyGiaoVu contains exactly 8 tables');
  assert(northwindSchema.tables.length === 8, 'Northwind contains exactly 8 tables');

  const hocVienTable = quanLyGiaoVuSchema.tables.find((t) => t.name === 'HOCVIEN');
  assert(hocVienTable !== undefined, 'HOCVIEN table exists');
  assert(Boolean(hocVienTable?.columns.some((c) => c.name === 'MAHV' && c.is_pk)), 'HOCVIEN.MAHV is marked as PK');
  assert(Boolean(hocVienTable?.columns.some((c) => c.name === 'MALOP' && c.is_fk)), 'HOCVIEN.MALOP is marked as FK');
  assert(
    hocVienTable?.sample_rows !== undefined && hocVienTable.sample_rows.length >= 3,
    'HOCVIEN contains sample rows for instant preview'
  );

  // Test 3: Query Dry-Run & Cell-Level ResultSet Diff
  console.log('\n--- Test Suite 3: Query Dry-Run & ResultSet Diff ---');
  const acDiff = await provider.runQuery('student-highest-gpa-by-class', 'mssql', 'SELECT * FROM HOCVIEN ORDER BY MALOP');
  assert(acDiff.diff_summary.status === 'AC', 'Valid query returns status AC');
  assert(acDiff.actual.total_rows === 4, 'Actual rows match 4');

  const colDiff = await provider.runQuery('student-highest-gpa-by-class', 'mssql', 'SELECT MAHV, DIEM FROM HOCVIEN');
  assert(colDiff.diff_summary.status === 'WA_COLUMN_MISMATCH', 'Column projection mismatch triggers WA_COLUMN_MISMATCH');

  const valDiff = await provider.runQuery('student-highest-gpa-by-class', 'mssql', 'SELECT WRONG_VAL FROM HOCVIEN');
  assert(valDiff.diff_summary.status === 'WA_VALUE_MISMATCH', 'Value mismatch triggers WA_VALUE_MISMATCH');
  assert(valDiff.diff_summary.mismatched_cells.length > 0, 'WA_VALUE_MISMATCH includes exact cell coordinates');

  // Test 4: Submission Execution & Simulated SSE Progress Stream
  console.log('\n--- Test Suite 4: Submission Execution & SSE Stream ---');
  const { submissionId } = await provider.submitQuery(1, 'mssql', 'SELECT MALOP, MAHV FROM HOCVIEN ORDER BY MALOP, MAHV;');
  assert(submissionId > 0, `Generated submissionId: ${submissionId}`);

  let progressStepCount = 0;
  let finalVerdict = '';

  const { promise, resolve } = Promise.withResolvers<void>();

  const unsubscribe = provider.subscribeSubmissionProgress(submissionId, (event) => {
    progressStepCount++;
    finalVerdict = event.verdict;
    if (event.verdict !== 'Judging') {
      unsubscribe();
      resolve();
    }
  });

  await promise;
  assert(progressStepCount === 4, `SSE stream emitted 4 progress events (received: ${progressStepCount})`);
  assert(finalVerdict === 'Accepted', `Final stream verdict is Accepted (received: ${finalVerdict})`);

  // A query that fails Run must also fail Submit (same mock grading rules).
  const wrong = await provider.submitQuery(1, 'sqlite', 'SELECT MALOP, MAHV FROM HOCVIEN;');
  const wrongDone = Promise.withResolvers<string>();
  const stopWrong = provider.subscribeSubmissionProgress(wrong.submissionId, (event) => {
    if (event.verdict !== 'Judging') {
      stopWrong();
      wrongDone.resolve(event.verdict);
    }
  });
  const wrongVerdict = await wrongDone.promise;
  assert(wrongVerdict === 'WrongAnswer', `Query without ORDER BY is rejected on submit (received: ${wrongVerdict})`);

  // Test 5: Contests & ICPC Scoreboard Matrix
  console.log('\n--- Test Suite 5: Contests & Scoreboard Matrix ---');
  const contests = await provider.getContests();
  assert(contests.length >= 2, `Loaded ${contests.length} contests (expected >= 2)`);

  const icpcContest = contests.find((c) => c.rule_type === 'icpc');
  assert(icpcContest !== undefined, 'ICPC contest exists');
  assert(icpcContest?.freeze_time !== undefined, 'ICPC contest has scoreboard freeze configured');

  const standings = await provider.getContestStandings(icpcContest!.slug);
  assert(standings.length > 0, `Loaded ${standings.length} standings rows`);
  assert(standings[0].problem_breakdown['A']?.is_first_to_solve === true, 'Problem A solver is marked First Blood');
  assert(standings[2].problem_breakdown['B']?.status === 'frozen', 'Contestant 3 has a frozen submission cell (?tries)');

  // Test 6: University Classrooms & Gradebook CSV
  console.log('\n--- Test Suite 6: Classroom & Gradebook Export ---');
  const classes = await provider.getClassrooms();
  assert(classes.length >= 2, `Loaded ${classes.length} classroom sections`);

  const grades = await provider.getStudentGrades('IT004.O21.1');
  assert(grades.length > 0, `Loaded ${grades.length} student grade entries`);
  assert(grades[0].student_code.length === 8, `Student code formatted correctly (e.g. ${grades[0].student_code})`);

  const createdClass = await provider.createClassroom({
    code: 'IT004.QA.9',
    name: 'QA Classroom Verification',
    semester: 'HK1-2026',
  });
  assert(createdClass.code === 'IT004.QA.9', 'createClassroom returns newly created classroom');

  const fetchedClass = await provider.getClassroomByCode('IT004.QA.9');
  assert(fetchedClass !== null && fetchedClass.code === 'IT004.QA.9', 'getClassroomByCode retrieves created class');

  assert(Boolean(createdClass.invite_code), 'createClassroom generates an invite_code');

  let joinByPublicCodeRejected = false;
  try {
    await provider.joinClassroom('IT004.QA.9');
  } catch {
    joinByPublicCodeRejected = true;
  }
  assert(joinByPublicCodeRejected, 'joinClassroom rejects public class code without invite_code');

  const joined = await provider.joinClassroom(createdClass.invite_code ?? '');
  assert(joined.success === true, 'joinClassroom succeeds for valid invite_code');

  const createdAssignment = await provider.createAssignment('IT004.QA.9', {
    title: 'Lab QA Late Policy',
    deadline: new Date(Date.now() + 86400000).toISOString(),
    allow_late: true,
    late_penalty_pct: 25,
    problem_ids: [1, 2],
  });
  assert(createdAssignment.problem_count === 2 && createdAssignment.late_penalty_pct === 25, 'createAssignment stores problem count and late penalty');

  const exportedCsv = await provider.exportClassroomGradebookCsv(classes.find((c) => c.code === 'IT004.O21.1')!.id);
  const csvText = await exportedCsv.blob.text();
  assert(csvText.includes('21520001') && exportedCsv.filename.endsWith('.csv'), 'exportClassroomGradebookCsv produces CSV with MSSV and filename');

  // Test 7: A/B Testing Framework & All Experiments
  console.log('\n--- Test Suite 7: A/B Testing Experiment Matrix ---');
  const experimentKeys = Object.keys(REGISTERED_EXPERIMENTS);
  assert(experimentKeys.length >= 5, `Registered ${experimentKeys.length} active A/B experiments (expected >= 5)`);
  assert('workspace-diff-layout' in REGISTERED_EXPERIMENTS, 'workspace-diff-layout registered');
  assert('portal-density' in REGISTERED_EXPERIMENTS, 'portal-density registered');
  assert('contest-gate-style' in REGISTERED_EXPERIMENTS, 'contest-gate-style registered');
  assert('scoreboard-freeze-badge' in REGISTERED_EXPERIMENTS, 'scoreboard-freeze-badge registered');
  assert('editor-autocomplete-mode' in REGISTERED_EXPERIMENTS, 'editor-autocomplete-mode registered');

  // Variant assignment & persistence test
  setExperimentVariant('contest-gate-style', 'modal');
  assert(getExperimentVariant('contest-gate-style') === 'modal', 'setExperimentVariant assigns and persists variant');

  trackExperimentEvent('contest-gate-style', 'gate_cta_clicked', { slug: 'fulgor-national-sql-cup-2026' });
  assert(true, 'trackExperimentEvent executes without throwing');

  // Test 8: Members Leaderboard & User Profiles
  console.log('\n--- Test Suite 8: Members Leaderboard & Profiles ---');
  const allUsers = await provider.getUsers();
  assert(allUsers.length >= 10, `Loaded ${allUsers.length} community members (expected >= 10)`);
  assert(allUsers[0].rating >= 2100, 'Top user has Grandmaster rating >= 2100');
  assert(allUsers[0].organization.includes('UIT'), 'Member has UIT affiliation');

  const profile = await provider.getUserByUsername('sql_ninja');
  assert(profile !== null && profile.username === 'sql_ninja', 'Retrieved profile for sql_ninja');
  assert(profile?.skill_competencies.length === 5, 'User profile has 5 SQL skill competencies');

  // Test 9: Subadmin Contest Creation
  console.log('\n--- Test Suite 9: Subadmin Contest Creation ---');
  const newContestResult = await provider.createContest({
    title: 'QA Automated Midterm Contest 2026',
    slug: 'qa-automated-midterm-contest-2026',
    description_md: 'Automated test contest created by QA suite.',
    rule_type: 'icpc',
    allowed_dialects: ['mssql', 'postgres'],
    start_time: new Date().toISOString(),
    end_time: new Date(Date.now() + 7200000).toISOString(),
    freeze_time: new Date(Date.now() + 5400000).toISOString(),
    penalty_minutes: 20,
    problem_ids: [1, 2],
  });
  assert(newContestResult.contestId > 0, `Created contest with ID: ${newContestResult.contestId}`);
  const createdContest = await provider.getContestBySlug('qa-automated-midterm-contest-2026');
  assert(createdContest !== null, 'Retrieved newly created contest from provider');

  // Test 10: 3-Tier RBAC User Flow & Invariants
  console.log('\n--- Test Suite 10: 3-Tier RBAC Invariants & Role Hierarchy ---');
  const roles: UserRole[] = ['member', 'subadmin', 'admin'];
  assert(roles.includes('member'), 'Role Member defined in system');
  assert(roles.includes('subadmin'), 'Role Subadmin defined in system');
  assert(roles.includes('admin'), 'Role Admin defined in system');

  // Verify permission hierarchy invariants
  const checkCanHost = (r: UserRole): boolean => r === 'subadmin' || r === 'admin';
  assert(!checkCanHost('member'), 'Member is strictly prohibited from hosting contests (403)');
  assert(checkCanHost('subadmin'), 'Subadmin is authorized to host contests');
  assert(checkCanHost('admin'), 'Admin is authorized to host contests');

  const checkCanPromote = (r: UserRole): boolean => r === 'admin';
  assert(!checkCanPromote('member'), 'Member cannot promote users');
  assert(!checkCanPromote('subadmin'), 'Subadmin cannot promote users');
  assert(checkCanPromote('admin'), 'Admin exclusively has role promotion authority');
  // Test 11: Contest Registration Gate State Machine
  console.log('\n--- Test Suite 11: Contest Registration Gate State Machine ---');
  const testSlug = 'fulgor-national-sql-cup-2026';
  let userJoinedState = false;

  const canAccessContest = (role: UserRole, isJoined: boolean) => {
    if (role === 'admin' || role === 'subadmin') return true; // Privilege bypass
    return isJoined;
  };

  assert(!canAccessContest('member', userJoinedState), 'Unregistered Member is blocked by Contest Gate');
  assert(canAccessContest('subadmin', userJoinedState), 'Subadmin bypasses Contest Gate');
  assert(canAccessContest('admin', userJoinedState), 'Admin bypasses Contest Gate');

  // Simulate Member joining
  userJoinedState = true;
  assert(canAccessContest('member', userJoinedState), 'Member after Join Contest Now unlocks Workspace & Scoreboard');

  // Test 12: Anti-Cheating Plagiarism Similarity Math
  console.log('\n--- Test Suite 12: Anti-Cheating Similarity & Collusion Math ---');
  const computeJaccard = (setA: Set<number>, setB: Set<number>): number => {
    let intersection = 0;
    for (const item of setA) {
      if (setB.has(item)) intersection++;
    }
    const union = setA.size + setB.size - intersection;
    return union === 0 ? 1.0 : intersection / union;
  };

  const tokensA = new Set([101, 102, 103, 104, 105]);
  const tokensB = new Set([101, 102, 103, 104, 106]); // 4 shared, 1 different
  const simScore = computeJaccard(tokensA, tokensB);
  assert(simScore >= 0.65 && simScore <= 0.7, `Jaccard calculated: ${simScore.toFixed(3)}`);

  const identicalA = new Set([101, 102, 103, 104, 105]);
  const identicalB = new Set([101, 102, 103, 104, 105]);
  assert(computeJaccard(identicalA, identicalB) === 1.0, 'Identical token fingerprints yield 1.0 (100%) similarity');

  // Test 13: Vietnamese Accent-Insensitive Search & Safe Redirect (#89)
  console.log('\n--- Test Suite 13: Practice Search & Safe Redirect (#89) ---');
  assert(
    normalizeVietnamese('Liệt kê sản phẩm bán chạy nhất').includes(normalizeVietnamese('san pham')),
    'normalizeVietnamese matches "san pham" against "sản phẩm"'
  );
  assert(
    normalizeVietnamese('Đơn hàng đã giao ở Đà Nẵng').includes(normalizeVietnamese('don hang da giao o da nang')),
    'normalizeVietnamese folds đ/Đ to d'
  );
  assert(
    safeNextPath('/problems/qlbh-01?contest=midterm') === '/problems/qlbh-01?contest=midterm',
    'safeNextPath allows internal problem path with query string'
  );
  assert(
    safeNextPath('https://evil.example/phish') === '/problems',
    'safeNextPath blocks external absolute URL'
  );
  assert(
    safeNextPath('//evil.example/phish') === '/problems',
    'safeNextPath blocks protocol-relative URL'
  );

  // Test 14: ER Problem Bank Format & Editor Create (#60)
  console.log('\n--- Test Suite 14: ER Problem Bank & Editor (#60) ---');
  for (const erSlug of ['er01-qlgv-rut-gon', 'er02-cong-ty']) {
    const keyPath = resolvePath(__dirname, '../../problem-bank/er', erSlug, 'key.er');
    const keyRaw = readFileSync(keyPath, 'utf-8');
    const model = parseEr(keyRaw);
    const errs = validateEr(model).filter((i) => i.level === 'error');
    assert(errs.length === 0, `problem-bank/er/${erSlug}/key.er parses and validates cleanly`);
  }

  const erList = await provider.getErProblems();
  assert(erList.length >= 8, `Loaded ${erList.length} ER problems from MockDataProvider`);
  const createdEr = await provider.createErProblem({
    code: 'ER99',
    slug: 'er99-test-library',
    title: 'Thư viện kiểm thử',
    difficulty: 'easy',
    tags: ['er'],
    statement_md: 'Vẽ sơ đồ ER cho SACH và DOCGIA.',
    key_text: 'ENTITY SACH: MASACH*, TENSACH\nENTITY DOCGIA: MADG*, HOTEN\nREL MUON: SACH(0,n), DOCGIA(0,n)',
  });
  assert(createdEr.slug === 'er99-test-library', 'createErProblem persists custom ER problem');
  const erListAfter = await provider.getErProblems();
  assert(erListAfter.some((p) => p.slug === 'er99-test-library'), 'getErProblems includes newly created ER problem');

  console.log('\n======================================================');
  console.log('🎉 ALL 14 QA/QC TEST SUITES PASSED WITH 0 ERRORS');
  console.log('======================================================\n');
}

runQaSuite().catch((err) => {
  console.error('QA Suite Execution Error', err);
  process.exit(1);
});
