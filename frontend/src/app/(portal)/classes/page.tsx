'use client';

import * as React from 'react';
import Link from 'next/link';
import { Users } from 'lucide-react';
import { getDataProvider } from '@/services/data-provider';
import { isOrganizer, useAsync, useRole } from '@/lib/ui';
import { Empty, Loading, PageIcon, tint } from '@/components/ui-kit';

export default function ClassesPage() {
  const provider = getDataProvider();
  const role = useRole();
  const { data: classes, loading } = useAsync(() => provider.getClassrooms(), []);
  const [code, setCode] = React.useState('');
  const [message, setMessage] = React.useState<{ ok: boolean; text: React.ReactNode } | null>(null);

  const join = (e: React.FormEvent) => {
    e.preventDefault();
    const found = classes?.find((c) => c.code.toUpperCase() === code.trim().toUpperCase());
    setMessage(found
      ? { ok: true, text: <>Bạn đã ở trong lớp <Link href={`/classes/${encodeURIComponent(found.code)}`}>{found.name}</Link>.</> }
      : { ok: false, text: 'Không tìm thấy lớp với mã này. Kiểm tra lại mã giáo viên gửi.' });
  };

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
      </div>

      <div className="card" style={{ marginBottom: '1.4rem' }}><div className="card-body">
        <form className="join-box" onSubmit={join}>
          <label htmlFor="join_code" style={{ fontWeight: 600, marginRight: '.3rem' }}>Tham gia lớp bằng mã</label>
          <input id="join_code" value={code} onChange={(e) => setCode(e.target.value)} maxLength={16} required placeholder="IT004.O21.1" autoComplete="off" />
          <button type="submit" className="btn btn-primary">Tham gia</button>
          <span className="muted small">Xin giáo viên mã lớp của bạn.</span>
        </form>
        {message && <div className={`msg ${message.ok ? 'msg-success' : 'msg-error'}`} style={{ margin: '1rem 0 0' }}>{message.text}</div>}
      </div></div>

      {loading && <Loading />}
      {classes && classes.length > 0 && (
        <div className="cards">
          {classes.map((c) => (
            <Link key={c.id} className="card class-card" style={tint(c.code)} href={`/classes/${encodeURIComponent(c.code)}`}>
              <div className="card-body">
                <div className="meta" style={{ margin: 0 }}>
                  {isOrganizer(role) ? <span className="badge badge-accent">Giáo viên</span> : <span className="badge">Học sinh</span>}
                  <span className="badge">{c.semester}</span>
                </div>
                <h3>{c.name}</h3>
                <p className="muted small" style={{ margin: 0 }}>{c.instructor_name} · {c.student_count} học sinh · {c.assignments.length} bài tập</p>
                <div className="foot"><span className="class-code">{c.code}</span><span>{c.problem_count} đề</span></div>
              </div>
            </Link>
          ))}
        </div>
      )}
      {classes && classes.length === 0 && (
        <div className="card">
          <Empty icon={<Users />} title="Bạn chưa tham gia lớp nào">Nhập mã tham gia mà giáo viên gửi cho bạn ở ô phía trên.</Empty>
        </div>
      )}
    </div>
  );
}
