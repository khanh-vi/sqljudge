'use client';

import * as React from 'react';
import Link from 'next/link';
import { useSearchParams } from 'next/navigation';
import { CircleAlert, CircleCheck, CircleX, Lightbulb, PencilLine, RefreshCw, RotateCcw, Shuffle } from 'lucide-react';
import {
  FdError,
  FdSystem,
  checkAnswer,
  generateExercise,
  parseAttrList,
  parseAttrSet,
  parseFds,
  type Fd,
  type FdExerciseKind,
  type FdVerdict,
} from '@/lib/fd';
import { FD_WORK, fdDone, fdItem, parseFdWork, readDraft, withFdAnswer, writeDraft, type DraftOwner, type FdDone, type FdWork } from '@/lib/practice-draft';
import { isLiveApiMode } from '@/services/auth-session';
import { canSavePractice, getPracticeProgress, saveFdAnswer, type FdItem } from '@/services/practice';

const KINDS: { kind: FdExerciseKind; label: string }[] = [
  { kind: 'closure', label: 'Bao đóng' },
  { kind: 'keys', label: 'Tìm khoá' },
  { kind: 'normal-form', label: 'Dạng chuẩn' },
  { kind: 'minimal-cover', label: 'Phủ tối thiểu' },
];

const HINT: Record<FdExerciseKind, string> = {
  closure: 'Viết liền các thuộc tính, ví dụ ABDE',
  keys: 'Các khoá cách nhau dấu phẩy, ví dụ AB, CD',
  'normal-form': '',
  'minimal-cover': 'Mỗi phụ thuộc một dòng, ví dụ A → B (gõ -> cũng được)',
};

const randomSeed = () => 1 + Math.floor(Math.random() * 99999);

interface Problem {
  attrs: string[];
  fds: Fd[];
  kind: FdExerciseKind;
  target?: string[];
}

export function FdPractice({ owner }: { owner: DraftOwner }) {
  const params = useSearchParams();
  // Đáp án và đề đang làm, lưu trên trình duyệt.
  const [work, setWork] = React.useState<FdWork>(() => parseFdWork(readDraft(FD_WORK, owner)));
  const updateWork = React.useCallback(
    (change: (w: FdWork) => FdWork) => {
      // Đọc lại trước khi ghi, để không xoá mất bài làm ở tab khác.
      const next = change(parseFdWork(readDraft(FD_WORK, owner)));
      writeDraft(FD_WORK, owner, JSON.stringify(next));
      setWork(next);
    },
    [owner],
  );
  const kind: FdExerciseKind =
    KINDS.find((k) => k.kind === params.get('dang'))?.kind ?? (params.get('so') ? undefined : work.last?.kind) ?? 'keys';
  const custom = params.get('tu-nhap') === '1';
  const seedParam = Number(params.get('so'));
  const [seed, setSeed] = React.useState<number | null>(Number.isFinite(seedParam) && seedParam > 0 ? seedParam : work.last?.seed ?? null);

  React.useEffect(() => {
    if (seed === null) setSeed(randomSeed()); // sinh ở trình duyệt để tránh lệch khi render phía máy chủ
    else if (!custom) updateWork((w) => ({ ...w, last: { kind, seed } }));
  }, [seed, kind, custom, updateWork]);

  const setParams = (patch: Record<string, string | null>) => {
    const sp = new URLSearchParams(params.toString());
    for (const [k, v] of Object.entries(patch)) {
      if (v === null) sp.delete(k);
      else sp.set(k, v);
    }
    window.history.replaceState(null, '', `/on-thi?${sp.toString()}`);
  };
  // Các đề đã làm đúng (server chấm và lưu). null khi chưa tải được.
  const [solved, setSolved] = React.useState<FdItem[] | null>(null);
  const loadSolved = React.useCallback(() => {
    if (canSavePractice()) getPracticeProgress().then((p) => setSolved(p.fd), () => {});
  }, []);
  React.useEffect(loadSolved, [loadSolved]);
  const done = fdDone(work, kind, solved && solved.filter((s) => s.kind === kind).map((s) => s.seed));

  const goSeed = (s: number) => {
    setSeed(s);
    setParams({ dang: kind, so: String(s) });
  };

  return (
    <div className="container wide fd-page">
      <div className="fd-top">
        <div className="seg" role="tablist" aria-label="Dạng bài">
          {KINDS.map((k) => (
            <button
              key={k.kind}
              type="button"
              role="tab"
              aria-selected={kind === k.kind}
              className={kind === k.kind ? 'active' : undefined}
              onClick={() => setParams({ dang: k.kind })}
            >
              {k.label}
            </button>
          ))}
        </div>
        <span className="spacer" />
        <button type="button" className={`btn btn-sm${custom ? ' btn-primary' : ''}`} onClick={() => setParams({ 'tu-nhap': custom ? null : '1' })}>
          <PencilLine />
          Tự nhập đề
        </button>
      </div>

      {!custom && <DoneList key={kind} done={done} seed={seed} onSeed={goSeed} />}

      {custom ? (
        <CustomFd kind={kind} />
      ) : seed === null ? null : (
        <GeneratedFd
          key={`${kind}-${seed}`}
          kind={kind}
          seed={seed}
          work={work}
          unsaved={done.some((d) => d.seed === seed && d.state === 'unsaved')}
          onWork={updateWork}
          onSeed={goSeed}
          onSaved={loadSolved}
        />
      )}
    </div>
  );
}

/* ---------------- Các đề đã làm ---------------- */

const DONE: Record<FdDone['state'], { icon: typeof CircleCheck; text: string }> = {
  ok: { icon: CircleCheck, text: 'đã làm đúng' },
  bad: { icon: CircleX, text: 'chưa đúng' },
  unsaved: { icon: CircleAlert, text: 'đã làm đúng nhưng chưa lưu lên server' },
};
const DONE_SHOWN = 12;

function DoneList({ done, seed, onSeed }: { done: FdDone[]; seed: number | null; onSeed: (s: number) => void }) {
  const [all, setAll] = React.useState(false);
  const shown = all ? done : done.slice(0, DONE_SHOWN);
  return (
    <div className="fd-done">
      <span className="small muted">{done.length ? 'Đã làm:' : 'Các đề bạn đã làm sẽ hiện ở đây.'}</span>
      {shown.map((d) => {
        const { icon: Icon, text } = DONE[d.state];
        return (
          <button
            key={d.seed}
            type="button"
            className={`ra-pick fd-done-${d.state}${d.seed === seed ? ' active' : ''}`}
            title={`Đề ${d.seed}: ${text}`}
            aria-label={`Mở đề ${d.seed}, ${text}`}
            onClick={() => onSeed(d.seed)}
          >
            <Icon />
            {d.seed}
          </button>
        );
      })}
      {done.length > DONE_SHOWN && (
        <button type="button" className="btn btn-ghost btn-sm" onClick={() => setAll(!all)}>
          {all ? 'Thu gọn' : `Xem thêm ${done.length - DONE_SHOWN}`}
        </button>
      )}
    </div>
  );
}

/* ---------------- Đề sinh ngẫu nhiên ---------------- */

interface GeneratedFdProps {
  kind: FdExerciseKind;
  seed: number;
  work: FdWork;
  /** Đã làm đúng trên máy này nhưng server chưa có. */
  unsaved: boolean;
  onWork: (change: (w: FdWork) => FdWork) => void;
  onSeed: (s: number) => void;
  onSaved: () => void;
}

function GeneratedFd({ kind, seed, work, unsaved, onWork, onSeed, onSaved }: GeneratedFdProps) {
  const ex = React.useMemo(() => {
    try {
      return generateExercise(seed, kind);
    } catch {
      return null;
    }
  }, [seed, kind]);
  const item = fdItem(work, kind, seed);
  const [answer, setAnswerText] = React.useState(item?.answer ?? '');
  // Đáp án chưa sửa gì từ lần kiểm tra trước thì hiện lại luôn kết quả.
  const [verdict, setVerdict] = React.useState<FdVerdict | null>(() =>
    ex && item?.checked && item.checked === item.answer ? checkAnswer(ex, item.checked) : null,
  );
  const [save, setSave] = React.useState<'idle' | 'saving' | 'saved' | 'failed'>('idle');
  const saveSeq = React.useRef(0);
  const [tries, setTries] = React.useState(0);
  const [showSolution, setShowSolution] = React.useState(false);
  const [seedText, setSeedText] = React.useState(String(seed));

  if (!ex) {
    return (
      <div className="card card-body">
        Không sinh được đề số {seed}.{' '}
        <button type="button" className="btn btn-sm" onClick={() => onSeed(randomSeed())}>
          Đề khác
        </button>
      </div>
    );
  }
  const sys = new FdSystem(ex.attrs, ex.fds);

  const setAnswer = (value: string) => {
    setAnswerText(value);
    onWork((w) => withFdAnswer(w, kind, seed, value, Date.now()));
  };
  const store = (value: string) => {
    if (!canSavePractice()) return;
    const seq = ++saveSeq.current;
    setSave('saving');
    saveFdAnswer(kind, seed, value).then(
      () => {
        if (seq === saveSeq.current) setSave('saved');
        onSaved();
      },
      () => {
        if (seq === saveSeq.current) setSave('failed');
      },
    );
  };
  const check = (value = answer) => {
    if (!value.trim()) return;
    const result = checkAnswer(ex, value);
    setVerdict(result);
    setTries((n) => n + 1);
    onWork((w) => withFdAnswer(w, kind, seed, value, Date.now(), result.correct));
    store(value);
  };
  const redo = () => {
    setAnswer('');
    setVerdict(null);
    setTries(0);
    setShowSolution(false);
    setSave('idle');
  };
  const notSaved = save === 'failed' || (save === 'idle' && unsaved && verdict?.correct);

  return (
    <div className="fd-grid">
      <section className="card fd-question">
        <div className="card-head">
          <h2>
            Đề số{' '}
            <input
              className="fd-seed"
              value={seedText}
              inputMode="numeric"
              aria-label="Số đề"
              onChange={(e) => setSeedText(e.target.value.replace(/\D/g, ''))}
              onBlur={() => Number(seedText) > 0 && Number(seedText) !== seed && onSeed(Number(seedText))}
              onKeyDown={(e) => e.key === 'Enter' && Number(seedText) > 0 && onSeed(Number(seedText))}
            />
          </h2>
          <button type="button" className="btn btn-sm" onClick={() => onSeed(randomSeed())}>
            <Shuffle />
            Đề khác
          </button>
        </div>
        <div className="card-body">
          <Statement sys={sys} target={ex.target} kind={kind} />

          <div className="fd-answer">
            {kind === 'normal-form' ? (
              <div className="fd-choices">
                {['1NF', '2NF', '3NF', 'BCNF'].map((f) => (
                  <button
                    key={f}
                    type="button"
                    className={`btn${answer === f ? ' btn-primary' : ''}`}
                    onClick={() => {
                      setAnswerText(f);
                      check(f);
                    }}
                  >
                    {f}
                  </button>
                ))}
              </div>
            ) : (
              <>
                <label className="small muted" htmlFor="fd-ans">
                  {HINT[kind]}
                </label>
                <div className="fd-input-row">
                  {kind === 'minimal-cover' ? (
                    <textarea id="fd-ans" rows={4} value={answer} onChange={(e) => setAnswer(e.target.value)} spellCheck={false} />
                  ) : (
                    <input
                      id="fd-ans"
                      value={answer}
                      onChange={(e) => setAnswer(e.target.value)}
                      onKeyDown={(e) => e.key === 'Enter' && check()}
                      spellCheck={false}
                      autoComplete="off"
                    />
                  )}
                  <button type="button" className="btn btn-primary" onClick={() => check()}>
                    Kiểm tra
                  </button>
                </div>
              </>
            )}
            {verdict && (
              <div className={`fd-verdict ${verdict.correct ? 'ok' : 'bad'}`} role="status">
                {verdict.correct ? <CircleCheck /> : <CircleX />}
                <span>{verdict.correct ? 'Đúng' : verdict.feedback}</span>
              </div>
            )}
            {verdict && notSaved && (
              <div className="fd-save failed" role="alert">
                <CircleAlert />
                <span>Chưa lưu được kết quả này lên server.</span>
                <button type="button" className="btn btn-sm" onClick={() => store(item?.checked ?? answer)}>
                  <RefreshCw />
                  Lưu lại
                </button>
              </div>
            )}
            {verdict && save === 'saving' && <p className="fd-save small muted">Đang lưu…</p>}
            {verdict && save === 'saved' && <p className="fd-save small muted" role="status">Đã lưu vào tài khoản.</p>}
            {verdict && isLiveApiMode() && !canSavePractice() && (
              <p className="fd-save small muted">
                <span>
                  <Link href={`/login?next=${encodeURIComponent(`/on-thi?phan=pth&dang=${kind}&so=${seed}`)}`}>Đăng nhập</Link> để lưu kết quả vào tài khoản.
                </span>
              </p>
            )}
          </div>

          {!showSolution && !verdict?.correct && (
            <button type="button" className="btn btn-ghost btn-sm" onClick={() => setShowSolution(true)}>
              <Lightbulb />
              {verdict || tries > 0 ? 'Xem lời giải' : 'Bỏ qua, xem lời giải'}
            </button>
          )}
          {verdict && (
            <button type="button" className="btn btn-ghost btn-sm" onClick={redo}>
              <RotateCcw />
              Làm lại
            </button>
          )}
        </div>
      </section>

      <section className="card fd-solution">
        <div className="card-head">
          <h2>Lời giải</h2>
        </div>
        <div className="card-body">
          {showSolution || verdict?.correct ? (
            <Solution sys={sys} kind={kind} target={ex.target} />
          ) : (
            <p className="muted small">Lời giải từng bước hiện ở đây khi bạn trả lời đúng hoặc bấm xem.</p>
          )}
        </div>
      </section>
    </div>
  );
}

/* ---------------- Tự nhập đề ---------------- */

function CustomFd({ kind }: { kind: FdExerciseKind }) {
  const [rel, setRel] = React.useState('Q(A, B, C, D, E)');
  const [fdText, setFdText] = React.useState('AB → C\nC → D\nD → B');
  const [targetText, setTargetText] = React.useState('A');

  let sys: FdSystem | null = null;
  let error = '';
  let target: string[] | undefined;
  try {
    const attrs = parseAttrList(rel);
    sys = new FdSystem(attrs, parseFds(fdText, attrs));
    if (kind === 'closure') target = parseAttrSet(targetText, attrs);
  } catch (e) {
    if (!(e instanceof FdError)) throw e;
    error = e.message;
    sys = null;
  }

  return (
    <div className="fd-grid">
      <section className="card fd-question">
        <div className="card-head">
          <h2>Đề của bạn</h2>
        </div>
        <div className="card-body fd-form">
          <label>
            <span>Lược đồ</span>
            <input value={rel} onChange={(e) => setRel(e.target.value)} spellCheck={false} />
          </label>
          <label>
            <span>Tập phụ thuộc hàm F, mỗi dòng một phụ thuộc</span>
            <textarea rows={6} value={fdText} onChange={(e) => setFdText(e.target.value)} spellCheck={false} />
          </label>
          {kind === 'closure' && (
            <label>
              <span>Tìm bao đóng của</span>
              <input value={targetText} onChange={(e) => setTargetText(e.target.value)} spellCheck={false} />
            </label>
          )}
          <p className="small muted">
            Thuộc tính một chữ cái thì viết liền (<code>AB → C</code>); tên dài thì ngăn bằng dấu phẩy (<code>MAHV, MAMH → DIEM</code>).
          </p>
          {error && <div className="fd-verdict bad">{error}</div>}
        </div>
      </section>
      <section className="card fd-solution">
        <div className="card-head">
          <h2>Lời giải</h2>
        </div>
        <div className="card-body">{sys && !error ? <Solution sys={sys} kind={kind} target={target} /> : <p className="muted small">Sửa đề để xem lời giải.</p>}</div>
      </section>
    </div>
  );
}

/* ---------------- Hiển thị ---------------- */

function Statement({ sys, kind, target }: { sys: FdSystem; kind: FdExerciseKind; target?: string[] }) {
  const ask: Record<FdExerciseKind, React.ReactNode> = {
    closure: (
      <>
        Tìm <span className="mono">({sys.format(target ?? [])})⁺</span>
      </>
    ),
    keys: 'Tìm tất cả các khoá của Q',
    'normal-form': 'Q đạt dạng chuẩn cao nhất nào?',
    'minimal-cover': 'Tìm một phủ tối thiểu của F',
  };
  return (
    <div className="fd-statement">
      <div className="rel">Q({sys.attrs.join(', ')})</div>
      <ol className="fds">
        {sys.fds.map((f, i) => (
          <li key={i}>
            <FdText sys={sys} fd={f} />
          </li>
        ))}
      </ol>
      <p className="ask">{ask[kind]}</p>
    </div>
  );
}

function FdText({ sys, fd }: { sys: FdSystem; fd: Fd }) {
  return (
    <span className="fd">
      <span>{sys.format(fd.lhs)}</span>
      <span className="arrow">→</span>
      <span>{sys.format(fd.rhs)}</span>
    </span>
  );
}

function Solution({ sys, kind, target }: { sys: FdSystem; kind: FdExerciseKind; target?: string[] }) {
  if (kind === 'closure') {
    const t = target ?? [];
    const { result, steps } = sys.closure(t);
    return (
      <div className="fd-sol">
        <p>
          Bắt đầu với X⁺ = {'{'}
          {sys.format(t)}
          {'}'}, lặp qua F, gặp phụ thuộc có vế trái nằm trong X⁺ thì thêm vế phải.
        </p>
        <table className="fd-table">
          <thead>
            <tr>
              <th>Bước</th>
              <th>Dùng</th>
              <th>Thêm</th>
              <th>X⁺</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <td>0</td>
              <td className="muted">khởi đầu</td>
              <td />
              <td className="mono">{sys.format(t)}</td>
            </tr>
            {steps.map((s, i) => (
              <tr key={i}>
                <td>{i + 1}</td>
                <td>
                  <FdText sys={sys} fd={s.fd} />
                </td>
                <td className="mono add">{sys.format(s.added)}</td>
                <td className="mono">{sys.format(s.result)}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <p className="fd-final">
          ({sys.format(t)})⁺ = <span className="mono">{sys.format(result)}</span>
          {result.length === sys.attrs.length && ' — bằng Q⁺, nên đây là siêu khoá.'}
        </p>
      </div>
    );
  }

  if (kind === 'keys') {
    const k = sys.keys();
    return (
      <div className="fd-sol">
        <p>
          <strong>TN</strong> (tập nguồn: không nằm ở vế phải nào) = {'{'}
          {sys.format(k.source)}
          {'}'}. <strong>TG</strong> (tập trung gian: có ở cả hai vế) = {'{'}
          {sys.format(k.middle)}
          {'}'}.
        </p>
        <p>Mọi khoá đều chứa TN. Thử TN ∪ Xᵢ với Xᵢ là các tập con của TG, từ nhỏ đến lớn; bỏ qua tập đã chứa một khoá tìm được.</p>
        <table className="fd-table">
          <thead>
            <tr>
              <th>TN ∪ Xᵢ</th>
              <th>(TN ∪ Xᵢ)⁺</th>
              <th>Kết luận</th>
            </tr>
          </thead>
          <tbody>
            {k.trials.map((t, i) => (
              <tr key={i} className={t.verdict === 'key' ? 'hit' : t.verdict === 'contains-key' ? 'skip' : undefined}>
                <td className="mono">{sys.format(t.set)}</td>
                <td className="mono">{t.verdict === 'contains-key' ? '' : sys.format(t.closure)}</td>
                <td>{t.verdict === 'key' ? 'Khoá' : t.verdict === 'contains-key' ? 'Chứa khoá, bỏ' : 'Không phải siêu khoá'}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <p className="fd-final">
          Q có {k.keys.length} khoá: <span className="mono">{k.keys.map((x) => sys.format(x)).join(', ')}</span>
        </p>
      </div>
    );
  }

  if (kind === 'normal-form') {
    const nf = sys.normalForm();
    const nonprime = sys.attrs.filter((a) => !nf.prime.includes(a));
    const order = ['1NF', '2NF', '3NF', 'BCNF'];
    const reached = order.indexOf(nf.form);
    return (
      <div className="fd-sol">
        <p>
          Khoá: <span className="mono">{nf.keys.map((x) => sys.format(x)).join(', ')}</span>. Thuộc tính khoá:{' '}
          <span className="mono">{sys.format(nf.prime)}</span>; không khoá: <span className="mono">{sys.format(nonprime)}</span>.
        </p>
        <ol className="fd-nf">
          <li className={reached >= 1 ? 'ok' : 'bad'}>
            <strong>2NF</strong>: thuộc tính không khoá không được phụ thuộc vào một phần của khoá.
            {reached === 0 && nf.violation && <Violation sys={sys} v={nf.violation} />}
          </li>
          {reached >= 1 && (
            <li className={reached >= 2 ? 'ok' : 'bad'}>
              <strong>3NF</strong>: với mỗi X → A trong F, X là siêu khoá hoặc A là thuộc tính khoá.
              {reached === 1 && nf.violation && <Violation sys={sys} v={nf.violation} />}
            </li>
          )}
          {reached >= 2 && (
            <li className={reached >= 3 ? 'ok' : 'bad'}>
              <strong>BCNF</strong>: với mỗi X → A trong F, X là siêu khoá.
              {reached === 2 && nf.violation && <Violation sys={sys} v={nf.violation} />}
            </li>
          )}
        </ol>
        <p className="fd-final">
          Dạng chuẩn cao nhất: <strong>{nf.form}</strong>
        </p>
      </div>
    );
  }

  const cover = sys.minimalCover();
  return (
    <div className="fd-sol">
      <ol className="fd-steps">
        {cover.steps.map((s, i) => (
          <li key={i}>{s}</li>
        ))}
      </ol>
      <p className="fd-final">Một phủ tối thiểu:</p>
      <ul className="fds">
        {cover.fds.map((f, i) => (
          <li key={i}>
            <FdText sys={sys} fd={f} />
          </li>
        ))}
      </ul>
      <p className="small muted">Phủ tối thiểu có thể không duy nhất; bài làm khác vẫn được chấm đúng nếu tương đương F và không còn gì thừa.</p>
    </div>
  );
}

function Violation({ sys, v }: { sys: FdSystem; v: { fd: Fd; reason: string } }) {
  return (
    <div className="fd-violation">
      Vi phạm: <FdText sys={sys} fd={v.fd} /> — {v.reason}.
    </div>
  );
}
