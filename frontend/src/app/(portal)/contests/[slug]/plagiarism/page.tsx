'use client';

import * as React from 'react';
import Link from 'next/link';
import { useParams } from 'next/navigation';
import { ShieldAlert } from 'lucide-react';
import type { PlagiarismCase, PlagiarismLevel, PlagiarismMember } from '@/types/fulgor';
import { getDataProvider } from '@/services/data-provider';
import { formatDateTimeSec, isOrganizer, useAsync, useRole } from '@/lib/ui';
import { Empty, LoadError, Loading } from '@/components/ui-kit';

const LEVEL_WORD: Record<PlagiarismLevel, string> = { high: 'Nghi vấn cao', medium: 'Cần xem', low: 'Ít nghi vấn' };

type Decision = 'meet' | 'ok';
const DECISION_LABEL: Record<Decision, string> = { meet: 'Cần gặp sinh viên', ok: 'Không vấn đề' };

/** Kết luận của giảng viên cho từng ca, lưu trên trình duyệt này. */
function useDecisions(slug: string) {
  const storageKey = `sqljudge-plagiarism-${slug}`;
  const [decisions, setDecisions] = React.useState<Record<string, Decision>>({});
  React.useEffect(() => {
    try {
      setDecisions(JSON.parse(localStorage.getItem(storageKey) ?? '{}'));
    } catch {
      setDecisions({});
    }
  }, [storageKey]);
  const decide = (id: string, d: Decision) => {
    setDecisions((prev) => {
      const next = { ...prev };
      if (prev[id] === d) delete next[id];
      else next[id] = d;
      localStorage.setItem(storageKey, JSON.stringify(next));
      return next;
    });
  };
  return { decisions, decide };
}

function pad2(n: number) {
  return String(n).padStart(2, '0');
}

function names(c: PlagiarismCase) {
  const [first, ...rest] = c.members;
  if (rest.length === 0) return first.username;
  if (rest.length === 1) return `${first.username} → ${rest[0].username}`;
  return `${first.username} → ${rest[0].username} +${rest.length - 1}`;
}

/** Thước điểm: mỗi vạch là 1 điểm, vạch âm nằm bên trái số 0. */
function ScoreRule({ score, level }: { score: number; level: PlagiarismLevel }) {
  const min = -6;
  const max = 8;
  const ticks = [];
  for (let v = min; v < max; v++) {
    const on = score > 0 ? v >= 0 && v < score : v < 0 && v >= score;
    ticks.push(<i key={v} className={`${on ? 'on' : ''}${v === 0 ? ' zero' : ''}`} />);
  }
  return <span className={`score-rule lv-${level}`} aria-label={`Điểm ${score}`}>{ticks}</span>;
}

function gapWords(ms: number): string {
  const sec = Math.round(ms / 1000);
  if (sec < 60) return `${sec} giây`;
  if (sec < 3600) return `${Math.round(sec / 60)} phút`;
  if (sec < 86_400) return `${Math.round(sec / 3600)} giờ`;
  return `${Math.round(sec / 86_400)} ngày`;
}

/**
 * Diễn biến các lần nộp của những người trong ca, theo thứ tự thời gian. Mỗi dòng cho biết
 * lần nộp đó giống bài trùng bao nhiêu, để thấy ai đi từ hướng khác rồi bỗng nộp y hệt.
 */
function Steps({ c }: { c: PlagiarismCase }) {
  const firstUser = c.members[0];
  const events = c.members
    .flatMap((m) => m.attempts.map((a) => ({ a, m })))
    .sort((p, q) => new Date(p.a.submitted_at).getTime() - new Date(q.a.submitted_at).getTime());

  return (
    <ol className="steps">
      {events.map(({ a, m }, i) => {
        const prev = events[i - 1];
        const gap = prev ? new Date(a.submitted_at).getTime() - new Date(prev.a.submitted_at).getTime() : null;
        const ok = a.verdict === 'Accepted' || a.verdict === 'PartialAccepted';
        const pct = Math.round(a.similarity * 100);
        let note: string;
        if (a.in_case && m.user_id === firstUser.user_id) note = 'Bài gốc: được chấm đúng trước';
        else if (a.in_case) note = `Trùng bài của ${firstUser.username}`;
        else note = `Khác hướng, giống bài trùng ${pct}%`;
        return (
          <li key={a.submission_id} className={a.in_case ? 'hit' : undefined}>
            {gap !== null && <span className="steps-gap">{gapWords(gap)} sau</span>}
            <div className="steps-row">
              <span className="steps-time">{formatDateTimeSec(a.submitted_at)}</span>
              <Link className="steps-who" href={`/submissions/${a.submission_id}`}>{m.username}</Link>
              <span className={ok ? 'steps-ok' : 'steps-bad'}>{ok ? 'Đúng' : 'Sai'}</span>
              <span className="steps-sim" title={`Giống bài trùng ${pct}%`}>
                <span className="steps-bar"><span style={{ width: `${pct}%` }} /></span>
                <span>{note}</span>
              </span>
            </div>
          </li>
        );
      })}
    </ol>
  );
}

const squash = (line: string) => line.toLowerCase().replace(/;\s*$/, '').replace(/\s+/g, ' ').trim();

/** Câu lệnh có đánh số dòng; dòng trùng với bài khác được gạch dưới, chú thích giữ nguyên được tô. */
function Source({ m, shared, quotes }: { m: PlagiarismMember; shared: Set<string>; quotes: string[] }) {
  const lines = m.source_code.replace(/\s+$/, '').split('\n');
  return (
    <figure className="src">
      <figcaption>
        <span className="src-who">
          <Link href={`/users/${m.username}`}>{m.username}</Link>
          <span>{m.student_code ?? ''}</span>
        </span>
        <span className="src-meta">
          {m.first ? <b>nộp trước</b> : m.changed_approach ? <b className="warn">đổi hướng</b> : null}
          <span>{formatDateTimeSec(m.submitted_at)}</span>
          <Link href={`/submissions/${m.submission_id}`}>#{m.submission_id}</Link>
        </span>
      </figcaption>
      <pre>
        {lines.map((line, i) => {
          const sq = squash(line);
          const quoted = sq.startsWith('--') && quotes.some((q) => sq.includes(q));
          const same = !quoted && sq.length > 3 && shared.has(sq);
          return (
            <span key={i} className={`ln${quoted ? ' quoted' : same ? ' same' : ''}`}>
              <i>{i + 1}</i>{line || ' '}
            </span>
          );
        })}
      </pre>
    </figure>
  );
}

function CaseView({ c, decision, onDecide }: { c: PlagiarismCase; decision?: Decision; onDecide: (d: Decision) => void }) {
  const quotes = c.evidence.flatMap((e) => e.quotes ?? []);
  const shared = React.useMemo(() => {
    const seen = new Map<string, number>();
    for (const m of c.members) {
      for (const l of new Set(m.source_code.split('\n').map(squash))) seen.set(l, (seen.get(l) ?? 0) + 1);
    }
    return new Set([...seen].filter(([, n]) => n >= 2).map(([l]) => l));
  }, [c]);

  return (
    <article className={`case lv-${c.level}`}>
      <header className="case-head">
        <div>
          <span className="case-code">{c.problem_code}</span>
          <h2>{c.problem_title}</h2>
        </div>
        <div className="case-verdict">
          <span className="case-level">{LEVEL_WORD[c.level]}</span>
          <span className="case-score">{c.score > 0 ? `+${c.score}` : c.score}</span>
        </div>
      </header>

      <table className="ledger">
        <tbody>
          {c.evidence.map((e, i) => (
            <tr key={i} className={e.weight < 0 ? 'minus' : undefined}>
              <td className="w">{e.weight > 0 ? `+${e.weight}` : e.weight}</td>
              <td>
                {e.text}
                {e.quotes?.map((q) => <q key={q}>{q}</q>)}
              </td>
            </tr>
          ))}
        </tbody>
        <tfoot>
          <tr>
            <td className="w">{c.score > 0 ? `+${c.score}` : c.score}</td>
            <td>Từ 4 điểm: nghi vấn cao · từ 2 điểm: cần xem</td>
          </tr>
        </tfoot>
      </table>

      <section className="case-block">
        <h3>Diễn biến các lần nộp</h3>
        <Steps c={c} />
      </section>

      <section className="case-block">
        <h3>Câu lệnh</h3>
        <div className="src-grid" style={{ '--cols': Math.min(c.members.length, 3) } as React.CSSProperties}>
          {c.members.map((m) => <Source key={m.submission_id} m={m} shared={shared} quotes={quotes} />)}
        </div>
      </section>

      <footer className="case-decide">
        {(Object.keys(DECISION_LABEL) as Decision[]).map((d) => (
          <button
            key={d}
            type="button"
            className={`decide d-${d}${decision === d ? ' active' : ''}`}
            aria-pressed={decision === d}
            onClick={() => onDecide(d)}
          >
            {DECISION_LABEL[d]}
          </button>
        ))}
      </footer>
    </article>
  );
}

export default function PlagiarismPage() {
  const { slug } = useParams<{ slug: string }>();
  const provider = getDataProvider();
  const role = useRole();
  const organizer = isOrganizer(role);
  const { decisions, decide } = useDecisions(slug);
  const [selected, setSelected] = React.useState<string | null>(null);
  const [showLow, setShowLow] = React.useState(false);

  const { data, error, loading, reload } = useAsync(
    async () => (organizer ? provider.getPlagiarismReport(slug) : null),
    [slug, organizer],
  );

  if (role === null || loading) return <div className="container wide"><Loading /></div>;
  if (!organizer) {
    return (
      <div className="container">
        <div className="card">
          <Empty icon={<ShieldAlert />} title="Chỉ ban tổ chức xem được trang này">
            <Link href={`/contests/${slug}`}>Quay lại kỳ thi →</Link>
          </Empty>
        </div>
      </div>
    );
  }
  if (error || !data) {
    return <div className="container"><div className="card"><LoadError message={error ?? 'Không có dữ liệu'} onRetry={reload} /></div></div>;
  }

  const flagged = data.cases.filter((c) => c.level !== 'low');
  const low = data.cases.filter((c) => c.level === 'low');
  const current = data.cases.find((c) => c.id === selected) ?? flagged[0] ?? null;

  const row = (c: PlagiarismCase, n: number) => (
    <li key={c.id}>
      <button
        type="button"
        className={`dock-row lv-${c.level}${current?.id === c.id ? ' active' : ''}`}
        onClick={() => setSelected(c.id)}
      >
        <span className="dock-n">{pad2(n)}</span>
        <span className="dock-main">
          <span className="dock-code">{c.problem_code}</span>
          <span className="dock-names">{names(c)}</span>
        </span>
        <ScoreRule score={c.score} level={c.level} />
        {decisions[c.id] && <span className={`dock-mark d-${decisions[c.id]}`} title={DECISION_LABEL[decisions[c.id]]} />}
      </button>
    </li>
  );

  return (
    <div className="container wide plag">
      <nav className="breadcrumb">
        <Link href="/contests">Kỳ thi</Link><span className="sep">/</span>
        <Link href={`/contests/${data.contest_slug}`}>{data.contest_title}</Link>
      </nav>
      <div className="plag-top">
        <h1>Bài làm giống nhau</h1>
        <span className="plag-count">{data.accepted_checked} bài đúng · {data.participants} thí sinh</span>
        <button type="button" className="plag-rescan" onClick={reload}>Quét lại</button>
      </div>

      <div className="plag-body">
        <aside className="dock">
          {flagged.length === 0 && <p className="dock-none">Không có ca nào đáng ngờ.</p>}
          <ol>{flagged.map((c, i) => row(c, i + 1))}</ol>
          {low.length > 0 && (
            <>
              <button type="button" className="dock-fold" onClick={() => setShowLow((v) => !v)} aria-expanded={showLow}>
                {showLow ? '−' : '+'} {low.length} ca trùng lời giải mẫu hoặc phổ biến
              </button>
              {showLow && <ol className="dock-low">{low.map((c, i) => row(c, flagged.length + i + 1))}</ol>}
            </>
          )}
        </aside>

        <main className="plag-detail">
          {current ? (
            <CaseView c={current} decision={decisions[current.id]} onDecide={(d) => decide(current.id, d)} />
          ) : (
            <div className="plag-quiet">
              <p>Không có bài đúng nào giống nhau một cách đáng ngờ.</p>
            </div>
          )}
        </main>
      </div>
    </div>
  );
}
