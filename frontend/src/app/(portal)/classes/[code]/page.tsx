'use client';

import * as React from 'react';
import Link from 'next/link';
import { useParams, useRouter } from 'next/navigation';
import { Check, Clock, Copy, Download, LogOut, Pencil, Plus, Printer, RefreshCw, Trash2, UserMinus, Users } from 'lucide-react';
import type { Classroom, ClassroomAssignment, StudentGrade } from '@/types/fulgor';
import { ApiHttpError, getDataProvider } from '@/services/data-provider';
import { isLiveApiMode } from '@/services/auth-session';
import { ClassPractice } from '@/components/classes/ClassPractice';
import {
  downloadBlob,
  formatDateTime,
  formatShort,
  isOrganizer,
  useAuthSession,
  useCurrentUser,
  useNow,
  useRole,
} from '@/lib/ui';
import {
  defaultAssignmentDeadline,
  formatVietnamDateTimeLocal,
  parseVietnamDateTimeLocal,
} from '@/lib/assignment-deadline';
import { withOrigin } from '@/lib/nav';
import { PageNav } from '@/components/PageNav';
import { Avatar, Countdown, Empty, Loading } from '@/components/ui-kit';
import { ProblemChoices, loadPickableProblems, type PickableProblem } from '@/components/ProblemChoices';

interface LoadedClassState {
  cls: Classroom | null;
  classError: { status?: number; message: string } | null;
  grades: StudentGrade[];
  gradesError: string | null;
}

export default function ClassDetailPage() {
  const { code: raw } = useParams<{ code: string }>();
  const router = useRouter();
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
  const [inviteCopied, setInviteCopied] = React.useState(false);

  // Xuất CSV từ server thật
  const [exporting, setExporting] = React.useState(false);
  const [actionMsg, setActionMsg] = React.useState<{ ok: boolean; text: string } | null>(null);

  // Vừa tham gia hoặc vừa tạo lớp ở trang danh sách: báo một lần rồi bỏ tham số khỏi địa chỉ.
  React.useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    if (params.has('joined')) {
      setActionMsg({ ok: true, text: 'Bạn đã vào lớp. Bài tập giảng viên giao nằm ngay bên dưới.' });
    } else if (params.has('created')) {
      setActionMsg({ ok: true, text: 'Đã tạo lớp. Sao chép mã mời ở khung bên phải để gửi cho sinh viên, rồi bấm "Giao bài tập".' });
    } else {
      return;
    }
    window.history.replaceState(null, '', window.location.pathname);
  }, []);

  // Sửa / Xoá lớp học (giảng viên / admin)
  const [showEditClass, setShowEditClass] = React.useState(false);
  const [editClassName, setEditClassName] = React.useState('');
  const [editClassSemester, setEditClassSemester] = React.useState('');
  const [savingClass, setSavingClass] = React.useState(false);
  const [deletingClass, setDeletingClass] = React.useState(false);
  const [editClassError, setEditClassError] = React.useState<string | null>(null);

  // Xoá thành viên / Rời lớp (#88)
  const [removingMemberKey, setRemovingMemberKey] = React.useState<string | null>(null);

  // Form giao / sửa bài tập (giảng viên / admin)
  const [showAssignForm, setShowAssignForm] = React.useState(false);
  const [editingAssignmentId, setEditingAssignmentId] = React.useState<number | null>(null);
  const [originalEditDeadline, setOriginalEditDeadline] = React.useState<string>('');
  const [assignTitle, setAssignTitle] = React.useState('');
  const [assignDesc, setAssignDesc] = React.useState('');
  const [assignDeadline, setAssignDeadline] = React.useState('');
  const [allowLate, setAllowLate] = React.useState(true);
  const [latePenaltyPct, setLatePenaltyPct] = React.useState(20);
  const [pickedProblemIds, setPickedProblemIds] = React.useState<number[]>([]);
  const [availableProblems, setAvailableProblems] = React.useState<PickableProblem[] | null>(null);
  const [loadingProblems, setLoadingProblems] = React.useState(false);
  const [assignSaving, setAssignSaving] = React.useState(false);
  const [deletingAssignmentId, setDeletingAssignmentId] = React.useState<number | null>(null);
  const [assignError, setAssignError] = React.useState<string | null>(null);

  React.useEffect(() => {
    setAssignDeadline(defaultAssignmentDeadline(new Date()));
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

  const isClassInstructor = state.cls ? (state.cls.is_instructor ?? teacher) : teacher;

  React.useEffect(() => {
    if (!isClassInstructor || !showAssignForm || availableProblems !== null) return;
    let alive = true;
    setLoadingProblems(true);
    loadPickableProblems(sessionUserId)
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
  }, [isClassInstructor, showAssignForm, availableProblems, sessionUserId]);

  const handleQuickJoin = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = joinInviteCode.trim();
    if (!trimmed) {
      setJoinDetailErr('Nhập mã mời vào lớp do giảng viên cung cấp.');
      return;
    }
    setJoiningFromDetail(true);
    setJoinDetailErr(null);
    try {
      await provider.joinClassroom(trimmed);
      setJoinInviteCode('');
      setActionMsg({ ok: true, text: 'Bạn đã vào lớp. Bài tập giảng viên giao nằm ngay bên dưới.' });
      setReloadKey((k) => k + 1);
    } catch (err) {
      setJoinDetailErr(err instanceof Error ? err.message : 'Không thể tham gia lớp học.');
    } finally {
      setJoiningFromDetail(false);
    }
  };

  const copyInvite = async (inviteCode: string) => {
    try {
      await navigator.clipboard.writeText(inviteCode);
      setInviteCopied(true);
      setTimeout(() => setInviteCopied(false), 1800);
    } catch {
      setActionMsg({ ok: false, text: `Trình duyệt không cho sao chép. Mã mời là ${inviteCode}.` });
    }
  };

  const handleRegenerateInvite = async (cls: Classroom) => {
    if (!window.confirm('Đổi mã mời? Mã cũ sẽ không dùng được nữa. Sinh viên đã vào lớp không bị ảnh hưởng.')) return;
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

  const handleLeaveClass = async (cls: Classroom) => {
    if (
      typeof window !== 'undefined' &&
      !window.confirm(`Bạn có chắc muốn rời khỏi lớp "${cls.code} – ${cls.name}"?`)
    ) {
      return;
    }
    setRemovingMemberKey('me');
    setActionMsg(null);
    try {
      await provider.removeClassMember(cls.code, 'me');
      router.push('/classes');
    } catch (err) {
      setActionMsg({
        ok: false,
        text: err instanceof Error ? err.message : 'Không thể rời khỏi lớp học.',
      });
      setRemovingMemberKey(null);
    }
  };

  const handleRemoveMember = async (cls: Classroom, grade: StudentGrade) => {
    if (grade.user_id === undefined) return;
    if (
      typeof window !== 'undefined' &&
      !window.confirm(`Xoá sinh viên "${grade.full_name} (${grade.student_code})" khỏi lớp ${cls.code}?`)
    ) {
      return;
    }
    const key = String(grade.user_id);
    setRemovingMemberKey(key);
    setActionMsg(null);
    try {
      await provider.removeClassMember(cls.code, grade.user_id);
      setActionMsg({ ok: true, text: `Đã xoá ${grade.full_name} khỏi lớp.` });
      setReloadKey((k) => k + 1);
    } catch (err) {
      setActionMsg({
        ok: false,
        text: err instanceof Error ? err.message : 'Không thể xoá thành viên khỏi lớp.',
      });
    } finally {
      setRemovingMemberKey(null);
    }
  };

  const handleExportCsv = async (cls: Classroom) => {
    setExporting(true);
    setActionMsg(null);
    try {
      const { filename, blob } = await provider.exportClassroomGradebookCsv(cls.id);
      downloadBlob(filename, blob);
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

  const resetAssignForm = () => {
    setEditingAssignmentId(null);
    setOriginalEditDeadline('');
    setAssignTitle('');
    setAssignDesc('');
    setAssignDeadline(defaultAssignmentDeadline(new Date()));
    setAllowLate(true);
    setLatePenaltyPct(20);
    setPickedProblemIds([]);
    setAssignError(null);
  };

  const openEditClass = (cls: Classroom) => {
    setEditClassName(cls.name);
    setEditClassSemester(cls.semester);
    setEditClassError(null);
    setShowEditClass((v) => !v);
  };

  const handleUpdateClass = async (e: React.FormEvent, cls: Classroom) => {
    e.preventDefault();
    const name = editClassName.trim();
    const semester = editClassSemester.trim();
    if (!name || name.length > 255) {
      setEditClassError('Tên lớp phải dài từ 1 đến 255 ký tự.');
      return;
    }
    if (!semester || semester.length > 30) {
      setEditClassError('Học kỳ phải dài từ 1 đến 30 ký tự.');
      return;
    }
    setSavingClass(true);
    setEditClassError(null);
    setActionMsg(null);
    try {
      await provider.updateClassroom(cls.code, { name, semester });
      setShowEditClass(false);
      setActionMsg({ ok: true, text: 'Đã cập nhật thông tin lớp học.' });
      setReloadKey((k) => k + 1);
    } catch (err) {
      setEditClassError(err instanceof Error ? err.message : 'Cập nhật lớp học thất bại.');
    } finally {
      setSavingClass(false);
    }
  };

  const handleDeleteClass = async (cls: Classroom) => {
    if (
      typeof window !== 'undefined' &&
      !window.confirm(`Bạn có chắc muốn xoá lớp "${cls.code} – ${cls.name}"? Lớp sẽ được ẩn khỏi hệ thống.`)
    ) {
      return;
    }
    setDeletingClass(true);
    setActionMsg(null);
    try {
      await provider.deleteClassroom(cls.code);
      router.push('/classes');
    } catch (err) {
      setActionMsg({
        ok: false,
        text: err instanceof Error ? err.message : 'Xoá lớp học thất bại.',
      });
      setDeletingClass(false);
    }
  };

  const openEditAssignment = (assignment: ClassroomAssignment) => {
    const deadlineDate = new Date(assignment.deadline);
    const localDeadline = Number.isFinite(deadlineDate.getTime())
      ? formatVietnamDateTimeLocal(deadlineDate)
      : '';
    setEditingAssignmentId(assignment.id);
    setOriginalEditDeadline(localDeadline);
    setAssignTitle(assignment.title);
    setAssignDesc(assignment.description_md ?? '');
    setAssignDeadline(localDeadline);
    setAllowLate(Boolean(assignment.allow_late));
    setLatePenaltyPct(assignment.late_penalty_pct ?? 20);
    setPickedProblemIds((assignment.problems ?? []).map((p) => p.problem_id));
    setAssignError(null);
    setShowAssignForm(true);
  };

  const handleDeleteAssignment = async (cls: Classroom, assignment: ClassroomAssignment) => {
    if (
      typeof window !== 'undefined' &&
      !window.confirm(`Bạn có chắc muốn xoá bài tập "${assignment.title}"?`)
    ) {
      return;
    }
    setDeletingAssignmentId(assignment.id);
    setActionMsg(null);
    try {
      await provider.deleteAssignment(cls.code, assignment.id);
      if (editingAssignmentId === assignment.id) {
        resetAssignForm();
        setShowAssignForm(false);
      }
      setActionMsg({ ok: true, text: `Đã xoá bài tập "${assignment.title}".` });
      setReloadKey((k) => k + 1);
    } catch (err) {
      setActionMsg({
        ok: false,
        text: err instanceof Error ? err.message : 'Xoá bài tập thất bại.',
      });
    } finally {
      setDeletingAssignmentId(null);
    }
  };

  const handleSaveAssignment = async (e: React.FormEvent, cls: Classroom) => {
    e.preventDefault();
    const title = assignTitle.trim();
    const deadlineMs = parseVietnamDateTimeLocal(assignDeadline);
    if (!title || title.length > 255) {
      setAssignError('Tiêu đề bài tập phải dài từ 1 đến 255 ký tự.');
      return;
    }
    if (!Number.isFinite(deadlineMs)) {
      setAssignError('Chọn hạn nộp hợp lệ.');
      return;
    }
    const deadlineChanged = editingAssignmentId === null || assignDeadline !== originalEditDeadline;
    if (deadlineChanged && deadlineMs <= Date.now()) {
      setAssignError('Hạn nộp bài tập phải ở thời điểm trong tương lai.');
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
    const payload = {
      title,
      description_md: assignDesc.trim() || undefined,
      deadline: new Date(deadlineMs).toISOString(),
      allow_late: allowLate,
      late_penalty_pct: allowLate ? Math.round(latePenaltyPct) : 0,
      problem_ids: pickedProblemIds,
    };
    try {
      if (editingAssignmentId !== null) {
        await provider.updateAssignment(cls.code, editingAssignmentId, payload);
        setActionMsg({ ok: true, text: `Đã cập nhật bài tập "${title}".` });
      } else {
        await provider.createAssignment(cls.code, payload);
        setActionMsg({ ok: true, text: `Đã giao bài tập "${title}".` });
      }
      resetAssignForm();
      setShowAssignForm(false);
      setReloadKey((k) => k + 1);
    } catch (err) {
      setAssignError(
        err instanceof Error
          ? err.message
          : editingAssignmentId !== null
            ? 'Cập nhật bài tập thất bại.'
            : 'Giao bài tập thất bại.'
      );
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
        <PageNav parent="/classes">
          <Link href="/classes">Lớp học</Link>
          <span className="sep">/</span>
          <span className="mono">{code}</span>
        </PageNav>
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
              <Link className="btn btn-primary" href={`/login?next=${encodeURIComponent(`/classes/${encodeURIComponent(code)}`)}`}>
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

  const isInstructor = cls.is_instructor ?? teacher;
  const grades = [...rawGrades].sort((a, b) => a.student_code.localeCompare(b.student_code));
  const myCode = currentUser?.studentCode ?? currentUser?.username;
  const me =
    (myCode ? grades.find((g) => g.student_code === myCode) : undefined) ??
    (!isInstructor && grades.length === 1 ? grades[0] : undefined);
  const detailColumns = grades[0]?.problem_details ?? [];
  const problemSlugs = new Map(
    cls.assignments.flatMap((a) => a.problems ?? []).map((p) => [p.problem_id, p.slug] as const)
  );
  const studentWorkHref = (username: string, problem?: string) => {
    const params = new URLSearchParams({ user: username, class: cls.code });
    if (problem) params.set('problem', problem);
    return `/submissions?${params.toString()}`;
  };
  const hasDueAssignments = grades.some((g) => (g.due_total_problems ?? 0) > 0);

  return (
    <div className={`container${isInstructor ? ' wide' : ''}`}>
      <PageNav parent="/classes">
        <Link href="/classes">Lớp học</Link>
        <span className="sep">/</span>
        <span className="mono">{cls.code}</span>
      </PageNav>
      <div className="page-head">
        <div>
          <h1>{cls.name}</h1>
          <p className="subtitle">
            {cls.semester} · {cls.instructor_name}
          </p>
        </div>
        {isInstructor ? (
          <div className="page-actions" style={{ display: 'flex', gap: '.6rem', flexWrap: 'wrap' }}>
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => {
                if (showAssignForm && editingAssignmentId === null) {
                  setShowAssignForm(false);
                } else {
                  resetAssignForm();
                  setShowAssignForm(true);
                }
              }}
            >
              <Plus /> {showAssignForm && editingAssignmentId === null ? 'Đóng form giao bài' : 'Giao bài tập'}
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => openEditClass(cls)}
            >
              <Pencil style={{ width: 15, height: 15 }} /> {showEditClass ? 'Đóng sửa lớp' : 'Sửa lớp'}
            </button>
            <button
              type="button"
              className="btn btn-ghost"
              onClick={() => handleDeleteClass(cls)}
              disabled={deletingClass}
              style={{ color: 'var(--bad)' }}
            >
              <Trash2 style={{ width: 15, height: 15 }} /> {deletingClass ? 'Đang xoá…' : 'Xoá lớp'}
            </button>
            {grades.length > 0 && (
              <button type="button" className="btn" onClick={() => window.print()}>
                <Printer /> In bảng điểm
              </button>
            )}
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
        ) : (
          <div className="page-actions" style={{ display: 'flex', gap: '.6rem', flexWrap: 'wrap' }}>
            <button
              type="button"
              className="btn btn-ghost"
              onClick={() => handleLeaveClass(cls)}
              disabled={removingMemberKey === 'me'}
              style={{ color: 'var(--bad)' }}
            >
              <LogOut style={{ width: 15, height: 15 }} />{' '}
              {removingMemberKey === 'me' ? 'Đang rời lớp…' : 'Rời lớp'}
            </button>
          </div>
        )}
      </div>

      {actionMsg && (
        <div className={`msg ${actionMsg.ok ? 'msg-success' : 'msg-error'}`} style={{ marginBottom: '1rem' }}>
          {actionMsg.text}
        </div>
      )}

      {isInstructor && showEditClass && (
        <div className="card" style={{ marginBottom: '1.4rem' }}>
          <div className="card-head">
            <h2>Chỉnh sửa thông tin lớp học</h2>
            <span className="mono muted small">{cls.code}</span>
          </div>
          <div className="card-body">
            <form className="form" onSubmit={(e) => handleUpdateClass(e, cls)}>
              {editClassError && <div className="msg msg-error">{editClassError}</div>}
              <div className="form-row">
                <div className="field">
                  <label htmlFor="edit_class_name">Tên lớp học</label>
                  <input
                    id="edit_class_name"
                    value={editClassName}
                    onChange={(e) => setEditClassName(e.target.value)}
                    maxLength={255}
                    required
                  />
                </div>
                <div className="field">
                  <label htmlFor="edit_class_semester">Học kỳ</label>
                  <input
                    id="edit_class_semester"
                    value={editClassSemester}
                    onChange={(e) => setEditClassSemester(e.target.value)}
                    maxLength={30}
                    required
                  />
                  <span className="helptext">Tối đa 30 ký tự.</span>
                </div>
              </div>
              <div className="form-actions">
                <button type="submit" className="btn btn-primary" disabled={savingClass}>
                  {savingClass ? 'Đang lưu…' : 'Lưu thay đổi'}
                </button>
                <button type="button" className="btn btn-ghost" onClick={() => setShowEditClass(false)}>
                  Huỷ
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {isInstructor && showAssignForm && (
        <div className="card" style={{ marginBottom: '1.4rem' }}>
          <div className="card-head">
            <h2>{editingAssignmentId !== null ? 'Chỉnh sửa bài tập' : 'Giao bài tập mới'}</h2>
            <span className="muted small">{pickedProblemIds.length} đề đã chọn</span>
          </div>
          <div className="card-body">
            <form className="form" onSubmit={(e) => handleSaveAssignment(e, cls)}>
              {assignError && <div className="msg msg-error">{assignError}</div>}
              <div className="form-row">
                <div className="field">
                  <label htmlFor="assign_title">Tiêu đề bài tập</label>
                  <input
                    id="assign_title"
                    value={assignTitle}
                    onChange={(e) => setAssignTitle(e.target.value)}
                    maxLength={255}
                    placeholder="Lab 02 - Truy vấn JOIN và GROUP BY"
                    required
                  />
                </div>
                <div className="field">
                  <label htmlFor="assign_deadline">Hạn nộp (giờ Việt Nam, UTC+7)</label>
                  <input
                    id="assign_deadline"
                    type="datetime-local"
                    value={assignDeadline}
                    min={editingAssignmentId === null ? formatVietnamDateTimeLocal(new Date()) : undefined}
                    onChange={(e) => setAssignDeadline(e.target.value)}
                    required
                  />
                  <span className="helptext">Chọn thời điểm trong tương lai để sinh viên có thể nộp bài.</span>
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
                  <>
                    <ProblemChoices
                      problems={availableProblems ?? []}
                      isPicked={(id) => pickedProblemIds.includes(id)}
                      onToggle={toggleProblemPick}
                    />
                    {availableProblems && availableProblems.length === 0 && (
                      <div className="muted small" style={{ padding: '.4rem' }}>
                        Chưa có đề nào khả dụng.
                      </div>
                    )}
                    <span className="helptext">Đề Nháp không hiện ở Luyện tập, chỉ thành viên lớp được giao mới làm được.</span>
                  </>
                )}
              </div>

              <div className="form-actions">
                <button type="submit" className="btn btn-primary" disabled={assignSaving}>
                  {assignSaving
                    ? 'Đang lưu…'
                    : editingAssignmentId !== null
                      ? 'Lưu thay đổi'
                      : 'Giao bài tập'}
                </button>
                <button
                  type="button"
                  className="btn btn-ghost"
                  onClick={() => {
                    resetAssignForm();
                    setShowAssignForm(false);
                  }}
                >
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
                        {isInstructor && (
                          <>
                            <button
                              type="button"
                              className="btn btn-ghost btn-sm"
                              onClick={() => openEditAssignment(a)}
                              title="Chỉnh sửa bài tập"
                            >
                              <Pencil style={{ width: 13, height: 13 }} /> Sửa
                            </button>
                            <button
                              type="button"
                              className="btn btn-ghost btn-sm"
                              onClick={() => handleDeleteAssignment(cls, a)}
                              disabled={deletingAssignmentId === a.id}
                              style={{ color: 'var(--bad)' }}
                              title="Xoá bài tập"
                            >
                              <Trash2 style={{ width: 13, height: 13 }} />{' '}
                              {deletingAssignmentId === a.id ? 'Đang xoá…' : 'Xoá'}
                            </button>
                          </>
                        )}
                      </div>
                    </div>

                    <div className="muted small" style={{ marginTop: '.45rem' }}>
                      Hạn nộp: <strong style={{ color: 'var(--text)' }}>{formatDateTime(a.deadline)}</strong> (giờ Việt Nam)
                      {a.allow_late
                        ? ` · Nộp muộn trừ ${a.late_penalty_pct ?? 0}%`
                        : ' · Không nhận bài sau hạn'}
                    </div>

                    {problems.length > 0 && (
                      <div style={{ display: 'flex', flexWrap: 'wrap', gap: '.45rem', marginTop: '.75rem' }}>
                        {problems.map((p) => (
                          <Link
                            key={`${a.id}-${p.problem_id}`}
                            href={withOrigin(`/problems/${encodeURIComponent(p.slug)}`, { class: cls.code })}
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

          <div className="table-card print-target" style={{ marginTop: '1.4rem' }}>
            <div className="card-head">
              <div>
                <h2>Bảng điểm</h2>
                <p className="muted small" style={{ margin: '.2rem 0 0' }}>
                  Điểm hệ 10 tính trên toàn bộ bài tập đã giao; cột &ldquo;Điểm đến hạn&rdquo; chỉ tính các bài đã quá hạn nộp.
                  {isInstructor && ' Bấm tên sinh viên để xem các bài đã nộp.'}
                </p>
              </div>
              <span className="muted small">
                {isInstructor ? `${grades.length} sinh viên` : me ? 'Kết quả của bạn' : `${grades.length} sinh viên`}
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
                      <th>Sinh viên</th>
                      <th>MSSV</th>
                      <th className="num">Đã giải</th>
                      <th className="num">Điểm hệ 10</th>
                      {hasDueAssignments && <th className="num">Điểm đến hạn</th>}
                      <th className="num hide-sm">Lần nộp</th>
                      <th className="hide-sm">Nộp gần nhất</th>
                      {isInstructor && <th className="num">Thao tác</th>}
                    </tr>
                  </thead>
                  <tbody>
                    {grades.map((g) => {
                      const isMine = me !== undefined && g.student_code === me.student_code;
                      const isRemoving = g.user_id !== undefined && removingMemberKey === String(g.user_id);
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
                              {isInstructor && g.username ? (
                                <Link href={studentWorkHref(g.username)} title="Xem các bài đã nộp">
                                  {g.full_name}
                                </Link>
                              ) : (
                                <span>{g.full_name}</span>
                              )}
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
                          {hasDueAssignments && (
                            <td className="num">
                              {(g.due_total_problems ?? 0) > 0 ? (
                                <strong className={(g.due_grade_10 ?? 0) >= 5 ? 'text-ok' : 'text-bad'}>
                                  {(g.due_grade_10 ?? 0).toFixed(2)}
                                </strong>
                              ) : (
                                <span className="muted">—</span>
                              )}
                            </td>
                          )}
                          <td className="num hide-sm">{g.submissions_count}</td>
                          <td className="hide-sm muted nowrap">{formatShort(g.last_submission_at)}</td>
                          {isInstructor && (
                            <td className="num">
                              {g.user_id !== undefined && (
                                <button
                                  type="button"
                                  className="btn btn-ghost btn-sm"
                                  onClick={() => handleRemoveMember(cls, g)}
                                  disabled={isRemoving}
                                  style={{ color: 'var(--bad)' }}
                                  title="Xoá sinh viên khỏi lớp"
                                >
                                  <UserMinus style={{ width: 14, height: 14 }} />{' '}
                                  {isRemoving ? 'Đang xoá…' : 'Xoá'}
                                </button>
                              )}
                            </td>
                          )}
                        </tr>
                      );
                    })}
                    {grades.length === 0 && (
                      <tr className="empty-row">
                        <td colSpan={6 + (hasDueAssignments ? 1 : 0) + (isInstructor ? 1 : 0)}>
                          Lớp chưa có dữ liệu bảng điểm.
                        </td>
                      </tr>
                    )}
                  </tbody>
                </table>
              </div>
            )}
          </div>

          {!gradesError && grades.length > 0 && detailColumns.length > 0 && (
            <div className="table-card" style={{ marginTop: '1.4rem' }}>
              <div className="card-head">
                <div>
                  <h2>Chi tiết tiến độ từng đề</h2>
                  <p className="muted small" style={{ margin: '.2rem 0 0' }}>
                    Trạng thái của từng sinh viên trên từng đề bài được giao (Đúng hạn / Muộn / Chưa giải).
                    {isInstructor && ' Bấm vào một ô để xem các bài sinh viên đã nộp cho đề đó.'}
                  </p>
                </div>
                <span className="muted small">{detailColumns.length} mục</span>
              </div>
              <div className="table-scroll">
                <table className="table">
                  <thead>
                    <tr>
                      <th>Sinh viên</th>
                      {detailColumns.map((col) => (
                        <th key={`${col.assignment_id}-${col.problem_id}`} className="num" title={col.assignment_title}>
                          <div className="mono">{col.problem_code}</div>
                          <div className="muted" style={{ fontSize: '.72rem', fontWeight: 400 }}>
                            {col.assignment_title.length > 16
                              ? `${col.assignment_title.slice(0, 16)}…`
                              : col.assignment_title}
                          </div>
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {grades.map((g) => (
                      <tr key={`detail-${g.student_code}`}>
                        <td>
                          <div style={{ fontWeight: 500 }}>{g.full_name}</div>
                          <div className="mono muted small">{g.student_code}</div>
                        </td>
                        {detailColumns.map((col) => {
                          const cell = (g.problem_details ?? []).find(
                            (d) => d.assignment_id === col.assignment_id && d.problem_id === col.problem_id
                          );
                          const status = cell?.status ?? 'unsolved';
                          const slug = problemSlugs.get(col.problem_id);
                          const badge =
                            status === 'solved' ? (
                                <span className="badge badge-ok" title={`${cell?.earned_points ?? 0}/${col.max_points}đ`}>
                                  Đúng hạn
                                </span>
                              ) : status === 'late' ? (
                                <span className="badge badge-accent" title={`${cell?.earned_points ?? 0}/${col.max_points}đ`}>
                                  Muộn
                                </span>
                              ) : (
                                <span className="muted small">Chưa</span>
                              );
                          return (
                            <td key={`${g.student_code}-${col.assignment_id}-${col.problem_id}`} className="num">
                              {isInstructor && g.username && slug ? (
                                <Link
                                  href={studentWorkHref(g.username, slug)}
                                  aria-label={`Bài nộp của ${g.full_name} cho đề ${col.problem_code}`}
                                >
                                  {badge}
                                </Link>
                              ) : (
                                badge
                              )}
                            </td>
                          );
                        })}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          )}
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
                <p className="muted small" style={{ margin: '.5rem 0 0' }}>
                  Tính trên tất cả {me.total_problems} đề đã giao (kể cả bài chưa đến hạn).
                  {(me.due_total_problems ?? 0) > 0 && (
                    <>
                      {' '}
                      Điểm các bài đã đến hạn:{' '}
                      <strong style={{ color: 'var(--text)' }}>
                        {(me.due_grade_10 ?? 0).toFixed(2)}/10
                      </strong>{' '}
                      ({me.due_total_problems} đề).
                    </>
                  )}
                </p>
                <hr />
              </>
            )}
            {cls.invite_code && (
              <div className="invite-box">
                <span className="muted small">Mã mời vào lớp</span>
                <div>
                  <strong className="mono">{cls.invite_code}</strong>
                  <button
                    type="button"
                    className="btn btn-sm btn-primary"
                    onClick={() => void copyInvite(cls.invite_code!)}
                    title="Sao chép mã mời để gửi cho sinh viên"
                    aria-live="polite"
                  >
                    {inviteCopied ? <Check /> : <Copy />}
                    {inviteCopied ? 'Đã chép' : 'Sao chép'}
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost btn-sm"
                    disabled={regeneratingCode}
                    onClick={() => handleRegenerateInvite(cls)}
                    title="Đổi mã mời mới (mã cũ sẽ hết hiệu lực)"
                  >
                    <RefreshCw />
                    {regeneratingCode ? 'Đang đổi…' : 'Đổi mã'}
                  </button>
                </div>
              </div>
            )}
            <dl className="facts-list">
              <div>
                <dt>Mã lớp</dt>
                <dd className="mono">{cls.code}</dd>
              </div>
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

      <ClassPractice code={cls.code} />
    </div>
  );
}
