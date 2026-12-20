'use client';

import * as React from 'react';
import Link from 'next/link';
import { useParams } from 'next/navigation';
import { Download, Printer, Snowflake, Trophy } from 'lucide-react';
import type { Contest, ContestStanding, ProblemStanding } from '@/types/fulgor';
import { ApiHttpError, getDataProvider } from '@/services/data-provider';
import { contestFreezeAt, contestStatus, downloadBlob, formatTime, useAsync, useCurrentUser, useNow } from '@/lib/ui';
import { PageNav } from '@/components/PageNav';
import { Avatar, Countdown, Empty, Loading } from '@/components/ui-kit';

function IcpcCell({ c }: { c?: ProblemStanding }) {
  if (!c || c.status === 'unattempted') return null;
  if (c.deducted_percent) {
    return <span className="sb-cell sb-void" title={`Giảng viên đã huỷ kết quả bài này · ${c.attempts} lần nộp`}>Huỷ</span>;
  }
  if (c.status === 'accepted') {
    const wrong = Math.max(0, c.attempts - 1);
    const min = Math.floor((c.solved_time_sec ?? 0) / 60);
    return (
      <span
        className={`sb-cell ${c.is_first_to_solve ? 'sb-first' : 'sb-ac'}`}
        title={`Đúng ở phút ${min}${wrong ? `, sau ${wrong} lần sai` : ''}${c.is_first_to_solve ? ' · giải đầu tiên' : ''}`}
      >
        +{wrong || ''}<small>{min}</small>
      </span>
    );
  }
  if (c.status === 'frozen') {
    return <span className="sb-cell sb-pending" title={`${c.attempts} bài nộp sau khi đóng băng`}>?{c.attempts}</span>;
  }
  return <span className="sb-cell sb-wa" title={`${c.attempts} lần sai`}>−{c.attempts}</span>;
}

function IoiCell({ c, max }: { c?: ProblemStanding; max: number }) {
  if (!c || c.status === 'unattempted') return null;
  if (c.status === 'frozen') return <span className="sb-cell sb-pending">?</span>;
  if (c.deducted_percent) {
    return (
      <span className="sb-cell sb-void" title={`Điểm sau khi giảng viên trừ ${c.deducted_percent}%`}>
        {c.deducted_percent >= 100 ? 'Huỷ' : <>{c.score}<small>−{c.deducted_percent}%</small></>}
      </span>
    );
  }
  return <span className={`sb-cell ${c.score >= max ? 'sb-ac' : 'sb-partial'}`}>{c.score}</span>;
}

export default function StandingsPage() {
  const { slug } = useParams<{ slug: string }>();
  const provider = getDataProvider();
  const now = useNow();
  const currentUser = useCurrentUser();
  const { data, loading } = useAsync(async () => {
    const contest = await provider.getContestBySlug(slug);
    if (!contest) return { contest, standings: [] as ContestStanding[], blocked: null as ApiHttpError | null };
    // Lỗi của bảng xếp hạng (chưa đăng nhập, chưa đăng ký) khác với kỳ thi không tồn tại.
    try {
      return { contest, standings: await provider.getContestStandings(slug), blocked: null as ApiHttpError | null };
    } catch (err) {
      if (err instanceof ApiHttpError) return { contest, standings: [] as ContestStanding[], blocked: err };
      throw err;
    }
  }, [slug]);
  const [rows, setRows] = React.useState<ContestStanding[] | null>(null);
  const [exporting, setExporting] = React.useState(false);
  const [exportError, setExportError] = React.useState<string | null>(null);
  // Bản kỳ thi mới nhất: giờ kết thúc hoặc giờ đóng băng có thể bị giảng viên đổi khi trang đang mở.
  const [liveContest, setLiveContest] = React.useState<Contest | null>(null);

  // Tự cập nhật bảng xếp hạng khi kỳ thi chưa kết thúc.
  React.useEffect(() => {
    if (!data?.contest || data.blocked) return;
    setRows(data.standings);
    if (contestStatus(data.contest, Date.now()) === 'ended') return;
    return provider.subscribeContestStandings(slug, (next) => {
      setRows(next);
      void provider.getContestBySlug(slug).then((c) => { if (c) setLiveContest(c); }).catch(() => {});
    });
  }, [data, slug, provider]);

  if (loading || now === null) return <div className="container wide"><Loading /></div>;
  const contest = liveContest ?? data?.contest;
  if (!contest) {
    return (
      <div className="container">
        <div className="card"><Empty icon={<Trophy />} title="Không tìm thấy kỳ thi"><Link href="/contests">Quay lại danh sách kỳ thi →</Link></Empty></div>
      </div>
    );
  }

  const blocked = data?.blocked;
  if (blocked) {
    const needLogin = blocked.status === 401;
    return (
      <div className="container">
        <PageNav parent={`/contests/${contest.slug}`}>
          <Link href="/contests">Kỳ thi</Link><span className="sep">/</span>
          <Link href={`/contests/${contest.slug}`}>{contest.title}</Link><span className="sep">/</span><span>Bảng xếp hạng</span>
        </PageNav>
        <div className="card">
          <Empty icon={<Trophy />} title={needLogin ? "Cần đăng nhập để xem bảng xếp hạng" : "Chưa xem được bảng xếp hạng"}>
            <p className="muted">{needLogin ? "Hãy đăng nhập rồi quay lại trang này." : "Bạn cần đăng ký tham gia kỳ thi này để xem bảng xếp hạng khi kỳ thi đang diễn ra."}</p>
            {needLogin
              ? <Link href={`/login?next=${encodeURIComponent(`/contests/${contest.slug}/standings`)}`}>Đăng nhập →</Link>
              : <Link href={`/contests/${contest.slug}`}>Về trang kỳ thi để đăng ký →</Link>}
          </Empty>
        </div>
      </div>
    );
  }

  const exportCsv = async () => {
    setExporting(true);
    setExportError(null);
    try {
      const { filename, blob } = await provider.exportContestStandingsCsv(contest.slug);
      downloadBlob(filename, blob);
    } catch (err) {
      setExportError(err instanceof Error ? err.message : 'Không thể tải kết quả kỳ thi.');
    } finally {
      setExporting(false);
    }
  };

  const status = contestStatus(contest, now);
  // Kỳ thi ẩn kết quả: bảng xếp hạng chỉ mở sau khi kết thúc (giảng viên tạo kỳ thi và admin vẫn xem được).
  if (contest.hide_verdict && status !== 'ended' && !contest.can_manage) {
    return (
      <div className="container">
        <PageNav parent={`/contests/${contest.slug}`}>
          <Link href="/contests">Kỳ thi</Link><span className="sep">/</span>
          <Link href={`/contests/${contest.slug}`}>{contest.title}</Link><span className="sep">/</span><span>Bảng xếp hạng</span>
        </PageNav>
        <div className="card">
          <Empty icon={<Trophy />} title="Bảng xếp hạng được ẩn đến khi kỳ thi kết thúc">
            <p className="muted">Kỳ thi này không hiện kết quả chấm cho đến khi hết giờ. Bài nộp của bạn vẫn được chấm và lưu bình thường.</p>
            <Link href={`/contests/${contest.slug}`}>Về trang kỳ thi →</Link>
          </Empty>
        </div>
      </div>
    );
  }
  const icpc = contest.rule_type === 'icpc';
  const items = [...contest.problems].sort((a, b) => a.sort_order - b.sort_order);
  const board = rows ?? (data?.standings ?? []);
  const freezeAt = contestFreezeAt(contest);
  // Nhãn đóng băng hiện ngay từ giờ đóng băng, không chờ có bài nộp bị ẩn.
  const frozen = freezeAt !== null && now >= freezeAt && status !== 'ended';

  return (
    <div className="container wide">
      <PageNav parent={`/contests/${contest.slug}`}>
        <Link href="/contests">Kỳ thi</Link><span className="sep">/</span>
        <Link href={`/contests/${contest.slug}`}>{contest.title}</Link><span className="sep">/</span><span>Bảng xếp hạng</span>
      </PageNav>
      <div className="page-head">
        <div>
          <h1>Bảng xếp hạng</h1>
          <p className="subtitle">{contest.title} · {contest.rule_type.toUpperCase()}{status !== 'ended' && ' · tự cập nhật trực tiếp'}</p>
        </div>
        <div className="page-actions">
          {status === 'running' && (
            <span className="badge badge-ok badge-dot live-dot" style={{ height: 38, padding: '0 .9rem' }}>Còn <Countdown target={contest.end_time} /></span>
          )}
          {contest.can_manage && (
            <button type="button" className="btn" onClick={() => void exportCsv()} disabled={exporting}>
              <Download /> {exporting ? 'Đang tải…' : 'Tải kết quả CSV (Excel)'}
            </button>
          )}
          <button type="button" className="btn" onClick={() => window.print()}><Printer /> In bảng xếp hạng</button>
        </div>
      </div>

      {exportError && <div className="msg msg-error">{exportError}</div>}

      {frozen && (
        <div className="frozen-banner">
          <Snowflake /> Bảng xếp hạng đóng băng từ {formatTime(new Date(freezeAt!).toISOString())}. Kết quả sau thời điểm này sẽ được công bố khi mở băng.
        </div>
      )}

      <div className="table-card print-target">
        <div className="table-scroll">
          <table className="table scoreboard">
            <thead>
              <tr>
                <th className="rank">#</th>
                <th className="who">Thí sinh</th>
                {icpc ? <><th>Đúng</th><th>Penalty</th></> : <th>Tổng</th>}
                {items.map((it) => (
                  <th key={it.problem_id} title={it.title}>
                    <Link href={`/problems/${it.slug}?contest=${contest.slug}`}>{it.display_label}</Link>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {board.map((row) => (
                <tr key={row.user_id} className={row.username === currentUser?.username ? 'me' : undefined}>
                  <td className="rank"><span>{row.rank}</span></td>
                  <td className="who">
                    <div className="user-cell">
                      <Avatar name={row.full_name || row.username} />
                      <div>
                        <Link href={`/users/${row.username}`}>{row.username}</Link>
                        {row.full_name && <div className="muted small">{row.full_name}{row.student_code ? ` · ${row.student_code}` : ''}</div>}
                      </div>
                    </div>
                  </td>
                  {icpc ? (
                    <><td><strong style={{ fontSize: '1.05rem' }}>{row.total_score}</strong></td><td className="muted">{row.total_penalty_min}</td></>
                  ) : (
                    <td><strong style={{ fontSize: '1.05rem' }}>{row.total_score}</strong></td>
                  )}
                  {items.map((it) => {
                    const c = row.problem_breakdown[it.display_label];
                    return <td key={it.problem_id}>{icpc ? <IcpcCell c={c} /> : <IoiCell c={c} max={it.points} />}</td>;
                  })}
                </tr>
              ))}
              {board.length === 0 && <tr className="empty-row"><td colSpan={items.length + 4}>Chưa có thí sinh.</td></tr>}
            </tbody>
          </table>
        </div>
      </div>

      <div className="legend">
        {icpc ? (
          <>
            <span><span className="sb-cell sb-ac">+2<small>45</small></span> đúng ở phút 45, sau 2 lần sai</span>
            <span><span className="sb-cell sb-first">+<small>8</small></span> giải nhanh nhất bài đó</span>
            <span><span className="sb-cell sb-wa">−3</span> sai 3 lần</span>
          </>
        ) : (
          <>
            <span><span className="sb-cell sb-ac">100</span> điểm tối đa</span>
            <span><span className="sb-cell sb-partial">50</span> một phần</span>
          </>
        )}
        {board.some((row) => Object.values(row.problem_breakdown).some((c) => c.deducted_percent)) && (
          <span><span className="sb-cell sb-void">Huỷ</span> giảng viên trừ điểm hoặc huỷ kết quả (chỉ ban tổ chức và sinh viên đó thấy)</span>
        )}
        <span><span className="sb-cell sb-pending">?</span> đang chấm / ẩn do đóng băng</span>
      </div>
    </div>
  );
}
