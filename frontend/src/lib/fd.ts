/**
 * Phụ thuộc hàm: bao đóng, khóa (phương pháp tập nguồn / tập trung gian),
 * dạng chuẩn, phủ tối thiểu, sinh đề ngẫu nhiên có hạt giống và chấm đáp án.
 *
 * Mọi hàm đều trả kèm các bước giải để giao diện hiển thị lời giải.
 * Thuộc tính một ký tự (A, B, C...) được viết liền: AB → C. Thuộc tính nhiều ký tự
 * (MAHV, MAMH...) ngăn bằng dấu phẩy: MAHV, MAMH → DIEM.
 */

export interface Fd {
  lhs: string[];
  rhs: string[];
}

export type NormalForm = '1NF' | '2NF' | '3NF' | 'BCNF';

export interface ClosureStep {
  fd: Fd;
  added: string[];
  result: string[];
}

export interface KeyTrial {
  /** TN ∪ tập con đang thử */
  set: string[];
  closure: string[];
  verdict: 'key' | 'not-superkey' | 'contains-key';
}

export interface KeysResult {
  keys: string[][];
  /** tập nguồn: không nằm ở vế phải phụ thuộc nào */
  source: string[];
  /** tập trung gian: ở cả hai vế */
  middle: string[];
  trials: KeyTrial[];
}

export interface NormalFormResult {
  form: NormalForm;
  keys: string[][];
  prime: string[];
  /** phụ thuộc làm hỏng dạng chuẩn kế tiếp (không có nếu đạt BCNF) */
  violation?: { fd: Fd; reason: string };
}

export interface CoverResult {
  fds: Fd[];
  steps: string[];
}

export class FdError extends Error {}

/* ------------------------------------------------------------------------- */
/* Hệ phụ thuộc hàm (tính bằng mặt nạ bit)                                    */
/* ------------------------------------------------------------------------- */

interface MFd {
  l: number;
  r: number;
}

const popcount = (m: number) => {
  let c = 0;
  for (let x = m >>> 0; x; x &= x - 1) c++;
  return c;
};

export class FdSystem {
  readonly attrs: string[];
  readonly fds: Fd[];
  private idx = new Map<string, number>();
  private F: MFd[];
  private all: number;

  constructor(attrs: string[], fds: Fd[]) {
    if (!attrs.length) throw new FdError('Lược đồ chưa có thuộc tính nào');
    if (attrs.length > 30) throw new FdError('Tối đa 30 thuộc tính');
    this.attrs = attrs;
    attrs.forEach((a, i) => {
      const k = a.toUpperCase();
      if (this.idx.has(k)) throw new FdError(`Thuộc tính ${a} bị lặp`);
      this.idx.set(k, i);
    });
    this.all = attrs.length === 30 ? 0x3fffffff : (1 << attrs.length) - 1;
    this.F = fds.map((f) => ({ l: this.mask(f.lhs), r: this.mask(f.rhs) }));
    this.fds = this.F.map((f) => this.toFd(f));
  }

  /* ---- chuyển đổi ---- */

  mask(xs: string[]): number {
    let m = 0;
    for (const x of xs) {
      const i = this.idx.get(x.toUpperCase());
      if (i === undefined) throw new FdError(`Thuộc tính ${x} không có trong lược đồ (${this.attrs.join(', ')})`);
      m |= 1 << i;
    }
    return m >>> 0;
  }

  names(m: number): string[] {
    return this.attrs.filter((_, i) => m & (1 << i));
  }

  private toFd(f: MFd): Fd {
    return { lhs: this.names(f.l), rhs: this.names(f.r) };
  }

  /** "ABC" khi mọi thuộc tính một ký tự, ngược lại "MAHV, MAMH" */
  format(xs: string[]): string {
    if (!xs.length) return '∅';
    return this.attrs.every((a) => a.length === 1) ? xs.join('') : xs.join(', ');
  }

  formatFd(f: Fd): string {
    return `${this.format(f.lhs)} → ${this.format(f.rhs)}`;
  }

  /* ---- bao đóng ---- */

  private closureMask(x: number, F: MFd[] = this.F): number {
    let c = x >>> 0;
    for (let changed = true; changed; ) {
      changed = false;
      for (const f of F) {
        if ((f.l & c) === f.l && (f.r & ~c) !== 0) {
          c = (c | f.r) >>> 0;
          changed = true;
        }
      }
    }
    return c;
  }

  closure(xs: string[]): { result: string[]; steps: ClosureStep[] } {
    let c = this.mask(xs);
    const steps: ClosureStep[] = [];
    for (let changed = true; changed; ) {
      changed = false;
      for (const f of this.F) {
        const add = f.r & ~c;
        if ((f.l & c) === f.l && add) {
          c = (c | f.r) >>> 0;
          steps.push({ fd: this.toFd(f), added: this.names(add), result: this.names(c) });
          changed = true;
        }
      }
    }
    return { result: this.names(c), steps };
  }

  /** F ⊨ X → Y ? */
  implies(fd: Fd): boolean {
    const r = this.mask(fd.rhs);
    return (this.closureMask(this.mask(fd.lhs)) & r) === r;
  }

  isSuperkey(xs: string[]): boolean {
    return this.closureMask(this.mask(xs)) === this.all;
  }

  isKey(xs: string[]): boolean {
    const m = this.mask(xs);
    if (this.closureMask(m) !== this.all) return false;
    for (let i = 0; i < this.attrs.length; i++) {
      if (m & (1 << i) && this.closureMask(m & ~(1 << i)) === this.all) return false;
    }
    return true;
  }

  /* ---- khóa ---- */

  private keyMasks(): { keys: number[]; source: number; middle: number; trials: { m: number; c: number; v: KeyTrial['verdict'] }[] } {
    let lhs = 0;
    let rhs = 0;
    for (const f of this.F) {
      lhs |= f.l;
      rhs |= f.r & ~f.l;
    }
    const source = (this.all & ~rhs) >>> 0; // không xuất hiện ở vế phải (kể cả không xuất hiện đâu cả)
    const middle = (lhs & rhs) >>> 0;
    const midBits = this.attrs.map((_, i) => 1 << i).filter((b) => middle & b);
    const subsets: number[] = [];
    for (let s = 0; s < 1 << midBits.length; s++) {
      let m = 0;
      midBits.forEach((b, j) => {
        if (s & (1 << j)) m |= b;
      });
      subsets.push(m >>> 0);
    }
    subsets.sort((a, b) => popcount(a) - popcount(b) || a - b);
    const keys: number[] = [];
    const trials: { m: number; c: number; v: KeyTrial['verdict'] }[] = [];
    for (const s of subsets) {
      const m = (source | s) >>> 0;
      if (keys.some((k) => (k & m) === k)) {
        trials.push({ m, c: this.all, v: 'contains-key' });
        continue;
      }
      const c = this.closureMask(m);
      if (c === this.all) {
        keys.push(m);
        trials.push({ m, c, v: 'key' });
      } else {
        trials.push({ m, c, v: 'not-superkey' });
      }
    }
    return { keys, source, middle, trials };
  }

  keys(): KeysResult {
    const r = this.keyMasks();
    return {
      keys: r.keys.map((k) => this.names(k)),
      source: this.names(r.source),
      middle: this.names(r.middle),
      trials: r.trials.map((t) => ({ set: this.names(t.m), closure: this.names(t.c), verdict: t.v })),
    };
  }

  /* ---- dạng chuẩn ---- */

  normalForm(): NormalFormResult {
    const { keys } = this.keyMasks();
    const prime = keys.reduce((a, k) => a | k, 0) >>> 0;
    const base = { keys: keys.map((k) => this.names(k)), prime: this.names(prime) };
    const nonprime = (this.all & ~prime) >>> 0;

    // 2NF: thuộc tính không khóa phụ thuộc vào một phần thật sự của khóa
    for (const k of keys) {
      const bits = this.attrs.map((_, i) => 1 << i).filter((b) => k & b);
      for (let s = 1; s < (1 << bits.length) - 1; s++) {
        let part = 0;
        bits.forEach((b, j) => {
          if (s & (1 << j)) part |= b;
        });
        const bad = this.closureMask(part) & nonprime & ~part;
        if (bad) {
          const fd = { lhs: this.names(part), rhs: this.names(bad) };
          return {
            form: '1NF',
            ...base,
            violation: {
              fd,
              reason: `${this.format(fd.rhs)} không thuộc khóa nhưng phụ thuộc vào ${this.format(fd.lhs)}, chỉ là một phần của khóa ${this.format(this.names(k))}`,
            },
          };
        }
      }
    }

    // 3NF / BCNF: xét từng phụ thuộc X → A trong F (đã tách vế phải)
    let bcnf: NormalFormResult['violation'];
    for (const f of this.F) {
      for (let i = 0; i < this.attrs.length; i++) {
        const a = 1 << i;
        if (!(f.r & a) || f.l & a) continue;
        const superkey = this.closureMask(f.l) === this.all;
        if (superkey) continue;
        const fd = { lhs: this.names(f.l), rhs: this.names(a) };
        if (!(prime & a)) {
          return {
            form: '2NF',
            ...base,
            violation: {
              fd,
              reason: `${this.format(fd.lhs)} không phải siêu khóa và ${this.format(fd.rhs)} không phải thuộc tính khóa (phụ thuộc bắc cầu)`,
            },
          };
        }
        bcnf ??= {
          fd,
          reason: `${this.format(fd.lhs)} không phải siêu khóa (dù ${this.format(fd.rhs)} là thuộc tính khóa)`,
        };
      }
    }
    if (bcnf) return { form: '3NF', ...base, violation: bcnf };
    return { form: 'BCNF', ...base };
  }

  /* ---- phủ tối thiểu ---- */

  minimalCover(): CoverResult {
    const steps: string[] = [];
    // 1. tách vế phải
    let G: MFd[] = [];
    for (const f of this.F) {
      for (let i = 0; i < this.attrs.length; i++) {
        const a = 1 << i;
        if (f.r & a && !(f.l & a)) G.push({ l: f.l, r: a });
      }
    }
    G = dedupe(G);
    steps.push(`Tách vế phải thành một thuộc tính: ${G.map((f) => this.formatFd(this.toFd(f))).join('; ')}`);

    // 2. bỏ thuộc tính thừa ở vế trái
    for (const f of G) {
      for (let i = 0; i < this.attrs.length; i++) {
        const b = 1 << i;
        if (!(f.l & b) || popcount(f.l) === 1) continue;
        const smaller = (f.l & ~b) >>> 0;
        if ((this.closureMask(smaller, G) & f.r) === f.r) {
          steps.push(
            `${this.formatFd(this.toFd(f))}: bỏ ${this.attrs[i]} vì (${this.format(this.names(smaller))})⁺ đã chứa ${this.format(this.names(f.r))}`,
          );
          f.l = smaller;
        }
      }
    }
    G = dedupe(G);

    // 3. bỏ phụ thuộc thừa
    for (let i = 0; i < G.length; ) {
      const rest = G.filter((_, j) => j !== i);
      if ((this.closureMask(G[i].l, rest) & G[i].r) === G[i].r) {
        steps.push(`Bỏ ${this.formatFd(this.toFd(G[i]))} vì suy ra được từ các phụ thuộc còn lại`);
        G = rest;
      } else {
        i++;
      }
    }
    return { fds: G.map((f) => this.toFd(f)), steps };
  }

  /** Hai tập phụ thuộc tương đương (cùng bao đóng) */
  equivalent(other: Fd[]): boolean {
    const G = other.map((f) => ({ l: this.mask(f.lhs), r: this.mask(f.rhs) }));
    const covers = (A: MFd[], B: MFd[]) => B.every((f) => (this.closureMask(f.l, A) & f.r) === f.r);
    return covers(this.F, G) && covers(G, this.F);
  }

  /** G có phải một phủ tối thiểu (bất kỳ) của F không; trả lý do nếu không */
  checkMinimalCover(G: Fd[]): { ok: boolean; reason?: string } {
    if (!this.equivalent(G)) return { ok: false, reason: 'Tập phụ thuộc này không tương đương với F' };
    const M = G.map((f) => ({ l: this.mask(f.lhs), r: this.mask(f.rhs) }));
    for (const f of M) {
      if (popcount(f.r) !== 1) return { ok: false, reason: `${this.formatFd(this.toFd(f))}: vế phải phải là một thuộc tính` };
      if (f.l & f.r) return { ok: false, reason: `${this.formatFd(this.toFd(f))} là phụ thuộc hiển nhiên` };
    }
    for (const f of M) {
      for (let i = 0; i < this.attrs.length; i++) {
        const b = 1 << i;
        if (!(f.l & b) || popcount(f.l) === 1) continue;
        if ((this.closureMask((f.l & ~b) >>> 0, M) & f.r) === f.r) {
          return { ok: false, reason: `${this.formatFd(this.toFd(f))}: ${this.attrs[i]} ở vế trái là thừa` };
        }
      }
    }
    for (let i = 0; i < M.length; i++) {
      const rest = M.filter((_, j) => j !== i);
      if ((this.closureMask(M[i].l, rest) & M[i].r) === M[i].r) {
        return { ok: false, reason: `${this.formatFd(this.toFd(M[i]))} là thừa (suy ra được từ các phụ thuộc khác)` };
      }
    }
    return { ok: true };
  }
}

function dedupe(G: MFd[]): MFd[] {
  const seen = new Set<string>();
  return G.filter((f) => {
    const k = `${f.l}:${f.r}`;
    if (seen.has(k)) return false;
    seen.add(k);
    return true;
  }).map((f) => ({ ...f }));
}

/* ------------------------------------------------------------------------- */
/* Đọc dữ liệu người học gõ                                                    */
/* ------------------------------------------------------------------------- */

/** "Q(A, B, C)", "Q(ABC)", "ABC" hoặc "MAHV, MAMH, DIEM" → danh sách thuộc tính */
export function parseAttrList(text: string): string[] {
  let t = text.trim();
  const m = /^[^(]*\(([\s\S]*)\)\s*$/.exec(t);
  if (m) t = m[1];
  t = t.replace(/[{}]/g, ' ').trim();
  if (!t) return [];
  const parts = /[,\s]/.test(t) ? t.split(/[\s,]+/).filter(Boolean) : Array.from(t);
  return parts;
}

const singleChar = (attrs: string[]) => attrs.every((a) => a.length === 1);

/** Đọc một tập thuộc tính theo lược đồ: "AB", "{A, B}", "MAHV, MAMH" */
export function parseAttrSet(text: string, attrs: string[]): string[] {
  const t = text.replace(/[{}()+⁺]/g, ' ').trim();
  if (!t || t === '∅') return [];
  const parts = singleChar(attrs) ? Array.from(t.replace(/[\s,]/g, '')) : t.split(/[\s,]+/).filter(Boolean);
  const byUpper = new Map(attrs.map((a) => [a.toUpperCase(), a]));
  const out: string[] = [];
  for (const p of parts) {
    const a = byUpper.get(p.toUpperCase());
    if (!a) throw new FdError(`Thuộc tính ${p} không có trong lược đồ (${attrs.join(', ')})`);
    if (!out.includes(a)) out.push(a);
  }
  return attrs.filter((a) => out.includes(a));
}

/** Đọc danh sách khóa: "AB, CD" / "{A,B}; {C,D}" / "MAHV, MAMH; MAHV, LANTHI" */
export function parseKeyList(text: string, attrs: string[]): string[][] {
  const t = text.trim();
  if (!t) return [];
  let groups: string[];
  if (t.includes('{')) groups = [...t.matchAll(/\{([^}]*)\}/g)].map((m) => m[1]);
  else if (singleChar(attrs)) groups = t.split(/[,;\s]+/);
  else groups = t.split(/[;\n]+/);
  return groups.map((g) => parseAttrSet(g, attrs)).filter((g) => g.length);
}

/**
 * Đọc tập phụ thuộc hàm. Ngăn các phụ thuộc bằng `;` hoặc xuống dòng
 * (dấu phẩy cũng được: dấu phẩy cuối cùng trước một → là chỗ ngăn).
 * Nhận →, ->, =>, ⟶; bỏ qua "F = {", "}", nhãn "f1:".
 */
export function parseFds(text: string, attrs: string[]): Fd[] {
  const src = text
    .replace(/^\s*F\s*=\s*/i, '')
    .replace(/[{}]/g, '\n')
    .replace(/-+>|=>|⟶|⇒/g, '→');
  const out: Fd[] = [];
  for (const chunk of src.split(/[;\n]+/)) {
    const c = chunk.trim();
    if (!c) continue;
    const parts = c.split('→');
    if (parts.length < 2) throw new FdError(`"${c}" không có dấu →`);
    const lhsList = [parts[0]];
    const rhsList: string[] = [];
    for (let i = 1; i < parts.length - 1; i++) {
      const p = parts[i];
      const cut = p.lastIndexOf(',');
      if (cut < 0) throw new FdError(`Không tách được "${c}" thành các phụ thuộc; hãy ngăn bằng dấu ;`);
      rhsList.push(p.slice(0, cut));
      lhsList.push(p.slice(cut + 1));
    }
    rhsList.push(parts[parts.length - 1]);
    lhsList.forEach((l, i) => {
      const lhs = parseAttrSet(l.replace(/^\s*[a-zA-Z]\w*\s*:/, ''), attrs);
      const rhs = parseAttrSet(rhsList[i], attrs);
      if (!lhs.length || !rhs.length) throw new FdError(`Phụ thuộc "${l.trim()} → ${rhsList[i].trim()}" thiếu một vế`);
      out.push({ lhs, rhs });
    });
  }
  return out;
}

/* ------------------------------------------------------------------------- */
/* Sinh đề                                                                     */
/* ------------------------------------------------------------------------- */

export type FdExerciseKind = 'closure' | 'keys' | 'normal-form' | 'minimal-cover';

export interface FdExercise {
  seed: number;
  kind: FdExerciseKind;
  attrs: string[];
  fds: Fd[];
  /** tập X cần tìm bao đóng (chỉ với kind = closure) */
  target?: string[];
  question: string;
}

/** Bộ sinh số ngẫu nhiên có hạt giống (mulberry32) — cùng hạt giống ra cùng đề */
export function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const LETTERS = 'ABCDEFGHIJ'.split('');

function randomFds(rand: () => number, attrs: string[], count: number): Fd[] {
  const pick = (n: number, from: string[]) => {
    const pool = [...from];
    const out: string[] = [];
    while (out.length < n && pool.length) out.push(pool.splice(Math.floor(rand() * pool.length), 1)[0]);
    return attrs.filter((a) => out.includes(a));
  };
  const fds: Fd[] = [];
  const seen = new Set<string>();
  for (let guard = 0; fds.length < count && guard < 200; guard++) {
    const lhs = pick(rand() < 0.55 ? 1 : rand() < 0.85 ? 2 : 3, attrs);
    const rest = attrs.filter((a) => !lhs.includes(a));
    const rhs = pick(rand() < 0.7 ? 1 : 2, rest);
    const k = `${lhs.join('')}>${rhs.join('')}`;
    if (!rhs.length || seen.has(k)) continue;
    seen.add(k);
    fds.push({ lhs, rhs });
  }
  return fds;
}

/**
 * Sinh một bài tập phụ thuộc hàm. Cùng (seed, kind) luôn ra cùng đề.
 * Đề được chọn sao cho có ý nghĩa: bao đóng không hiển nhiên, 1–3 khóa,
 * dạng chuẩn phân bố đều, phủ tối thiểu khác F.
 */
export function generateExercise(seed: number, kind: FdExerciseKind): FdExercise {
  const rand = rng(seed);
  const wantForm: NormalForm = (['1NF', '2NF', '3NF', 'BCNF'] as const)[Math.floor(rand() * 4)];
  for (let attempt = 0; attempt < 500; attempt++) {
    const n = 5 + Math.floor(rand() * 3); // 5–7 thuộc tính
    const attrs = LETTERS.slice(0, n);
    const fds = randomFds(rand, attrs, 3 + Math.floor(rand() * 3));
    const sys = new FdSystem(attrs, fds);
    const keys = sys.keys().keys;
    if (keys.length > 3) continue;
    const rel = `Q(${attrs.join(', ')})`;
    const F = `F = {${fds.map((f) => sys.formatFd(f)).join('; ')}}`;
    if (kind === 'closure') {
      const target = attrs.filter(() => rand() < 0.3).slice(0, 2);
      if (!target.length) continue;
      const { result, steps } = sys.closure(target);
      if (steps.length < 2 || result.length === attrs.length) continue;
      return { seed, kind, attrs, fds, target, question: `Cho ${rel}, ${F}. Tìm (${sys.format(target)})⁺.` };
    }
    if (kind === 'keys') {
      if (sys.keys().middle.length < 2) continue;
      return { seed, kind, attrs, fds, question: `Cho ${rel}, ${F}. Tìm tất cả các khóa của Q.` };
    }
    if (kind === 'normal-form') {
      if (sys.normalForm().form !== wantForm) continue;
      return { seed, kind, attrs, fds, question: `Cho ${rel}, ${F}. Q đạt dạng chuẩn cao nhất nào?` };
    }
    const cover = sys.minimalCover();
    if (cover.steps.length < 3) continue; // F phải có thuộc tính hoặc phụ thuộc thừa
    return { seed, kind, attrs, fds, question: `Cho ${rel}, ${F}. Tìm một phủ tối thiểu của F.` };
  }
  throw new FdError('Không sinh được đề, thử hạt giống khác');
}

/* ------------------------------------------------------------------------- */
/* Chấm                                                                        */
/* ------------------------------------------------------------------------- */

export interface FdVerdict {
  correct: boolean;
  feedback: string;
}

const sameSet = (a: string[], b: string[]) => a.length === b.length && a.every((x) => b.includes(x));

export function checkAnswer(ex: FdExercise, answer: string): FdVerdict {
  const sys = new FdSystem(ex.attrs, ex.fds);
  try {
    if (ex.kind === 'closure') {
      const want = sys.closure(ex.target ?? []).result;
      const got = parseAttrSet(answer, ex.attrs);
      if (sameSet(got, want)) return { correct: true, feedback: 'Đúng' };
      const missing = want.filter((a) => !got.includes(a));
      const extra = got.filter((a) => !want.includes(a));
      return {
        correct: false,
        feedback: [
          missing.length ? `Còn thiếu ${sys.format(missing)}` : '',
          extra.length ? `${sys.format(extra)} không thuộc bao đóng` : '',
        ]
          .filter(Boolean)
          .join('; '),
      };
    }
    if (ex.kind === 'keys') {
      const want = sys.keys().keys;
      const got = parseKeyList(answer, ex.attrs);
      const problems: string[] = [];
      for (const k of got) {
        if (want.some((w) => sameSet(w, k))) continue;
        problems.push(
          sys.isSuperkey(k) ? `${sys.format(k)} là siêu khóa nhưng chưa tối thiểu` : `${sys.format(k)} không phải khóa`,
        );
      }
      const missed = want.filter((w) => !got.some((k) => sameSet(w, k)));
      if (missed.length) problems.push(`Còn thiếu ${missed.length} khóa`);
      return problems.length ? { correct: false, feedback: problems.join('; ') } : { correct: true, feedback: 'Đúng' };
    }
    if (ex.kind === 'normal-form') {
      const want = sys.normalForm();
      const got = answer.trim().toUpperCase().replace(/\s+/g, '').replace(/^DẠNGCHUẨN/, '');
      const norm = got === 'BC' || got === 'BCNF' ? 'BCNF' : /^[123]/.test(got) ? `${got[0]}NF` : got;
      return norm === want.form
        ? { correct: true, feedback: 'Đúng' }
        : { correct: false, feedback: `Chưa đúng. ${want.violation ? want.violation.reason : ''}`.trim() };
    }
    const G = parseFds(answer, ex.attrs);
    const r = sys.checkMinimalCover(G);
    return r.ok ? { correct: true, feedback: 'Đúng' } : { correct: false, feedback: r.reason ?? 'Chưa đúng' };
  } catch (e) {
    if (e instanceof FdError) return { correct: false, feedback: e.message };
    throw e;
  }
}
