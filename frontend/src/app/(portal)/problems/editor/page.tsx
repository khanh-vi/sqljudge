'use client';

import * as React from 'react';
import Link from 'next/link';
import { useSearchParams } from 'next/navigation';
import {
  CheckCircle2,
  Database,
  Diamond,
  Eye,
  EyeOff,
  FileCode2,
  Lock,
  Pencil,
  Play,
  Plus,
  Save,
  Trash2,
  XCircle,
} from 'lucide-react';
import type {
  AffectedProblemCheck,
  EditableProblemSummary,
  EnvironmentSummary,
  HiddenPatchInput,
  ProblemDifficulty,
  ProblemDraftInput,
  ProblemMode,
  ProblemVerifyResult,
  Tag,
  WrongSolutionItem,
} from '@/types/fulgor';
import { getDataProvider } from '@/services/data-provider';
import { isOrganizer, slugify, useAuthSession, useRole } from '@/lib/ui';
import { Empty, Loading, PageIcon } from '@/components/ui-kit';
import { ErProblemEditor } from '@/components/ErProblemEditor';
import { useScrollIntoView } from '@/lib/useScrollIntoView';

function buildProblemToml(d: ProblemDraftInput): string {
  const esc = (s: string) => s.replace(/\\/g, '\\\\').replace(/"/g, '\\"');
  const tags = d.tags.map((t) => `"${esc(t)}"`).join(', ');
  const forbidden = d.forbidden_ast_keywords.map((k) => `"${esc(k)}"`).join(', ');
  const lines = [
    `code = "${esc(d.code)}"`,
    `title = "${esc(d.title)}"`,
    `environment = "${esc(d.environment_slug)}"`,
    `difficulty = "${d.difficulty}"`,
    `mode = "${d.mode === 'dml_mutation' ? 'dml' : 'query'}"`,
    `tags = [${tags}]`,
    '',
    '[judge]',
    `order = "${d.strict_order ? 'exact' : 'any'}"`,
    'column_names = "ignore"',
    `float_epsilon = ${d.float_epsilon}`,
    `time_limit_ms = ${d.time_limit_ms}`,
  ];
  if (d.mode === 'dml_mutation' && d.check_query?.trim()) {
    lines.push(`check_query = "${esc(d.check_query.trim())}"`);
  }
  lines.push(`forbidden = [${forbidden}]`);
  return lines.join('\n');
}

export default function ProblemEditorPage() {
  return (
    <div className="container wide">
      <React.Suspense fallback={<Loading />}>
        <ProblemEditorInner />
      </React.Suspense>
    </div>
  );
}

function ProblemEditorInner() {
  const provider = getDataProvider();
  const searchParams = useSearchParams();
  const initialSlug = searchParams.get('slug') ?? '';
  const role = useRole();
  const session = useAuthSession();
  const sessionUserId = session?.user.id ?? null;

  const [tab, setTab] = React.useState<'problem' | 'er' | 'env'>('problem');
  const [environments, setEnvironments] = React.useState<EnvironmentSummary[]>([]);
  const [problems, setProblems] = React.useState<EditableProblemSummary[]>([]);
  const [catalogTags, setCatalogTags] = React.useState<Tag[]>([]);
  const [loadingInit, setLoadingInit] = React.useState(true);
  const [initError, setInitError] = React.useState<string | null>(null);

  // Problem editor state
  const [editingSlug, setEditingSlug] = React.useState<string | null>(null);
  const [editingIsBank, setEditingIsBank] = React.useState(false);
  const [isVisible, setIsVisible] = React.useState(false);
  const [code, setCode] = React.useState('');
  const [slug, setSlug] = React.useState('');
  const [slugTouched, setSlugTouched] = React.useState(false);
  const [title, setTitle] = React.useState('');
  const [environmentSlug, setEnvironmentSlug] = React.useState('');
  const [difficulty, setDifficulty] = React.useState<ProblemDifficulty>('easy');
  const [mode, setMode] = React.useState<ProblemMode>('query_only');
  const [tags, setTags] = React.useState<string[]>(['select']);
  const [strictOrder, setStrictOrder] = React.useState(false);
  const [floatEpsilon, setFloatEpsilon] = React.useState(1e-6);
  const [timeLimitMs, setTimeLimitMs] = React.useState(2000);
  const [forbiddenText, setForbiddenText] = React.useState('');
  const [statementMd, setStatementMd] = React.useState('');
  const [hintMd, setHintMd] = React.useState('');
  const [editorialMd, setEditorialMd] = React.useState('');
  const [solutionSql, setSolutionSql] = React.useState('');
  const [checkQuery, setCheckQuery] = React.useState('');
  const [wrongSolutions, setWrongSolutions] = React.useState<WrongSolutionItem[]>([
    { name: 'sai-dieu-kien', sql_code: '' },
  ]);

  const [verifying, setVerifying] = React.useState(false);
  const [verifyResult, setVerifyResult] = React.useState<ProblemVerifyResult | null>(null);
  const [saving, setSaving] = React.useState(false);
  const [togglingVisibility, setTogglingVisibility] = React.useState(false);
  // fromVerify marks the verification verdict, so it can be cleared once the draft changes (#72).
  const [statusMsg, setStatusMsg] = React.useState<{ ok: boolean; text: React.ReactNode; fromVerify?: boolean } | null>(null);
  const statusRef = useScrollIntoView<HTMLDivElement>(statusMsg);
  const [showToml, setShowToml] = React.useState(false);

  // Environment editor state
  const [editingEnvSlug, setEditingEnvSlug] = React.useState<string | null>(null);
  const [loadingEnvEdit, setLoadingEnvEdit] = React.useState(false);
  const [envAffectedProblems, setEnvAffectedProblems] = React.useState<AffectedProblemCheck[]>([]);
  const [envSlug, setEnvSlug] = React.useState('');
  const [envName, setEnvName] = React.useState('');
  const [envDesc, setEnvDesc] = React.useState('');
  const [schemaSql, setSchemaSql] = React.useState(
    'CREATE TABLE SANPHAM (\n  MASP CHAR(4) PRIMARY KEY,\n  TENSP VARCHAR(40),\n  GIA MONEY\n);'
  );
  const [dataSql, setDataSql] = React.useState(
    "INSERT INTO SANPHAM (MASP, TENSP, GIA) VALUES ('SP01', 'But bi', 5000), ('SP02', 'Vo 100 trang', 12000);"
  );
  const [constraintsSql, setConstraintsSql] = React.useState('');
  const [hiddenPatches, setHiddenPatches] = React.useState<HiddenPatchInput[]>([
    { name: '01-du-lieu-bien', sql: "INSERT INTO SANPHAM (MASP, TENSP, GIA) VALUES ('SP03', 'Thuoc ke', 10000);" },
  ]);
  const [savingEnv, setSavingEnv] = React.useState(false);
  const [envMsg, setEnvMsg] = React.useState<{ ok: boolean; text: string } | null>(null);

  const loadProblemIntoForm = React.useCallback(
    async (targetSlug: string) => {
      if (!targetSlug) {
        setEditingSlug(null);
        setEditingIsBank(false);
        setIsVisible(false);
        setCode('');
        setSlug('');
        setSlugTouched(false);
        setTitle('');
        setDifficulty('easy');
        setMode('query_only');
        setTags(['select']);
        setStrictOrder(false);
        setFloatEpsilon(1e-6);
        setTimeLimitMs(2000);
        setForbiddenText('');
        setStatementMd('');
        setHintMd('');
        setEditorialMd('');
        setSolutionSql('');
        setCheckQuery('');
        setWrongSolutions([{ name: 'sai-dieu-kien', sql_code: '' }]);
        setVerifyResult(null);
        setStatusMsg(null);
        return;
      }

      setStatusMsg(null);
      setVerifyResult(null);
      try {
        const detail = await provider.getProblemForEditor(targetSlug);
        if (!detail) {
          setStatusMsg({ ok: false, text: `Không tìm thấy đề "${targetSlug}".` });
          return;
        }
        setEditingSlug(detail.slug);
        setEditingIsBank(Boolean(detail.is_bank));
        setIsVisible(Boolean(detail.is_visible));
        setCode(detail.code);
        setSlug(detail.slug);
        setSlugTouched(true);
        setTitle(detail.title);
        setEnvironmentSlug(detail.environment_slug);
        setDifficulty(detail.difficulty);
        setMode(detail.mode);
        setTags(detail.tags.map((t) => (t === 'date-time' ? 'date' : t)));
        setStrictOrder(detail.strict_order);
        setFloatEpsilon(detail.float_epsilon);
        setTimeLimitMs(detail.time_limit_ms);
        setForbiddenText(detail.forbidden_ast_keywords.join(', '));
        setStatementMd(detail.statement_md);
        setHintMd(detail.hint_md ?? '');
        setEditorialMd(detail.editorial_md ?? '');
        setSolutionSql(detail.solution_sql);
        setCheckQuery(detail.check_query ?? '');
        setWrongSolutions(
          detail.wrong_solutions.length > 0
            ? detail.wrong_solutions
            : [{ name: 'sai-dieu-kien', sql_code: '' }]
        );
      } catch (err) {
        setStatusMsg({
          ok: false,
          text: err instanceof Error ? err.message : 'Không tải được dữ liệu đề.',
        });
      }
    },
    [provider]
  );

  React.useEffect(() => {
    if (role === null) return;
    if (!isOrganizer(role)) {
      setLoadingInit(false);
      return;
    }
    let alive = true;
    setLoadingInit(true);
    setInitError(null);
    Promise.all([
      provider.getEnvironments(),
      provider.getEditableProblems(),
      provider.getTags(),
    ])
      .then(async ([envs, probs, tagsData]) => {
        if (!alive) return;
        setEnvironments(envs);
        setProblems(probs);
        setCatalogTags(tagsData);
        const customEnvs = envs.filter((e) => Boolean(e.is_custom));
        if (customEnvs.length > 0) {
          setEnvironmentSlug((prev) =>
            customEnvs.some((e) => e.slug === prev) ? prev : customEnvs[0].slug
          );
        }
        if (initialSlug) {
          await loadProblemIntoForm(initialSlug);
        }
      })
      .catch((err) => {
        if (alive) {
          setInitError(err instanceof Error ? err.message : 'Không tải được dữ liệu khởi tạo.');
        }
      })
      .finally(() => {
        if (alive) setLoadingInit(false);
      });

    return () => {
      alive = false;
    };
  }, [provider, role, sessionUserId, initialSlug, loadProblemIntoForm]);

  // Clear stale verification output whenever grading-relevant fields change (#72).
  React.useEffect(() => {
    setVerifyResult(null);
    setStatusMsg((prev) => (prev?.fromVerify ? null : prev));
  }, [
    environmentSlug,
    mode,
    strictOrder,
    floatEpsilon,
    timeLimitMs,
    forbiddenText,
    solutionSql,
    checkQuery,
    wrongSolutions,
  ]);

  React.useEffect(() => {
    if (editingSlug) return;
    const customEnvs = environments.filter((e) => Boolean(e.is_custom));
    if (environmentSlug && customEnvs.some((e) => e.slug === environmentSlug)) return;
    const next = customEnvs[0]?.slug ?? '';
    if (next !== environmentSlug) {
      setEnvironmentSlug(next);
    }
  }, [editingSlug, environments, environmentSlug]);

  if (role === null) {
    return <Loading />;
  }

  if (!isOrganizer(role)) {
    return (
      <div className="container narrow">
        <div className="card">
          <Empty icon={<Lock />} title="Chỉ giáo viên và quản trị viên được soạn đề">
            <Link href="/problems">Quay lại trang Luyện tập →</Link>
          </Empty>
        </div>
      </div>
    );
  }

  const buildDraftPayload = (): ProblemDraftInput => ({
    code: code.trim(),
    slug: slug.trim(),
    title: title.trim(),
    environment_slug: environmentSlug,
    difficulty,
    mode,
    statement_md: statementMd.trim(),
    hint_md: hintMd.trim() || undefined,
    editorial_md: editorialMd.trim() || undefined,
    strict_order: strictOrder,
    float_epsilon: Number(floatEpsilon),
    time_limit_ms: Number(timeLimitMs),
    forbidden_ast_keywords: forbiddenText
      .split(',')
      .map((s) => s.trim().toUpperCase())
      .filter(Boolean),
    tags,
    solution_sql: solutionSql.trim(),
    check_query: mode === 'dml_mutation' ? checkQuery.trim() : undefined,
    wrong_solutions: wrongSolutions
      .filter((w) => w.name.trim() && w.sql_code.trim())
      .map((w) => ({ name: w.name.trim(), sql_code: w.sql_code.trim() })),
    is_visible: isVisible,
  });

  const findHalfEmptyWrongSolution = (): number =>
    wrongSolutions.findIndex(
      (w) => Boolean(w.name.trim()) !== Boolean(w.sql_code.trim())
    );

  const handleVerify = async () => {
    if (!environmentSlug) {
      setStatusMsg({ ok: false, text: 'Vui lòng tạo và chọn một môi trường CSDL tùy chỉnh trước.' });
      return;
    }
    const halfIdx = findHalfEmptyWrongSolution();
    if (halfIdx >= 0) {
      setStatusMsg({
        ok: false,
        text: `Bài sai mẫu #${halfIdx + 1} cần nhập đủ cả tên và câu SQL (hoặc bấm nút xoá dòng trống).`,
      });
      return;
    }
    setVerifying(true);
    setStatusMsg(null);
    setVerifyResult(null);
    try {
      const payload = buildDraftPayload();
      const res = await provider.verifyProblemDraft(payload);
      setVerifyResult(res);
      setStatusMsg({
        fromVerify: true,
        ok: res.valid,
        text: res.valid
          ? res.sandbox_executed
            ? 'Lời giải mẫu chạy đúng trên mọi bộ dữ liệu và bắt được toàn bộ bài sai mẫu.'
            : 'Kiểm tra cú pháp & AST hợp lệ.'
          : 'Có bài sai mẫu chưa bị bắt, bị lỗi cú pháp hoặc có cảnh báo cần xem lại phía dưới.',
      });
    } catch (err) {
      setStatusMsg({
        fromVerify: true,
        ok: false,
        text: err instanceof Error ? err.message : 'Kiểm tra đề thất bại.',
      });
    } finally {
      setVerifying(false);
    }
  };

  const handleSaveProblem = async (e: React.FormEvent) => {
    e.preventDefault();
    if (editingIsBank) {
      setStatusMsg({
        ok: false,
        text: 'Đề thuộc ngân hàng đề (problem-bank/) không thể chỉnh sửa hoặc ghi đè từ giao diện web.',
      });
      return;
    }
    if (!environmentSlug) {
      setStatusMsg({ ok: false, text: 'Vui lòng tạo và chọn một môi trường CSDL tùy chỉnh trước.' });
      return;
    }
    const halfIdx = findHalfEmptyWrongSolution();
    if (halfIdx >= 0) {
      setStatusMsg({
        ok: false,
        text: `Bài sai mẫu #${halfIdx + 1} cần nhập đủ cả tên và câu SQL (hoặc bấm nút xoá dòng trống).`,
      });
      return;
    }
    setSaving(true);
    setStatusMsg(null);
    try {
      const payload = buildDraftPayload();
      const saved = editingSlug
        ? await provider.updateProblem(editingSlug, payload)
        : await provider.createProblem(payload);
      setEditingSlug(saved.slug);
      setIsVisible(Boolean(saved.is_visible));
      setProblems(await provider.getEditableProblems());
      setStatusMsg({
        ok: true,
        text: (
          <>
            Đã lưu đề <strong>{saved.code} – {saved.title}</strong> (
            {saved.is_visible ? 'Công khai' : 'Nháp'}){' · '}
            <Link href={`/problems/${encodeURIComponent(saved.slug)}`}>Mở trang làm bài →</Link>
          </>
        ),
      });
    } catch (err) {
      setStatusMsg({
        ok: false,
        text: err instanceof Error ? err.message : 'Lưu đề thất bại.',
      });
    } finally {
      setSaving(false);
    }
  };

  const handleToggleVisibility = async () => {
    if (!editingSlug || editingIsBank) return;
    setTogglingVisibility(true);
    setStatusMsg(null);
    try {
      const next = !isVisible;
      const res = await provider.setProblemVisibility(editingSlug, next);
      setIsVisible(res.is_visible);
      setProblems(await provider.getEditableProblems());
      setStatusMsg({
        ok: true,
        text: res.is_visible
          ? 'Đã công khai đề trên trang Luyện tập.'
          : 'Đã chuyển đề về trạng thái Nháp (sinh viên không thấy ngoài trang Luyện tập).',
      });
    } catch (err) {
      setStatusMsg({
        ok: false,
        text: err instanceof Error ? err.message : 'Không cập nhật được trạng thái hiển thị.',
      });
    } finally {
      setTogglingVisibility(false);
    }
  };

  const resetEnvForm = () => {
    setEditingEnvSlug(null);
    setEnvSlug('');
    setEnvName('');
    setEnvDesc('');
    setSchemaSql(
      'CREATE TABLE SANPHAM (\n  MASP CHAR(4) PRIMARY KEY,\n  TENSP VARCHAR(40),\n  GIA MONEY\n);'
    );
    setDataSql(
      "INSERT INTO SANPHAM (MASP, TENSP, GIA) VALUES ('SP01', 'But bi', 5000), ('SP02', 'Vo 100 trang', 12000);"
    );
    setConstraintsSql('');
    setHiddenPatches([
      {
        name: '01-du-lieu-bien',
        sql: "INSERT INTO SANPHAM (MASP, TENSP, GIA) VALUES ('SP03', 'Thuoc ke', 10000);",
      },
    ]);
    setEnvAffectedProblems([]);
    setEnvMsg(null);
  };

  const handleLoadEnvForEdit = async (targetSlug: string) => {
    setLoadingEnvEdit(true);
    setEnvMsg(null);
    setEnvAffectedProblems([]);
    try {
      const detail = await provider.getEnvironmentForEditor(targetSlug);
      if (!detail) {
        setEnvMsg({ ok: false, text: `Không tìm thấy môi trường "${targetSlug}".` });
        return;
      }
      setEditingEnvSlug(detail.slug);
      setEnvSlug(detail.slug);
      setEnvName(detail.name);
      setEnvDesc(detail.description_md ?? '');
      setSchemaSql(detail.schema_sql);
      setDataSql(detail.data_sql);
      setConstraintsSql(detail.constraints_sql ?? '');
      setHiddenPatches(detail.hidden_patches);
    } catch (err) {
      setEnvMsg({
        ok: false,
        text: err instanceof Error ? err.message : 'Không tải được dữ liệu môi trường.',
      });
    } finally {
      setLoadingEnvEdit(false);
    }
  };

  const handleSaveEnv = async (e: React.FormEvent) => {
    e.preventDefault();
    const badPatchIdx = hiddenPatches.findIndex(
      (h) => Boolean(h.name.trim()) !== Boolean(h.sql.trim())
    );
    if (badPatchIdx >= 0) {
      setEnvMsg({
        ok: false,
        text: `Bản vá ẩn #${badPatchIdx + 1} cần nhập đủ cả tên và câu SQL (hoặc bấm nút xoá dòng trống).`,
      });
      return;
    }
    setSavingEnv(true);
    setEnvMsg(null);
    setEnvAffectedProblems([]);
    try {
      const envInput = {
        slug: envSlug.trim(),
        name: envName.trim(),
        description_md: envDesc.trim(),
        schema_sql: schemaSql,
        data_sql: dataSql,
        constraints_sql: constraintsSql.trim() || undefined,
        hidden_patches: hiddenPatches.filter((h) => h.name.trim() && h.sql.trim()),
      };
      const saved = editingEnvSlug
        ? await provider.updateEnvironment(editingEnvSlug, envInput)
        : await provider.saveEnvironment(envInput);
      const updatedEnvs = await provider.getEnvironments();
      setEnvironments(updatedEnvs);
      setEditingEnvSlug(saved.slug);
      setEnvironmentSlug(saved.slug);
      const affected = saved.affected_problems ?? [];
      setEnvAffectedProblems(affected);
      const brokenCount = affected.filter((p) => !p.ok).length;
      setEnvMsg({
        ok: brokenCount === 0,
        text:
          brokenCount > 0
            ? `Đã cập nhật môi trường "${saved.name}", nhưng có ${brokenCount} đề đang dùng môi trường này bị lỗi kiểm tra lại bên dưới.`
            : `Đã lưu môi trường "${saved.name}" (${saved.dataset_count} bộ dữ liệu) và chọn sẵn cho đề bài.`,
      });
    } catch (err) {
      setEnvMsg({
        ok: false,
        text: err instanceof Error ? err.message : 'Lưu môi trường thất bại.',
      });
    } finally {
      setSavingEnv(false);
    }
  };

  const toggleTag = (t: string) => {
    setTags((prev) => (prev.includes(t) ? prev.filter((x) => x !== t) : [...prev, t]));
  };

  const customEnvironments = environments.filter((e) => Boolean(e.is_custom));
  const editableProblems = problems.filter((p) => !p.is_bank);
  const selectedEnv = environments.find((e) => e.slug === environmentSlug);

  return (
    <>
      <nav className="breadcrumb">
        <Link href="/problems">Luyện tập</Link>
        <span className="sep">/</span>
        <span>Soạn đề &amp; Testcase</span>
      </nav>

      <div className="page-head">
        <div className="title-row">
          <PageIcon tone="violet"><FileCode2 /></PageIcon>
          <div>
            <h1>Trang soạn đề &amp; Testcase (T-SQL)</h1>
            <p className="subtitle">
              Soạn đề theo chuẩn <code>docs/dinh-dang-de.md</code>, chạy lời giải mẫu để sinh đáp án và kiểm tra bài sai mẫu.
            </p>
          </div>
        </div>
        <div className="page-actions" style={{ display: 'flex', gap: '.5rem', flexWrap: 'wrap' }}>
          <button
            type="button"
            className={`btn ${tab === 'problem' ? 'btn-primary' : ''}`}
            onClick={() => setTab('problem')}
          >
            <FileCode2 /> Soạn đề SQL
          </button>
          <button
            type="button"
            className={`btn ${tab === 'er' ? 'btn-primary' : ''}`}
            onClick={() => setTab('er')}
          >
            <Diamond /> Sơ đồ ER
          </button>
          <button
            type="button"
            className={`btn ${tab === 'env' ? 'btn-primary' : ''}`}
            onClick={() => setTab('env')}
          >
            <Database /> Môi trường CSDL ({environments.length})
          </button>
        </div>
      </div>

      {loadingInit && <Loading />}
      {initError && <div className="msg msg-error">{initError}</div>}

      {!loadingInit && !initError && tab === 'er' && <ErProblemEditor />}

      {!loadingInit && !initError && tab === 'problem' && (
        <div className="form">
          <div className="card">
            <div className="card-body" style={{ display: 'flex', gap: '.75rem', alignItems: 'center', flexWrap: 'wrap' }}>
              <label htmlFor="load_existing" style={{ fontWeight: 600 }}>Tải đề để sửa:</label>
              <select
                id="load_existing"
                value={editingSlug ?? ''}
                onChange={(e) => loadProblemIntoForm(e.target.value)}
                style={{ minWidth: 260, flex: 1 }}
              >
                <option value="">-- Tạo đề mới --</option>
                {editableProblems.map((p) => (
                  <option key={p.id} value={p.slug}>
                    {p.code} – {p.title} [{p.is_visible ? 'Công khai' : 'Nháp'}]
                  </option>
                ))}
              </select>
              {editingSlug && (
                <button
                  type="button"
                  className="btn btn-ghost btn-sm"
                  onClick={() => loadProblemIntoForm('')}
                >
                  <Plus /> Tạo đề mới
                </button>
              )}
            </div>
          </div>

          {editingIsBank && (
            <div className="msg msg-error">
              Đề <strong>{editingSlug}</strong> thuộc ngân hàng đề <code>problem-bank/</code> (chỉ xem). Để chỉnh sửa nội dung, hãy cập nhật file hoặc tạo đề mới trong môi trường tùy chỉnh.
            </div>
          )}

          {statusMsg && (
            <div ref={statusRef} role="alert" className={`msg ${statusMsg.ok ? 'msg-success' : 'msg-error'}`}>
              {statusMsg.text}
            </div>
          )}

          <form className="form" onSubmit={handleSaveProblem}>
            <div className="card">
              <div className="card-head">
                <h2>1. Thông tin đề &amp; Môi trường</h2>
                {selectedEnv && (
                  <span className="muted small">
                    {selectedEnv.allowed_tables.length} bảng · {selectedEnv.dataset_count} bộ dữ liệu
                  </span>
                )}
              </div>
              <div className="card-body form">
                <div className="form-row">
                  <div className="field">
                    <label htmlFor="p_code">Mã đề</label>
                    <input
                      id="p_code"
                      className="mono"
                      value={code}
                      maxLength={30}
                      placeholder="QLBH-06"
                      onChange={(e) => {
                        const val = e.target.value;
                        setCode(val);
                        if (!slugTouched && title) setSlug(slugify(`${val}-${title}`));
                      }}
                      required
                    />
                  </div>
                  <div className="field">
                    <label htmlFor="p_title">Tiêu đề đề</label>
                    <input
                      id="p_title"
                      value={title}
                      maxLength={255}
                      placeholder="Khách hàng có tổng trị giá hóa đơn cao nhất"
                      onChange={(e) => {
                        const val = e.target.value;
                        setTitle(val);
                        if (!slugTouched) setSlug(slugify(code ? `${code}-${val}` : val));
                      }}
                      required
                    />
                  </div>
                </div>

                <div className="form-row">
                  <div className="field">
                    <label htmlFor="p_slug">Slug (đường dẫn)</label>
                    <input
                      id="p_slug"
                      className="mono"
                      value={slug}
                      readOnly={Boolean(editingSlug)}
                      onChange={(e) => {
                        setSlugTouched(true);
                        setSlug(slugify(e.target.value));
                      }}
                      placeholder="qlbh-06-khach-hang-cao-nhat"
                      required
                    />
                    <span className="helptext">/problems/{slug || 'slug-de'}</span>
                  </div>
                  <div className="field">
                    <label htmlFor="p_env">Môi trường CSDL</label>
                    <div style={{ display: 'flex', gap: '.5rem' }}>
                      <select
                        id="p_env"
                        value={environmentSlug}
                        onChange={(e) => setEnvironmentSlug(e.target.value)}
                        disabled={editingIsBank}
                        style={{ flex: 1 }}
                        required
                      >
                        <option value="">
                          {customEnvironments.length === 0
                            ? '-- Chưa có môi trường tùy chỉnh --'
                            : '-- Chọn môi trường CSDL --'}
                        </option>
                        {editingIsBank && selectedEnv && !selectedEnv.is_custom && (
                          <option value={selectedEnv.slug}>
                            {selectedEnv.slug} – {selectedEnv.name} (ngân hàng đề)
                          </option>
                        )}
                        {customEnvironments.map((env) => (
                          <option key={env.id} value={env.slug}>
                            {env.slug} – {env.name} ({env.dataset_count} bộ)
                          </option>
                        ))}
                      </select>
                      <button type="button" className="btn btn-sm" onClick={() => setTab('env')}>
                        + Môi trường
                      </button>
                    </div>
                    {!editingIsBank && customEnvironments.length === 0 && (
                      <span className="helptext" style={{ color: 'var(--bad)' }}>
                        Chưa có môi trường CSDL tùy chỉnh (<code>custom_</code>). Môi trường{' '}
                        <code>qlbh</code>, <code>qlgv</code> chỉ đọc nên cần{' '}
                        <button type="button" className="link" onClick={() => setTab('env')}>
                          tạo môi trường tùy chỉnh trước
                        </button>
                        .
                      </span>
                    )}
                    {selectedEnv && (
                      <span className="helptext">
                        Bảng hợp lệ: <span className="mono">{selectedEnv.allowed_tables.join(', ')}</span>
                      </span>
                    )}
                  </div>
                </div>

                <div className="form-row">
                  <div className="field">
                    <label htmlFor="p_diff">Độ khó</label>
                    <select
                      id="p_diff"
                      value={difficulty}
                      onChange={(e) => setDifficulty(e.target.value as ProblemDifficulty)}
                    >
                      <option value="easy">Dễ (easy)</option>
                      <option value="medium">Trung bình (medium)</option>
                      <option value="hard">Khó (hard)</option>
                    </select>
                  </div>
                  <div className="field">
                    <label htmlFor="p_mode">Kiểu bài</label>
                    <select
                      id="p_mode"
                      value={mode}
                      onChange={(e) => setMode(e.target.value as ProblemMode)}
                    >
                      <option value="query_only">Truy vấn SELECT (query)</option>
                      <option value="dml_mutation">Thay đổi dữ liệu INSERT/UPDATE/DELETE (dml)</option>
                    </select>
                  </div>
                </div>

                <div className="field">
                  <span className="label">Chủ đề (tags chuẩn theo danh mục)</span>
                  <div className="checks">
                    {catalogTags.map((t) => (
                      <label key={t.slug}>
                        <input
                          type="checkbox"
                          checked={tags.includes(t.slug)}
                          onChange={() => toggleTag(t.slug)}
                        />
                        {t.name}
                      </label>
                    ))}
                  </div>
                </div>
              </div>
            </div>

            <div className="card">
              <div className="card-head">
                <h2>2. Đề bài &amp; Quy tắc chấm</h2>
              </div>
              <div className="card-body form">
                <div className="field">
                  <label htmlFor="p_stmt">Đề bài (statement.md – Markdown)</label>
                  <textarea
                    id="p_stmt"
                    rows={5}
                    value={statementMd}
                    onChange={(e) => setStatementMd(e.target.value)}
                    placeholder="Ghi rõ yêu cầu, cột kết quả theo thứ tự và có yêu cầu ORDER BY hay không..."
                    required
                  />
                </div>

                <div className="form-row">
                  <div className="field">
                    <label htmlFor="p_hint">Gợi ý (tùy chọn)</label>
                    <input
                      id="p_hint"
                      value={hintMd}
                      onChange={(e) => setHintMd(e.target.value)}
                      placeholder="Gợi ý ngắn cho sinh viên nếu cần"
                    />
                  </div>
                  <div className="field">
                    <label htmlFor="p_forbidden">Từ khóa AST cấm thêm (cách nhau dấu phẩy)</label>
                    <input
                      id="p_forbidden"
                      className="mono"
                      value={forbiddenText}
                      onChange={(e) => setForbiddenText(e.target.value)}
                      placeholder="Ví dụ: TOP"
                    />
                  </div>
                </div>

                <div className="field">
                  <label htmlFor="p_editorial">Lời giải chi tiết (editorial.md — tùy chọn)</label>
                  <textarea
                    id="p_editorial"
                    rows={4}
                    value={editorialMd}
                    onChange={(e) => setEditorialMd(e.target.value)}
                    placeholder="Giải thích hướng giải hoặc câu SQL chuẩn (chỉ hiện với sinh viên đã giải đúng)..."
                  />
                </div>

                <div className="form-row">
                  <div className="field field-check" style={{ alignSelf: 'center' }}>
                    <label>
                      <input
                        type="checkbox"
                        checked={strictOrder}
                        onChange={(e) => setStrictOrder(e.target.checked)}
                      />
                      Chấm đúng thứ tự dòng (<code>order = &quot;exact&quot;</code>)
                    </label>
                  </div>
                  <div className="field field-check" style={{ alignSelf: 'center' }}>
                    <label>
                      <input
                        type="checkbox"
                        checked={isVisible}
                        disabled={editingIsBank}
                        onChange={(e) => setIsVisible(e.target.checked)}
                      />
                      Công khai ngay trên trang Luyện tập (tắt = lưu ở chế độ Nháp)
                    </label>
                  </div>
                  <div className="field">
                    <label htmlFor="p_eps">Sai số số thực (float_epsilon)</label>
                    <input
                      id="p_eps"
                      type="number"
                      step="any"
                      min={0}
                      value={floatEpsilon}
                      onChange={(e) => setFloatEpsilon(Number(e.target.value))}
                    />
                  </div>
                  <div className="field">
                    <label htmlFor="p_tl">Giới hạn thời gian (ms)</label>
                    <input
                      id="p_tl"
                      type="number"
                      min={100}
                      max={30000}
                      value={timeLimitMs}
                      onChange={(e) => setTimeLimitMs(Number(e.target.value))}
                    />
                  </div>
                </div>
              </div>
            </div>

            <div className="card">
              <div className="card-head">
                <h2>3. Lời giải mẫu (solution.sql) &amp; Kiểm tra DML</h2>
              </div>
              <div className="card-body form">
                <div className="field">
                  <label htmlFor="p_sol">Lời giải mẫu T-SQL (1 câu lệnh, không có GO)</label>
                  <textarea
                    id="p_sol"
                    className="mono"
                    rows={5}
                    value={solutionSql}
                    onChange={(e) => setSolutionSql(e.target.value)}
                    placeholder="SELECT ..."
                    required
                  />
                </div>
                {mode === 'dml_mutation' && (
                  <div className="field">
                    <label htmlFor="p_check">Câu SELECT kiểm tra trạng thái sau DML (judge.check_query)</label>
                    <textarea
                      id="p_check"
                      className="mono"
                      rows={3}
                      value={checkQuery}
                      onChange={(e) => setCheckQuery(e.target.value)}
                      placeholder="SELECT ... FROM ... ORDER BY ...;"
                      required
                    />
                  </div>
                )}
              </div>
            </div>

            <div className="card">
              <div className="card-head">
                <h2>4. Bài sai mẫu (wrong/*.sql)</h2>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() =>
                    setWrongSolutions((prev) => [
                      ...prev,
                      { name: `bai-sai-${prev.length + 1}`, sql_code: '' },
                    ])
                  }
                >
                  <Plus /> Thêm bài sai
                </button>
              </div>
              <div className="card-body form">
                {wrongSolutions.map((w, idx) => (
                  <div
                    key={idx}
                    style={{
                      border: '1px solid var(--border)',
                      borderRadius: 'var(--radius-sm)',
                      padding: '.8rem',
                      background: 'var(--surface-2)',
                    }}
                  >
                    <div style={{ display: 'flex', gap: '.5rem', alignItems: 'center', marginBottom: '.5rem' }}>
                      <input
                        className="mono"
                        value={w.name}
                        onChange={(e) =>
                          setWrongSolutions((prev) =>
                            prev.map((item, i) => (i === idx ? { ...item, name: e.target.value } : item))
                          )
                        }
                        placeholder="chep-cung-dap-an"
                        style={{ maxWidth: 260 }}
                      />
                      <button
                        type="button"
                        className="btn btn-ghost btn-sm"
                        onClick={() => setWrongSolutions((prev) => prev.filter((_, i) => i !== idx))}
                        title="Xoá bài sai này"
                      >
                        <Trash2 />
                      </button>
                    </div>
                    <textarea
                      className="mono"
                      rows={3}
                      value={w.sql_code}
                      onChange={(e) =>
                        setWrongSolutions((prev) =>
                          prev.map((item, i) => (i === idx ? { ...item, sql_code: e.target.value } : item))
                        )
                      }
                      placeholder="-- Câu SQL sai hay gặp để kiểm tra bộ test có bắt được không"
                    />
                  </div>
                ))}
                {wrongSolutions.length === 0 && (
                  <div className="muted small">Chưa có bài sai mẫu. Nên có ít nhất 1 bài sai để bẫy lỗi.</div>
                )}
              </div>
            </div>

            <div className="form-actions" style={{ display: 'flex', gap: '.75rem', flexWrap: 'wrap' }}>
              <button type="button" className="btn" onClick={handleVerify} disabled={verifying}>
                <Play /> {verifying ? 'Đang chạy trên SQL Server…' : 'Chạy lời giải mẫu & kiểm tra bài sai'}
              </button>
              <button
                type="submit"
                className="btn btn-primary"
                disabled={saving || editingIsBank || !environmentSlug}
              >
                <Save /> {saving ? 'Đang lưu…' : editingSlug ? 'Cập nhật đề' : 'Lưu đề lên hệ thống'}
              </button>
              {editingSlug && !editingIsBank && (
                <button
                  type="button"
                  className="btn"
                  onClick={handleToggleVisibility}
                  disabled={togglingVisibility}
                >
                  {isVisible ? <EyeOff /> : <Eye />}{' '}
                  {togglingVisibility
                    ? 'Đang cập nhật…'
                    : isVisible
                      ? 'Ẩn đề (chuyển về Nháp)'
                      : 'Công khai đề'}
                </button>
              )}
              <button type="button" className="btn btn-ghost" onClick={() => setShowToml((v) => !v)}>
                {showToml ? 'Ẩn problem.toml' : 'Xem problem.toml'}
              </button>
            </div>
          </form>

          {showToml && (
            <div className="card">
              <div className="card-head">
                <h3>problem.toml (chuẩn docs/dinh-dang-de.md)</h3>
              </div>
              <div className="card-body">
                <pre className="mono small" style={{ margin: 0, whiteSpace: 'pre-wrap' }}>
                  {buildProblemToml(buildDraftPayload())}
                </pre>
              </div>
            </div>
          )}

          {verifyResult && (
            <div className="card">
              <div className="card-head">
                <h2>Kết quả sinh đáp án &amp; kiểm tra bài sai</h2>
                <span className={`badge ${verifyResult.valid ? 'badge-ok' : 'badge-bad'}`}>
                  {verifyResult.valid ? 'Đạt chuẩn' : 'Cần chỉnh sửa'}
                </span>
              </div>
              <div className="card-body form">
                {verifyResult.warnings.length > 0 && (
                  <div className="msg msg-error" style={{ margin: 0 }}>
                    {verifyResult.warnings.map((w, i) => (
                      <div key={i}>{w}</div>
                    ))}
                  </div>
                )}

                {verifyResult.datasets.length > 0 && (
                  <div>
                    <h3 style={{ margin: '0 0 .6rem', fontSize: '.95rem' }}>
                      Đáp án sinh ra từ lời giải mẫu ({verifyResult.datasets.length} bộ dữ liệu)
                    </h3>
                    <div style={{ display: 'flex', flexDirection: 'column', gap: '.8rem' }}>
                      {verifyResult.datasets.map((ds) => (
                        <div
                          key={ds.dataset_id}
                          style={{
                            border: '1px solid var(--border)',
                            borderRadius: 'var(--radius-sm)',
                            padding: '.75rem',
                          }}
                        >
                          <div style={{ display: 'flex', justifyContent: 'space-between', marginBottom: '.4rem' }}>
                            <strong>{ds.dataset_name}</strong>
                            <span className="muted small">
                              {ds.row_count} dòng · {ds.execution_time_ms} ms
                            </span>
                          </div>
                          {ds.columns.length > 0 && (
                            <div className="table-scroll">
                              <table className="table">
                                <thead>
                                  <tr>
                                    {ds.columns.map((col, idx) => (
                                      <th key={idx} className="mono">{col || `(cột ${idx + 1})`}</th>
                                    ))}
                                  </tr>
                                </thead>
                                <tbody>
                                  {ds.preview.slice(0, 8).map((row, rIdx) => (
                                    <tr key={rIdx}>
                                      {row.map((cell, cIdx) => (
                                        <td key={cIdx} className="mono small">{cell}</td>
                                      ))}
                                    </tr>
                                  ))}
                                  {ds.row_count === 0 && (
                                    <tr className="empty-row">
                                      <td colSpan={ds.columns.length}>0 dòng</td>
                                    </tr>
                                  )}
                                </tbody>
                              </table>
                            </div>
                          )}
                        </div>
                      ))}
                    </div>
                  </div>
                )}

                {verifyResult.wrong_results.length > 0 && (
                  <div>
                    <h3 style={{ margin: '0 0 .6rem', fontSize: '.95rem' }}>Kiểm tra bài sai mẫu</h3>
                    <div className="table-scroll">
                      <table className="table">
                        <thead>
                          <tr>
                            <th>Tên bài sai</th>
                            <th>Trạng thái</th>
                            <th>Verdict</th>
                            <th>Bắt ở</th>
                          </tr>
                        </thead>
                        <tbody>
                          {verifyResult.wrong_results.map((w, i) => (
                            <tr key={i}>
                              <td className="mono">{w.name}</td>
                              <td>
                                {w.verdict === 'SyntaxError' ? (
                                  <span className="badge badge-bad" style={{ display: 'inline-flex', gap: '.25rem', alignItems: 'center' }}>
                                    <XCircle style={{ width: 14, height: 14 }} /> Lỗi cú pháp
                                  </span>
                                ) : w.caught ? (
                                  <span className="badge badge-ok" style={{ display: 'inline-flex', gap: '.25rem', alignItems: 'center' }}>
                                    <CheckCircle2 style={{ width: 14, height: 14 }} /> Đã bắt được
                                  </span>
                                ) : (
                                  <span className="badge badge-bad" style={{ display: 'inline-flex', gap: '.25rem', alignItems: 'center' }}>
                                    <XCircle style={{ width: 14, height: 14 }} /> Chưa bắt được
                                  </span>
                                )}
                              </td>
                              <td className="mono small">{w.verdict}</td>
                              <td className="small">{w.caught_on ?? w.error ?? '–'}</td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  </div>
                )}
              </div>
            </div>
          )}
        </div>
      )}

      {!loadingInit && !initError && tab === 'env' && (
        <div className="form">
          <div className="card">
            <div className="card-head">
              <h2>Các môi trường CSDL hiện có</h2>
            </div>
            <div className="table-scroll">
              <table className="table">
                <thead>
                  <tr>
                    <th>Slug</th>
                    <th>Tên môi trường</th>
                    <th>Loại</th>
                    <th>Các bảng</th>
                    <th className="num">Số bộ dữ liệu</th>
                    <th>Thao tác</th>
                  </tr>
                </thead>
                <tbody>
                  {environments.map((env) => {
                    const canEditEnv =
                      Boolean(env.is_custom) &&
                      (role === 'admin' || env.created_by === sessionUserId);
                    return (
                      <tr key={env.id}>
                        <td className="mono">{env.slug}</td>
                        <td>{env.name}</td>
                        <td className="small muted">
                          {env.is_custom
                            ? 'Tùy chỉnh (custom_)'
                            : env.is_bank
                              ? 'Ngân hàng đề (chỉ đọc)'
                              : 'Mẫu hệ thống'}
                        </td>
                        <td className="mono small">{env.allowed_tables.join(', ')}</td>
                        <td className="num">{env.dataset_count}</td>
                        <td>
                          {canEditEnv ? (
                            <button
                              type="button"
                              className="btn btn-sm"
                              disabled={loadingEnvEdit}
                              onClick={() => handleLoadEnvForEdit(env.slug)}
                            >
                              <Pencil /> Sửa
                            </button>
                          ) : (
                            <span className="small muted">Chỉ xem</span>
                          )}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </div>

          <div className="card">
            <div className="card-head">
              <h2>
                {editingEnvSlug
                  ? `Chỉnh sửa môi trường: ${editingEnvSlug}`
                  : 'Tạo mới môi trường CSDL tùy chỉnh'}
              </h2>
              <div style={{ display: 'flex', gap: '.5rem', alignItems: 'center' }}>
                <span className="muted small">Chuẩn T-SQL (không ghi dbo. / USE / CREATE DATABASE)</span>
                {editingEnvSlug && (
                  <button type="button" className="btn btn-ghost btn-sm" onClick={resetEnvForm}>
                    <Plus /> Tạo môi trường mới
                  </button>
                )}
              </div>
            </div>
            <div className="card-body">
              <form className="form" onSubmit={handleSaveEnv}>
                {envMsg && (
                  <div className={`msg ${envMsg.ok ? 'msg-success' : 'msg-error'}`}>{envMsg.text}</div>
                )}
                <div className="form-row">
                  <div className="field">
                    <label htmlFor="env_slug">Slug môi trường</label>
                    <input
                      id="env_slug"
                      className="mono"
                      value={envSlug}
                      readOnly={Boolean(editingEnvSlug)}
                      onChange={(e) => setEnvSlug(slugify(e.target.value))}
                      maxLength={40}
                      placeholder="qlkh-custom"
                      required
                    />
                  </div>
                  <div className="field">
                    <label htmlFor="env_name">Tên môi trường</label>
                    <input
                      id="env_name"
                      value={envName}
                      onChange={(e) => setEnvName(e.target.value)}
                      placeholder="Quản lý khách hàng (Custom)"
                      required
                    />
                  </div>
                </div>

                <div className="field">
                  <label htmlFor="env_desc">Mô tả</label>
                  <input
                    id="env_desc"
                    value={envDesc}
                    onChange={(e) => setEnvDesc(e.target.value)}
                    placeholder="CSDL mẫu cho bài tập..."
                  />
                </div>

                <div className="field">
                  <label htmlFor="env_schema">schema.sql (CREATE TABLE + PRIMARY KEY)</label>
                  <textarea
                    id="env_schema"
                    className="mono"
                    rows={5}
                    value={schemaSql}
                    onChange={(e) => setSchemaSql(e.target.value)}
                    required
                  />
                </div>

                <div className="field">
                  <label htmlFor="env_data">data.sql (Dữ liệu bộ công khai)</label>
                  <textarea
                    id="env_data"
                    className="mono"
                    rows={4}
                    value={dataSql}
                    onChange={(e) => setDataSql(e.target.value)}
                    required
                  />
                </div>

                <div className="field">
                  <label htmlFor="env_cons">constraints.sql (Khóa ngoại / CHECK — tùy chọn)</label>
                  <textarea
                    id="env_cons"
                    className="mono"
                    rows={3}
                    value={constraintsSql}
                    onChange={(e) => setConstraintsSql(e.target.value)}
                    placeholder="ALTER TABLE ... ADD CONSTRAINT ... FOREIGN KEY ..."
                  />
                </div>

                <div className="field">
                  <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: '.4rem' }}>
                    <span className="label" style={{ margin: 0 }}>Bản vá dữ liệu ẩn (hidden/*.sql)</span>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={() =>
                        setHiddenPatches((prev) => [
                          ...prev,
                          { name: `patch-${prev.length + 1}`, sql: '' },
                        ])
                      }
                    >
                      <Plus /> Thêm bộ ẩn
                    </button>
                  </div>
                  <div style={{ display: 'flex', flexDirection: 'column', gap: '.6rem' }}>
                    {hiddenPatches.map((h, idx) => (
                      <div
                        key={idx}
                        style={{
                          border: '1px solid var(--border)',
                          borderRadius: 'var(--radius-sm)',
                          padding: '.75rem',
                          background: 'var(--surface-2)',
                        }}
                      >
                        <div style={{ display: 'flex', gap: '.5rem', alignItems: 'center', marginBottom: '.4rem' }}>
                          <input
                            className="mono"
                            value={h.name}
                            onChange={(e) =>
                              setHiddenPatches((prev) =>
                                prev.map((x, i) => (i === idx ? { ...x, name: e.target.value } : x))
                              )
                            }
                            placeholder="01-bien-va-null"
                            style={{ maxWidth: 240 }}
                          />
                          <button
                            type="button"
                            className="btn btn-ghost btn-sm"
                            onClick={() => setHiddenPatches((prev) => prev.filter((_, i) => i !== idx))}
                          >
                            <Trash2 />
                          </button>
                        </div>
                        <textarea
                          className="mono"
                          rows={3}
                          value={h.sql}
                          onChange={(e) =>
                            setHiddenPatches((prev) =>
                              prev.map((x, i) => (i === idx ? { ...x, sql: e.target.value } : x))
                            )
                          }
                          placeholder="-- INSERT/UPDATE/DELETE chạy thêm cho bộ ẩn này"
                        />
                      </div>
                    ))}
                  </div>
                </div>

                <div className="form-actions">
                  <button type="submit" className="btn btn-primary" disabled={savingEnv}>
                    <Save />{' '}
                    {savingEnv
                      ? 'Đang lưu môi trường…'
                      : editingEnvSlug
                        ? 'Cập nhật môi trường'
                        : 'Lưu môi trường'}
                  </button>
                </div>
              </form>
            </div>
          </div>

          {envAffectedProblems.length > 0 && (
            <div className="card">
              <div className="card-head">
                <h2>Kiểm tra các đề đang dùng môi trường này</h2>
              </div>
              <div className="table-scroll">
                <table className="table">
                  <thead>
                    <tr>
                      <th>Mã đề</th>
                      <th>Tiêu đề</th>
                      <th>Trạng thái</th>
                      <th>Chi tiết</th>
                    </tr>
                  </thead>
                  <tbody>
                    {envAffectedProblems.map((p) => (
                      <tr key={p.slug}>
                        <td className="mono">{p.code}</td>
                        <td>{p.title}</td>
                        <td>
                          <span className={`badge ${p.ok ? 'badge-ok' : 'badge-bad'}`}>
                            {p.ok ? 'Hợp lệ' : 'Bị lỗi'}
                          </span>
                        </td>
                        <td className="small">{p.error ?? '–'}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          )}
        </div>
      )}
    </>
  );
}
