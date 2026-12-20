'use client';

import * as React from 'react';
import Link from 'next/link';
import { Eye, EyeOff, Library, Lock, PenSquare, Plus, Search } from 'lucide-react';
import type { ProblemDifficulty } from '@/types/fulgor';
import { getDataProvider } from '@/services/data-provider';
import { isOrganizer, useAsync, useCurrentUser, useRole } from '@/lib/ui';
import { normalizeVietnamese } from '@/lib/text';
import { useUrlState } from '@/lib/useUrlState';
import { DifficultyBadge, Empty, LoadError, Loading, PageIcon } from '@/components/ui-kit';

interface Row {
  id: number;
  code: string;
  slug: string;
  title: string;
  environment_slug: string;
  difficulty: ProblemDifficulty;
  is_visible: boolean;
}

export default function ProblemBankPage() {
  const role = useRole();
  if (role === null) return <div className="container"><Loading /></div>;
  if (!isOrganizer(role)) {
    return (
      <div className="container narrow">
        <div className="card">
          <Empty icon={<Lock />} title="Chỉ giảng viên và quản trị viên xem được ngân hàng đề">
            <Link href="/problems">Tới trang Luyện tập →</Link>
          </Empty>
        </div>
      </div>
    );
  }
  return <ProblemBank isAdmin={role === 'admin'} />;
}

function ProblemBank({ isAdmin }: { isAdmin: boolean }) {
  const provider = getDataProvider();
  const username = useCurrentUser()?.username ?? null;
  const [tab, setTab] = useUrlState<'authored' | 'shared'>('nhom', 'authored');
  const [search, setSearch] = React.useState('');
  const [busySlug, setBusySlug] = React.useState<string | null>(null);
  const [message, setMessage] = React.useState<{ ok: boolean; text: string } | null>(null);

  const { data, loading, error, reload, setData } = useAsync(async () => {
    const [editable, visible] = await Promise.all([provider.getEditableProblems(), provider.getProblems()]);
    const authored: Row[] = editable.filter((p) => !p.is_bank);
    const ids = new Set(authored.map((p) => p.id));
    const shared: Row[] = visible.filter((p) => !ids.has(p.id)).map((p) => ({ ...p, is_visible: true }));
    return { authored, shared };
  }, [username]);

  if (error) return <LoadError message={error} onRetry={reload} />;
  if (loading || !data) return <div className="container"><Loading /></div>;

  const toggleVisibility = async (row: Row) => {
    setBusySlug(row.slug);
    setMessage(null);
    try {
      const res = await provider.setProblemVisibility(row.slug, !row.is_visible);
      setData((prev) => prev && {
        ...prev,
        authored: prev.authored.map((p) => (p.slug === row.slug ? { ...p, is_visible: res.is_visible } : p)),
      });
      setMessage({
        ok: true,
        text: res.is_visible
          ? `Đã công khai đề ${row.code} trên trang Luyện tập.`
          : `Đề ${row.code} đã về Nháp. Lớp và kỳ thi đang dùng đề này vẫn làm được.`,
      });
    } catch (err) {
      setMessage({ ok: false, text: err instanceof Error ? err.message : 'Không đổi được trạng thái đề.' });
    } finally {
      setBusySlug(null);
    }
  };

  const needle = normalizeVietnamese(search.trim());
  const rows = data[tab === 'shared' ? 'shared' : 'authored']
    .filter((p) => !needle || normalizeVietnamese(`${p.code} ${p.title} ${p.environment_slug}`).includes(needle))
    .sort((a, b) => a.code.localeCompare(b.code, 'en', { numeric: true }));
  const authoredLabel = isAdmin ? 'Đề giảng viên soạn' : 'Đề của tôi';

  return (
    <div className="container">
      <div className="page-head">
        <div className="title-row">
          <PageIcon tone="cyan"><Library /></PageIcon>
          <div>
            <h1>Ngân hàng đề</h1>
            <p className="subtitle">Soạn đề ở dạng Nháp, đưa vào lớp hoặc kỳ thi, rồi công khai khi muốn cho mọi người luyện tập.</p>
          </div>
        </div>
        <div className="page-actions">
          <Link href="/problems/editor" className="btn btn-primary"><Plus />Soạn đề mới</Link>
        </div>
      </div>

      <div className="toolbar">
        <div className="seg" role="tablist" aria-label="Nhóm đề">
          <button type="button" role="tab" aria-selected={tab === 'authored'} className={tab === 'authored' ? 'active' : undefined} onClick={() => setTab('authored')}>
            {authoredLabel} ({data.authored.length})
          </button>
          <button type="button" role="tab" aria-selected={tab === 'shared'} className={tab === 'shared' ? 'active' : undefined} onClick={() => setTab('shared')}>
            Đề chung ({data.shared.length})
          </button>
        </div>
        <label className="search">
          <Search />
          <span className="sr-only">Tìm đề</span>
          <input type="search" value={search} onChange={(e) => setSearch(e.target.value)} placeholder="Tìm theo mã, tên đề hoặc CSDL…" />
        </label>
      </div>

      {message && <div className={`msg ${message.ok ? 'msg-success' : 'msg-error'}`} role="status">{message.text}</div>}

      <div className="table-card">
        <div className="table-scroll">
          <table className="table">
            <thead>
              <tr>
                <th>Đề</th>
                <th className="hide-sm">CSDL</th>
                <th>Độ khó</th>
                {tab === 'authored' && <><th>Trạng thái</th><th>Thao tác</th></>}
              </tr>
            </thead>
            <tbody>
              {rows.map((p) => (
                <tr key={p.id}>
                  <td className="title-cell">
                    <Link href={`/problems/${p.slug}?from=bank`}>{p.title}</Link>
                    <div className="small pcode">{p.code}</div>
                  </td>
                  <td className="hide-sm mono small">{p.environment_slug}</td>
                  <td><DifficultyBadge value={p.difficulty} /></td>
                  {tab === 'authored' && (
                    <>
                      <td><span className={`badge ${p.is_visible ? 'badge-ok' : 'badge-warn'}`}>{p.is_visible ? 'Công khai' : 'Nháp'}</span></td>
                      <td>
                        <div style={{ display: 'flex', gap: '.35rem', flexWrap: 'wrap' }}>
                          <Link href={`/problems/editor?slug=${encodeURIComponent(p.slug)}`} className="btn btn-sm"><PenSquare />Sửa</Link>
                          <button type="button" className="btn btn-sm" disabled={busySlug !== null} onClick={() => toggleVisibility(p)}>
                            {p.is_visible ? <EyeOff /> : <Eye />}
                            {busySlug === p.slug ? 'Đang lưu…' : p.is_visible ? 'Về Nháp' : 'Công khai'}
                          </button>
                        </div>
                      </td>
                    </>
                  )}
                </tr>
              ))}
              {rows.length === 0 && (
                <tr className="empty-row">
                  <td colSpan={tab === 'authored' ? 5 : 3}>
                    {needle ? 'Không có đề nào khớp.' : tab === 'authored' ? 'Chưa có đề nào. Bấm "Soạn đề mới" để bắt đầu.' : 'Chưa có đề chung nào.'}
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
