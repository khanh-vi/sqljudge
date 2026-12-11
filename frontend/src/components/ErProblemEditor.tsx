'use client';

import * as React from 'react';
import {
  CheckCircle2,
  Diamond,
  FileCode2,
  Plus,
  Save,
  Table2,
  TriangleAlert,
  XCircle,
} from 'lucide-react';
import type {
  ErProblemDraftInput,
  ErProblemSummary,
  ProblemDifficulty,
} from '@/types/fulgor';
import { getDataProvider } from '@/services/data-provider';
import { slugify } from '@/lib/ui';
import {
  ErParseError,
  layoutEr,
  parseEr,
  tableToString,
  toRelational,
  validateEr,
  type ErIssue,
  type ErModel,
} from '@/lib/er';
import { ErCanvas } from '@/components/ErCanvas';
import { Markdown } from '@/components/Markdown';
import { Loading } from '@/components/ui-kit';

const ER_TAGS = [
  'er',
  'cardinality',
  'weak-entity',
  'multivalued',
  'derived',
  'recursive',
  'ternary',
];

const DEFAULT_STATEMENT = `Vẽ sơ đồ ER cho phần mô tả sau.

- Mỗi **khoa** (KHOA) có mã khoa (MAKHOA, duy nhất), tên khoa (TENKHOA).
- Mỗi **giáo viên** (GIAOVIEN) có mã giáo viên (MAGV, duy nhất), họ tên (HOTEN). Mỗi giáo viên thuộc đúng một khoa; mỗi khoa có ít nhất một giáo viên.

Tên mối kết hợp đặt tuỳ ý. Bản số ghi theo kiểu (min,max) cạnh thực thể.`;

const DEFAULT_KEY = `ENTITY KHOA: MAKHOA*, TENKHOA
ENTITY GIAOVIEN|GV: MAGV*, HOTEN
REL THUOC: GIAOVIEN(1,1), KHOA(1,n)`;

function buildErProblemToml(d: ErProblemDraftInput): string {
  const esc = (s: string) => s.replace(/\\/g, '\\\\').replace(/"/g, '\\"');
  const tags = d.tags.map((t) => `"${esc(t)}"`).join(', ');
  return [
    `code = "${esc(d.code)}"`,
    `title = "${esc(d.title)}"`,
    `difficulty = "${d.difficulty}"`,
    `tags = [${tags}]`,
  ].join('\n');
}

export function ErProblemEditor() {
  const provider = getDataProvider();

  const [erProblems, setErProblems] = React.useState<ErProblemSummary[]>([]);
  const [loadingList, setLoadingList] = React.useState(true);
  const [editingSlug, setEditingSlug] = React.useState<string | null>(null);
  const [editingIsBank, setEditingIsBank] = React.useState(false);

  const [code, setCode] = React.useState('');
  const [slug, setSlug] = React.useState('');
  const [slugTouched, setSlugTouched] = React.useState(false);
  const [title, setTitle] = React.useState('');
  const [difficulty, setDifficulty] = React.useState<ProblemDifficulty>('easy');
  const [tags, setTags] = React.useState<string[]>(['er']);
  const [statementMd, setStatementMd] = React.useState(DEFAULT_STATEMENT);
  const [keyText, setKeyText] = React.useState(DEFAULT_KEY);

  const [previewTab, setPreviewTab] = React.useState<'canvas' | 'relational' | 'statement'>('canvas');
  const [showExportFiles, setShowExportFiles] = React.useState(false);
  const [saving, setSaving] = React.useState(false);
  const [statusMsg, setStatusMsg] = React.useState<{ ok: boolean; text: string } | null>(null);

  const refreshList = React.useCallback(async () => {
    try {
      const list = await provider.getErProblems();
      setErProblems(list);
    } catch {
      /* giữ danh sách hiện tại nếu server chưa bật API ER */
    } finally {
      setLoadingList(false);
    }
  }, [provider]);

  React.useEffect(() => {
    void refreshList();
  }, [refreshList]);

  const resetForm = () => {
    setEditingSlug(null);
    setEditingIsBank(false);
    setCode('');
    setSlug('');
    setSlugTouched(false);
    setTitle('');
    setDifficulty('easy');
    setTags(['er']);
    setStatementMd(DEFAULT_STATEMENT);
    setKeyText(DEFAULT_KEY);
    setStatusMsg(null);
  };

  const loadExisting = async (targetSlug: string) => {
    if (!targetSlug) {
      resetForm();
      return;
    }
    setStatusMsg(null);
    try {
      const detail = await provider.getErProblemForEditor(targetSlug);
      if (!detail) {
        setStatusMsg({ ok: false, text: `Không tìm thấy đề ER '${targetSlug}'.` });
        return;
      }
      setEditingSlug(detail.slug);
      setEditingIsBank(Boolean(detail.is_bank));
      setCode(detail.code);
      setSlug(detail.slug);
      setSlugTouched(true);
      setTitle(detail.title);
      setDifficulty(detail.difficulty);
      setTags(detail.tags.length > 0 ? detail.tags : ['er']);
      setStatementMd(detail.statement_md);
      setKeyText(detail.key_text);
    } catch (err) {
      setStatusMsg({
        ok: false,
        text: err instanceof Error ? err.message : 'Không thể tải đề ER.',
      });
    }
  };

  const parsed = React.useMemo<{
    model: ErModel | null;
    parseError: { line: number; message: string } | null;
    issues: ErIssue[];
  }>(() => {
    const trimmed = keyText.trim();
    if (!trimmed) {
      return {
        model: null,
        parseError: { line: 1, message: 'Đáp án sơ đồ ER không được để trống.' },
        issues: [],
      };
    }
    try {
      const m = layoutEr(parseEr(trimmed), true);
      const issues = validateEr(m);
      return { model: m, parseError: null, issues };
    } catch (err) {
      if (err instanceof ErParseError) {
        return { model: null, parseError: { line: err.line, message: err.message }, issues: [] };
      }
      return {
        model: null,
        parseError: { line: 1, message: err instanceof Error ? err.message : 'Cú pháp đáp án ER không hợp lệ.' },
        issues: [],
      };
    }
  }, [keyText]);

  const relational = React.useMemo(
    () => (parsed.model ? toRelational(parsed.model) : null),
    [parsed.model]
  );

  const errorIssues = parsed.issues.filter((i) => i.level === 'error');
  const warnIssues = parsed.issues.filter((i) => i.level === 'warn');
  const isKeyValid = parsed.model !== null && parsed.parseError === null && errorIssues.length === 0;

  const toggleTag = (t: string) => {
    setTags((prev) => (prev.includes(t) ? prev.filter((x) => x !== t) : [...prev, t]));
  };

  const buildDraft = (): ErProblemDraftInput => ({
    code: code.trim(),
    slug: slug.trim() || slugify(`${code}-${title}`),
    title: title.trim(),
    difficulty,
    tags: tags.length > 0 ? tags : ['er'],
    statement_md: statementMd.trim(),
    key_text: keyText.trim(),
  });

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    const draft = buildDraft();
    if (!draft.code || !draft.slug || !draft.title) {
      setStatusMsg({ ok: false, text: 'Nhập đầy đủ mã đề, tiêu đề và slug.' });
      return;
    }
    if (!draft.statement_md) {
      setStatusMsg({ ok: false, text: 'Nội dung đề bài không được để trống.' });
      return;
    }
    if (parsed.parseError) {
      setStatusMsg({
        ok: false,
        text: `Đáp án ER lỗi cú pháp (dòng ${parsed.parseError.line}): ${parsed.parseError.message}`,
      });
      return;
    }
    if (errorIssues.length > 0) {
      setStatusMsg({
        ok: false,
        text: `Đáp án ER còn ${errorIssues.length} lỗi cần sửa trước khi lưu: ${errorIssues[0].message}`,
      });
      return;
    }

    setSaving(true);
    setStatusMsg(null);
    try {
      const saved = editingSlug
        ? await provider.updateErProblem(editingSlug, draft)
        : await provider.createErProblem(draft);
      setEditingSlug(saved.slug);
      setEditingIsBank(Boolean(saved.is_bank));
      setSlug(saved.slug);
      setSlugTouched(true);
      await refreshList();
      setStatusMsg({
        ok: true,
        text: `Đã lưu đề sơ đồ ER "${saved.code} – ${saved.title}".`,
      });
    } catch (err) {
      setStatusMsg({
        ok: false,
        text: err instanceof Error ? err.message : 'Lưu đề sơ đồ ER thất bại.',
      });
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="form">
      <div className="card">
        <div className="card-body" style={{ display: 'flex', gap: '.75rem', alignItems: 'center', flexWrap: 'wrap' }}>
          <label htmlFor="load_existing_er" style={{ fontWeight: 600 }}>Tải đề ER để xem / sửa:</label>
          {loadingList ? (
            <Loading text="Đang tải danh sách đề ER…" />
          ) : (
            <select
              id="load_existing_er"
              value={editingSlug ?? ''}
              onChange={(e) => void loadExisting(e.target.value)}
              style={{ minWidth: 260, flex: 1 }}
            >
              <option value="">-- Tạo đề sơ đồ ER mới --</option>
              {erProblems.map((p) => (
                <option key={p.slug} value={p.slug}>
                  {p.code} – {p.title}{p.is_bank ? ' (ngân hàng đề)' : ''}
                </option>
              ))}
            </select>
          )}
          {editingSlug && (
            <button type="button" className="btn btn-ghost btn-sm" onClick={resetForm}>
              <Plus /> Tạo đề ER mới
            </button>
          )}
        </div>
      </div>

      {editingIsBank && (
        <div className="msg msg-error">
          Đề <strong>{editingSlug}</strong> thuộc ngân hàng đề <code>problem-bank/er/</code> (chỉ xem). Để tạo bản mới có thể lưu, bấm &ldquo;Tạo đề ER mới&rdquo;.
        </div>
      )}

      {statusMsg && (
        <div className={`msg ${statusMsg.ok ? 'msg-success' : 'msg-error'}`}>
          {statusMsg.text}
        </div>
      )}

      <form className="form" onSubmit={handleSave}>
        <div className="card">
          <div className="card-head">
            <h2>1. Thông tin đề sơ đồ ER</h2>
            <span className="muted small">Định dạng <code>problem-bank/er/&lt;slug&gt;/</code></span>
          </div>
          <div className="card-body form">
            <div className="form-row">
              <div className="field">
                <label htmlFor="er_code">Mã đề</label>
                <input
                  id="er_code"
                  className="mono"
                  value={code}
                  maxLength={30}
                  placeholder="ER09"
                  onChange={(e) => {
                    const val = e.target.value;
                    setCode(val);
                    if (!slugTouched && title) setSlug(slugify(`${val}-${title}`));
                  }}
                  required
                />
              </div>
              <div className="field">
                <label htmlFor="er_title">Tiêu đề đề</label>
                <input
                  id="er_title"
                  value={title}
                  maxLength={255}
                  placeholder="Quản lý thư viện: mượn trả sách"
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
                <label htmlFor="er_slug">Slug (đường dẫn)</label>
                <input
                  id="er_slug"
                  className="mono"
                  value={slug}
                  readOnly={Boolean(editingSlug)}
                  placeholder="er09-quan-ly-thu-vien"
                  onChange={(e) => {
                    setSlugTouched(true);
                    setSlug(slugify(e.target.value));
                  }}
                  required
                />
                <span className="helptext">/on-thi?phan=er&amp;de={slug || 'slug-de'}</span>
              </div>
              <div className="field">
                <label htmlFor="er_diff">Độ khó</label>
                <select
                  id="er_diff"
                  value={difficulty}
                  onChange={(e) => setDifficulty(e.target.value as ProblemDifficulty)}
                >
                  <option value="easy">Dễ (easy)</option>
                  <option value="medium">Trung bình (medium)</option>
                  <option value="hard">Khó (hard)</option>
                </select>
              </div>
            </div>

            <div className="field">
              <span className="label">Thẻ chủ đề (tags)</span>
              <div style={{ display: 'flex', flexWrap: 'wrap', gap: '.4rem' }}>
                {ER_TAGS.map((t) => {
                  const active = tags.includes(t);
                  return (
                    <button
                      key={t}
                      type="button"
                      className={`btn btn-sm ${active ? 'btn-primary' : ''}`}
                      onClick={() => toggleTag(t)}
                    >
                      {t}
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        </div>

        <div className="card">
          <div className="card-head">
            <h2>2. Đề bài (Markdown) &amp; Đáp án ER dạng văn bản</h2>
            <span className="muted small">Ghi rõ tên thực thể và thuộc tính trong ngoặc để bộ chấm khớp tên</span>
          </div>
          <div className="card-body form">
            <div className="field">
              <label htmlFor="er_statement">Nội dung đề bài (<code>statement.md</code>)</label>
              <textarea
                id="er_statement"
                rows={7}
                value={statementMd}
                onChange={(e) => setStatementMd(e.target.value)}
                required
              />
            </div>

            <div className="field">
              <label htmlFor="er_key">Đáp án sơ đồ ER (<code>key.er</code>)</label>
              <textarea
                id="er_key"
                className="mono"
                rows={10}
                spellCheck={false}
                value={keyText}
                onChange={(e) => setKeyText(e.target.value)}
                required
              />
              <span className="helptext">
                Cú pháp: <code>ENTITY TEN|TEN_KHAC: KHOA*, THUOC_TINH, &#123;DA_TRI&#125;, /DAN_XUAT</code> ·{' '}
                <code>WEAK ENTITY ...</code> · <code>REL TEN: A(1,1), B(0,n); TT_MKH</code> ·{' '}
                <code>IDENTIFYING REL ...</code>
              </span>
            </div>

            <div
              style={{
                border: '1px solid var(--border)',
                borderRadius: 'var(--radius-sm)',
                padding: '.75rem .9rem',
                background: 'var(--surface-2)',
              }}
            >
              {parsed.parseError ? (
                <div style={{ display: 'flex', alignItems: 'center', gap: '.5rem', color: 'var(--bad)' }}>
                  <XCircle style={{ width: 16, height: 16, flex: 'none' }} />
                  <span>
                    <strong>Lỗi cú pháp (dòng {parsed.parseError.line}):</strong> {parsed.parseError.message}
                  </span>
                </div>
              ) : (
                <div style={{ display: 'flex', flexDirection: 'column', gap: '.45rem' }}>
                  <div
                    style={{
                      display: 'flex',
                      alignItems: 'center',
                      gap: '.5rem',
                      color: errorIssues.length === 0 ? 'var(--ok)' : 'var(--bad)',
                    }}
                  >
                    {errorIssues.length === 0 ? (
                      <CheckCircle2 style={{ width: 16, height: 16, flex: 'none' }} />
                    ) : (
                      <XCircle style={{ width: 16, height: 16, flex: 'none' }} />
                    )}
                    <strong>
                      {errorIssues.length === 0
                        ? `Đáp án hợp lệ (${parsed.model?.entities.length ?? 0} thực thể, ${parsed.model?.rels.length ?? 0} mối kết hợp).`
                        : `Đáp án còn ${errorIssues.length} lỗi cần sửa trước khi lưu.`}
                    </strong>
                  </div>
                  {errorIssues.map((iss, idx) => (
                    <div key={`err-${idx}`} className="small" style={{ color: 'var(--bad)' }}>
                      • {iss.message}
                    </div>
                  ))}
                  {warnIssues.map((iss, idx) => (
                    <div
                      key={`warn-${idx}`}
                      className="small"
                      style={{ display: 'flex', alignItems: 'center', gap: '.35rem', color: 'var(--warn)' }}
                    >
                      <TriangleAlert style={{ width: 14, height: 14, flex: 'none' }} />
                      <span>{iss.message}</span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        </div>

        <div className="card">
          <div className="card-head">
            <h2>3. Xem trước sơ đồ &amp; Lược đồ quan hệ</h2>
            <div className="tabs" role="tablist">
              <button
                type="button"
                role="tab"
                aria-selected={previewTab === 'canvas'}
                className={`tab${previewTab === 'canvas' ? ' active' : ''}`}
                onClick={() => setPreviewTab('canvas')}
              >
                <Diamond /> Xem trước sơ đồ
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={previewTab === 'relational'}
                className={`tab${previewTab === 'relational' ? ' active' : ''}`}
                onClick={() => setPreviewTab('relational')}
              >
                <Table2 /> Lược đồ quan hệ
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={previewTab === 'statement'}
                className={`tab${previewTab === 'statement' ? ' active' : ''}`}
                onClick={() => setPreviewTab('statement')}
              >
                <FileCode2 /> Xem trước đề
              </button>
            </div>
          </div>
          <div className="card-body">
            {previewTab === 'canvas' && (
              parsed.model ? (
                <div
                  style={{
                    height: 460,
                    border: '1px solid var(--border)',
                    borderRadius: 'var(--radius-sm)',
                    overflow: 'hidden',
                    display: 'flex',
                    flexDirection: 'column',
                  }}
                >
                  <ErCanvas model={parsed.model} readOnly />
                </div>
              ) : (
                <p className="muted small" style={{ margin: 0 }}>
                  Sửa lỗi cú pháp đáp án để hiển thị sơ đồ ER xem trước.
                </p>
              )
            )}

            {previewTab === 'relational' && (
              relational ? (
                <div style={{ display: 'flex', flexDirection: 'column', gap: '.6rem' }}>
                  {relational.tables.length === 0 ? (
                    <p className="muted small" style={{ margin: 0 }}>Chưa có quan hệ nào được chuyển đổi.</p>
                  ) : (
                    <pre
                      className="mono small"
                      style={{
                        margin: 0,
                        padding: '.85rem 1rem',
                        borderRadius: 'var(--radius-sm)',
                        background: 'var(--surface-2)',
                        overflowX: 'auto',
                        whiteSpace: 'pre-wrap',
                      }}
                    >
                      {relational.tables.map(tableToString).join('\n')}
                    </pre>
                  )}
                  {relational.notes.length > 0 && (
                    <ul className="muted small" style={{ margin: '.25rem 0 0', paddingLeft: '1.2rem' }}>
                      {relational.notes.map((n, idx) => (
                        <li key={idx}>{n}</li>
                      ))}
                    </ul>
                  )}
                </div>
              ) : (
                <p className="muted small" style={{ margin: 0 }}>
                  Sửa lỗi cú pháp đáp án để xem lược đồ quan hệ tương ứng.
                </p>
              )
            )}

            {previewTab === 'statement' && (
              <div style={{ padding: '.25rem 0' }}>
                <Markdown source={statementMd || '*Chưa có nội dung đề bài.*'} />
              </div>
            )}
          </div>
        </div>

        <div className="form-actions" style={{ justifyContent: 'space-between', flexWrap: 'wrap' }}>
          <div style={{ display: 'flex', gap: '.6rem', flexWrap: 'wrap' }}>
            <button
              type="submit"
              className="btn btn-primary"
              disabled={saving || editingIsBank || !isKeyValid}
            >
              <Save /> {saving ? 'Đang lưu…' : editingSlug ? 'Cập nhật đề ER' : 'Lưu đề ER'}
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => setShowExportFiles((v) => !v)}
            >
              <FileCode2 /> {showExportFiles ? 'Ẩn file problem-bank' : 'Xem problem.toml / key.er'}
            </button>
          </div>
          {!isKeyValid && (
            <span className="muted small">
              Cần đáp án đọc được bằng <code>parseEr</code> và không có lỗi <code>validateEr</code> mới lưu được.
            </span>
          )}
        </div>
      </form>

      {showExportFiles && (
        <div className="card">
          <div className="card-head">
            <h2>Xuất file <code>problem-bank/er/{slug || 'slug-de'}/</code></h2>
          </div>
          <div className="card-body form">
            <div className="field">
              <span className="label">problem.toml</span>
              <pre className="mono small" style={{ margin: 0, padding: '.75rem', background: 'var(--surface-2)', borderRadius: 'var(--radius-sm)' }}>
                {buildErProblemToml(buildDraft())}
              </pre>
            </div>
            <div className="field">
              <span className="label">key.er</span>
              <pre className="mono small" style={{ margin: 0, padding: '.75rem', background: 'var(--surface-2)', borderRadius: 'var(--radius-sm)' }}>
                {keyText.trim()}
              </pre>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
