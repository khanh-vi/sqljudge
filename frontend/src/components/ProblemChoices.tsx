'use client';

import * as React from 'react';
import type { Problem, ProblemDifficulty, SqlDialect } from '@/types/fulgor';
import { getDataProvider } from '@/services/data-provider';
import { DIALECT_LABEL, DIFFICULTY_LABEL } from '@/lib/ui';

/** Đề chọn được khi giao bài tập lớp hoặc tạo kỳ thi. */
export interface PickableProblem {
  id: number;
  code: string;
  title: string;
  difficulty: ProblemDifficulty;
  supported_dialects?: SqlDialect[];
  is_draft: boolean;
  group: 'mine' | 'others' | 'shared';
}

const GROUPS: { key: PickableProblem['group']; title: string }[] = [
  { key: 'mine', title: 'Đề của tôi' },
  { key: 'others', title: 'Đề nháp của giảng viên khác' }, // server chỉ trả nhóm này cho quản trị viên
  { key: 'shared', title: 'Đề chung' },
];

/** Đề công khai, cộng với đề người này được sửa (kể cả Nháp). */
export async function loadPickableProblems(userId: number | null): Promise<PickableProblem[]> {
  const provider = getDataProvider();
  const [visible, editable] = await Promise.all([provider.getProblems(), provider.getEditableProblems()]);
  const own = new Set(editable.filter((p) => !p.is_bank && p.created_by === userId).map((p) => p.id));
  const shown = new Set(visible.map((p) => p.id));
  const fromVisible = (p: Problem): PickableProblem => ({
    id: p.id,
    code: p.code,
    title: p.title,
    difficulty: p.difficulty,
    supported_dialects: p.supported_dialects,
    is_draft: false,
    group: own.has(p.id) ? 'mine' : 'shared',
  });
  const drafts = editable
    .filter((p) => !p.is_bank && !p.is_visible && !shown.has(p.id))
    .map((p): PickableProblem => ({
      id: p.id,
      code: p.code,
      title: p.title,
      difficulty: p.difficulty,
      supported_dialects: ['mssql'], // trang soạn đề chỉ tạo đề T-SQL
      is_draft: true,
      group: own.has(p.id) ? 'mine' : 'others',
    }));
  return [...visible.map(fromVisible), ...drafts];
}

export function ProblemChoices({
  problems,
  isPicked,
  onToggle,
  disabled = false,
  renderExtra,
  ...rest
}: {
  problems: PickableProblem[];
  isPicked: (id: number) => boolean;
  onToggle: (id: number) => void;
  disabled?: boolean;
  renderExtra?: (problem: PickableProblem) => React.ReactNode;
} & Omit<React.HTMLAttributes<HTMLDivElement>, 'onToggle'>) {
  return (
    <div className="choices" {...rest}>
      {GROUPS.map(({ key, title }) => {
        const items = problems.filter((p) => p.group === key);
        if (!items.length) return null;
        return (
          <div key={key} role="group" aria-label={title} style={{ display: 'grid', gap: '.3rem' }}>
            <div className="muted small" style={{ fontWeight: 600, padding: '.35rem .35rem 0' }}>{title} ({items.length})</div>
            {items.map((p) => (
              <label key={p.id} style={{ gap: '.5rem' }}>
                <input type="checkbox" disabled={disabled} checked={isPicked(p.id)} onChange={() => onToggle(p.id)} />
                <span style={{ flex: 1, minWidth: 0 }}>
                  {p.title}{' '}
                  <span className="muted small mono">
                    {p.code} · {DIFFICULTY_LABEL[p.difficulty] ?? p.difficulty}
                    {p.supported_dialects?.length ? ` · ${p.supported_dialects.map((d) => DIALECT_LABEL[d]).join(', ')}` : ''}
                  </span>
                </span>
                {p.is_draft && <span className="badge badge-warn">Nháp</span>}
                {renderExtra?.(p)}
              </label>
            ))}
          </div>
        );
      })}
    </div>
  );
}
