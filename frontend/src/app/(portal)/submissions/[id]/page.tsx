'use client';

import * as React from 'react';
import Link from 'next/link';
import { useParams, useSearchParams } from 'next/navigation';
import { Code, Copy, FileText, Inbox } from 'lucide-react';
import { getDataProvider } from '@/services/data-provider';
import { VERDICT_LABEL, formatDateTimeSec, useAsync, useCurrentUser, useNow } from '@/lib/ui';
import { withOrigin } from '@/lib/nav';
import { PageNav } from '@/components/PageNav';
import { Empty, Loading, Verdict, DialectBadge } from '@/components/ui-kit';
import { DiffDetail } from '@/components/ResultPanel';
import { submissionRetry } from './retry';

export default function SubmissionDetailPage() {
  return (
    <React.Suspense fallback={<div className="container"><Loading /></div>}>
      <SubmissionDetail />
    </React.Suspense>
  );
}

function SubmissionDetail() {
  const { id } = useParams<{ id: string }>();
  const classCode = useSearchParams().get('class'); // giảng viên mở từ bảng điểm của lớp
  const viewer = useCurrentUser()?.username ?? null;
  const provider = getDataProvider();
  const [copied, setCopied] = React.useState(false);
  const now = useNow();
  const { data, loading } = useAsync(async () => {
    const numericId = Number(id);
    const [directSub, problems] = await Promise.all([
      Number.isFinite(numericId) ? provider.getSubmissionById(numericId) : Promise.resolve(null),
      provider.getProblems(),
    ]);
    let sub = directSub;
    if (!sub) {
      const subs = await provider.getSubmissions(200);
      sub = subs.find((s) => String(s.id) === id) ?? null;
    }
    const contestId = sub?.contest_id;
    const contest = contestId != null
      ? await provider.getContests().then((contests) => contests.find((c) => c.id === contestId) ?? null).catch(() => null)
      : null;
    const problem = sub && (problems.find((p) => p.id === sub.problem_id)
      ?? contest?.problems.find((p) => p.problem_id === sub.problem_id));
    return { sub, problem, contest };
  }, [id]);

  if (loading) return <div className="container"><Loading /></div>;
  const sub = data?.sub;
  if (!sub) {
    return (
      <div className="container">
        <div className="card"><Empty icon={<Inbox />} title="Không tìm thấy bài nộp"><Link href="/submissions">Quay lại danh sách bài nộp →</Link></Empty></div>
      </div>
    );
  }
  const retry = data.problem && now !== null
    ? submissionRetry(data.problem.slug, sub.contest_id, data.contest, now)
    : null;

  // Chỉ người nộp mới "làm lại"; giảng viên xem bài của sinh viên thì mở đề để xem.
  const own = viewer === sub.username;
  const studentHref = withOrigin(`/submissions?user=${encodeURIComponent(sub.username)}`, { class: classCode });

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(sub.source_code);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      /* trình duyệt không cho phép truy cập clipboard */
    }
  };

  return (
    <div className="container">
      <PageNav parent={classCode ? studentHref : '/submissions'}>
        {classCode ? (
          <>
            <Link href="/classes">Lớp học</Link><span className="sep">/</span>
            <Link className="mono" href={`/classes/${encodeURIComponent(classCode)}`}>{classCode}</Link><span className="sep">/</span>
            <Link href={studentHref}>{sub.username}</Link>
          </>
        ) : <Link href="/submissions">Bài nộp</Link>}
        <span className="sep">/</span><span className="mono">#{sub.id}</span>
      </PageNav>
      <div className="page-head">
        <div>
          <h1>{sub.problem_title}</h1>
          <div className="meta" style={{ margin: 0 }}>
            <Verdict value={sub.verdict} hidden={sub.result_hidden} />
            <span className="badge">{sub.result_hidden ? 'Đã nộp · kết quả được ẩn đến khi kỳ thi kết thúc' : VERDICT_LABEL[sub.verdict]}</span>
            <DialectBadge dialect={sub.dialect} />
            {!sub.result_hidden && <span className="badge badge-accent">{sub.score} điểm</span>}
            {sub.execution_time_ms != null && <span className="badge">{sub.execution_time_ms} ms</span>}
          </div>
        </div>
        {data.problem && (
          <div className="page-actions">
            {!own ? (
              retry?.href && <Link className="btn" href={withOrigin(retry.href, { class: classCode })}><FileText /> Xem đề</Link>
            ) : retry?.href ? (
              <Link className="btn" href={retry.href}><Code /> {retry.label}</Link>
            ) : retry ? (
              <span className="muted small">{retry.label}</span>
            ) : null}
          </div>
        )}
      </div>

      <div className="two-col">
        <div>
          {sub.source_code ? (
            <div className="code-view">
              <button type="button" className="btn btn-sm copy" onClick={copy}><Copy />{copied ? 'Đã chép' : 'Sao chép'}</button>
              <pre>{sub.source_code}</pre>
            </div>
          ) : (
            <div className="card">
              <div className="card-body muted">
                Mã nguồn bài nộp này được ẩn. Chỉ người nộp và giảng viên phụ trách xem được.
              </div>
            </div>
          )}
          {sub.error_message && <p className="error" style={{ marginTop: '1rem' }}>{sub.error_message}</p>}
          {sub.diff_payload && (
            <>
              <h2>Kết quả test mẫu</h2>
              <DiffDetail diff={sub.diff_payload} />
            </>
          )}
        </div>
        <aside className="card"><div className="card-body">
          <dl className="facts-list">
            <div><dt>Người nộp</dt><dd><Link href={`/users/${sub.username}`}>{sub.username}</Link></dd></div>
            <div><dt>Đề</dt><dd className="mono small">{sub.problem_code}</dd></div>
            <div><dt>Nộp lúc</dt><dd>{formatDateTimeSec(sub.created_at)}</dd></div>
            <div><dt>Số test đúng</dt><dd>{sub.passed_test_count}/{sub.total_test_count}</dd></div>
          </dl>
        </div></aside>
      </div>
    </div>
  );
}
