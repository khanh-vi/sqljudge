'use client';

import * as React from 'react';

/**
 * Độ rộng một khung, lưu trong localStorage. `null` nghĩa là dùng mặc định trong CSS.
 */
export function useStoredSize(key: string): [number | null, (v: number | null) => void] {
  const [size, setSize] = React.useState<number | null>(null);
  React.useEffect(() => {
    try {
      const v = Number(window.localStorage.getItem(key));
      if (Number.isFinite(v) && v > 0) setSize(v);
    } catch {
      /* không đọc được thì dùng mặc định */
    }
  }, [key]);
  const set = React.useCallback(
    (v: number | null) => {
      setSize(v);
      try {
        if (v === null) window.localStorage.removeItem(key);
        else window.localStorage.setItem(key, String(Math.round(v)));
      } catch {
        /* hết chỗ lưu thì thôi */
      }
    },
    [key],
  );
  return [size, set];
}

/**
 * Thanh kéo đổi kích thước giữa hai khung liền nhau.
 *  - `axis="x"` (mặc định): hai khung đặt cạnh nhau, đổi độ rộng, phím ← →.
 *  - `axis="y"`: hai khung xếp chồng, đổi chiều cao, phím ↑ ↓.
 * `target` là khung được đổi kích thước: `prev` (trước thanh) hoặc `next` (sau thanh).
 * Kéo để đổi, nhấp đúp để về mặc định.
 */
export function Splitter({
  target,
  size,
  onResize,
  min = 220,
  maxRatio = 0.6,
  label,
  axis = 'x',
}: {
  axis?: 'x' | 'y';
  target: 'prev' | 'next';
  size: number | null;
  onResize: (v: number | null) => void;
  min?: number;
  /** Kích thước tối đa của khung, tính theo tỉ lệ kích thước cả vùng chứa. */
  maxRatio?: number;
  label: string;
}) {
  const ref = React.useRef<HTMLDivElement>(null);
  const drag = React.useRef<{ x: number; w: number } | null>(null);
  const [active, setActive] = React.useState(false);

  const pane = () => {
    const el = ref.current;
    return (target === 'prev' ? el?.previousElementSibling : el?.nextElementSibling) as HTMLElement | null;
  };
  const horizontal = axis === 'x';
  const clamp = (v: number) => {
    const parent = ref.current?.parentElement;
    const total = (horizontal ? parent?.clientWidth : parent?.clientHeight) ?? 1200;
    return Math.round(Math.min(Math.max(v, min), Math.max(min, total * maxRatio)));
  };
  const current = () => {
    const r = pane()?.getBoundingClientRect();
    return size ?? (r ? (horizontal ? r.width : r.height) : min);
  };
  const pos = (ev: React.PointerEvent) => (horizontal ? ev.clientX : ev.clientY);

  const onPointerDown = (ev: React.PointerEvent) => {
    if (ev.button !== 0) return;
    ev.preventDefault();
    drag.current = { x: pos(ev), w: current() };
    ref.current?.setPointerCapture(ev.pointerId);
    setActive(true);
    document.body.classList.add(horizontal ? 'is-resizing' : 'is-resizing-y');
  };
  const onPointerMove = (ev: React.PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    const dx = pos(ev) - d.x;
    onResize(clamp(d.w + (target === 'prev' ? dx : -dx)));
  };
  const end = () => {
    drag.current = null;
    setActive(false);
    document.body.classList.remove('is-resizing', 'is-resizing-y');
  };
  React.useEffect(() => () => document.body.classList.remove('is-resizing', 'is-resizing-y'), []);

  const onKeyDown = (ev: React.KeyboardEvent) => {
    const [less, more] = horizontal ? ['ArrowLeft', 'ArrowRight'] : ['ArrowUp', 'ArrowDown'];
    if (ev.key !== less && ev.key !== more) return;
    ev.preventDefault();
    const step = (ev.shiftKey ? 80 : 20) * (ev.key === more ? 1 : -1);
    onResize(clamp(current() + (target === 'prev' ? step : -step)));
  };

  return (
    <div
      ref={ref}
      className={`splitter${horizontal ? '' : ' splitter-y'}${active ? ' active' : ''}`}
      role="separator"
      aria-orientation={horizontal ? 'vertical' : 'horizontal'}
      aria-label={label}
      aria-valuenow={size ?? undefined}
      tabIndex={0}
      title={`Kéo để đổi ${horizontal ? 'độ rộng' : 'chiều cao'} · nhấp đúp để về mặc định`}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={end}
      onPointerCancel={end}
      onDoubleClick={() => onResize(null)}
      onKeyDown={onKeyDown}
    />
  );
}
