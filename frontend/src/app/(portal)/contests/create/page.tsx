'use client';

import * as React from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { Lock } from 'lucide-react';
import type { CreateContestInput, ScoringRule, SqlDialect } from '@/types/fulgor';
import { getDataProvider } from '@/services/data-provider';
import { DIALECTS, DIALECT_LABEL, DIFFICULTY_LABEL, isOrganizer, slugify, useAsync, useRole } from '@/lib/ui';
import { Empty, Loading } from '@/components/ui-kit';

/** Chuỗi cho ô datetime-local theo giờ máy người dùng. */
function toLocalInput(d: Date): string {
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

type Picked = Record<number, { label: string; points: number }>;

export default function CreateContestPage() {
  const router = useRouter();
  const provider = getDataProvider();
  const role = useRole();

  const [title, setTitle] = React.useState('');
  const [slug, setSlug] = React.useState('');
  const [slugTouched, setSlugTouched] = React.useState(false);
  const [description, setDescription] = React.useState('');
  const [ruleType, setRuleType] = React.useState<ScoringRule>('icpc');
  const [penalty, setPenalty] = React.useState(20);
  const [start, setStart] = React.useState('');
  const [end, setEnd] = React.useState('');
  const [freeze, setFreeze] = React.useState(true);
  const [freezeMinutes, setFreezeMinutes] = React.useState(30);
  const [privacy, setPrivacy] = React.useState<'public' | 'password' | 'classroom'>('public');
  const [password, setPassword] = React.useState('');
  const [classCode, setClassCode] = React.useState('');
  const [dialects, setDialects] = React.useState<SqlDialect[]>(['mssql']);
  const [plagiarism, setPlagiarism] = React.useState(true);
  const [clarifications, setClarifications] = React.useState(true);
  const [picked, setPicked] = React.useState<Picked>({});
  const [errors, setErrors] = React.useState<string[]>([]);
  const [saving, setSaving] = React.useState(false);

  // Đề và lớp lấy từ server (database), không dùng dữ liệu mẫu.
  const { data: problems, loading: problemsLoading, error: problemsError } = useAsync(() => provider.getProblems(), []);
  const { data: classrooms, loading: classesLoading, error: classesError } = useAsync(() => provider.getClassrooms(), []);

  // Chọn sẵn lớp đầu tiên khi danh sách lớp tải xong.
  React.useEffect(() => {
    if (!classCode && classrooms?.length) setClassCode(classrooms[0].code);
  }, [classrooms, classCode]);

  // Giờ mặc định: bắt đầu sau 1 ngày, kéo dài 2 giờ (đặt sau khi chạy trên trình duyệt để đúng giờ máy).
  React.useEffect(() => {
    const s = new Date(Date.now() + 24 * 3600 * 1000);
    s.setMinutes(0, 0, 0);
    setStart(toLocalInput(s));
    setEnd(toLocalInput(new Date(s.getTime() + 2 * 3600 * 1000)));
  }, []);

  if (role === null) return <div className="container narrow"><Loading /></div>;
  if (!isOrganizer(role)) {
    return (
      <div className="container narrow">
        <div className="card">
          <Empty icon={<Lock />} title="Chỉ giáo viên và quản trị viên được tạo kỳ thi">
            Đổi vai trò xem thử trong menu tài khoản (góc trên bên phải) để thử tính năng này.
          </Empty>
        </div>
      </div>
    );
  }

  // Đề sắp theo nhãn (A, B, C…).
  const order = Object.keys(picked).map(Number).sort((a, b) => picked[a].label.localeCompare(picked[b].label));
  const togglePick = (id: number) => {
    setPicked((prev) => {
      const next = { ...prev };
      if (next[id]) delete next[id];
      else {
        // Nhãn chữ cái đầu tiên chưa dùng (A, B, C…), để bỏ chọn rồi chọn lại không bị trùng nhãn.
        const used = new Set(Object.values(prev).map((x) => x.label));
        let code = 65;
        while (used.has(String.fromCharCode(code))) code++;
        next[id] = { label: String.fromCharCode(code), points: 100 };
      }
      return next;
    });
  };
  const toggleDialect = (d: SqlDialect) =>
    setDialects((prev) => (prev.includes(d) ? prev.filter((x) => x !== d) : [...prev, d]));

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    const errs: string[] = [];
    const startMs = Date.parse(start);
    const endMs = Date.parse(end);
    if (!title.trim()) errs.push('Nhập tên kỳ thi.');
    if (!slug.trim()) errs.push('Nhập mã kỳ thi.');
    else if (slug.trim().length < 3 || slug.trim().length > 120) errs.push('Mã kỳ thi dài từ 3 đến 120 ký tự.');
    if (!Number.isFinite(startMs) || !Number.isFinite(endMs)) errs.push('Chọn thời gian bắt đầu và kết thúc.');
    else if (endMs <= startMs) errs.push('Thời gian kết thúc phải sau thời gian bắt đầu.');
    if (freeze && Number.isFinite(endMs) && freezeMinutes * 60000 >= endMs - startMs) errs.push('Thời gian đóng băng phải ngắn hơn thời lượng kỳ thi.');
    if (!order.length) errs.push('Chọn ít nhất một đề.');
    const labels = order.map((id) => picked[id]?.label.trim() ?? '');
    if (new Set(labels).size !== labels.length) errs.push('Nhãn đề (A, B, …) không được trùng nhau.');
    if (ruleType === 'ioi' && order.some((id) => !((picked[id]?.points ?? 0) > 0))) errs.push('Điểm của mỗi đề phải lớn hơn 0.');
    if (!dialects.length) errs.push('Chọn ít nhất một loại SQL.');
    else {
      // Đề không có dữ liệu chấm cho loại SQL nào của kỳ thi thì thí sinh không nộp được.
      const unsolvable = order
        .map((id) => problems?.find((p) => p.id === id))
        .filter((p) => p?.supported_dialects?.length && !p.supported_dialects.some((d) => dialects.includes(d)));
      if (unsolvable.length) {
        errs.push(`Đề ${unsolvable.map((p) => p?.code).join(', ')} không chấm được bằng loại SQL đã chọn cho kỳ thi.`);
      }
    }
    if (privacy === 'password' && !password.trim()) errs.push('Nhập mật khẩu cho kỳ thi.');
    if (privacy === 'classroom' && !classCode) errs.push('Chọn lớp được tham gia.');
    setErrors(errs);
    if (errs.length) return;

    const input: CreateContestInput = {
      title: title.trim(),
      slug: slug.trim(),
      description_md: description.trim(),
      rule_type: ruleType,
      allowed_dialects: dialects,
      start_time: new Date(startMs).toISOString(),
      end_time: new Date(endMs).toISOString(),
      freeze_time: freeze ? new Date(endMs - freezeMinutes * 60000).toISOString() : undefined,
      penalty_minutes: ruleType === 'icpc' ? penalty : 0,
      problem_ids: order,
      is_freeze_enabled: freeze,
      freeze_minutes_before_end: freeze ? freezeMinutes : undefined,
      privacy_mode: privacy,
      access_password: privacy === 'password' ? password : undefined,
      class_code: privacy === 'classroom' ? classCode : undefined,
      enable_plagiarism_detection: plagiarism,
      enable_clarifications: clarifications,
      problem_customizations: picked,
    };
    setSaving(true);
    try {
      const res = await provider.createContest(input);
      router.push(`/contests/${res.slug}`);
    } catch (err) {
      setErrors([err instanceof Error ? err.message : 'Tạo kỳ thi thất bại.']);
      setSaving(false);
    }
  };

  return (
    <div className="container narrow">
      <nav className="breadcrumb"><Link href="/contests">Kỳ thi</Link><span className="sep">/</span><span>Tạo kỳ thi</span></nav>
      <div className="page-head">
        <div>
          <h1>Tạo kỳ thi</h1>
          <p className="subtitle">Chọn đề, thể thức và thời gian. Kỳ thi hiện ngay trong danh sách sau khi tạo.</p>
        </div>
      </div>

      {errors.length > 0 && <div className="msg msg-error">{errors.join(' ')}</div>}

      <form className="form" onSubmit={submit} noValidate>
        <div className="card"><div className="card-body form">
          <div className="field">
            <label htmlFor="title">Tên kỳ thi</label>
            <input id="title" value={title} placeholder="Kỳ thi thực hành SQL HK1-2026" onChange={(e) => {
              setTitle(e.target.value);
              if (!slugTouched) setSlug(slugify(e.target.value));
            }} />
          </div>
          <div className="field">
            <label htmlFor="slug">Mã kỳ thi</label>
            <input id="slug" className="mono" value={slug} onChange={(e) => { setSlugTouched(true); setSlug(slugify(e.target.value)); }} />
            <span className="helptext">Dùng trong đường dẫn: /contests/{slug || 'ma-ky-thi'}</span>
          </div>
          <div className="field">
            <label htmlFor="desc">Thể lệ</label>
            <textarea id="desc" value={description} onChange={(e) => setDescription(e.target.value)} placeholder="Quy định, cách tính điểm, tài liệu được dùng…" />
          </div>
        </div></div>

        <div className="card"><div className="card-head"><h3>Thời gian &amp; thể thức</h3></div><div className="card-body form">
          <div className="form-row">
            <div className="field"><label htmlFor="start">Bắt đầu</label><input id="start" type="datetime-local" value={start} onChange={(e) => setStart(e.target.value)} /></div>
            <div className="field"><label htmlFor="end">Kết thúc</label><input id="end" type="datetime-local" value={end} onChange={(e) => setEnd(e.target.value)} /></div>
          </div>
          <div className="form-row">
            <div className="field">
              <label htmlFor="rule">Thể thức</label>
              <select id="rule" value={ruleType} onChange={(e) => setRuleType(e.target.value as ScoringRule)}>
                <option value="icpc">ICPC – đúng/sai, tính penalty</option>
                <option value="ioi">IOI – điểm từng phần theo test</option>
              </select>
            </div>
            {ruleType === 'icpc' && (
              <div className="field">
                <label htmlFor="penalty">Phạt mỗi lần sai (phút)</label>
                <input id="penalty" type="number" min={0} value={penalty} onChange={(e) => setPenalty(Number(e.target.value))} />
              </div>
            )}
          </div>
          <div className="field field-check">
            <label><input type="checkbox" checked={freeze} onChange={(e) => setFreeze(e.target.checked)} />Đóng băng bảng xếp hạng phút cuối</label>
          </div>
          {freeze && (
            <div className="form-row">
              <div className="field">
                <label htmlFor="freeze">Đóng băng trước khi kết thúc (phút)</label>
                <input id="freeze" type="number" min={1} value={freezeMinutes} onChange={(e) => setFreezeMinutes(Number(e.target.value))} />
              </div>
              <div className="field" style={{ alignSelf: 'end' }}>
                <span className="helptext">Bảng xếp hạng tự mở băng khi kỳ thi kết thúc.</span>
              </div>
            </div>
          )}
        </div></div>

        <div className="card"><div className="card-head"><h3>Đề thi</h3><span className="muted small">{order.length} đề đã chọn</span></div><div className="card-body">
          <div className="field">
            {problemsLoading && <Loading text="Đang tải danh sách đề…" />}
            {problemsError && <div className="msg msg-error">Không tải được danh sách đề: {problemsError}</div>}
            {!problemsLoading && !problemsError && !problems?.length && (
              <Empty title="Chưa có đề nào">Thêm đề vào ngân hàng đề trước khi tạo kỳ thi.</Empty>
            )}
            <div className="choices">
              {(problems ?? []).map((p) => {
                const sel = picked[p.id];
                const supported = p.supported_dialects?.length
                  ? ` · ${p.supported_dialects.map((d) => DIALECT_LABEL[d]).join(', ')}`
                  : '';
                return (
                  <label key={p.id} style={{ gap: '.5rem' }}>
                    <input type="checkbox" checked={Boolean(sel)} onChange={() => togglePick(p.id)} />
                    <span style={{ flex: 1, minWidth: 0 }}>{p.title} <span className="muted small mono">{p.code} · {DIFFICULTY_LABEL[p.difficulty] ?? p.difficulty}{supported}</span></span>
                    {sel && (
                      <>
                        <input aria-label="Nhãn" value={sel.label} maxLength={2} style={{ width: 52 }}
                          onChange={(e) => setPicked({ ...picked, [p.id]: { ...sel, label: e.target.value.toUpperCase() } })} />
                        {ruleType === 'ioi' && (
                          <input aria-label="Điểm" type="number" min={1} value={sel.points} style={{ width: 80 }}
                            onChange={(e) => setPicked({ ...picked, [p.id]: { ...sel, points: Number(e.target.value) } })} />
                        )}
                      </>
                    )}
                  </label>
                );
              })}
            </div>
            <span className="helptext">Đề được sắp theo nhãn (A, B, C…), bạn có thể đổi nhãn{ruleType === 'ioi' ? ' và điểm tối đa của từng đề' : ''}.</span>
          </div>
        </div></div>

        <div className="card"><div className="card-head"><h3>Quyền tham gia &amp; luật thi</h3></div><div className="card-body form">
          <div className="field">
            <span className="label">Ai được tham gia</span>
            <div className="checks">
              <label><input type="radio" name="privacy" checked={privacy === 'public'} onChange={() => setPrivacy('public')} />Mọi người</label>
              <label><input type="radio" name="privacy" checked={privacy === 'password'} onChange={() => setPrivacy('password')} />Có mật khẩu</label>
              <label><input type="radio" name="privacy" checked={privacy === 'classroom'} onChange={() => setPrivacy('classroom')} />Chỉ học sinh một lớp</label>
            </div>
          </div>
          {privacy === 'password' && (
            <div className="field"><label htmlFor="pw">Mật khẩu</label><input id="pw" value={password} onChange={(e) => setPassword(e.target.value)} /></div>
          )}
          {privacy === 'classroom' && (
            <div className="field">
              <label htmlFor="cls">Lớp</label>
              {classesLoading && <Loading text="Đang tải danh sách lớp…" />}
              {classesError && <div className="msg msg-error">Không tải được danh sách lớp: {classesError}</div>}
              {!classesLoading && !classesError && !classrooms?.length && (
                <span className="helptext">Chưa có lớp nào. Tạo lớp trước, hoặc chọn &quot;Mọi người&quot; / &quot;Có mật khẩu&quot;.</span>
              )}
              {!!classrooms?.length && (
                <select id="cls" value={classCode} onChange={(e) => setClassCode(e.target.value)}>
                  {classrooms.map((c) => <option key={c.code} value={c.code}>{c.code} – {c.name}</option>)}
                </select>
              )}
            </div>
          )}
          <div className="field">
            <span className="label">Loại SQL được dùng</span>
            <div className="checks">
              {DIALECTS.map((d) => (
                <label key={d}><input type="checkbox" checked={dialects.includes(d)} onChange={() => toggleDialect(d)} />{DIALECT_LABEL[d]}</label>
              ))}
            </div>
          </div>
          <div className="checks">
            <label><input type="checkbox" checked={plagiarism} onChange={(e) => setPlagiarism(e.target.checked)} />Phát hiện bài làm giống nhau</label>
            <label><input type="checkbox" checked={clarifications} onChange={(e) => setClarifications(e.target.checked)} />Cho phép hỏi đáp trong giờ thi</label>
          </div>
        </div></div>

        <div className="form-actions">
          <button type="submit" className="btn btn-primary" disabled={saving}>{saving ? 'Đang tạo…' : 'Tạo kỳ thi'}</button>
          <Link className="btn btn-ghost" href="/contests">Huỷ</Link>
        </div>
      </form>
    </div>
  );
}
