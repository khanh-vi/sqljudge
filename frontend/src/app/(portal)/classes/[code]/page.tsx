'use client';

import * as React from 'react';
import Link from 'next/link';
import { useParams } from 'next/navigation';
import { Check, Clock, Download, Plus, RefreshCw, Users } from 'lucide-react';
import type { Classroom, Problem, StudentGrade } from '@/types/fulgor';
import { ApiHttpError, getDataProvider } from '@/services/data-provider';
import { isLiveApiMode } from '@/services/auth-session';
import {
  DIFFICULTY_LABEL,
  formatDateTime,
  formatShort,
  isOrganizer,
  useAuthSession,
  useCurrentUser,
  useNow,
  useRole,
} from '@/lib/ui';
import { Avatar, Countdown, Empty, Loading } from '@/components/ui-kit';

function toLocalInput(d: Date): string {
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

interface LoadedClassState {
  cls: Classroom | null;
  classError: { status?: number; message: string } | null;
  grades: StudentGrade[];
  gradesError: string | null;
}

export default function ClassDetailPage() {
  const { code: raw } = useParams<{ code: string }>();
  const code = decodeURIComponent(raw);
  const provider = getDataProvider();
  const role = useRole();
  const session = useAuthSession();
  const currentUser = useCurrentUser();
  const now = useNow(60000);
  const teacher = isOrganizer(role);
  const sessionUserId = session?.user.id ?? null;

  const [reloadKey, setReloadKey] = React.useState(0);
  const [loading, setLoading] = React.useState(true);
  const [state, setState] = React.useState<LoadedClassState>({
    cls: null,
    classError: null,
    grades: [],
    gradesError: null,
  });

  // Tham gia nhanh bằng mã mời nếu mở link lớp chưa tham gia
  const [joinInviteCode, setJoinInviteCode] = React.useState('');
  const [joiningFromDetail, setJoiningFromDetail] = React.useState(false);
  const [joinDetailErr, setJoinDetailErr] = React.useState<string | null>(null);
  const [regeneratingCode, setRegeneratingCode] = React.useState(false);

  // Xuất CSV từ server thật
  const [exporting, setExporting] = React.useState(false);
  const [actionMsg, setActionMsg] = React.useState<{ ok: boolean; text: string } | null>(null);

  // Form giao bài tập (giáo viên / admin)
  const [showAssignForm, setShowAssignForm] = React.useState(false);
  const [assignTitle, setAssignTitle] = React.useState('');
  const [assignDesc, setAssignDesc] = React.useState('');
  const [assignDeadline, setAssignDeadline] = React.useState('');
  const [allowLate, setAllowLate] = React.useState(true);
  const [latePenaltyPct, setLatePenaltyPct] = React.useState(20);
  const [pickedProblemIds, setPickedProblemIds] = React.useState<number[]>([]);
  const [availableProblems, setAvailableProblems] = React.useState<Problem[] | null>(null);
  const [loadingProblems, setLoadingProblems] = React.useState(false);
  const [assignSaving, setAssignSaving] = React.useState(false);
  const [assignError, setAssignError] = React.useState<string | null>(null);

  React.useEffect(() => {
    const d = new Date(Date.now() + 7 * 24 * 3600 * 1000);
    d.setHours(23, 59, 0, 0);
    setAssignDeadline(toLocalInput(d));
  }, []);

  React.useEffect(() => {
    let alive = true;
    setLoading(true);

    (async () => {
      let cls: Classroom | null = null;
      let classError: { status?: number; message: string } | null = null;

      try {
        cls = await provider.getClassroomByCode(code);
      } catch (err) {
        classError = {
          status: err instanceof ApiHttpError ? err.status : undefined,
          message: err instanceof Error ? err.message : 'Không thể tải thông tin lớp học.',
        };
      }

      let grades: StudentGrade[] = [];
      let gradesError: string | null = null;
      if (cls) {
        try {
          grades = await provider.getStudentGrades(cls.code);
        } catch (err) {
          gradesError = err instanceof Error ? err.message : 'Không thể tải bảng điểm.';
        }
      }

      if (alive) {
        setState({ cls, classError, grades, gradesError });
        setLoading(false);
      }
    })();

    return () => {
      alive = false;
    };
  }, [code, sessionUserId, reloadKey, provider]);

  React.useEffect(() => {
    if (!teacher || !showAssignForm || availableProblems !== null) return;
    let alive = true;
    setLoadingProblems(true);
    provider
      .getProblems()
      .then((list) => {
        if (alive) setAvailableProblems(list);
      })
      .catch((err) => {
        if (alive) {
          setAssignError(err instanceof Error ? err.message : 'Không thể tải danh sách đề.');
        }
      })
      .finally(() => {
        if (alive) setLoadingProblems(false);
      });
    return () => {
      alive = false;
    };
  }, [teacher, showAssignForm, availableProblems, provider]);

  const handleQuickJoin = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = joinInviteCode.trim();
    if (!trimmed) {
      setJoinDetailErr('Nhập mã mời vào lớp do giáo viên cung cấp.');
      return;
    }
    setJoiningFromDetail(true);
    setJoinDetailErr(null);
    try {
      await provider.joinClassroom(trimmed);
      setJoinInviteCode('');
      setReloadKey((k) => k + 1);
    } catch (err) {
      setJoinDetailErr(err instanceof Error ? err.message : 'Không thể tham gia lớp học.');
    } finally {
      setJoiningFromDetail(false);
    }
  };

  const handleRegenerateInvite = async (cls: Classroom) => {
    setRegeneratingCode(true);
    setActionMsg(null);
    try {
      const res = await provider.regenerateClassInviteCode(cls.code);
      setActionMsg({ ok: true, text: `Đã tạo mã mời mới: ${res.invite_code}` });
      setReloadKey((k) => k + 1);
    } catch (err) {
      setActionMsg({
        ok: false,
        text: err instanceof Error ? err.message : 'Không thể tạo lại mã mời.',
      });
    } finally {
      setRegeneratingCode(false);
    }
  };

  const handleExportCsv = async (cls: Classroom) => {
    setExporting(true);
    setActionMsg(null);
    try {
      const { filename, blob } = await provider.exportClassroomGradebookCsv(cls.code);
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = filename;
      a.click();
      URL.revokeObjectURL(url);
    } catch (err) {
      setActionMsg({
        ok: false,
        text: err instanceof Error ? err.message : 'Xuất bảng điểm CSV thất bại.',
      });
    } finally {
      setExporting(false);
    }
  };

  const toggleProblemPick = (id: number) => {
    setPickedProblemIds((prev) => (prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]));
  };

  const handleCreateAssignment = async (e: React.FormEvent, cls: Classroom) => {
    e.preventDefault();
    const title = assignTitle.trim();
    const deadlineMs = Date.parse(assignDeadline);
    if (!title) {
      setAssignError('Nhập tiêu đề bài tập.');
      return;
    }
    if (!Number.isFinite(deadlineMs)) {
      setAssignError('Chọn hạn nộp hợp lệ.');
      return;
    }
    if (allowLate && (latePenaltyPct < 0 || latePenaltyPct > 100 || !Number.isFinite(latePenaltyPct))) {
      setAssignError('Tỷ lệ trừ điểm nộp muộn phải từ 0 đến 100%.');
      return;
    }
    if (pickedProblemIds.length === 0) {
      setAssignError('Chọn ít nhất 1 bài tập từ ngân hàng đề.');
      return;
    }

    setAssignSaving(true);
    setAssignError(null);
    try {
      await provider.createAssignment(cls.code, {
        title,
        description_md: assignDesc.trim() || undefined,
        deadline: new Date(deadlineMs).toISOString(),
        allow_late: allowLate,
        late_penalty_pct: allowLate ? Math.round(latePenaltyPct) : 0,
        problem_ids: pickedProblemIds,
      });
      setAssignTitle('');
      setAssignDesc('');
      setPickedProblemIds([]);
      setShowAssignForm(false);
      setActionMsg({ ok: true, text: `Đã giao bài tập "${title}".` });
      setReloadKey((k) => k + 1);
    } catch (err) {
      setAssignError(err instanceof Error ? err.message : 'Giao bài tập thất bại.');
    } finally {
      setAssignSaving(false);
    }
  };

  if (loading || now === null) {
    return (
      <div className="container">
        <Loading />
      </div>
    );
  }

  const { cls, classError, grades: rawGrades, gradesError } = state;

  if (classError) {
    const isUnauth = classError.status === 401 || (isLiveApiMode() && session === null);
    const isForbidden = classError.status === 403;
    return (
      <div className="container">
        <nav className="breadcrumb">
          <Link href="/classes">Lớp học</Link>
          <span className="sep">/</span>
          <span className="mono">{code}</span>
        </nav>
        <div className="card">
          <Empty
            icon={<Users />}
            title={
              isUnauth
                ? 'Vui lòng đăng nhập để xem lớp học'
                : isForbidden
                  ? `Bạn chưa tham gia lớp ${code}`
                  : 'Không thể tải thông tin lớp'
            }
          >
            {isUnauth ? (
              <Link className="btn btn-primary" href="/login">
                Đi tới trang đăng nhập
              </Link>
            ) : isForbidden ? (
              <form
                onSubmit={handleQuickJoin}
                style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: '.75rem' }}
              >
                <span>Nhập mã mời vào lớp để xem bài tập và bảng điểm.</span>
                {joinDetailErr && <div className="msg msg-error">{joinDetailErr}</div>}
                <div style={{ display: 'flex', gap: '.6rem', flexWrap: 'wrap', justifyContent: 'center' }}>
                  <input
                    className="mono"
                    value={joinInviteCode}
                    onChange={(e) => setJoinInviteCode(e.target.value)}
                    maxLength={16}
                    placeholder="Nhập mã mời (VD: A1B2C3D4)"
                    disabled={joiningFromDetail}
                    style={{ maxWidth: 220 }}
                  />
                  <button type="submit" className="btn btn-primary" disabled={joiningFromDetail}>
                    {joiningFromDetail ? 'Đang tham gia…' : 'Tham gia lớp'}
                  </button>
                  <Link className="btn btn-ghost" href="/classes">
                    Quay lại danh sách lớp
                  </Link>
                </div>
              </form>
            ) : (
              <>
                <span style={{ display: 'block', marginBottom: '.6rem' }}>{classError.message}</span>
                <Link href="/classes">Quay lại danh sách lớp →</Link>
              </>
            )}
          </Empty>
        </div>
      </div>
    );
  }

  if (!cls) {
    return (
      <div className="container">
        <div className="card">
          <Empty icon={<Users />} title="Không tìm thấy lớp">
            <Link href="/classes">Quay lại danh sách lớp →</Link>
          </Empty>
        </div>
      </div>
    );
  }

  const grades = [...rawGrades].sort((a, b) => a.student_code.localeCompare(b.student_code));
  const myCode = currentUser?.studentCode ?? currentUser?.username;
  const me =
    (myCode ? grades.find((g) => g.student_code === myCode) : undefined) ??
    (!teacher && grades.length === 1 ? grades[0] : undefined);

  return (
    <div className={`container${teacher ? ' wide' : ''}`}>
      <nav className="breadcrumb">
        <Link href="/classes">Lớp học</Link>
        <span className="sep">/</span>
        <span className="mono">{cls.code}</span>
      </nav>
      <div className="page-head">
        <div>
          <h1>{cls.name}</h1>
          <p className="subtitle">
            {cls.semester} · {cls.instructor_name}
          </p>
        </div>
        {teacher && (
          <div className="page-actions" style={{ display: 'flex', gap: '.6rem', flexWrap: 'wrap' }}>
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => {
                setAssignError(null);
                setShowAssignForm((v) => !v);
              }}
            >
              <Plus /> {showAssignForm ? 'Đóng form giao bài' : 'Giao bài tập'}
            </button>
            {grades.length > 0 && (
              <button
                type="button"
                className="btn"
                onClick={() => handleExportCsv(cls)}
                disabled={exporting}
              >
                <Download /> {exporting ? 'Đang xuất…' : 'Tải bảng điểm CSV (Excel)'}
              </button>
            )}
          </div>
        )}
      </div>

      {actionMsg && (
        <div className={`msg ${actionMsg.ok ? 'msg-success' : 'msg-error'}`} style={{ marginBottom: '1rem' }}>
          {actionMsg.text}
        </div>
      )}

      {teacher && showAssignForm && (
        <div className="card" style={{ marginBottom: '1.4rem' }}>
          <div className="card-head">
            <h2>Giao bài tập mới</h2>
            <span className="muted small">{pickedProblemIds.length} đề đã chọn</span>
          </div>
          <div className="card-body">
            <form className="form" onSubmit={(e) => handleCreateAssignment(e, cls)}>
              {assignError && <div className="msg msg-error">{assignError}</div>}
              <div className="form-row">
                <div className="field">
                  <label htmlFor="assign_title">Tiêu đề bài tập</label>
                  <input
                    id="assign_title"
                    value={assignTitle}
                    onChange={(e) => setAssignTitle(e.target.value)}
                    maxLength={200}
                    placeholder="Lab 02 - Truy vấn JOIN và GROUP BY"
                    required
                  />
                </div>
                <div className="field">
                  <label htmlFor="assign_deadline">Hạn nộp</label>
                  <input
                    id="assign_deadline"
                    type="datetime-local"
                    value={assignDeadline}
                    onChange={(e) => setAssignDeadline(e.target.value)}
                    required
                  />
                </div>
              </div>

              <div className="field">
                <label htmlFor="assign_desc">Ghi chú / yêu cầu thêm</label>
                <input
                  id="assign_desc"
                  value={assignDesc}
                  onChange={(e) => setAssignDesc(e.target.value)}
                  placeholder="Ví dụ: Hoàn thành các câu truy vấn trên CSDL QLBH."
                />
              </div>

              <div className="form-row">
                <div className="field field-check" style={{ alignSelf: 'center' }}>
                  <label>
                    <input
                      type="checkbox"
                      checked={allowLate}
                      onChange={(e) => setAllowLate(e.target.checked)}
                    />
                    Cho phép nộp muộn sau hạn
                  </label>
                </div>
                {allowLate && (
                  <div className="field">
                    <label htmlFor="late_penalty">Trừ điểm khi nộp muộn (%)</label>
                    <input
                      id="late_penalty"
                      type="number"
                      min={0}
                      max={100}
                      value={latePenaltyPct}
                      onChange={(e) => setLatePenaltyPct(Number(e.target.value))}
                    />
                    <span className="helptext">Ví dụ 20% → bài AC sau hạn vẫn được 80% điểm tối đa.</span>
                  </div>
                )}
              </div>

              <div className="field">
                <span className="label">Chọn đề bài</span>
                {loadingProblems ? (
                  <Loading text="Đang tải ngân hàng đề…" />
                ) : (
                  <div className="choices">
                    {(availableProblems ?? []).map((p) => (
                      <label key={p.id} style={{ gap: '.5rem' }}>
                        <input
                          type="checkbox"
                          checked={pickedProblemIds.includes(p.id)}
                          onChange={() => toggleProblemPick(p.id)}
                        />
                        <span style={{ flex: 1, minWidth: 0 }}>
                          <span className="mono small" style={{ marginRight: '.4rem' }}>{p.code}</span>
                          {p.title}
                        </span>
                        <span className="muted small">
                          {DIFFICULTY_LABEL[p.difficulty] ?? p.difficulty}
                        </span>
                      </label>
                    ))}
                    {availableProblems && availableProblems.length === 0 && (
                      <div className="muted small" style={{ padding: '.4rem' }}>
                        Chưa có đề nào khả dụng.
                      </div>
                    )}
                  </div>
                )}
              </div>

              <div className="form-actions">
                <button type="submit" className="btn btn-primary" disabled={assignSaving}>
                  {assignSaving ? 'Đang lưu…' : 'Giao bài tập'}
                </button>
                <button type="button" className="btn btn-ghost" onClick={() => setShowAssignForm(false)}>
                  Huỷ
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      <div className="two-col">
        <div>
          <div className="card">
            <div className="card-head">
              <h2>Bài tập được giao</h2>
              <span className="muted small">{cls.assignments.length} bài</span>
            </div>
            <div className="card-body" style={{ display: 'flex', flexDirection: 'column', gap: '1rem' }}>
              {cls.assignments.map((a) => {
                const deadlineMs = Date.parse(a.deadline);
                const isOpen = Number.isFinite(deadlineMs) ? deadlineMs >= now : true;
                const problems = a.problems ?? [];
                return (
                  <div
                    key={a.id}
                    style={{
                      border: '1px solid var(--border)',
                      borderRadius: 'var(--radius-sm)',
                      padding: '.9rem 1rem',
                      background: 'var(--surface-2)',
                    }}
                  >
                    <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-start', gap: '.75rem', flexWrap: 'wrap' }}>
                      <div>
                        <strong style={{ fontSize: '.98rem' }}>{a.title}</strong>
                        {a.description_md && (
                          <p className="muted small" style={{ margin: '.25rem 0 0' }}>{a.description_md}</p>
                        )}
                      </div>
                      <div style={{ display: 'flex', gap: '.4rem', alignItems: 'center', flexWrap: 'wrap' }}>
                        <span className="badge">{a.problem_count} đề</span>
                        {isOpen ? (
                          <span className="badge badge-ok badge-dot">Đang mở</span>
                        ) : a.allow_late ? (
                          <span className="badge badge-accent">Nộp muộn (-{a.late_penalty_pct ?? 0}%)</span>
                        ) : (
                          <span className="badge badge-bad">Đã đóng</span>
                        )}
                      </div>
                    </div>

                    <div className="muted small" style={{ marginTop: '.45rem' }}>
                      Hạn nộp: <strong style={{ color: 'var(--text)' }}>{formatDateTime(a.deadline)}</strong>
                      {a.allow_late
                        ? ` · Nộp muộn trừ ${a.late_penalty_pct ?? 0}%`
                        : ' · Không nhận bài sau hạn'}
                    </div>

                    {problems.length > 0 && (
                      <div style={{ display: 'flex', flexWrap: 'wrap', gap: '.45rem', marginTop: '.75rem' }}>
                        {problems.map((p) => (
                          <Link
                            key={`${a.id}-${p.problem_id}`}
                            href={`/problems/${encodeURIComponent(p.slug)}`}
                            className="btn btn-sm"
                            style={{
                              height: 'auto',
                              minHeight: 32,
                              padding: '.35rem .65rem',
                              gap: '.4rem',
                              whiteSpace: 'normal',
                              textAlign: 'left',
                              lineHeight: 1.35,
                              maxWidth: '100%',
                              borderColor: p.is_solved ? 'var(--ok)' : undefined,
                            }}
                            title={`${p.title} (${p.points}đ)`}
                          >
                            {p.is_solved && (
                              p.is_late_solved
                                ? <Clock style={{ width: 14, height: 14, color: 'var(--accent)' }} />
                                : <Check style={{ width: 14, height: 14, color: 'var(--ok)' }} />
                            )}
                            <span className="mono" style={{ fontWeight: 600 }}>{p.code}</span>
                            <span>{p.title}</span>
                          </Link>
                        ))}
                      </div>
                    )}
                  </div>
                );
              })}

              {cls.assignments.length === 0 && (
                <div className="muted small" style={{ textAlign: 'center', padding: '1rem 0' }}>
                  Lớp chưa có bài tập nào được giao.
                </div>
              )}
            </div>
          </div>

          <div className="table-card" style={{ marginTop: '1.4rem' }}>
            <div className="card-head">
              <h2>Bảng điểm</h2>
              <span className="muted small">
                {teacher ? `${grades.length} học sinh` : me ? 'Kết quả của bạn' : `${grades.length} học sinh`}
              </span>
            </div>
            {gradesError ? (
              <div className="card-body">
                <div className="msg msg-error" style={{ margin: 0 }}>{gradesError}</div>
              </div>
            ) : (
              <div className="table-scroll">
                <table className="table">
                  <thead>
                    <tr>
                      <th>Học sinh</th>
                      <th>MSSV</th>
                      <th className="num">Đã giải</th>
                      <th className="num">Điểm hệ 10</th>
                      <th className="num hide-sm">Lần nộp</th>
                      <th className="hide-sm">Nộp gần nhất</th>
                    </tr>
                  </thead>
                  <tbody>
                    {grades.map((g) => {
                      const isMine = me !== undefined && g.student_code === me.student_code;
                      return (
                        <tr
                          key={g.student_code}
                          style={
                            isMine
                              ? { background: 'color-mix(in srgb, var(--accent) 8%, transparent)' }
                              : undefined
                          }
                        >
                          <td>
                            <div className="user-cell">
                              <Avatar name={g.full_name} />
                              <span>{g.full_name}</span>
                              {isMine && <span className="badge badge-accent">Bạn</span>}
                            </div>
                          </td>
                          <td className="mono">{g.student_code}</td>
                          <td className="num">
                            {g.solved_problems}/{g.total_problems}
                          </td>
                          <td className="num">
                            <strong className={g.grade_10 >= 5 ? 'text-ok' : 'text-bad'}>
                              {g.grade_10.toFixed(2)}
                            </strong>
                          </td>
                          <td className="num hide-sm">{g.submissions_count}</td>
                          <td className="hide-sm muted nowrap">{formatShort(g.last_submission_at)}</td>
                        </tr>
                      );
                    })}
                    {grades.length === 0 && (
                      <tr className="empty-row">
                        <td colSpan={6}>Lớp chưa có dữ liệu bảng điểm.</td>
                      </tr>
                    )}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </div>

        <aside className="card side">
          <div className="card-body">
            {me && (
              <>
                <div className="eyebrow">Điểm của bạn</div>
                <div className="progress-label">
                  <strong>
                    {me.grade_10.toFixed(2)}
                    <span className="muted" style={{ fontSize: '1rem', fontWeight: 500 }}>
                      /10
                    </span>
                  </strong>
                  <span className="muted small">
                    {me.solved_problems}/{me.total_problems} đề
                  </span>
                </div>
                <div className="progress">
                  <span style={{ width: `${Math.min(100, Math.max(0, me.grade_10 * 10))}%` }} />
                </div>
                <hr />
              </>
            )}
            <dl className="facts-list">
              <div>
                <dt>Mã lớp</dt>
                <dd className="mono">{cls.code}</dd>
              </div>
              {cls.invite_code && (
                <div>
                  <dt>Mã mời vào lớp</dt>
                  <dd style={{ display: 'flex', alignItems: 'center', gap: '.45rem', flexWrap: 'wrap' }}>
                    <span className="mono" style={{ fontWeight: 700 }}>{cls.invite_code}</span>
                    <button
                      type="button"
                      className="btn btn-ghost btn-sm"
                      disabled={regeneratingCode}
                      onClick={() => handleRegenerateInvite(cls)}
                      title="Đổi mã mời mới (mã cũ sẽ hết hiệu lực)"
                    >
                      <RefreshCw style={{ width: 13, height: 13 }} />{' '}
                      {regeneratingCode ? 'Đang đổi…' : 'Đổi mã'}
                    </button>
                  </dd>
                </div>
              )}
              <div>
                <dt>Học kỳ</dt>
                <dd>{cls.semester}</dd>
              </div>
              <div>
                <dt>Giảng viên</dt>
                <dd>{cls.instructor_name}</dd>
              </div>
              <div>
                <dt>Sĩ số</dt>
                <dd>{cls.student_count}</dd>
              </div>
              <div>
                <dt>Số đề</dt>
                <dd>{cls.problem_count}</dd>
              </div>
              {(() => {
                const next = cls.assignments
                  .filter((a) => Date.parse(a.deadline) > now)
                  .sort((a, b) => Date.parse(a.deadline) - Date.parse(b.deadline))[0];
                return next ? (
                  <div>
                    <dt>Hạn gần nhất</dt>
                    <dd>
                      <Countdown target={next.deadline} />
                    </dd>
                  </div>
                ) : null;
              })()}
            </dl>
          </div>
        </aside>
      </div>
    </div>
  );
}
