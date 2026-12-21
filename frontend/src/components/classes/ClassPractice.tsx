'use client';

import * as React from 'react';
import Link from 'next/link';
import { Check, Plus, Trash2 } from 'lucide-react';
import type { FdExerciseKind } from '@/lib/fd';
import { withOrigin } from '@/lib/nav';
import {
  canSavePractice,
  createPracticeSet,
  deletePracticeSet,
  getClassPractice,
  type ClassPractice as Data,
  type FdItem,
} from '@/services/practice';

const KIND_LABEL: Record<FdExerciseKind, string> = {
  closure: 'Bao đóng',
  keys: 'Tìm khoá',
  'normal-form': 'Dạng chuẩn',
  'minimal-cover': 'Phủ tối thiểu',
};

export function ClassPractice({ code }: { code: string }) {
  const [data, setData] = React.useState<Data | null>(null);
  const [error, setError] = React.useState<string | null>(null);
  const [title, setTitle] = React.useState('');
  const [items, setItems] = React.useState<FdItem[]>([]);
  const [kind, setKind] = React.useState<FdExerciseKind>('closure');
  const [seed, setSeed] = React.useState('');
  const [seedError, setSeedError] = React.useState<string | null>(null);

  const load = React.useCallback(() => {
    if (!canSavePractice()) return;
    getClassPractice(code).then(setData, (e: Error) => setError(e.message));
  }, [code]);
  React.useEffect(load, [load]);

  if (!data) return error ? <p className="msg msg-error">{error}</p> : null;

  const run = (action: Promise<unknown>) => {
    setError(null);
    action.then(load, (e: Error) => setError(e.message));
  };
  const addItem = () => {
    const n = Number(seed);
    if (!Number.isInteger(n) || n < 1 || n > 99999) {
      setSeedError('Số đề phải là số nguyên từ 1 đến 99999.');
      return;
    }
    setSeedError(null);
    setItems((list) => [...list, { kind, seed: n }]);
    setSeed('');
  };

  return (
    <div className="table-card" style={{ marginTop: '1.4rem' }}>
      <div className="card-head">
        <h2>Ôn thi phụ thuộc hàm</h2>
      </div>
      <div className="card-body" style={{ display: 'flex', flexDirection: 'column', gap: '.8rem' }}>
        {error && <div className="msg msg-error">{error}</div>}
        {data.sets.length === 0 && <p className="muted small">Lớp chưa có bộ đề nào.</p>}
        {data.sets.map((set) => (
          <div key={set.id}>
            <strong>{set.title}</strong>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: '.45rem', marginTop: '.4rem' }}>
              {set.items.map((item) => (
                <Link
                  key={`${item.kind}-${item.seed}`}
                  className="btn btn-sm"
                  href={withOrigin(`/on-thi?phan=pth&dang=${item.kind}&so=${item.seed}`, { class: code })}
                >
                  {item.solved && <Check style={{ color: 'var(--ok)' }} />}
                  {KIND_LABEL[item.kind]} #{item.seed}
                </Link>
              ))}
              {data.can_manage && (
                <button type="button" className="btn btn-ghost btn-sm" onClick={() => run(deletePracticeSet(code, set.id))}>
                  <Trash2 /> Xoá bộ
                </button>
              )}
            </div>
          </div>
        ))}

        {data.can_manage && (
          <>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: '.45rem', alignItems: 'center' }}>
              <input placeholder="Tên bộ đề" maxLength={100} value={title} onChange={(e) => setTitle(e.target.value)} />
              <select aria-label="Dạng bài" value={kind} onChange={(e) => setKind(e.target.value as FdExerciseKind)}>
                {Object.entries(KIND_LABEL).map(([value, label]) => (
                  <option key={value} value={value}>{label}</option>
                ))}
              </select>
              <input
                placeholder="Số đề"
                inputMode="numeric"
                style={{ width: '7rem' }}
                value={seed}
                onChange={(e) => {
                  setSeed(e.target.value.replace(/\D/g, ''));
                  setSeedError(null);
                }}
                onKeyDown={(e) => e.key === 'Enter' && addItem()}
              />
              <button type="button" className="btn btn-sm" onClick={addItem}><Plus /> Thêm đề</button>
              <button
                type="button"
                className="btn btn-primary btn-sm"
                disabled={!title.trim() || items.length === 0}
                onClick={() =>
                  run(createPracticeSet(code, title, items).then(() => {
                    setTitle('');
                    setItems([]);
                  }))
                }
              >
                Tạo bộ đề
              </button>
            </div>
            {seedError && <p className="small" style={{ color: 'var(--bad)', margin: 0 }}>{seedError}</p>}
            {items.length > 0 && (
              <p className="small muted">{items.map((i) => `${KIND_LABEL[i.kind]} #${i.seed}`).join(', ')}</p>
            )}
          </>
        )}
      </div>
      {data.can_manage && data.students.length > 0 && (
        <div className="table-scroll">
          <table className="table">
            <thead>
              <tr>
                <th>Sinh viên</th>
                <th>Đề PTH đúng</th>
                <th>Đề ER đạt</th>
                {data.sets.map((s) => <th key={s.id}>{s.title}</th>)}
              </tr>
            </thead>
            <tbody>
              {data.students.map((s) => (
                <tr key={s.username}>
                  <td>{s.full_name || s.username}</td>
                  <td>{s.fd_solved}</td>
                  <td>{s.er_solved}</td>
                  {data.sets.map((set, i) => <td key={set.id}>{s.sets[i]}/{set.items.length}</td>)}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
