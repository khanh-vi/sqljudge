'use client';

import * as React from 'react';
import Link from 'next/link';
import { useRouter } from 'next/navigation';
import { Lock } from 'lucide-react';
import type { CreateContestInput, ScoringRule, SqlDialect, UpdateContestInput } from '@/types/fulgor';

/** Các ô có thể báo lỗi, theo thứ tự từ trên xuống dưới. `id` là phần tử nhận con trỏ khi ô sai. */
const FIELD_ORDER = [
  ['title', 'title'],
  ['slug', 'slug'],
  ['start', 'start'],
  ['end', 'end'],
  ['freeze', 'freeze'],
  ['problems', 'problems-choices'],
  ['password', 'pw'],
  ['classCode', 'cls'],
  ['dialects', 'dialects-choices'],
] as const;
type FieldKey = (typeof FIELD_ORDER)[number][0];
type FieldErrors = Partial<Record<FieldKey, string>>;
import { getDataProvider } from '@/services/data-provider';
import { DIALECTS, DIALECT_LABEL, DIFFICULTY_LABEL, isOrganizer, slugify, useAsync, useRole } from '@/lib/ui';
import { Empty, Loading } from '@/components/ui-kit';
import { useScrollIntoView } from '@/lib/useScrollIntoView';

/** Chuỗi cho ô datetime-local theo giờ máy người dùng. */
function toLocalInput(d: Date): string {
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

type Picked = Record<number, { label: string; points: number }>;

export function ContestForm({ editSlug }: { editSlug?: string }) {
  const editing = Boolean(editSlug);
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
  const [freezeText, setFreezeText] = React.useState('30'); // giữ dạng chữ để ô có thể để trống
  const freezeMinutes = freezeText.trim() === '' ? NaN : Number(freezeText);
  const freezeInvalid = !Number.isInteger(freezeMinutes) || freezeMinutes < 1;
  const [privacy, setPrivacy] = React.useState<'public' | 'password' | 'classroom'>('public');
  const [password, setPassword] = React.useState('');
  const [classCode, setClassCode] = React.useState('');
  const [dialects, setDialects] = React.useState<SqlDialect[]>(['mssql']);
  const [plagiarism, setPlagiarism] = React.useState(true);
  const [hideVerdict, setHideVerdict] = React.useState(false);
  const [clarifications, setClarifications] = React.useState(true);
  const [picked, setPicked] = React.useState<Picked>({});
  // `errors`: lỗi chung (từ server). Lỗi nhập liệu hiện ngay dưới từng ô, xem validate().
  const [errors, setErrors] = React.useState<string[]>([]);
  const errorRef = useScrollIntoView<HTMLDivElement>(errors);
  const [attempted, setAttempted] = React.useState(false);
  const [focusTick, setFocusTick] = React.useState(0);
  const focusIdRef = React.useRef<string | null>(null);
  // Sau khi bấm Tạo/Lưu mà có ô sai: cuộn tới ô sai đầu tiên và đưa con trỏ vào đó.
  React.useEffect(() => {
    const el = focusIdRef.current ? document.getElementById(focusIdRef.current) : null;
    if (!el) return;
    el.scrollIntoView({ behavior: 'smooth', block: 'center' });
    el.focus({ preventScroll: true });
  }, [focusTick]);
  const [saving, setSaving] = React.useState(false);

  // Đề và lớp lấy từ server (database), không dùng dữ liệu mẫu.
  const { data: problems, loading: problemsLoading, error: problemsError } = useAsync(() => provider.getProblems(), []);
  const { data: classrooms, loading: classesLoading, error: classesError } = useAsync(() => provider.getClassrooms(), []);

  // Chọn sẵn lớp đầu tiên khi danh sách lớp tải xong.
  React.useEffect(() => {
    if (!classCode && classrooms?.length) setClassCode(classrooms[0].code);
  }, [classrooms, classCode]);

  // Chế độ sửa: tải kỳ thi hiện có rồi điền sẵn vào form (một lần).
  const { data: existing, loading: existingLoading, error: existingError } = useAsync(
    () => (editSlug ? provider.getContestBySlug(editSlug) : Promise.resolve(null)),
    [editSlug],
  );
  const [prefilled, setPrefilled] = React.useState(false);
  React.useEffect(() => {
    if (!existing || prefilled || classesLoading) return;
    setTitle(existing.title);
    setSlug(existing.slug);
    setSlugTouched(true);
    setDescription(existing.description_md ?? '');
    setRuleType(existing.rule_type);
    setPenalty(existing.penalty_minutes);
    setStart(toLocalInput(new Date(existing.start_time)));
    setEnd(toLocalInput(new Date(existing.end_time)));
    if (existing.freeze_time) {
      setFreeze(true);
      const minutes = Math.round((Date.parse(existing.end_time) - Date.parse(existing.freeze_time)) / 60000);
      setFreezeText(String(Math.max(minutes, 1)));
    } else {
      setFreeze(false);
    }
    setPrivacy(existing.privacy_mode ?? 'public');
    const cls = classrooms?.find((c) => c.id === existing.class_id);
    if (cls) setClassCode(cls.code);
    setDialects(existing.allowed_dialects);
    setPlagiarism(existing.enable_plagiarism_detection ?? true);
    setHideVerdict(existing.hide_verdict ?? false);
    setPicked(Object.fromEntries(existing.problems.map((p) => [p.problem_id, { label: p.display_label, points: p.points }])));
    setPrefilled(true);
  }, [existing, prefilled, classesLoading, classrooms]);

  // Giờ mặc định: bắt đầu sau 1 ngày, kéo dài 2 giờ (đặt sau khi chạy trên trình duyệt để đúng giờ máy).
  React.useEffect(() => {
    if (editing) return;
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

  if (editing) {
    if (existingLoading || (existing && !prefilled)) return <div className="container narrow"><Loading /></div>;
    if (existingError || !existing) {
      return <div className="container narrow"><div className="card"><Empty icon={<Lock />} title="Không tìm thấy kỳ thi">Kỳ thi có thể đã bị xoá.</Empty></div></div>;
    }
    if (!existing.can_manage) {
      return <div className="container narrow"><div className="card"><Empty icon={<Lock />} title="Bạn không sửa được kỳ thi này">Chỉ người tạo kỳ thi hoặc quản trị viên được sửa.</Empty></div></div>;
    }
    if (Date.parse(existing.end_time) <= Date.now()) {
      return <div className="container narrow"><div className="card"><Empty icon={<Lock />} title="Kỳ thi đã kết thúc">Kỳ thi đã kết thúc thì không sửa được nữa.</Empty></div></div>;
    }
  }
  // Kỳ thi đã bắt đầu: chỉ sửa được phần an toàn (tên, thể lệ, giờ kết thúc, đóng băng, mật khẩu).
  // Đổi đề, thể thức hay giờ bắt đầu lúc này sẽ làm sai bảng xếp hạng.
  const lockCore = editing && existing ? Date.parse(existing.start_time) <= Date.now() : false;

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

  /** Kiểm tra dữ liệu nhập, trả lỗi theo từng ô (nhiều lỗi của một ô được nối lại). */
  const validate = (): FieldErrors => {
    const found: FieldErrors = {};
    const add = (key: FieldKey, msg: string) => { found[key] = found[key] ? `${found[key]} ${msg}` : msg; };
    const startMs = Date.parse(start);
    const endMs = Date.parse(end);
    if (!title.trim()) add('title', 'Nhập tên kỳ thi.');
    else if (title.trim().length > 255) add('title', 'Tên kỳ thi dài tối đa 255 ký tự.');
    if (editing) { /* mã kỳ thi không đổi khi sửa */ }
    else if (!slug.trim()) add('slug', 'Nhập mã kỳ thi.');
    else if (slug.trim().length < 3 || slug.trim().length > 120) add('slug', 'Mã kỳ thi dài từ 3 đến 120 ký tự.');
    if (!Number.isFinite(startMs)) add('start', 'Chọn thời gian bắt đầu.');
    if (!Number.isFinite(endMs)) add('end', 'Chọn thời gian kết thúc.');
    else if (Number.isFinite(startMs) && endMs <= startMs) add('end', 'Thời gian kết thúc phải sau thời gian bắt đầu.');
    else if (endMs <= Date.now()) add('end', 'Thời gian kết thúc đã qua, hãy chọn một thời điểm trong tương lai.');
    if (freeze && freezeInvalid) add('freeze', 'Số phút đóng băng phải từ 1 trở lên.');
    else if (freeze && Number.isFinite(endMs) && Number.isFinite(startMs) && freezeMinutes * 60000 >= endMs - startMs) add('freeze', 'Thời gian đóng băng phải ngắn hơn thời lượng kỳ thi.');
    if (!order.length) add('problems', 'Chọn ít nhất một đề.');
    const labels = order.map((id) => picked[id]?.label.trim() ?? '');
    if (new Set(labels).size !== labels.length) add('problems', 'Nhãn đề (A, B, …) không được trùng nhau.');
    if (ruleType === 'ioi' && order.some((id) => !((picked[id]?.points ?? 0) > 0))) add('problems', 'Điểm của mỗi đề phải lớn hơn 0.');
    if (!dialects.length) add('dialects', 'Chọn ít nhất một loại SQL.');
    else {
      // Đề không có dữ liệu chấm cho loại SQL nào của kỳ thi thì thí sinh không nộp được.
      const unsolvable = order
        .map((id) => problems?.find((p) => p.id === id))
        .filter((p) => p?.supported_dialects?.length && !p.supported_dialects.some((d) => dialects.includes(d)));
      if (unsolvable.length) {
        add('dialects', `Đề ${unsolvable.map((p) => p?.code).join(', ')} không chấm được bằng loại SQL đã chọn cho kỳ thi.`);
      }
    }
    if (privacy === 'password' && !password.trim() && !(editing && existing?.requires_password)) add('password', 'Nhập mật khẩu cho kỳ thi.');
    if (privacy === 'classroom' && !classCode) add('classCode', 'Chọn lớp được tham gia.');
    return found;
  };
  // Từ lần bấm đầu tiên, lỗi tự cập nhật khi người dùng sửa ô (hết sai thì mất lỗi ngay).
  const fe: FieldErrors = attempted ? validate() : {};
  const fieldErr = (key: FieldKey) => (fe[key] ? <span id={`${key}-error`} role="alert" className="helptext" style={{ color: 'var(--bad)' }}>{fe[key]}</span> : null);
  const bad = (key: FieldKey) => ({ 'aria-invalid': fe[key] ? true : undefined, 'aria-describedby': fe[key] ? `${key}-error` : undefined });

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    const startMs = Date.parse(start);
    const endMs = Date.parse(end);
    setAttempted(true);
    setErrors([]);
    const found = validate();
    const first = FIELD_ORDER.find(([key]) => found[key]);
    if (first) {
      focusIdRef.current = first[1];
      setFocusTick((n) => n + 1);
      return;
    }

    if (editing && editSlug) {
      const safe: UpdateContestInput = {
        title: title.trim(),
        description_md: description.trim(),
        end_time: new Date(endMs).toISOString(),
        freeze_time: freeze ? new Date(endMs - freezeMinutes * 60000).toISOString() : '',
        enable_plagiarism_detection: plagiarism,
        access_password: privacy === 'password' && password.trim() ? password : undefined,
      };
      const update: UpdateContestInput = lockCore
        ? safe
        : {
            ...safe,
            rule_type: ruleType,
            allowed_dialects: dialects,
            start_time: new Date(startMs).toISOString(),
            penalty_minutes: ruleType === 'icpc' ? penalty : 0,
            problem_ids: order,
            problem_customizations: picked,
            privacy_mode: privacy,
            class_code: privacy === 'classroom' ? classCode : undefined,
            hide_verdict: hideVerdict,
          };
      setSaving(true);
      try {
        await provider.updateContest(editSlug, update);
        router.push(`/contests/${editSlug}`);
      } catch (err) {
        setErrors([err instanceof Error ? err.message : 'Lưu kỳ thi thất bại.']);
        setSaving(false);
      }
      return;
    }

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
      hide_verdict: hideVerdict,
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
      <nav className="breadcrumb"><Link href="/contests">Kỳ thi</Link><span className="sep">/</span><span>{editing ? "Sửa kỳ thi" : "Tạo kỳ thi"}</span></nav>
      <div className="page-head">
        <div>
          <h1>{editing ? "Sửa kỳ thi" : "Tạo kỳ thi"}</h1>
          <p className="subtitle">{editing ? (lockCore ? "Kỳ thi đã bắt đầu nên chỉ sửa được tên, thể lệ, giờ kết thúc, đóng băng và mật khẩu." : "Kỳ thi chưa bắt đầu nên sửa được mọi thứ, trừ mã kỳ thi.") : "Chọn đề, thể thức và thời gian. Kỳ thi hiện ngay trong danh sách sau khi tạo."}</p>
        </div>
      </div>

      {errors.length > 0 && <div ref={errorRef} role="alert" className="msg msg-error">{errors.join(' ')}</div>}

      <form className="form" onSubmit={submit} noValidate>
        <div className="card"><div className="card-body form">
          <div className={`field${fe.title ? ' has-error' : ''}`}>
            <label htmlFor="title">Tên kỳ thi</label>
            <input id="title" value={title} maxLength={255} placeholder="Kỳ thi thực hành SQL HK1-2026" {...bad('title')} onChange={(e) => {
              setTitle(e.target.value);
              if (!slugTouched) setSlug(slugify(e.target.value));
            }} />
            {fieldErr('title')}
          </div>
          <div className={`field${fe.slug ? ' has-error' : ''}`}>
            <label htmlFor="slug">Mã kỳ thi</label>
            <input id="slug" className="mono" disabled={editing} value={slug} {...bad('slug')} onChange={(e) => { setSlugTouched(true); setSlug(slugify(e.target.value)); }} />
            {fieldErr('slug')}
            <span className="helptext">Dùng trong đường dẫn: /contests/{slug || 'ma-ky-thi'}</span>
          </div>
          <div className="field">
            <label htmlFor="desc">Thể lệ</label>
            <textarea id="desc" value={description} onChange={(e) => setDescription(e.target.value)} placeholder="Quy định, cách tính điểm, tài liệu được dùng…" />
          </div>
        </div></div>

        <div className="card"><div className="card-head"><h3>Thời gian &amp; thể thức</h3></div><div className="card-body form">
          <div className="form-row">
            <div className={`field${fe.start ? ' has-error' : ''}`}><label htmlFor="start">Bắt đầu</label><input id="start" type="datetime-local" disabled={lockCore} value={start} {...bad('start')} onChange={(e) => setStart(e.target.value)} />{fieldErr('start')}</div>
            <div className={`field${fe.end ? ' has-error' : ''}`}><label htmlFor="end">Kết thúc</label><input id="end" type="datetime-local" value={end} {...bad('end')} onChange={(e) => setEnd(e.target.value)} />{fieldErr('end')}</div>
          </div>
          <div className="form-row">
            <div className="field">
              <label htmlFor="rule">Thể thức</label>
              <select id="rule" disabled={lockCore} value={ruleType} onChange={(e) => setRuleType(e.target.value as ScoringRule)}>
                <option value="icpc">ICPC – đúng/sai, tính penalty</option>
                <option value="ioi">IOI – điểm từng phần theo test</option>
              </select>
            </div>
            {ruleType === 'icpc' && (
              <div className="field">
                <label htmlFor="penalty">Phạt mỗi lần sai (phút)</label>
                <input id="penalty" type="number" min={0} disabled={lockCore} value={penalty} onChange={(e) => setPenalty(Number(e.target.value))} />
              </div>
            )}
          </div>
          <div className="field field-check">
            <label><input type="checkbox" checked={freeze} onChange={(e) => setFreeze(e.target.checked)} />Đóng băng bảng xếp hạng phút cuối</label>
          </div>
          {freeze && (
            <div className="form-row">
              <div className={`field${fe.freeze || freezeInvalid ? ' has-error' : ''}`}>
                <label htmlFor="freeze">Đóng băng trước khi kết thúc (phút)</label>
                <input id="freeze" type="number" min={1} value={freezeText} onChange={(e) => setFreezeText(e.target.value)} aria-invalid={freezeInvalid || Boolean(fe.freeze)} aria-describedby={fe.freeze || freezeInvalid ? 'freeze-error' : undefined} />
                {fe.freeze
                  ? fieldErr('freeze')
                  : freezeInvalid && <span id="freeze-error" className="helptext" style={{ color: 'var(--bad)' }}>Số phút đóng băng phải từ 1 trở lên.</span>}
              </div>
              <div className="field" style={{ alignSelf: 'end' }}>
                <span className="helptext">Bảng xếp hạng tự mở băng khi kỳ thi kết thúc.</span>
              </div>
            </div>
          )}
        </div></div>

        <div className="card"><div className="card-head"><h3>Đề thi</h3><span className="muted small">{order.length} đề đã chọn</span></div><div className="card-body">
          <div className={`field${fe.problems ? ' has-error' : ''}`}>
            {problemsLoading && <Loading text="Đang tải danh sách đề…" />}
            {problemsError && <div className="msg msg-error">Không tải được danh sách đề: {problemsError}</div>}
            {!problemsLoading && !problemsError && !problems?.length && (
              <Empty title="Chưa có đề nào">Thêm đề vào ngân hàng đề trước khi tạo kỳ thi.</Empty>
            )}
            <div className="choices" id="problems-choices" tabIndex={-1} {...bad('problems')}>
              {(problems ?? []).map((p) => {
                const sel = picked[p.id];
                const supported = p.supported_dialects?.length
                  ? ` · ${p.supported_dialects.map((d) => DIALECT_LABEL[d]).join(', ')}`
                  : '';
                return (
                  <label key={p.id} style={{ gap: '.5rem' }}>
                    <input type="checkbox" disabled={lockCore} checked={Boolean(sel)} onChange={() => togglePick(p.id)} />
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
            {fieldErr('problems')}
            <span className="helptext">Đề được sắp theo nhãn (A, B, C…), bạn có thể đổi nhãn{ruleType === 'ioi' ? ' và điểm tối đa của từng đề' : ''}.</span>
          </div>
        </div></div>

        <div className="card"><div className="card-head"><h3>Quyền tham gia &amp; luật thi</h3></div><div className="card-body form">
          <div className="field">
            <span className="label">Ai được tham gia</span>
            <div className="checks">
              <label><input type="radio" name="privacy" disabled={lockCore} checked={privacy === 'public'} onChange={() => setPrivacy('public')} />Mọi người</label>
              <label><input type="radio" name="privacy" disabled={lockCore} checked={privacy === 'password'} onChange={() => setPrivacy('password')} />Có mật khẩu</label>
              <label><input type="radio" name="privacy" disabled={lockCore} checked={privacy === 'classroom'} onChange={() => setPrivacy('classroom')} />Chỉ học sinh một lớp</label>
            </div>
          </div>
          {privacy === 'password' && (
            <div className={`field${fe.password ? ' has-error' : ''}`}><label htmlFor="pw">Mật khẩu</label><input id="pw" value={password} placeholder={editing && existing?.requires_password ? "Để trống nếu giữ mật khẩu cũ" : undefined} {...bad('password')} onChange={(e) => setPassword(e.target.value)} />{fieldErr('password')}</div>
          )}
          {privacy === 'classroom' && (
            <div className={`field${fe.classCode ? ' has-error' : ''}`}>
              <label htmlFor="cls">Lớp</label>
              {classesLoading && <Loading text="Đang tải danh sách lớp…" />}
              {classesError && <div className="msg msg-error">Không tải được danh sách lớp: {classesError}</div>}
              {!classesLoading && !classesError && !classrooms?.length && (
                <span className="helptext">Chưa có lớp nào. Tạo lớp trước, hoặc chọn &quot;Mọi người&quot; / &quot;Có mật khẩu&quot;.</span>
              )}
              {!!classrooms?.length && (
                <select id="cls" disabled={lockCore} value={classCode} {...bad('classCode')} onChange={(e) => setClassCode(e.target.value)}>
                  {classrooms.map((c) => <option key={c.code} value={c.code}>{c.code} – {c.name}</option>)}
                </select>
              )}
              {fieldErr('classCode')}
            </div>
          )}
          <div className={`field${fe.dialects ? ' has-error' : ''}`}>
            <span className="label">Loại SQL được dùng</span>
            <div className="checks" id="dialects-choices" tabIndex={-1} {...bad('dialects')}>
              {DIALECTS.map((d) => (
                <label key={d}><input type="checkbox" disabled={lockCore} checked={dialects.includes(d)} onChange={() => toggleDialect(d)} />{DIALECT_LABEL[d]}</label>
              ))}
            </div>
            {fieldErr('dialects')}
          </div>
          <div className="checks">
            <label><input type="checkbox" checked={plagiarism} onChange={(e) => setPlagiarism(e.target.checked)} />Phát hiện bài làm giống nhau</label>
            <label><input type="checkbox" checked={clarifications} onChange={(e) => setClarifications(e.target.checked)} />Cho phép hỏi đáp trong giờ thi</label>
            <label><input type="checkbox" disabled={lockCore} checked={hideVerdict} onChange={(e) => setHideVerdict(e.target.checked)} />Ẩn kết quả chấm đến khi kỳ thi kết thúc</label>
          </div>
          {hideVerdict && (
            <p className="muted small" style={{ margin: '.25rem 0 0' }}>
              Sinh viên chỉ thấy "đã nộp", không thấy đúng hay sai, và không xem được bảng xếp hạng cho đến khi hết giờ. Chạy thử không hiện đúng/sai. Chỉ tính lần nộp cuối cùng của mỗi bài. Không đổi được sau khi kỳ thi bắt đầu.
            </p>
          )}
        </div></div>

        <div className="form-actions">
          <button type="submit" className="btn btn-primary" disabled={saving}>{saving ? (editing ? 'Đang lưu…' : 'Đang tạo…') : (editing ? 'Lưu thay đổi' : 'Tạo kỳ thi')}</button>
          <Link className="btn btn-ghost" href="/contests">Huỷ</Link>
        </div>
      </form>
    </div>
  );
}
