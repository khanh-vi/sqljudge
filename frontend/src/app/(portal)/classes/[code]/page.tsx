'use client';

import Link from 'next/link';
import { useParams } from 'next/navigation';
import { Download, Users } from 'lucide-react';
import type { Classroom, StudentGrade } from '@/types/fulgor';
import { getDataProvider } from '@/services/data-provider';
import { mockUsers } from '@/fixtures/users.fixture';
import { CURRENT_USERNAME, formatDateTime, formatShort, isOrganizer, useAsync, useNow, useRole } from '@/lib/ui';
import { Avatar, Countdown, Empty, Loading } from '@/components/ui-kit';

function downloadCsv(cls: Classroom, grades: StudentGrade[]) {
  const esc = (v: string | number) => {
    const s = String(v);
    return /[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
  };
  const header = ['STT', 'MSSV', 'Họ và tên', 'Lớp', 'Số bài giải', 'Tổng số bài', 'Điểm hệ 10', 'Số lần nộp'];
  const rows = grades.map((g, i) => [i + 1, g.student_code, g.full_name, g.class_code, g.solved_problems, g.total_problems, g.grade_10, g.submissions_count]);
  // BOM để Excel đọc đúng tiếng Việt.
  const csv = '﻿' + [header, ...rows].map((r) => r.map(esc).join(',')).join('\r\n');
  const url = URL.createObjectURL(new Blob([csv], { type: 'text/csv;charset=utf-8' }));
  const a = document.createElement('a');
  a.href = url;
  a.download = `bang-diem-${cls.code.replace(/\./g, '_')}.csv`;
  a.click();
  URL.revokeObjectURL(url);
}

export default function ClassDetailPage() {
  const { code: raw } = useParams<{ code: string }>();
  const code = decodeURIComponent(raw);
  const provider = getDataProvider();
  const role = useRole();
  const now = useNow(60000);
  const { data, loading } = useAsync(async () => {
    const [classes, grades] = await Promise.all([provider.getClassrooms(), provider.getStudentGrades(code)]);
    return { cls: classes.find((c) => c.code === code) ?? null, grades };
  }, [code]);

  if (loading || now === null) return <div className="container"><Loading /></div>;
  const cls = data?.cls;
  if (!cls) {
    return (
      <div className="container">
        <div className="card"><Empty icon={<Users />} title="Không tìm thấy lớp"><Link href="/classes">Quay lại danh sách lớp →</Link></Empty></div>
      </div>
    );
  }
  const teacher = isOrganizer(role);
  const grades = [...data.grades].sort((a, b) => a.student_code.localeCompare(b.student_code));
  const myCode = mockUsers.find((u) => u.username === CURRENT_USERNAME)?.student_code;
  const me = grades.find((g) => g.student_code === myCode);

  return (
    <div className={`container${teacher ? ' wide' : ''}`}>
      <nav className="breadcrumb"><Link href="/classes">Lớp học</Link><span className="sep">/</span><span className="mono">{cls.code}</span></nav>
      <div className="page-head">
        <div>
          <h1>{cls.name}</h1>
          <p className="subtitle">{cls.semester} · {cls.instructor_name}</p>
        </div>
        {teacher && grades.length > 0 && (
          <div className="page-actions">
            <button type="button" className="btn" onClick={() => downloadCsv(cls, grades)}><Download />Tải bảng điểm CSV (Excel)</button>
          </div>
        )}
      </div>

      <div className="two-col">
        <div>
          <div className="table-card">
            <div className="card-head"><h2>Bài tập</h2><span className="muted small">{cls.assignments.length} bài</span></div>
            <div className="table-scroll">
              <table className="table">
                <thead><tr><th>Tên</th><th className="num">Số đề</th><th>Hạn nộp</th><th>Trạng thái</th></tr></thead>
                <tbody>
                  {cls.assignments.map((a) => {
                    const open = Date.parse(a.deadline) > now;
                    return (
                      <tr key={a.id}>
                        <td className="title-cell">{a.title}</td>
                        <td className="num">{a.problem_count}</td>
                        <td className="nowrap">{formatDateTime(a.deadline)}</td>
                        <td>{open ? <span className="badge badge-ok badge-dot">Đang mở</span> : <span className="badge badge-bad">Đã đóng</span>}</td>
                      </tr>
                    );
                  })}
                  {cls.assignments.length === 0 && <tr className="empty-row"><td colSpan={4}>Chưa có bài tập.</td></tr>}
                </tbody>
              </table>
            </div>
          </div>

          {teacher && (
            <div className="table-card" style={{ marginTop: '1.4rem' }}>
              <div className="card-head"><h2>Bảng điểm</h2><span className="muted small">{grades.length} học sinh</span></div>
              <div className="table-scroll">
                <table className="table">
                  <thead>
                    <tr><th>Học sinh</th><th>MSSV</th><th className="num">Đã giải</th><th className="num">Điểm hệ 10</th><th className="num hide-sm">Lần nộp</th><th className="hide-sm">Nộp gần nhất</th></tr>
                  </thead>
                  <tbody>
                    {grades.map((g) => (
                      <tr key={g.student_code}>
                        <td><div className="user-cell"><Avatar name={g.full_name} /><span>{g.full_name}</span></div></td>
                        <td className="mono">{g.student_code}</td>
                        <td className="num">{g.solved_problems}/{g.total_problems}</td>
                        <td className="num"><strong className={g.grade_10 >= 5 ? 'text-ok' : 'text-bad'}>{g.grade_10.toFixed(2)}</strong></td>
                        <td className="num hide-sm">{g.submissions_count}</td>
                        <td className="hide-sm muted nowrap">{formatShort(g.last_submission_at)}</td>
                      </tr>
                    ))}
                    {grades.length === 0 && <tr className="empty-row"><td colSpan={6}>Lớp chưa có điểm.</td></tr>}
                  </tbody>
                </table>
              </div>
            </div>
          )}
        </div>

        <aside className="card side"><div className="card-body">
          {!teacher && me && (
            <>
              <div className="eyebrow">Điểm của bạn</div>
              <div className="progress-label"><strong>{me.grade_10.toFixed(2)}<span className="muted" style={{ fontSize: '1rem', fontWeight: 500 }}>/10</span></strong></div>
              <div className="progress"><span style={{ width: `${me.grade_10 * 10}%` }} /></div>
              <hr />
            </>
          )}
          <dl className="facts-list">
            <div><dt>Mã lớp</dt><dd className="mono">{cls.code}</dd></div>
            <div><dt>Học kỳ</dt><dd>{cls.semester}</dd></div>
            <div><dt>Giảng viên</dt><dd>{cls.instructor_name}</dd></div>
            <div><dt>Sĩ số</dt><dd>{cls.student_count}</dd></div>
            <div><dt>Số đề</dt><dd>{cls.problem_count}</dd></div>
            {(() => {
              const next = cls.assignments.filter((a) => Date.parse(a.deadline) > now).sort((a, b) => Date.parse(a.deadline) - Date.parse(b.deadline))[0];
              return next ? <div><dt>Hạn gần nhất</dt><dd><Countdown target={next.deadline} /></dd></div> : null;
            })()}
          </dl>
        </div></aside>
      </div>
    </div>
  );
}
