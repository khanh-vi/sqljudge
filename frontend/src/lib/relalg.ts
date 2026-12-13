/**
 * Đại số quan hệ → T-SQL.
 *
 * Nhận bài làm viết theo ký hiệu chương 3 (σ, π, ⋈, ⟕, ⟖, ⟗, ∪, ∩, −, ×, ÷, ℑ, ←)
 * và dịch thành MỘT câu SELECT của SQL Server, để chấm bằng đúng bộ chấm SQL đang có.
 *
 * - Mỗi phép toán thành một CTE, kết quả cuối là SELECT DISTINCT (ngữ nghĩa tập hợp).
 * - Phép gán `T ← E` đặt tên cho CTE; `T.A` dùng được ở các dòng sau.
 * - Tên bảng / thuộc tính không phân biệt hoa thường.
 * - Ngoài ký hiệu Unicode còn nhận cách gõ ASCII/LaTeX: <-, ->, <=, >=, <>, !=,
 *   AND/OR/NOT, \sigma, \pi, \bowtie, \cup, \cap, \setminus, \times, \div ...
 *
 * Chỉ số dưới viết `_{...}`, `_[...]`, `{...}` hoặc `[...]`; với σ, π, ρ, ℑ có thể
 * bỏ ngoặc (σ MaKhoa = 'KHMT' (HOCVIEN)).
 *
 * Thứ tự ưu tiên (chặt → lỏng): σ π ρ ℑ  >  ⋈ ⟕ ⟖ ⟗ × ÷  >  ∩  >  ∪ −.
 */

export type RelAlgSchema = Record<string, string[]>;

export async function loadPracticeContext<P extends { slug: string; environment_slug: string }, S>(
  slug: string | null,
  fallback: { environment: string; runner: string | null },
  getProblem: (slug: string) => Promise<P | null>,
  getSchema: (environment: string) => Promise<S | null>,
): Promise<{ problem: P | null; schema: S | null; runner: string | null }> {
  const problem = slug ? await getProblem(slug) : null;
  if (slug && !problem) return { problem: null, schema: null, runner: null };
  const environment = problem?.environment_slug ?? fallback.environment;
  const schema = await getSchema(environment);
  return { problem, schema, runner: problem?.slug ?? fallback.runner };
}

export interface RelAlgStep {
  /** Tên quan hệ được gán ở dòng này */
  name: string;
  line: number;
  columns: string[];
  /** Câu SQL trả về đúng quan hệ này (để chạy thử từng bước) */
  sql: string;
}

export interface RelAlgError {
  message: string;
  line: number;
  col: number;
}

export type RelAlgResult =
  | { ok: true; sql: string; columns: string[]; steps: RelAlgStep[]; warnings: string[] }
  | { ok: false; error: RelAlgError };

/** Lấy lược đồ {bảng: [cột]} từ metadata môi trường */
export function schemaFromMetadata(meta: {
  tables: { name: string; columns: { name: string }[] }[];
}): RelAlgSchema {
  const out: RelAlgSchema = {};
  for (const t of meta.tables) out[t.name] = t.columns.map((c) => c.name);
  return out;
}

export function compileRelAlg(source: string, schema: RelAlgSchema): RelAlgResult {
  try {
    const tokens = tokenize(source);
    const stmts = new Parser(tokens).program();
    return new Compiler(schema).run(stmts);
  } catch (e) {
    if (e instanceof RAError) {
      return { ok: false, error: { message: e.message, line: e.line, col: e.col } };
    }
    throw e;
  }
}

/* ------------------------------------------------------------------------- */
/* Lỗi                                                                         */
/* ------------------------------------------------------------------------- */

class RAError extends Error {
  constructor(
    message: string,
    public line: number,
    public col: number,
  ) {
    super(message);
  }
}

interface Pos {
  line: number;
  col: number;
}

const fail = (pos: Pos, message: string): never => {
  throw new RAError(message, pos.line, pos.col);
};

/* ------------------------------------------------------------------------- */
/* Tách từ                                                                     */
/* ------------------------------------------------------------------------- */

type TokKind = 'id' | 'num' | 'str' | 'op' | 'eof';

interface Tok extends Pos {
  kind: TokKind;
  v: string;
}

/** Ký hiệu một ký tự → dạng chuẩn */
const SYMBOLS: Record<string, string> = {
  'σ': 'σ',
  'π': 'π',
  'ρ': 'ρ',
  'ℑ': 'ℑ',
  '𝔍': 'ℑ',
  '𝓘': 'ℑ',
  'γ': 'ℑ',
  '⋈': '⋈',
  '⨝': '⋈',
  '⟕': '⟕',
  '⟖': '⟖',
  '⟗': '⟗',
  '×': '×',
  '÷': '÷',
  '∪': '∪',
  '∩': '∩',
  '−': '−',
  '-': '−',
  '–': '−',
  '∖': '−',
  '←': '←',
  '⟵': '←',
  '→': '→',
  '⟶': '→',
  '∧': '∧',
  '^': '∧',
  '&': '∧',
  '∨': '∨',
  '¬': '¬',
  '!': '¬',
  '=': '=',
  '≠': '≠',
  '<': '<',
  '>': '>',
  '≤': '≤',
  '≥': '≥',
  '+': '+',
  '*': '*',
  '/': '/',
  ',': ',',
  '.': '.',
  '(': '(',
  ')': ')',
  '{': '{',
  '}': '}',
  '[': '[',
  ']': ']',
  ';': ';',
};

/** Ký hiệu nhiều ký tự (xét trước) */
const MULTI: [string, string][] = [
  ['|><|', '⋈'],
  ['<=', '≤'],
  ['>=', '≥'],
  ['<>', '≠'],
  ['!=', '≠'],
  ['==', '='],
  ['->', '→'],
  [':=', '←'],
  ['&&', '∧'],
  ['||', '∨'],
];

/** Lệnh kiểu LaTeX: \sigma ... */
const LATEX: Record<string, string> = {
  sigma: 'σ',
  pi: 'π',
  rho: 'ρ',
  im: 'ℑ',
  gamma: 'ℑ',
  bowtie: '⋈',
  join: '⋈',
  natjoin: '⋈',
  leftouterjoin: '⟕',
  lojoin: '⟕',
  leftjoin: '⟕',
  rightouterjoin: '⟖',
  rojoin: '⟖',
  rightjoin: '⟖',
  fullouterjoin: '⟗',
  fojoin: '⟗',
  fulljoin: '⟗',
  outerjoin: '⟗',
  times: '×',
  cross: '×',
  div: '÷',
  cup: '∪',
  union: '∪',
  cap: '∩',
  intersect: '∩',
  setminus: '−',
  minus: '−',
  diff: '−',
  leftarrow: '←',
  gets: '←',
  larr: '←',
  rightarrow: '→',
  to: '→',
  rarr: '→',
  land: '∧',
  wedge: '∧',
  and: '∧',
  lor: '∨',
  vee: '∨',
  or: '∨',
  neg: '¬',
  lnot: '¬',
  not: '¬',
  neq: '≠',
  ne: '≠',
  leq: '≤',
  le: '≤',
  geq: '≥',
  ge: '≥',
};

/** Sau các phép này, `_` là bắt đầu chỉ số dưới chứ không phải tên */
const SUB_OPS = new Set(['σ', 'π', 'ρ', 'ℑ', '⋈', '⟕', '⟖', '⟗']);

const isIdStart = (ch: string) => /[\p{L}_]/u.test(ch) && !(ch in SYMBOLS);
const isIdPart = (ch: string) => /[\p{L}\p{M}\p{N}_]/u.test(ch) && !(ch in SYMBOLS);

function tokenize(source: string): Tok[] {
  const cs = Array.from(source.normalize('NFC').replace(/\r\n?/g, '\n'));
  const out: Tok[] = [];
  let i = 0;
  let line = 1;
  let col = 1;
  let depth = 0; // trong {} hoặc [] thì `<-` là `< -`

  const adv = (n = 1) => {
    for (let k = 0; k < n; k++) {
      if (cs[i] === '\n') {
        line++;
        col = 1;
      } else {
        col++;
      }
      i++;
    }
  };
  const starts = (s: string) => Array.from(s).every((ch, k) => cs[i + k] === ch);
  const push = (kind: TokKind, v: string, l: number, c: number) => {
    if (kind === 'op') {
      if (v === '{' || v === '[') depth++;
      if (v === '}' || v === ']') depth = Math.max(0, depth - 1);
    }
    out.push({ kind, v, line: l, col: c });
  };
  const last = () => out[out.length - 1];

  while (i < cs.length) {
    const ch = cs[i];
    const l = line;
    const c = col;

    if (/\s/u.test(ch)) {
      adv();
      continue;
    }
    if (starts('--') || starts('//')) {
      while (i < cs.length && cs[i] !== '\n') adv();
      continue;
    }

    // chuỗi: '...', "...", ‘...’, “...”
    if (ch === "'" || ch === '"' || ch === '‘' || ch === '“') {
      const closers = ch === "'" || ch === '‘' ? ["'", '’'] : ['"', '”'];
      adv();
      let s = '';
      for (;;) {
        if (i >= cs.length || cs[i] === '\n') fail({ line: l, col: c }, 'Chuỗi chưa có dấu nháy đóng');
        if (closers.includes(cs[i])) {
          if (cs[i] === closers[0] && cs[i + 1] === closers[0]) {
            s += closers[0];
            adv(2);
            continue;
          }
          adv();
          break;
        }
        s += cs[i];
        adv();
      }
      push('str', s, l, c);
      continue;
    }

    if (/[0-9]/.test(ch)) {
      let s = '';
      while (i < cs.length && /[0-9]/.test(cs[i])) {
        s += cs[i];
        adv();
      }
      if (cs[i] === '.' && /[0-9]/.test(cs[i + 1] ?? '')) {
        s += '.';
        adv();
        while (i < cs.length && /[0-9]/.test(cs[i])) {
          s += cs[i];
          adv();
        }
      }
      push('num', s, l, c);
      continue;
    }

    if (ch === '\\') {
      const nx = cs[i + 1] ?? '';
      if (starts('\\mathfrak{I}') || starts('\\mathcal{G}')) {
        adv(12 - (starts('\\mathcal{G}') ? 1 : 0));
        push('op', 'ℑ', l, c);
        continue;
      }
      if (/[a-zA-Z]/.test(nx)) {
        adv();
        let w = '';
        while (i < cs.length && /[a-zA-Z]/.test(cs[i])) {
          w += cs[i];
          adv();
        }
        const op = LATEX[w.toLowerCase()];
        if (!op) fail({ line: l, col: c }, `Không hiểu lệnh \\${w}`);
        push('op', op, l, c);
        continue;
      }
      if (nx === '{' || nx === '}') {
        adv(2);
        push('op', nx, l, c);
        continue;
      }
      if (nx === ',' || nx === ';' || nx === '!' || nx === ':') {
        adv(2); // khoảng trắng LaTeX
        continue;
      }
      adv();
      push('op', '−', l, c); // R \ S
      continue;
    }

    if (depth === 0 && starts('<-')) {
      adv(2);
      push('op', '←', l, c);
      continue;
    }
    const multi = MULTI.find(([s]) => starts(s));
    if (multi) {
      adv(Array.from(multi[0]).length);
      push('op', multi[1], l, c);
      continue;
    }

    if (ch === '_') {
      const nx = cs[i + 1] ?? '';
      const prev = last();
      if (nx === '{' || nx === '[' || (prev && prev.kind === 'op' && SUB_OPS.has(prev.v))) {
        adv();
        push('op', '_', l, c);
        continue;
      }
    }

    if (ch in SYMBOLS) {
      adv();
      push('op', SYMBOLS[ch], l, c);
      continue;
    }

    if (isIdStart(ch)) {
      let s = '';
      while (i < cs.length && isIdPart(cs[i])) {
        s += cs[i];
        adv();
      }
      push('id', s, l, c);
      continue;
    }

    fail({ line: l, col: c }, `Ký tự lạ "${ch}"`);
  }
  out.push({ kind: 'eof', v: '', line, col });
  return out;
}

/* ------------------------------------------------------------------------- */
/* Cây cú pháp                                                                 */
/* ------------------------------------------------------------------------- */

interface ColRef {
  k: 'col';
  qual?: string;
  name: string;
  pos: Pos;
}

interface AggCall {
  k: 'agg';
  fn: string;
  distinct: boolean;
  arg: Scalar | null;
  pos: Pos;
}

type Scalar =
  | ColRef
  | AggCall
  | { k: 'num'; v: string; pos: Pos }
  | { k: 'str'; v: string; pos: Pos }
  | { k: 'null'; pos: Pos }
  | { k: 'datepart'; v: string; pos: Pos }
  | { k: 'neg'; e: Scalar; pos: Pos }
  | { k: 'arith'; op: string; l: Scalar; r: Scalar; pos: Pos }
  | { k: 'func'; name: string; args: Scalar[]; pos: Pos }
  | { k: 'cmp'; op: string; l: Scalar; r: Scalar; pos: Pos }
  | { k: 'and' | 'or'; l: Scalar; r: Scalar; pos: Pos }
  | { k: 'not'; e: Scalar; pos: Pos }
  | { k: 'isnull'; e: Scalar; neg: boolean; pos: Pos }
  | { k: 'like'; e: Scalar; pat: Scalar; neg: boolean; pos: Pos }
  | { k: 'in'; e: Scalar; list: Scalar[]; neg: boolean; pos: Pos }
  | { k: 'between'; e: Scalar; lo: Scalar; hi: Scalar; neg: boolean; pos: Pos };

type JoinKind = 'INNER' | 'LEFT' | 'RIGHT' | 'FULL';
type JoinSpec = { k: 'natural' } | { k: 'attrs'; attrs: ColRef[] } | { k: 'cond'; cond: Scalar };

interface ProjItem {
  e: Scalar;
  alias?: string;
}
interface AggItem {
  agg: AggCall;
  alias?: string;
}

type RelExpr =
  | { k: 'ref'; name: string; pos: Pos }
  | { k: 'select'; cond: Scalar; e: RelExpr; pos: Pos }
  | { k: 'project'; items: ProjItem[]; e: RelExpr; pos: Pos }
  | { k: 'rename'; rel: string; attrs?: string[]; e: RelExpr; pos: Pos }
  | { k: 'agg'; group: ColRef[]; items: AggItem[]; e: RelExpr; pos: Pos }
  | { k: 'join'; kind: JoinKind; sym: string; spec: JoinSpec; l: RelExpr; r: RelExpr; pos: Pos }
  | { k: 'cross'; l: RelExpr; r: RelExpr; pos: Pos }
  | { k: 'setop'; op: 'UNION' | 'INTERSECT' | 'EXCEPT'; sym: string; l: RelExpr; r: RelExpr; pos: Pos }
  | { k: 'div'; l: RelExpr; r: RelExpr; pos: Pos };

interface Stmt {
  target?: { name: string; attrs?: string[]; pos: Pos };
  e: RelExpr;
  pos: Pos;
}

const AGG_FUNCS = new Set(['COUNT', 'SUM', 'AVG', 'MAX', 'MIN']);
const SCALAR_FUNCS = new Set([
  'YEAR',
  'MONTH',
  'DAY',
  'GETDATE',
  'DATEDIFF',
  'DATEADD',
  'LEN',
  'UPPER',
  'LOWER',
  'LTRIM',
  'RTRIM',
  'ABS',
  'ROUND',
  'CEILING',
  'FLOOR',
  'LEFT',
  'RIGHT',
  'SUBSTRING',
  'ISNULL',
  'COALESCE',
]);
const DATE_PARTS = new Set([
  'year',
  'yy',
  'yyyy',
  'quarter',
  'qq',
  'month',
  'mm',
  'm',
  'day',
  'dd',
  'd',
  'week',
  'wk',
  'hour',
  'hh',
  'minute',
  'mi',
  'second',
  'ss',
]);
const KEYWORDS = new Set(['AND', 'OR', 'NOT', 'IS', 'NULL', 'LIKE', 'IN', 'BETWEEN', 'DISTINCT', 'AS']);
const CMP_OPS = new Set(['=', '≠', '<', '>', '≤', '≥']);
const JOIN_OPS: Record<string, JoinKind> = { '⋈': 'INNER', '⟕': 'LEFT', '⟖': 'RIGHT', '⟗': 'FULL' };

/* ------------------------------------------------------------------------- */
/* Phân tích cú pháp                                                           */
/* ------------------------------------------------------------------------- */

const show = (t: Tok) => (t.kind === 'eof' ? 'cuối bài' : t.kind === 'str' ? `'${t.v}'` : `"${t.v}"`);

class Parser {
  private i = 0;

  constructor(private t: Tok[]) {}

  private peek(o = 0): Tok {
    return this.t[Math.min(this.i + o, this.t.length - 1)];
  }
  private next(): Tok {
    const tok = this.peek();
    if (this.i < this.t.length - 1) this.i++;
    return tok;
  }
  private isOp(v: string, o = 0) {
    const k = this.peek(o);
    return k.kind === 'op' && k.v === v;
  }
  private isKw(w: string, o = 0) {
    const k = this.peek(o);
    return k.kind === 'id' && k.v.toUpperCase() === w;
  }
  private eatOp(v: string) {
    if (!this.isOp(v)) return false;
    this.next();
    return true;
  }
  private eatKw(w: string) {
    if (!this.isKw(w)) return false;
    this.next();
    return true;
  }
  private expectOp(v: string, msg?: string) {
    if (!this.eatOp(v)) fail(this.peek(), msg ?? `Thiếu "${v}", lại gặp ${show(this.peek())}`);
  }
  private expectName(what: string): string {
    const tok = this.peek();
    if (tok.kind === 'id' && !KEYWORDS.has(tok.v.toUpperCase())) {
      this.next();
      return tok.v;
    }
    if (tok.kind === 'str') {
      this.next();
      return tok.v;
    }
    return fail(tok, `Cần ${what}, lại gặp ${show(tok)}`);
  }

  program(): Stmt[] {
    const stmts: Stmt[] = [];
    while (this.peek().kind !== 'eof') {
      if (this.eatOp(';')) continue;
      stmts.push(this.stmt());
      const tok = this.peek();
      if (tok.kind === 'op' && [')', '}', ']', ',', '→', '←'].includes(tok.v)) {
        fail(tok, `Thừa ${show(tok)}`);
      }
    }
    if (!stmts.length) fail(this.peek(), 'Chưa có biểu thức nào');
    return stmts;
  }

  private stmt(): Stmt {
    const t = this.peek();
    if (t.kind === 'id') {
      if (this.isOp('←', 1)) {
        this.i += 2;
        return { target: { name: t.v, pos: t }, e: this.expr(), pos: t };
      }
      if (this.isOp('(', 1)) {
        // T(A, B) ← E
        let j = 2;
        const attrs: string[] = [];
        while (this.peek(j).kind === 'id') {
          attrs.push(this.peek(j).v);
          j++;
          if (!this.isOp(',', j)) break;
          j++;
        }
        if (attrs.length && this.isOp(')', j) && this.isOp('←', j + 1)) {
          this.i += j + 2;
          return { target: { name: t.v, attrs, pos: t }, e: this.expr(), pos: t };
        }
      }
    }
    return { e: this.expr(), pos: t };
  }

  private expr(): RelExpr {
    let l = this.level2();
    while (this.isOp('∪') || this.isOp('−')) {
      const tok = this.next();
      const r = this.level2();
      l = { k: 'setop', op: tok.v === '∪' ? 'UNION' : 'EXCEPT', sym: tok.v, l, r, pos: tok };
    }
    return l;
  }

  private level2(): RelExpr {
    let l = this.level1();
    while (this.isOp('∩')) {
      const tok = this.next();
      const r = this.level1();
      l = { k: 'setop', op: 'INTERSECT', sym: '∩', l, r, pos: tok };
    }
    return l;
  }

  private level1(): RelExpr {
    let l = this.unary();
    for (;;) {
      const tok = this.peek();
      if (tok.kind !== 'op') return l;
      if (tok.v in JOIN_OPS) {
        this.next();
        const spec = this.sub((close) => this.joinSpec(close), false) ?? { k: 'natural' as const };
        const r = this.unary();
        l = { k: 'join', kind: JOIN_OPS[tok.v], sym: tok.v, spec, l, r, pos: tok };
      } else if (tok.v === '×') {
        this.next();
        l = { k: 'cross', l, r: this.unary(), pos: tok };
      } else if (tok.v === '÷' || tok.v === '/') {
        this.next();
        l = { k: 'div', l, r: this.unary(), pos: tok };
      } else {
        return l;
      }
    }
  }

  private unary(): RelExpr {
    const t = this.peek();
    if (t.kind === 'op') {
      if (t.v === 'σ') {
        this.next();
        const cond = this.sub(() => this.orExpr(), true)!;
        return { k: 'select', cond, e: this.unary(), pos: t };
      }
      if (t.v === 'π') {
        this.next();
        const items = this.sub(() => this.projItems(), true)!;
        return { k: 'project', items, e: this.unary(), pos: t };
      }
      if (t.v === 'ρ') {
        this.next();
        const rn = this.sub(() => this.renameSpec(), true)!;
        return { k: 'rename', rel: rn.rel, attrs: rn.attrs, e: this.unary(), pos: t };
      }
      if (t.v === 'ℑ') {
        this.next();
        return this.aggRest([], t);
      }
      if (t.v === '_' || t.v === '{') {
        // _{MaKhoa} ℑ_{...} R
        const group = this.sub(() => this.colList(), false)!;
        const at = this.peek();
        this.expectOp('ℑ', 'Sau danh sách thuộc tính gom nhóm cần ký hiệu ℑ');
        return this.aggRest(group, at);
      }
    }
    if (t.kind === 'id' && this.groupPrefixAhead()) {
      const group = this.colList();
      const at = this.peek();
      this.next(); // ℑ
      return this.aggRest(group, at);
    }
    return this.primary();
  }

  private groupPrefixAhead(): boolean {
    let j = 0;
    for (;;) {
      if (this.peek(j).kind !== 'id') return false;
      j++;
      if (this.isOp('.', j) && this.peek(j + 1).kind === 'id') j += 2;
      if (this.isOp(',', j)) {
        j++;
        continue;
      }
      return this.isOp('ℑ', j);
    }
  }

  private aggRest(group: ColRef[], pos: Pos): RelExpr {
    const spec = this.sub((close) => this.aggItems(close !== null), true)!;
    const e = this.unary();
    const all = [...group, ...spec.group];
    if (!spec.items.length && !all.length) fail(pos, 'Phép ℑ cần ít nhất một hàm (COUNT, SUM, AVG, MAX, MIN)');
    return { k: 'agg', group: all, items: spec.items, e, pos };
  }

  private primary(): RelExpr {
    const t = this.peek();
    if (this.eatOp('(')) {
      const e = this.expr();
      if (!this.eatOp(')')) fail(this.peek(), `Thiếu ")" đóng cho "(" ở dòng ${t.line}, cột ${t.col}`);
      return e;
    }
    if (t.kind === 'id' && !KEYWORDS.has(t.v.toUpperCase())) {
      this.next();
      return { k: 'ref', name: t.v, pos: t };
    }
    return fail(t, `Cần một quan hệ (tên bảng hoặc biểu thức trong ngoặc), lại gặp ${show(t)}`);
  }

  /**
   * Chỉ số dưới: `_{...}`, `_[...]`, `{...}`, `[...]`, hoặc (nếu allowBare) viết liền.
   * inner nhận dấu đóng mong đợi, null khi viết liền.
   */
  private sub<T>(inner: (close: string | null) => T, allowBare: boolean): T | null {
    const underscore = this.eatOp('_');
    if (this.isOp('{') || this.isOp('[')) {
      const open = this.next();
      const close = open.v === '{' ? '}' : ']';
      const r = inner(close);
      if (!this.eatOp(close)) {
        fail(this.peek(), `Thiếu "${close}" đóng chỉ số dưới mở ở dòng ${open.line}, cột ${open.col}; lại gặp ${show(this.peek())}`);
      }
      return r;
    }
    if (allowBare || underscore) return inner(null);
    return null;
  }

  private joinSpec(close: string | null): JoinSpec {
    // Danh sách thuộc tính (kết tự nhiên theo các thuộc tính đó) hay điều kiện?
    const save = this.i;
    if (this.peek().kind === 'id') {
      const attrs = this.colList();
      const after = this.peek();
      const ends = close ? this.isOp(close) : after.kind === 'id' || this.isOp('(');
      if (ends) return { k: 'attrs', attrs };
    }
    this.i = save;
    return { k: 'cond', cond: this.orExpr() };
  }

  private colRef(): ColRef {
    const t = this.peek();
    const name = this.expectName('tên thuộc tính');
    if (this.isOp('.') && this.peek(1).kind === 'id') {
      this.next();
      const n2 = this.next();
      return { k: 'col', qual: name, name: n2.v, pos: t };
    }
    return { k: 'col', name, pos: t };
  }

  private colList(): ColRef[] {
    const out = [this.colRef()];
    while (this.eatOp(',')) out.push(this.colRef());
    return out;
  }

  private projItems(): ProjItem[] {
    const items: ProjItem[] = [];
    do {
      const e = this.addExpr();
      let alias: string | undefined;
      if (this.eatOp('→') || this.eatKw('AS')) alias = this.expectName('tên mới sau →');
      items.push({ e, alias });
    } while (this.eatOp(','));
    return items;
  }

  private renameSpec(): { rel: string; attrs?: string[] } {
    const rel = this.expectName('tên mới cho quan hệ');
    if (!this.eatOp('(')) return { rel };
    const attrs = [this.expectName('tên thuộc tính')];
    while (this.eatOp(',')) attrs.push(this.expectName('tên thuộc tính'));
    this.expectOp(')');
    return { rel, attrs };
  }

  private aggItems(delimited: boolean): { group: ColRef[]; items: AggItem[] } {
    const group: ColRef[] = [];
    const items: AggItem[] = [];
    do {
      const t = this.peek();
      if (t.kind === 'id' && AGG_FUNCS.has(t.v.toUpperCase()) && this.isOp('(', 1)) {
        const agg = this.aggCall();
        let alias: string | undefined;
        if (this.eatOp('→') || this.eatKw('AS')) alias = this.expectName('tên cột kết quả sau →');
        items.push({ agg, alias });
      } else {
        group.push(this.colRef());
      }
    } while (this.eatOp(',') || (delimited && this.eatOp(';')));
    return { group, items };
  }

  private aggCall(): AggCall {
    const t = this.next();
    this.expectOp('(');
    const distinct = this.eatKw('DISTINCT');
    let arg: Scalar | null = null;
    if (!this.eatOp('*')) arg = this.addExpr();
    this.expectOp(')', `Thiếu ")" đóng hàm ${t.v.toUpperCase()}`);
    return { k: 'agg', fn: t.v.toUpperCase(), distinct, arg, pos: t };
  }

  /* ---- biểu thức điều kiện / giá trị ---- */

  private orExpr(): Scalar {
    let l = this.andExpr();
    while (this.isOp('∨') || this.isKw('OR')) {
      const t = this.next();
      l = { k: 'or', l, r: this.andExpr(), pos: t };
    }
    return l;
  }

  private andExpr(): Scalar {
    let l = this.notExpr();
    while (this.isOp('∧') || this.isKw('AND')) {
      const t = this.next();
      l = { k: 'and', l, r: this.notExpr(), pos: t };
    }
    return l;
  }

  private notExpr(): Scalar {
    const t = this.peek();
    if (this.isOp('¬') || (this.isKw('NOT') && !this.isKw('LIKE', 1) && !this.isKw('IN', 1) && !this.isKw('BETWEEN', 1))) {
      this.next();
      return { k: 'not', e: this.notExpr(), pos: t };
    }
    return this.cmpExpr();
  }

  private cmpExpr(): Scalar {
    const l = this.addExpr();
    const t = this.peek();
    if (t.kind === 'op' && CMP_OPS.has(t.v)) {
      this.next();
      return { k: 'cmp', op: t.v, l, r: this.addExpr(), pos: t };
    }
    if (this.eatKw('IS')) {
      const neg = this.eatKw('NOT');
      if (!this.eatKw('NULL')) fail(this.peek(), 'Sau IS cần NULL');
      return { k: 'isnull', e: l, neg, pos: t };
    }
    let neg = false;
    if (this.isKw('NOT') && (this.isKw('LIKE', 1) || this.isKw('IN', 1) || this.isKw('BETWEEN', 1))) {
      this.next();
      neg = true;
    }
    if (this.eatKw('LIKE')) return { k: 'like', e: l, pat: this.addExpr(), neg, pos: t };
    if (this.eatKw('IN')) {
      this.expectOp('(', 'Sau IN cần "(" và danh sách giá trị');
      const list = [this.addExpr()];
      while (this.eatOp(',')) list.push(this.addExpr());
      this.expectOp(')');
      return { k: 'in', e: l, list, neg, pos: t };
    }
    if (this.eatKw('BETWEEN')) {
      const lo = this.addExpr();
      if (!this.eatKw('AND')) fail(this.peek(), 'BETWEEN cần dạng BETWEEN a AND b');
      return { k: 'between', e: l, lo, hi: this.addExpr(), neg, pos: t };
    }
    if (neg) fail(this.peek(), 'Sau NOT cần LIKE, IN hoặc BETWEEN');
    return l;
  }

  private addExpr(): Scalar {
    let l = this.mulExpr();
    while (this.isOp('+') || this.isOp('−')) {
      const t = this.next();
      l = { k: 'arith', op: t.v === '+' ? '+' : '-', l, r: this.mulExpr(), pos: t };
    }
    return l;
  }

  private mulExpr(): Scalar {
    let l = this.unaryS();
    while (this.isOp('*') || this.isOp('×') || this.isOp('/') || this.isOp('÷')) {
      const t = this.next();
      const op = t.v === '*' || t.v === '×' ? '*' : '/';
      l = { k: 'arith', op, l, r: this.unaryS(), pos: t };
    }
    return l;
  }

  private unaryS(): Scalar {
    const t = this.peek();
    if (this.eatOp('−')) return { k: 'neg', e: this.unaryS(), pos: t };
    if (this.eatOp('+')) return this.unaryS();
    return this.atom();
  }

  private atom(): Scalar {
    const t = this.peek();
    if (t.kind === 'num') {
      this.next();
      return { k: 'num', v: t.v, pos: t };
    }
    if (t.kind === 'str') {
      this.next();
      return { k: 'str', v: t.v, pos: t };
    }
    if (this.eatOp('(')) {
      const e = this.orExpr();
      if (!this.eatOp(')')) fail(this.peek(), `Thiếu ")" đóng cho "(" ở dòng ${t.line}, cột ${t.col}`);
      return e;
    }
    if (t.kind === 'id') {
      const up = t.v.toUpperCase();
      if (up === 'NULL') {
        this.next();
        return { k: 'null', pos: t };
      }
      if (AGG_FUNCS.has(up) && this.isOp('(', 1)) return this.aggCall();
      if (SCALAR_FUNCS.has(up) && this.isOp('(', 1)) {
        this.next();
        this.next();
        const args: Scalar[] = [];
        if (!this.isOp(')')) {
          do {
            const a = this.peek();
            if (
              args.length === 0 &&
              (up === 'DATEDIFF' || up === 'DATEADD') &&
              a.kind === 'id' &&
              DATE_PARTS.has(a.v.toLowerCase()) &&
              this.isOp(',', 1)
            ) {
              this.next();
              args.push({ k: 'datepart', v: a.v.toLowerCase(), pos: a });
            } else {
              args.push(this.addExpr());
            }
          } while (this.eatOp(','));
        }
        this.expectOp(')', `Thiếu ")" đóng hàm ${up}`);
        return { k: 'func', name: up, args, pos: t };
      }
      if (KEYWORDS.has(up)) fail(t, `Thiếu toán hạng trước ${up}`);
      return this.colRef();
    }
    return fail(t, `Cần một giá trị hoặc thuộc tính, lại gặp ${show(t)}`);
  }
}

/* ------------------------------------------------------------------------- */
/* Dịch sang SQL                                                               */
/* ------------------------------------------------------------------------- */

interface Col {
  /** tên cột thật trong bảng / CTE nguồn */
  id: string;
  /** tên thuộc tính người học nhìn thấy */
  name: string;
  /** tên quan hệ dùng được để ghi rõ: R.A */
  quals: string[];
  /** tên quan hệ cũ (trước phép gán) — chỉ dùng khi không khớp quals */
  weak: string[];
  /** nhóm bằng nhau (sau điều kiện A = B) — để không báo mơ hồ khi hai cột chắc chắn bằng nhau */
  eq: number;
}

interface Rel {
  src: string;
  cols: Col[];
}

interface Cte {
  name: string;
  body: string[];
  deps: string[];
}

interface Entry {
  alias: string;
  col: Col;
  idx: number;
}

const q = (s: string) => `[${s.replace(/]/g, ']]')}]`;
const lower = (s: string) => s.toLowerCase();
const uniq = (xs: string[]) => {
  const seen = new Set<string>();
  return xs.filter((x) => {
    const k = lower(x);
    if (seen.has(k)) return false;
    seen.add(k);
    return true;
  });
};
const sanitize = (s: string) => s.replace(/[^\p{L}\p{N}_]+/gu, '_').replace(/^_+|_+$/g, '') || 'c';

class IdPool {
  private used = new Set<string>();
  take(desired: string, qual?: string): string {
    const base = sanitize(desired);
    const tries = [base];
    if (qual) tries.push(`${sanitize(qual)}_${base}`);
    for (const t of tries) {
      if (!this.used.has(lower(t))) {
        this.used.add(lower(t));
        return t;
      }
    }
    for (let n = 2; ; n++) {
      const t = `${base}_${n}`;
      if (!this.used.has(lower(t))) {
        this.used.add(lower(t));
        return t;
      }
    }
  }
}

const selItem = (expr: string, id: string) => (expr.endsWith(`.${q(id)}`) ? expr : `${expr} AS ${q(id)}`);

function aggText(a: AggCall): string {
  return `${a.fn}(${a.distinct ? 'DISTINCT ' : ''}${a.arg ? scalarText(a.arg) : '*'})`;
}

function scalarText(s: Scalar): string {
  switch (s.k) {
    case 'col':
      return s.qual ? `${s.qual}.${s.name}` : s.name;
    case 'agg':
      return aggText(s);
    case 'num':
      return s.v;
    case 'str':
      return `'${s.v}'`;
    case 'null':
      return 'NULL';
    case 'datepart':
      return s.v;
    case 'neg':
      return `-${scalarText(s.e)}`;
    case 'arith':
      return `${scalarText(s.l)}${s.op}${scalarText(s.r)}`;
    case 'func':
      return `${s.name}(${s.args.map(scalarText).join(', ')})`;
    default:
      return 'bieu_thuc';
  }
}

/** '20/10/2023' → '20231020' (định dạng SQL Server luôn hiểu đúng, bất kể DATEFORMAT) */
function dateLiteral(v: string): string | null {
  let m = /^(\d{1,2})[/-](\d{1,2})[/-](\d{4})$/.exec(v.trim());
  let d: number, mo: number, y: number;
  if (m) {
    d = +m[1];
    mo = +m[2];
    y = +m[3];
  } else {
    m = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(v.trim());
    if (!m) return null;
    y = +m[1];
    mo = +m[2];
    d = +m[3];
  }
  if (mo < 1 || mo > 12 || d < 1 || d > 31) return null;
  return `'${y}${String(mo).padStart(2, '0')}${String(d).padStart(2, '0')}'`;
}

const CMP_SQL: Record<string, string> = { '=': '=', '≠': '<>', '<': '<', '>': '>', '≤': '<=', '≥': '>=' };

class Compiler {
  private tables = new Map<string, { name: string; cols: string[] }>();
  private env = new Map<string, { name: string; rel: Rel }>();
  private ctes: Cte[] = [];
  private names = new Set<string>();
  private eqSeq = 0;
  private qSeq = 0;
  private warnings: string[] = [];

  constructor(schema: RelAlgSchema) {
    for (const [name, cols] of Object.entries(schema)) {
      this.tables.set(lower(name), { name, cols });
      this.names.add(lower(name));
    }
  }

  run(stmts: Stmt[]): RelAlgResult {
    const steps: RelAlgStep[] = [];
    let result: Rel | null = null;
    stmts.forEach((st, n) => {
      const before = this.ctes.length;
      let rel = this.compile(st.e);
      if (st.target) {
        const { name, attrs, pos } = st.target;
        if (attrs) rel = this.renameRel(rel, name, attrs, pos);
        const lastCte = this.ctes[this.ctes.length - 1];
        if (this.ctes.length > before && lastCte.name === rel.src) {
          this.names.delete(lower(lastCte.name));
          lastCte.name = this.freshName(name);
          rel = { ...rel, src: lastCte.name };
        }
        this.env.set(lower(name), { name, rel });
        const view = this.ref({ name, pos });
        steps.push({ name, line: pos.line, columns: view.cols.map((c) => c.name), sql: this.query(view) });
        result = view;
      } else {
        if (n !== stmts.length - 1) {
          fail(st.pos, 'Dòng này là một biểu thức chưa gán (thiếu ←), hoặc thiếu phép toán nối với dòng sau');
        }
        result = rel;
      }
    });
    const rel = result as unknown as Rel;
    return {
      ok: true,
      sql: this.query(rel),
      columns: rel.cols.map((c) => c.name),
      steps,
      warnings: uniq(this.warnings),
    };
  }

  /* ---- CTE ---- */

  private freshName(want: string): string {
    const base = want.trim() || 'q';
    let name = base;
    for (let n = 2; this.names.has(lower(name)); n++) name = `${base}_${n}`;
    this.names.add(lower(name));
    return name;
  }

  private emit(body: string[], from: Rel[]): Rel['src'] {
    let name: string;
    do name = `q${++this.qSeq}`;
    while (this.names.has(lower(name)));
    this.names.add(lower(name));
    const cteNames = new Set(this.ctes.map((c) => c.name));
    this.ctes.push({ name, body, deps: uniq(from.map((r) => r.src).filter((s) => cteNames.has(s))) });
    return name;
  }

  private query(rel: Rel): string {
    const need = new Set<string>();
    const visit = (name: string) => {
      const cte = this.ctes.find((c) => c.name === name);
      if (!cte || need.has(name)) return;
      need.add(name);
      cte.deps.forEach(visit);
    };
    visit(rel.src);
    const used = this.ctes.filter((c) => need.has(c.name));
    const head = used.length
      ? 'WITH ' + used.map((c) => `${q(c.name)} AS (\n${c.body.map((l) => '  ' + l).join('\n')}\n)`).join(',\n') + '\n'
      : '';
    const cols = rel.cols.map((c) => (c.id === c.name ? `a.${q(c.id)}` : `a.${q(c.id)} AS ${q(c.name)}`));
    return `${head}SELECT DISTINCT ${cols.join(', ')}\nFROM ${q(rel.src)} AS a`;
  }

  private fresh(): number {
    return ++this.eqSeq;
  }

  /* ---- các phép toán ---- */

  private compile(e: RelExpr): Rel {
    switch (e.k) {
      case 'ref':
        return this.ref(e);
      case 'select':
        return this.select(e);
      case 'project':
        return this.project(e);
      case 'rename':
        return this.renameRel(this.compile(e.e), e.rel, e.attrs, e.pos);
      case 'agg':
        return this.aggregate(e);
      case 'join':
        return this.join(e);
      case 'cross':
        return this.cross(this.compile(e.l), this.compile(e.r));
      case 'setop':
        return this.setop(e);
      case 'div':
        return this.divide(e);
    }
  }

  private ref(e: { name: string; pos: Pos }): Rel {
    const named = this.env.get(lower(e.name));
    if (named) {
      const remap = new Map<number, number>();
      return {
        src: named.rel.src,
        cols: named.rel.cols.map((c) => {
          if (!remap.has(c.eq)) remap.set(c.eq, this.fresh());
          return { ...c, quals: [named.name], weak: uniq([...c.quals, ...c.weak]), eq: remap.get(c.eq)! };
        }),
      };
    }
    const t = this.tables.get(lower(e.name));
    if (!t) {
      const known = [...this.tables.values()].map((x) => x.name);
      const mine = [...this.env.values()].map((x) => x.name);
      return fail(
        e.pos,
        `Không có bảng hoặc quan hệ "${e.name}". Các bảng: ${known.join(', ')}` +
          (mine.length ? `; quan hệ đã gán: ${mine.join(', ')}` : ''),
      );
    }
    return {
      src: t.name,
      cols: t.cols.map((c) => ({ id: c, name: c, quals: [t.name], weak: [], eq: this.fresh() })),
    };
  }

  private scope(rel: Rel, alias: string, offset = 0): Entry[] {
    return rel.cols.map((col, idx) => ({ alias, col, idx: idx + offset }));
  }

  private resolve(ref: ColRef, scope: Entry[]): Entry {
    const name = lower(ref.name);
    const byName = scope.filter((en) => lower(en.col.name) === name);
    let cands = byName;
    if (ref.qual) {
      const ql = lower(ref.qual);
      cands = byName.filter((en) => en.col.quals.some((x) => lower(x) === ql));
      if (!cands.length) cands = byName.filter((en) => en.col.weak.some((x) => lower(x) === ql));
      if (!cands.length) {
        const known = scope.some((en) => [...en.col.quals, ...en.col.weak].some((x) => lower(x) === ql));
        fail(
          ref.pos,
          known
            ? `${ref.qual} không có thuộc tính ${ref.name}`
            : `Không có quan hệ "${ref.qual}" ở đây. Ghi rõ được bằng: ${uniq(scope.flatMap((en) => en.col.quals)).join(', ') || '(không có)'}`,
        );
      }
    }
    if (!cands.length) {
      return fail(
        ref.pos,
        `Không có thuộc tính "${ref.name}". Các thuộc tính hiện có: ${uniq(scope.map((en) => en.col.name)).join(', ')}`,
      );
    }
    if (cands.length > 1 && !cands.every((c) => c.col.eq === cands[0].col.eq)) {
      const owners = uniq(cands.map((c) => c.col.quals[0] ?? '?'));
      fail(
        ref.pos,
        owners.length > 1
          ? `Thuộc tính "${ref.name}" mơ hồ: có ở ${owners.join(' và ')}. Hãy ghi rõ, ví dụ ${owners[0]}.${ref.name}`
          : `Thuộc tính "${ref.name}" xuất hiện ${cands.length} lần trong ${owners[0]}; hãy gán quan hệ sang tên khác để phân biệt`,
      );
    }
    return cands[0];
  }

  /** Dịch biểu thức giá trị / điều kiện */
  private gen(s: Scalar, scope: Entry[]): { sql: string; bool: boolean } {
    const val = (x: Scalar, what: string) => {
      const g = this.gen(x, scope);
      if (g.bool) fail(x.pos, `${what} phải là một giá trị, không phải điều kiện đúng/sai`);
      return g.sql;
    };
    const cond = (x: Scalar) => {
      const g = this.gen(x, scope);
      if (!g.bool) fail(x.pos, `"${scalarText(x)}" không phải điều kiện (thiếu phép so sánh?)`);
      return g.sql;
    };
    switch (s.k) {
      case 'col': {
        const en = this.resolve(s, scope);
        return { sql: `${en.alias}.${q(en.col.id)}`, bool: false };
      }
      case 'agg': {
        // tham chiếu tới cột do ℑ tạo ra mà không đặt tên: COUNT(MaHV)
        const text = lower(aggText(s).replace(/\s+/g, ''));
        const en = scope.find((x) => lower(x.col.name.replace(/\s+/g, '')) === text);
        if (!en) {
          return fail(
            s.pos,
            `Hàm ${s.fn} chỉ dùng trong phép ℑ. Nếu muốn dùng kết quả gom nhóm, hãy đặt tên: ℑ_{${aggText(s)} → Ten}`,
          );
        }
        return { sql: `${en.alias}.${q(en.col.id)}`, bool: false };
      }
      case 'num':
        return { sql: s.v, bool: false };
      case 'str':
        return { sql: dateLiteral(s.v) ?? `N'${s.v.replace(/'/g, "''")}'`, bool: false };
      case 'null':
        return { sql: 'NULL', bool: false };
      case 'datepart':
        return { sql: s.v, bool: false };
      case 'neg':
        return { sql: `-(${val(s.e, 'Toán hạng')})`, bool: false };
      case 'arith':
        return { sql: `(${val(s.l, 'Toán hạng')} ${s.op} ${val(s.r, 'Toán hạng')})`, bool: false };
      case 'func':
        return { sql: `${s.name}(${s.args.map((a) => val(a, 'Tham số')).join(', ')})`, bool: false };
      case 'cmp': {
        if (s.r.k === 'null' || s.l.k === 'null') {
          const other = s.r.k === 'null' ? s.l : s.r;
          if (s.op !== '=' && s.op !== '≠') fail(s.pos, 'Chỉ so sánh = hoặc ≠ với NULL');
          return { sql: `${val(other, 'Vế so sánh')} IS ${s.op === '=' ? '' : 'NOT '}NULL`, bool: true };
        }
        return { sql: `${val(s.l, 'Vế trái')} ${CMP_SQL[s.op]} ${val(s.r, 'Vế phải')}`, bool: true };
      }
      case 'and':
      case 'or':
        return { sql: `(${cond(s.l)} ${s.k.toUpperCase()} ${cond(s.r)})`, bool: true };
      case 'not':
        return { sql: `NOT (${cond(s.e)})`, bool: true };
      case 'isnull':
        return { sql: `${val(s.e, 'Vế trái')} IS ${s.neg ? 'NOT ' : ''}NULL`, bool: true };
      case 'like':
        return { sql: `${val(s.e, 'Vế trái')} ${s.neg ? 'NOT ' : ''}LIKE ${val(s.pat, 'Mẫu')}`, bool: true };
      case 'in':
        return {
          sql: `${val(s.e, 'Vế trái')} ${s.neg ? 'NOT ' : ''}IN (${s.list.map((x) => val(x, 'Giá trị')).join(', ')})`,
          bool: true,
        };
      case 'between':
        return {
          sql: `${val(s.e, 'Vế trái')} ${s.neg ? 'NOT ' : ''}BETWEEN ${val(s.lo, 'Cận dưới')} AND ${val(s.hi, 'Cận trên')}`,
          bool: true,
        };
    }
  }

  private condition(s: Scalar, scope: Entry[], what: string): string {
    const g = this.gen(s, scope);
    if (!g.bool) fail(s.pos, `${what} phải là điều kiện đúng/sai (ví dụ A = 'x'), không phải "${scalarText(s)}"`);
    return g.sql;
  }

  /** Các cặp A = B ở mức AND ngoài cùng → hai cột bằng nhau */
  private mergeEqualities(s: Scalar, scope: Entry[], cols: Col[]) {
    if (s.k === 'and') {
      this.mergeEqualities(s.l, scope, cols);
      this.mergeEqualities(s.r, scope, cols);
      return;
    }
    if (s.k !== 'cmp' || s.op !== '=' || s.l.k !== 'col' || s.r.k !== 'col') return;
    const a = cols[this.resolve(s.l, scope).idx];
    const b = cols[this.resolve(s.r, scope).idx];
    const from = b.eq;
    for (const c of cols) if (c.eq === from) c.eq = a.eq;
  }

  private select(e: Extract<RelExpr, { k: 'select' }>): Rel {
    const r = this.compile(e.e);
    const scope = this.scope(r, 'a');
    const where = this.condition(e.cond, scope, 'Điều kiện của σ');
    const cols = r.cols.map((c) => ({ ...c }));
    this.mergeEqualities(e.cond, scope, cols);
    const body = [`SELECT ${cols.map((c) => `a.${q(c.id)}`).join(', ')}`, `FROM ${q(r.src)} AS a`, `WHERE ${where}`];
    return { src: this.emit(body, [r]), cols };
  }

  private project(e: Extract<RelExpr, { k: 'project' }>): Rel {
    const r = this.compile(e.e);
    const scope = this.scope(r, 'a');
    const pool = new IdPool();
    const cols: Col[] = [];
    const sels: string[] = [];
    const taken = new Set<number>();
    for (const it of e.items) {
      if (it.e.k === 'col') {
        const en = this.resolve(it.e, scope);
        if (!it.alias && taken.has(en.idx)) continue;
        taken.add(en.idx);
        const id = pool.take(it.alias ?? en.col.name);
        cols.push({ ...en.col, id, name: it.alias ?? en.col.name });
        sels.push(selItem(`a.${q(en.col.id)}`, id));
      } else {
        const g = this.gen(it.e, scope);
        if (g.bool) fail(it.e.pos, 'π chỉ lấy thuộc tính hoặc biểu thức giá trị, không lấy điều kiện');
        const name = it.alias ?? (it.e.k === 'agg' ? aggText(it.e) : scalarText(it.e));
        const id = pool.take(name);
        cols.push({ id, name, quals: [], weak: [], eq: this.fresh() });
        sels.push(`${g.sql} AS ${q(id)}`);
      }
    }
    const body = [`SELECT DISTINCT ${sels.join(', ')}`, `FROM ${q(r.src)} AS a`];
    return { src: this.emit(body, [r]), cols };
  }

  private renameRel(r: Rel, name: string, attrs: string[] | undefined, pos: Pos): Rel {
    if (attrs && attrs.length !== r.cols.length) {
      fail(pos, `${name} khai báo ${attrs.length} thuộc tính nhưng biểu thức có ${r.cols.length} (${r.cols.map((c) => c.name).join(', ')})`);
    }
    if (attrs && uniq(attrs).length !== attrs.length) fail(pos, `Các thuộc tính của ${name} bị trùng tên`);
    return {
      src: r.src,
      cols: r.cols.map((c, i) => ({
        ...c,
        name: attrs ? attrs[i] : c.name,
        quals: [name],
        weak: uniq([...c.quals, ...c.weak]),
      })),
    };
  }

  private aggregate(e: Extract<RelExpr, { k: 'agg' }>): Rel {
    const r = this.compile(e.e);
    const scope = this.scope(r, 'a');
    const pool = new IdPool();
    const cols: Col[] = [];
    const sels: string[] = [];
    const groupBy: string[] = [];
    const seen = new Set<number>();
    for (const g of e.group) {
      const en = this.resolve(g, scope);
      if (seen.has(en.idx)) continue;
      seen.add(en.idx);
      const id = pool.take(en.col.name);
      cols.push({ ...en.col, id });
      sels.push(selItem(`a.${q(en.col.id)}`, id));
      groupBy.push(`a.${q(en.col.id)}`);
    }
    for (const it of e.items) {
      const a = it.agg;
      let arg = '*';
      if (a.arg) {
        const g = this.gen(a.arg, scope);
        if (g.bool) fail(a.arg.pos, `Tham số của ${a.fn} phải là thuộc tính hoặc giá trị`);
        arg = g.sql;
      } else if (a.fn !== 'COUNT') {
        fail(a.pos, `${a.fn}(*) không hợp lệ, cần một thuộc tính`);
      }
      const inner = `${a.distinct ? 'DISTINCT ' : ''}${a.fn === 'AVG' ? `CAST(${arg} AS FLOAT)` : arg}`;
      const name = it.alias ?? aggText(a);
      const id = pool.take(name);
      cols.push({ id, name, quals: [], weak: [], eq: this.fresh() });
      sels.push(`${a.fn}(${inner}) AS ${q(id)}`);
    }
    const body = [`SELECT ${sels.join(', ')}`, `FROM ${q(r.src)} AS a`];
    if (groupBy.length) body.push(`GROUP BY ${groupBy.join(', ')}`);
    return { src: this.emit(body, [r]), cols };
  }

  private cross(l: Rel, r: Rel): Rel {
    const pool = new IdPool();
    const cols: Col[] = [];
    const sels: string[] = [];
    for (const [rel, alias] of [
      [l, 'a'],
      [r, 'b'],
    ] as const) {
      for (const c of rel.cols) {
        const id = pool.take(c.name, c.quals[0]);
        cols.push({ ...c, id });
        sels.push(selItem(`${alias}.${q(c.id)}`, id));
      }
    }
    const body = [`SELECT ${sels.join(', ')}`, `FROM ${q(l.src)} AS a`, `CROSS JOIN ${q(r.src)} AS b`];
    return { src: this.emit(body, [l, r]), cols };
  }

  /** Tìm một cột theo tên (bỏ qua tên quan hệ nếu không khớp) — dùng cho kết tự nhiên và phép chia */
  private findByName(ref: ColRef, scope: Entry[]): Entry {
    if (ref.qual) {
      try {
        return this.resolve(ref, scope);
      } catch {
        /* thử lại không ghi rõ */
      }
    }
    return this.resolve({ ...ref, qual: undefined }, scope);
  }

  private join(e: Extract<RelExpr, { k: 'join' }>): Rel {
    const l = this.compile(e.l);
    const r = this.compile(e.r);
    const sl = this.scope(l, 'a');
    const sr = this.scope(r, 'b', l.cols.length);

    if (e.spec.k === 'cond') {
      const pool = new IdPool();
      const cols: Col[] = [];
      const sels: string[] = [];
      for (const en of [...sl, ...sr]) {
        const id = pool.take(en.col.name, en.col.quals[0]);
        cols.push({ ...en.col, id });
        sels.push(selItem(`${en.alias}.${q(en.col.id)}`, id));
      }
      const scope = [...sl, ...sr];
      const on = this.condition(e.spec.cond, scope, `Điều kiện của ${e.sym}`);
      if (e.kind === 'INNER') this.mergeEqualities(e.spec.cond, scope, cols);
      const body = [`SELECT ${sels.join(', ')}`, `FROM ${q(l.src)} AS a`, `${e.kind} JOIN ${q(r.src)} AS b ON ${on}`];
      return { src: this.emit(body, [l, r]), cols };
    }

    // kết tự nhiên (trên mọi thuộc tính chung, hoặc trên các thuộc tính liệt kê)
    const pairs: [Entry, Entry][] = [];
    if (e.spec.k === 'attrs') {
      for (const a of e.spec.attrs) {
        const le = this.findByName(a, sl);
        const re = this.findByName(a, sr);
        pairs.push([le, re]);
      }
    } else {
      const rightNames = new Set(r.cols.map((c) => lower(c.name)));
      const common = uniq(l.cols.map((c) => c.name).filter((n) => rightNames.has(lower(n))));
      for (const n of common) {
        const ref: ColRef = { k: 'col', name: n, pos: e.pos };
        pairs.push([this.resolve(ref, sl), this.resolve(ref, sr)]);
      }
      if (!pairs.length) {
        this.warnings.push(
          `Dòng ${e.pos.line}: phép ${e.sym} giữa hai quan hệ không có thuộc tính chung nên thành tích Descartes (×). Nếu muốn kết theo điều kiện, ghi ${e.sym}_{điều kiện}.`,
        );
      }
    }
    if (!pairs.length && e.kind === 'INNER') return this.cross(l, r);

    const pool = new IdPool();
    const cols: Col[] = [];
    const sels: string[] = [];
    const joinedRight = new Set(pairs.map(([, re]) => re.idx));
    const pairOfLeft = new Map(pairs.map(([le, re]) => [le.idx, re] as const));
    for (const en of sl) {
      const re = pairOfLeft.get(en.idx);
      const id = pool.take(en.col.name, en.col.quals[0]);
      if (re) {
        const expr =
          e.kind === 'RIGHT'
            ? `b.${q(re.col.id)}`
            : e.kind === 'FULL'
              ? `COALESCE(a.${q(en.col.id)}, b.${q(re.col.id)})`
              : `a.${q(en.col.id)}`;
        cols.push({
          id,
          name: en.col.name,
          quals: uniq([...en.col.quals, ...re.col.quals]),
          weak: uniq([...en.col.weak, ...re.col.weak]),
          eq: en.col.eq,
        });
        sels.push(selItem(expr, id));
      } else {
        cols.push({ ...en.col, id });
        sels.push(selItem(`a.${q(en.col.id)}`, id));
      }
    }
    for (const en of sr) {
      if (joinedRight.has(en.idx)) continue;
      const id = pool.take(en.col.name, en.col.quals[0]);
      cols.push({ ...en.col, id });
      sels.push(selItem(`b.${q(en.col.id)}`, id));
    }
    const on = pairs.length ? pairs.map(([le, re]) => `a.${q(le.col.id)} = b.${q(re.col.id)}`).join(' AND ') : '1 = 1';
    const body = [`SELECT ${sels.join(', ')}`, `FROM ${q(l.src)} AS a`, `${e.kind} JOIN ${q(r.src)} AS b ON ${on}`];
    return { src: this.emit(body, [l, r]), cols };
  }

  private setop(e: Extract<RelExpr, { k: 'setop' }>): Rel {
    const l = this.compile(e.l);
    const r = this.compile(e.r);
    if (l.cols.length !== r.cols.length) {
      fail(
        e.pos,
        `Phép ${e.sym} cần hai quan hệ cùng số thuộc tính, nhưng bên trái có ${l.cols.length} (${l.cols
          .map((c) => c.name)
          .join(', ')}), bên phải có ${r.cols.length} (${r.cols.map((c) => c.name).join(', ')})`,
      );
    }
    const cols = l.cols.map((c) => ({ ...c, eq: e.op === 'UNION' ? this.fresh() : c.eq }));
    const body = [
      `SELECT ${l.cols.map((c) => `a.${q(c.id)}`).join(', ')} FROM ${q(l.src)} AS a`,
      e.op,
      `SELECT ${r.cols.map((c) => `b.${q(c.id)}`).join(', ')} FROM ${q(r.src)} AS b`,
    ];
    return { src: this.emit(body, [l, r]), cols };
  }

  private divide(e: Extract<RelExpr, { k: 'div' }>): Rel {
    const l = this.compile(e.l);
    const r = this.compile(e.r);
    const sl = this.scope(l, 'a');
    if (uniq(r.cols.map((c) => c.name)).length !== r.cols.length) {
      fail(e.pos, 'Số chia của phép ÷ có hai thuộc tính trùng tên');
    }
    const matched = new Map<number, Col>();
    for (const rc of r.cols) {
      const ref: ColRef = { k: 'col', name: rc.name, pos: e.pos };
      if (!sl.some((en) => lower(en.col.name) === lower(rc.name))) {
        fail(
          e.pos,
          `Phép ÷: thuộc tính ${rc.name} của số chia không có trong số bị chia (${l.cols.map((c) => c.name).join(', ')})`,
        );
      }
      matched.set(this.resolve(ref, sl).idx, rc);
    }
    const keys = l.cols.filter((_, i) => !matched.has(i));
    if (!keys.length) fail(e.pos, 'Phép ÷: số bị chia phải có thêm thuộc tính ngoài các thuộc tính của số chia');
    const keyEq = keys.map((c) => `c.${q(c.id)} = a.${q(c.id)}`);
    const divEq = [...matched.entries()].map(([i, rc]) => `c.${q(l.cols[i].id)} = b.${q(rc.id)}`);
    const body = [
      `SELECT DISTINCT ${keys.map((c) => `a.${q(c.id)}`).join(', ')}`,
      `FROM ${q(l.src)} AS a`,
      `WHERE NOT EXISTS (`,
      `  SELECT 1 FROM ${q(r.src)} AS b`,
      `  WHERE NOT EXISTS (`,
      `    SELECT 1 FROM ${q(l.src)} AS c`,
      `    WHERE ${[...keyEq, ...divEq].join(' AND ')}))`,
    ];
    return { src: this.emit(body, [l, r]), cols: keys.map((c) => ({ ...c })) };
  }
}
