'use client';

import * as React from 'react';
import Link from 'next/link';
import { Plus, Users } from 'lucide-react';
import type { Classroom } from '@/types/fulgor';
import { ApiHttpError, getDataProvider } from '@/services/data-provider';
import { isLiveApiMode } from '@/services/auth-session';
import { isOrganizer, useAsync, useAuthSession, useRole } from '@/lib/ui';
import { Empty, Loading, PageIcon, tint } from '@/components/ui-kit';

function mergeClassroom(list: Classroom[] | undefined, next: Classroom): Classroom[] {
  const prev = list ?? [];
  const exists = prev.some((c) => c.id === next.id || c.code.toUpperCase() === next.code.toUpperCase());
  return exists
    ? prev.map((c) => (c.id === next.id || c.code.toUpperCase() === next.code.toUpperCase() ? next : c))
    : [next, ...prev];
}

export default function ClassesPage() {
  const provider = getDataProvider();
  const role = useRole();
  const session = useAuthSession();
  const teacher = isOrganizer(role);
  const sessionUserId = session?.user.id ?? null;
  const [reloadKey, setReloadKey] = React.useState(0);

  const { data: classes, error: loadError, loading, setData: setClasses } = useAsync(
    () => provider.getClassrooms(),
    [sessionUserId, reloadKey]
  );

  // Form tham gia lớp bằng mã
  const [joinCode, setJoinCode] = React.useState('');
  const [joining, setJoining] = React.useState(false);
  const [joinMessage, setJoinMessage] = React.useState<{ ok: boolean; text: React.ReactNode } | null>(null);

  // Form tạo lớp mới (giáo viên / admin)
  const [showCreate, setShowCreate] = React.useState(false);
  const [createCode, setCreateCode] = React.useState('');
  const [createName, setCreateName] = React.useState('');
  const [createSemester, setCreateSemester] = React.useState('HK1-2026');
  const [creating, setCreating] = React.useState(false);
  const [createError, setCreateError] = React.useState<string | null>(null);

  const join = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = joinCode.trim();
    if (!trimmed) {
      setJoinMessage({ ok: false, text: 'Nhập mã mời vào lớp mà giáo viên đã gửi.' });
      return;
    }

    setJoining(true);
    setJoinMessage(null);
    try {
      const res = await provider.joinClassroom(trimmed);
      const cls = res.classroom;
      if (cls) {
        setClasses((prev) => mergeClassroom(prev, cls));
      }
      setJoinCode('');
      setReloadKey((k) => k + 1);
      setJoinMessage({
        ok: true,
        text: cls ? (
          <span>
            Đã tham gia lớp{' '}
            <Link href={`/classes/${encodeURIComponent(cls.code)}`}>
              {cls.code} – {cls.name}
            </Link>
            .
          </span>
        ) : (
          res.message
        ),
      });
    } catch (err) {
      if (err instanceof ApiHttpError && err.status === 401) {
        setJoinMessage({
          ok: false,
          text: (
            <>
              Bạn cần <Link href="/login">đăng nhập</Link> trước khi tham gia lớp học.
            </>
          ),
        });
      } else if (err instanceof ApiHttpError && (err.status === 404 || err.code === 'CLASS_NOT_FOUND')) {
        setJoinMessage({
          ok: false,
          text: 'Mã mời lớp học không hợp lệ. Kiểm tra lại mã mời mà giáo viên đã gửi.',
        });
      } else {
        setJoinMessage({
          ok: false,
          text: err instanceof Error ? err.message : 'Không thể tham gia lớp học.',
        });
      }
    } finally {
      setJoining(false);
    }
  };

  const createClass = async (e: React.FormEvent) => {
    e.preventDefault();
    const code = createCode.trim();
    const name = createName.trim();
    const semester = createSemester.trim();

    if (!code || !name || !semester) {
      setCreateError('Nhập đầy đủ mã lớp, tên lớp và học kỳ.');
      return;
    }
    if (code.length > 50) {
      setCreateError('Mã lớp chỉ được dài tối đa 50 ký tự.');
      return;
    }
    if (name.length > 255) {
      setCreateError('Tên lớp chỉ được dài tối đa 255 ký tự.');
      return;
    }
    if (semester.length > 30) {
      setCreateError('Học kỳ chỉ được dài tối đa 30 ký tự.');
      return;
    }

    setCreating(true);
    setCreateError(null);
    try {
      const created = await provider.createClassroom({ code, name, semester });
      setClasses((prev) => mergeClassroom(prev, created));
      setCreateCode('');
      setCreateName('');
      setShowCreate(false);
      setReloadKey((k) => k + 1);
      setJoinMessage({
        ok: true,
        text: (
          <span>
            Đã tạo lớp mới{' '}
            <Link href={`/classes/${encodeURIComponent(created.code)}`}>
              {created.code} – {created.name}
            </Link>
            .
          </span>
        ),
      });
    } catch (err) {
      setCreateError(err instanceof Error ? err.message : 'Tạo lớp thất bại.');
    } finally {
      setCreating(false);
    }
  };

  const needsLogin =
    isLiveApiMode() &&
    session === null &&
    loadError !== null;

  return (
    <div className="container">
      <div className="page-head">
        <div className="title-row">
          <PageIcon tone="blue"><Users /></PageIcon>
          <div>
            <h1>Lớp học của tôi</h1>
            <p className="subtitle">Làm bài tập giáo viên giao và xem điểm của bạn.</p>
          </div>
        </div>
        {teacher && (
          <div className="page-actions">
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => {
                setCreateError(null);
                setShowCreate((v) => !v);
              }}
            >
              <Plus /> {showCreate ? 'Đóng' : 'Tạo lớp mới'}
            </button>
          </div>
        )}
      </div>

      {teacher && showCreate && (
        <div className="card" style={{ marginBottom: '1.4rem' }}>
          <div className="card-head">
            <h2>Tạo lớp học mới</h2>
            <span className="muted small">Hệ thống tự sinh mã mời ngẫu nhiên để sinh viên tham gia lớp</span>
          </div>
          <div className="card-body">
            <form className="form" onSubmit={createClass}>
              {createError && <div className="msg msg-error">{createError}</div>}
              <div className="form-row">
                <div className="field">
                  <label htmlFor="create_code">Mã lớp</label>
                  <input
                    id="create_code"
                    className="mono"
                    value={createCode}
                    onChange={(e) => setCreateCode(e.target.value)}
                    maxLength={50}
                    placeholder="IT004.O21.2"
                    required
                  />
                  <span className="helptext">Gồm chữ, số, dấu `.`, `-` hoặc `_`.</span>
                </div>
                <div className="field">
                  <label htmlFor="create_semester">Học kỳ</label>
                  <input
                    id="create_semester"
                    value={createSemester}
                    onChange={(e) => setCreateSemester(e.target.value)}
                    maxLength={30}
                    placeholder="HK1-2026"
                    required
                  />
                  <span className="helptext">Tối đa 30 ký tự.</span>
                </div>
              </div>
              <div className="field">
                <label htmlFor="create_name">Tên lớp học</label>
                <input
                  id="create_name"
                  value={createName}
                  onChange={(e) => setCreateName(e.target.value)}
                  maxLength={255}
                  placeholder="Cơ sở dữ liệu - Nhóm 2"
                  required
                />
              </div>
              <div className="form-actions">
                <button type="submit" className="btn btn-primary" disabled={creating}>
                  {creating ? 'Đang tạo…' : 'Tạo lớp'}
                </button>
                <button type="button" className="btn btn-ghost" onClick={() => setShowCreate(false)}>
                  Huỷ
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      <div className="card" style={{ marginBottom: '1.4rem' }}>
        <div className="card-body">
          <form className="join-box" onSubmit={join}>
            <label htmlFor="join_code" style={{ fontWeight: 600, marginRight: '.3rem' }}>
              Tham gia lớp bằng mã mời
            </label>
            <input
              id="join_code"
              className="mono"
              value={joinCode}
              onChange={(e) => setJoinCode(e.target.value)}
              maxLength={16}
              required
              placeholder="VD: A1B2C3D4"
              autoComplete="off"
              disabled={joining}
            />
            <button type="submit" className="btn btn-primary" disabled={joining}>
              {joining ? 'Đang tham gia…' : 'Tham gia'}
            </button>
            <span className="muted small">Nhập mã mời 8 ký tự do giáo viên cung cấp.</span>
          </form>
          {joinMessage && (
            <div className={`msg ${joinMessage.ok ? 'msg-success' : 'msg-error'}`} style={{ margin: '1rem 0 0' }}>
              {joinMessage.text}
            </div>
          )}
        </div>
      </div>

      {loading && <Loading />}

      {!loading && loadError && (
        <div className="card">
          <div className="card-body">
            <div className="msg msg-error" style={{ margin: 0 }}>
              {needsLogin ? (
                <>
                  Bạn cần <Link href="/login">đăng nhập</Link> để xem danh sách lớp học của mình.
                </>
              ) : (
                loadError
              )}
            </div>
          </div>
        </div>
      )}

      {!loading && !loadError && classes && classes.length > 0 && (
        <div className="cards">
          {classes.map((c) => (
            <Link key={c.id} className="card class-card" style={tint(c.code)} href={`/classes/${encodeURIComponent(c.code)}`}>
              <div className="card-body">
                <div className="meta" style={{ margin: 0 }}>
                  {(c.is_instructor ?? teacher) ? (
                    <span className="badge badge-accent">Giáo viên</span>
                  ) : (
                    <span className="badge">Sinh viên</span>
                  )}
                  <span className="badge">{c.semester}</span>
                </div>
                <h3>{c.name}</h3>
                <p className="muted small" style={{ margin: 0 }}>
                  {c.instructor_name} · {c.student_count} sinh viên · {c.assignments.length} bài tập
                </p>
                <div className="foot">
                  <span className="class-code">{c.code}</span>
                  <span>{c.problem_count} đề</span>
                </div>
              </div>
            </Link>
          ))}
        </div>
      )}

      {!loading && !loadError && classes && classes.length === 0 && (
        <div className="card">
          <Empty icon={<Users />} title="Bạn chưa tham gia lớp nào">
            {teacher
              ? 'Bấm "Tạo lớp mới" ở góc trên hoặc nhập mã mời để tham gia lớp.'
              : 'Nhập mã mời vào lớp mà giáo viên gửi cho bạn ở ô phía trên.'}
          </Empty>
        </div>
      )}
    </div>
  );
}
