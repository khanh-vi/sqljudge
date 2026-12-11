'use client';

import * as React from 'react';

/** Nút ký hiệu: `text` chèn vào chỗ con trỏ, `|` là vị trí con trỏ sau khi chèn */
export const RA_SYMBOLS: { sym: string; text: string; name: string; group: number }[] = [
  { sym: 'σ', text: 'σ_{|}()', name: 'Phép chọn σ_{điều kiện}(R)', group: 0 },
  { sym: 'π', text: 'π_{|}()', name: 'Phép chiếu π_{A, B}(R)', group: 0 },
  { sym: 'ℑ', text: 'ℑ_{|}()', name: 'Hàm gom nhóm G ℑ_{COUNT(A) → Ten}(R)', group: 0 },
  { sym: 'ρ', text: 'ρ_{|}()', name: 'Đổi tên ρ_{S}(R)', group: 0 },
  { sym: '⋈', text: ' ⋈ |', name: 'Kết tự nhiên R ⋈ S, kết theta R ⋈_{điều kiện} S', group: 1 },
  { sym: '⟕', text: ' ⟕_{|} ', name: 'Kết ngoài trái', group: 1 },
  { sym: '⟖', text: ' ⟖_{|} ', name: 'Kết ngoài phải', group: 1 },
  { sym: '⟗', text: ' ⟗_{|} ', name: 'Kết ngoài đầy đủ', group: 1 },
  { sym: '×', text: ' × |', name: 'Tích Descartes', group: 1 },
  { sym: '÷', text: ' ÷ |', name: 'Phép chia', group: 1 },
  { sym: '∪', text: ' ∪ |', name: 'Hợp', group: 2 },
  { sym: '∩', text: ' ∩ |', name: 'Giao', group: 2 },
  { sym: '−', text: ' − |', name: 'Trừ', group: 2 },
  { sym: '←', text: ' ← |', name: 'Gán T ← E', group: 3 },
  { sym: '→', text: ' → |', name: 'Đặt tên cột kết quả', group: 3 },
  { sym: '∧', text: ' ∧ |', name: 'Và', group: 4 },
  { sym: '∨', text: ' ∨ |', name: 'Hoặc', group: 4 },
  { sym: '¬', text: '¬|', name: 'Phủ định', group: 4 },
  { sym: '≠', text: ' ≠ |', name: 'Khác', group: 4 },
  { sym: '≤', text: ' ≤ |', name: 'Nhỏ hơn hoặc bằng', group: 4 },
  { sym: '≥', text: ' ≥ |', name: 'Lớn hơn hoặc bằng', group: 4 },
];

/** Gõ ASCII xong thì đổi sang ký hiệu: <- → ←, -> → →, <= → ≤ ... (chỉ khi vừa gõ ký tự cuối) */
const AUTO: [string, string][] = [
  ['<-', '←'],
  ['->', '→'],
  ['<=', '≤'],
  ['>=', '≥'],
  ['<>', '≠'],
  ['!=', '≠'],
  ['\\sigma', 'σ'],
  ['\\pi', 'π'],
  ['\\rho', 'ρ'],
  ['\\join', '⋈'],
  ['\\bowtie', '⋈'],
  ['\\cup', '∪'],
  ['\\cap', '∩'],
  ['\\times', '×'],
  ['\\div', '÷'],
  ['\\and', '∧'],
  ['\\or', '∨'],
  ['\\not', '¬'],
];

export interface RaEditorHandle {
  insert: (text: string) => void;
  focus: () => void;
}

interface Props {
  value: string;
  onChange: (v: string) => void;
  onRun: () => void;
  onSubmit?: () => void;
  errorAt?: { line: number; col: number } | null;
  placeholder?: string;
}

export const RaEditor = React.forwardRef<RaEditorHandle, Props>(function RaEditor(
  { value, onChange, onRun, onSubmit, errorAt, placeholder },
  ref,
) {
  const area = React.useRef<HTMLTextAreaElement>(null);
  const gutter = React.useRef<HTMLDivElement>(null);
  const lines = Math.max(1, value.split('\n').length);

  const insert = React.useCallback(
    (text: string) => {
      const el = area.current;
      if (!el) return;
      const caret = text.indexOf('|');
      const clean = text.replace('|', '');
      const start = el.selectionStart;
      const end = el.selectionEnd;
      const next = value.slice(0, start) + clean + value.slice(end);
      onChange(next);
      const pos = start + (caret < 0 ? clean.length : caret);
      requestAnimationFrame(() => {
        el.focus();
        el.setSelectionRange(pos, pos);
      });
    },
    [value, onChange],
  );

  React.useImperativeHandle(ref, () => ({ insert, focus: () => area.current?.focus() }), [insert]);

  const handleChange = (e: React.ChangeEvent<HTMLTextAreaElement>) => {
    const el = e.target;
    let v = el.value;
    let caret = el.selectionStart;
    const before = v.slice(0, caret);
    // `<-` trong điều kiện có thể là "< -5": chỉ đổi khi không nằm trong {...}
    const open = before.lastIndexOf('{') > before.lastIndexOf('}');
    for (const [from, to] of AUTO) {
      if (!before.endsWith(from)) continue;
      if (from === '<-' && open) continue;
      v = before.slice(0, -from.length) + to + v.slice(caret);
      caret = caret - from.length + to.length;
      const c = caret;
      requestAnimationFrame(() => el.setSelectionRange(c, c));
      break;
    }
    onChange(v);
  };

  const handleKey = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      if (e.shiftKey) onSubmit?.();
      else onRun();
      return;
    }
    if (e.key === 'Tab' && !e.shiftKey) {
      e.preventDefault();
      insert('  ');
    }
  };

  return (
    <div className="ra-editor">
      <div className="ra-gutter" ref={gutter} aria-hidden>
        {Array.from({ length: lines }, (_, i) => (
          <div key={i} className={errorAt?.line === i + 1 ? 'bad' : undefined}>
            {i + 1}
          </div>
        ))}
      </div>
      <textarea
        ref={area}
        value={value}
        spellCheck={false}
        autoCapitalize="off"
        autoComplete="off"
        placeholder={placeholder}
        aria-label="Biểu thức đại số quan hệ"
        onChange={handleChange}
        onKeyDown={handleKey}
        onScroll={(e) => {
          if (gutter.current) gutter.current.scrollTop = e.currentTarget.scrollTop;
        }}
      />
    </div>
  );
});

export function SymbolBar({ onInsert }: { onInsert: (text: string) => void }) {
  let last = -1;
  return (
    <div className="ra-symbols" role="toolbar" aria-label="Ký hiệu đại số quan hệ">
      {RA_SYMBOLS.map((s) => {
        const sep = last !== -1 && s.group !== last;
        last = s.group;
        return (
          <React.Fragment key={s.sym}>
            {sep && <span className="sep" />}
            <button type="button" title={s.name} onMouseDown={(e) => e.preventDefault()} onClick={() => onInsert(s.text)}>
              {s.sym}
            </button>
          </React.Fragment>
        );
      })}
    </div>
  );
}

/** Dòng lỗi kèm mũi tên chỉ đúng cột */
export function ErrorPointer({ source, line, col, message }: { source: string; line: number; col: number; message: string }) {
  const text = source.split('\n')[line - 1] ?? '';
  const chars = Array.from(text);
  const lead = chars.slice(0, Math.max(0, col - 1)).map((ch) => (ch === '\t' ? '\t' : ' ')).join('');
  return (
    <div className="ra-error" role="alert">
      <div className="where">
        Dòng {line}, cột {col}
      </div>
      <div className="ra-error-msg">{message}</div>
      {text.trim() && (
        <pre>
          {text}
          {'\n'}
          {lead}^
        </pre>
      )}
    </div>
  );
}
