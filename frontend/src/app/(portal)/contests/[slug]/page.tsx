'use client';

import * as React from 'react';
import Link from 'next/link';
import { useParams, useRouter } from 'next/navigation';
import { BarChart3, Check, Copy, FileText, Pencil, ShieldCheck, Trash2, Trophy } from 'lucide-react';
import { getDataProvider } from '@/services/data-provider';
import {
  DIALECT_LABEL, contestFreezeAt, contestStatus, formatDateTime, formatDuration, useAsync, useNow,
} from '@/lib/ui';
import { ContestStatusBadge } from '@/components/ContestCard';
import { PageNav } from '@/components/PageNav';
import { Countdown, DifficultyBadge, Empty, Loading, StatusIcon } from '@/components/ui-kit';
import { Markdown } from '@/components/Markdown';

export default function ContestDetailPage() {
  const { slug } = useParams<{ slug: string }>();
  const provider = getDataProvider();
  const router = useRouter();
  const [deleting, setDeleting] = React.useState(false);
  const now = useNow();
  const [joined, setJoined] = React.useState(false);
  const [submittingJoin, setSubmittingJoin] = React.useState(false);
  const [joinError, setJoinError] = React.useState<string | null>(null);

  const { data, loading, reload } = useAsync(async () => {
    const [contest, problems] = await Promise.all([provider.getContestBySlug(slug), provider.getProblems()]);
    return { contest, problems };
  }, [slug]);

  // Server chỉ trả danh sách đề cho người đã đăng ký khi kỳ thi đã bắt đầu, nên tải lại khi đến giờ thi.
  const startMs = data?.contest ? new Date(data.contest.start_time).getTime() : null;
  React.useEffect(() => {
    if (startMs === null) return;
    const wait = startMs - Date.now();
    if (wait <= 0 || wait > 2_000_000_000) return;
    const timer = setTimeout(reload, wait + 500);
    return () => clearTimeout(timer);
  }, [startMs, reload]);

  React.useEffect(() => {
    setJoined(Boolean(data?.contest?.is_joined)); // chỉ tin server, không lưu trên máy dùng chung
  }, [slug, data?.contest?.is_joined]);


  // Xoá kỳ thi: chưa có bài nộp thì xoá hẳn, đã có bài nộp thì chỉ ẩn để sinh viên còn lịch sử.
  const removeContest = async () => {
    if (!contest) return;
    const ok = window.confirm(
      `Xoá kỳ thi "${contest.title}"?\n\nNếu chưa có ai nộp bài thì kỳ thi bị xoá hẳn. Nếu đã có bài nộp thì kỳ thi chỉ bị ẩn khỏi danh sách.`,
    );
    if (!ok) return;
    setDeleting(true);
    try {
      await provider.deleteContest(contest.slug);
      router.push('/contests');
    } catch (err) {
      setJoinError(err instanceof Error ? err.message : 'Xoá kỳ thi thất bại.');
      setDeleting(false);
    }
  };
  if (loading || now === null) return <div className="container"><Loading /></div>;
  const contest = data?.contest;
  if (!contest) {
    return (
      <div className="container">
        <div className="card">
          <Empty icon={<Trophy />} title="Không tìm thấy kỳ thi">
            <Link href="/contests">Quay lại danh sách kỳ thi →</Link>
          </Empty>
        </div>
      </div>
    );
  }

  const status = contestStatus(contest, now);
  // Chỉ người tạo kỳ thi và quản trị viên là ban tổ chức; giảng viên khác vẫn thi được như mọi người.
  const organizer = Boolean(contest.can_manage);
  const canSeeProblems = organizer || status === 'ended' || (status === 'running' && joined);
  const canRegister = !organizer && !joined && status !== 'ended';
  const freezeAt = contestFreezeAt(contest);
  const byId = new Map(data.problems.map((p) => [p.id, p]));
  const items = [...contest.problems].sort((a, b) => a.sort_order - b.sort_order);

  const register = async () => {
    setJoinError(null);
    let password: string | undefined = undefined;
    if (contest.privacy_mode === 'password') {
      const input = window.prompt('Kỳ thi này có mật khẩu. Nhập mật khẩu giảng viên đã gửi:');
      if (input === null) return;
      password = input.trim();
    }
    setSubmittingJoin(true);
    try {
      await provider.joinContest(contest.slug, password);
      setJoined(true);
      reload(); // đăng ký xong server mới trả danh sách đề
    } catch (err) {
      setJoinError(err instanceof Error ? err.message : 'Đăng ký tham gia thất bại.');
    } finally {
      setSubmittingJoin(false);
    }
  };

  return (
    <div className="container">
      <PageNav parent="/contests"><Link href="/contests">Kỳ thi</Link><span className="sep">/</span><span>{contest.title}</span></PageNav>

      <div className={`contest-hero ${status}`}>
        <div className="row">
          <div>
            <div className="meta" style={{ marginBottom: '.5rem' }}>
              <ContestStatusBadge status={status} />
              <span className={`badge rule-${contest.rule_type}`}>{contest.rule_type.toUpperCase()}</span>
              {contest.privacy_mode === 'classroom' && <span className="badge badge-info">Lớp học</span>}
              {contest.hide_verdict && <span className="badge badge-info" title="Sinh viên chỉ thấy kết quả chấm và bảng xếp hạng sau khi kỳ thi kết thúc">Ẩn kết quả đến khi kết thúc</span>}
            </div>
            <h1 style={{ margin: 0 }}>{contest.title}</h1>
          </div>
          <div style={{ textAlign: 'right' }}>
            {status === 'upcoming' && <><div className="muted small">Bắt đầu sau</div><Countdown target={contest.start_time} className="big-clock" /></>}
            {status === 'running' && <><div className="muted small">Thời gian còn lại</div><Countdown target={contest.end_time} className="big-clock text-ok" /></>}
            {status === 'ended' && <div className="muted small">Đã kết thúc lúc {formatDateTime(contest.end_time)}</div>}
          </div>
        </div>
        <div className="page-actions" style={{ marginTop: '1.1rem' }}>
          {organizer ? (
            <span className="badge badge-info" style={{ height: 38, padding: '0 .9rem' }}><ShieldCheck /> Bạn là ban tổ chức</span>
          ) : joined ? (
            <span className="badge badge-ok" style={{ height: 38, padding: '0 .9rem' }}><Check /> Bạn đã đăng ký</span>
          ) : canRegister && (
            <button type="button" className="btn btn-primary" onClick={register} disabled={submittingJoin}>
              <Check />{submittingJoin ? 'Đang đăng ký...' : 'Đăng ký tham gia'}
            </button>
          )}
          {(status !== 'upcoming' || organizer) && (
            <Link className="btn" href={`/contests/${contest.slug}/standings`}><Trophy />Bảng xếp hạng</Link>
          )}
          {organizer && status !== 'upcoming' && (
            <Link className="btn" href={`/contests/${contest.slug}/stats`}><BarChart3 />Thống kê</Link>
          )}
          {organizer && contest.enable_plagiarism_detection !== false && (
            <Link className="btn" href={`/contests/${contest.slug}/plagiarism`}><Copy />Bài làm giống nhau</Link>
          )}
          {organizer && status !== 'ended' && (
            <Link className="btn" href={`/contests/${contest.slug}/edit`}><Pencil />Sửa kỳ thi</Link>
          )}
          {organizer && (
            <button type="button" className="btn btn-ghost" onClick={removeContest} disabled={deleting}>
              <Trash2 />{deleting ? 'Đang xoá...' : 'Xoá kỳ thi'}
            </button>
          )}
        </div>
        {joinError && <div className="msg msg-error" style={{ marginTop: '.8rem' }}>{joinError}</div>}
        {organizer && <p className="muted small" style={{ margin: '.8rem 0 0' }}>Bạn xem được đề trước giờ thi và không cần đăng ký. Bài bạn nộp không tính vào bảng xếp hạng.</p>}
        {!organizer && status === 'ended' && <p className="muted small" style={{ margin: '.8rem 0 0' }}>Bạn vẫn có thể làm lại các đề. Bài nộp sau giờ thi không tính vào bảng xếp hạng.</p>}
      </div>

      <div className="two-col">
        <div>
          <div className="table-card">
            <div className="card-head"><h2>Đề thi</h2><span className="muted small">{items.length} đề</span></div>
            {canSeeProblems ? (
              <table className="table">
                <tbody>
                  {items.map((it) => {
                    const p = byId.get(it.problem_id);
                    return (
                      <tr key={it.problem_id}>
                        <td style={{ width: 56 }}><span className="problem-label">{it.display_label}</span></td>
                        <td className="title-cell"><Link href={`/problems/${it.slug}?contest=${contest.slug}`}>{it.title}</Link></td>
                        <td>{p && <DifficultyBadge value={p.difficulty} />}</td>
                        {contest.rule_type === 'ioi' && <td className="num muted">{it.points} điểm</td>}
                        <td className="num" style={{ width: 44 }}><StatusIcon state={p?.is_solved ? 'solved' : null} /></td>
                      </tr>
                    );
                  })}
                  {items.length === 0 && <tr className="empty-row"><td>Chưa có đề.</td></tr>}
                </tbody>
              </table>
            ) : (
              <Empty icon={<FileText />} title={status === 'upcoming' ? 'Đề sẽ hiện khi kỳ thi bắt đầu' : 'Bạn cần đăng ký để xem đề'}>
                {status === 'upcoming' ? (joined ? 'Bạn đã sẵn sàng. Quay lại đúng giờ nhé!' : 'Hãy đăng ký trước để không bỏ lỡ.') : undefined}
              </Empty>
            )}
          </div>
          {contest.description_md && (
            <>
              <h2>Thể lệ</h2>
              <div className="card"><div className="card-body"><Markdown source={contest.description_md} /></div></div>
            </>
          )}
        </div>

        <aside className="card side"><div className="card-body">
          <dl className="facts-list">
            <div><dt>Bắt đầu</dt><dd>{formatDateTime(contest.start_time)}</dd></div>
            <div><dt>Kết thúc</dt><dd>{formatDateTime(contest.end_time)}</dd></div>
            <div><dt>Thời lượng</dt><dd>{formatDuration(Date.parse(contest.end_time) - Date.parse(contest.start_time))}</dd></div>
            <div><dt>Thể thức</dt><dd>{contest.rule_type.toUpperCase()}</dd></div>
            {contest.rule_type === 'icpc' && <div><dt>Phạt mỗi lần sai</dt><dd>{contest.penalty_minutes} phút</dd></div>}
            {freezeAt !== null && <div><dt>Đóng băng</dt><dd>{formatDuration(Date.parse(contest.end_time) - freezeAt)} cuối</dd></div>}
            <div><dt>Loại SQL</dt><dd>{contest.allowed_dialects.map((d) => DIALECT_LABEL[d]).join(', ')}</dd></div>
          </dl>
        </div></aside>
      </div>
    </div>
  );
}
