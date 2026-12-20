'use client';

import * as React from 'react';
import { Lock, Search } from 'lucide-react';
import type { UserProfile, UserRole } from '@/types/fulgor';
import { getDataProvider } from '@/services/data-provider';
import { ROLE_LABEL, formatDateTimeSec, useAsync, useRole } from '@/lib/ui';
import { PageNav } from '@/components/PageNav';
import { Avatar, Empty, Loading } from '@/components/ui-kit';

type Tier = 'member' | 'subadmin' | 'admin';
const TIERS: Tier[] = ['member', 'subadmin', 'admin'];
const toTier = (r: UserRole): Tier => (r === 'admin' ? 'admin' : r === 'instructor' || r === 'subadmin' ? 'subadmin' : 'member');

interface AuditEntry { at: string; username: string; from: Tier; to: Tier }

export default function AdminUsersPage() {
  const provider = getDataProvider();
  const role = useRole();
  const { data, loading } = useAsync(() => provider.getUsers(), []);
  const [roles, setRoles] = React.useState<Record<number, Tier>>({});
  const [q, setQ] = React.useState('');
  const [filter, setFilter] = React.useState<'' | Tier>('');
  const [audit, setAudit] = React.useState<AuditEntry[]>([]);
  const [notice, setNotice] = React.useState<{ ok: boolean; text: string } | null>(null);

  React.useEffect(() => {
    if (role === 'admin') {
      provider.getRoleAuditLogs().then((logs) => {
        if (logs.length > 0) {
          const userMap = new Map((data ?? []).map((u) => [u.id, u.username]));
          const formatted: AuditEntry[] = logs.map((l) => ({
            at: l.created_at,
            username: userMap.get(l.target_user_id) ?? `Người dùng #${l.target_user_id}`,
            from: toTier(l.old_role),
            to: toTier(l.new_role),
          }));
          setAudit(formatted);
        }
      }).catch(() => {});
    }
  }, [role, data, provider]);

  if (role === null || loading) return <div className="container"><Loading /></div>;
  if (role !== 'admin') {
    return (
      <div className="container narrow">
        <div className="card">
          <Empty icon={<Lock />} title="Chỉ quản trị viên được vào trang này">
            Đổi vai trò xem thử thành “Quản trị” trong menu tài khoản để thử tính năng này.
          </Empty>
        </div>
      </div>
    );
  }

  const tierOf = (u: UserProfile) => roles[u.id] ?? toTier(u.role);
  const needle = q.trim().toLowerCase();
  const users = (data ?? []).filter((u) =>
    (!needle || u.username.toLowerCase().includes(needle) || u.full_name.toLowerCase().includes(needle) || (u.student_code ?? '').includes(needle)) &&
    (!filter || tierOf(u) === filter));

  const change = async (u: UserProfile, to: Tier) => {
    const from = tierOf(u);
    if (from === to) return;
    if (!window.confirm(`Đổi vai trò của ${u.username} từ “${ROLE_LABEL[from]}” sang “${ROLE_LABEL[to]}”?`)) return;
    try {
      await provider.updateUserRole(u.id, to, `Role changed to ${to} via admin portal`);
      setRoles((prev) => ({ ...prev, [u.id]: to }));
      setAudit((prev) => [{ at: new Date().toISOString(), username: u.username, from, to }, ...prev]);
      setNotice({ ok: true, text: `Đã đổi vai trò của ${u.username} thành ${ROLE_LABEL[to]}.` });
    } catch (err) {
      setNotice({ ok: false, text: err instanceof Error ? err.message : 'Không thể cập nhật vai trò.' });
    }
  };

  return (
    <div className="container">
      <PageNav parent="/" />
      <div className="page-head">
        <div>
          <h1>Quản lý người dùng</h1>
          <p className="subtitle">Cấp quyền giảng viên hoặc quản trị. Mọi thay đổi được ghi lại bên dưới.</p>
        </div>
      </div>
      {notice && <div className={`msg ${notice.ok ? 'msg-success' : 'msg-error'}`} role="status">{notice.text}</div>}

      <div className="toolbar">
        <label className="search">
          <Search />
          <span className="sr-only">Tìm người dùng</span>
          <input type="search" value={q} onChange={(e) => setQ(e.target.value)} placeholder="Tìm theo tên, tên đăng nhập hoặc MSSV…" />
        </label>
        <select value={filter} onChange={(e) => setFilter(e.target.value as '' | Tier)} aria-label="Vai trò">
          <option value="">Mọi vai trò</option>
          {TIERS.map((t) => <option key={t} value={t}>{ROLE_LABEL[t]}</option>)}
        </select>
      </div>

      <div className="table-card">
        <div className="table-scroll">
          <table className="table">
            <thead><tr><th>Người dùng</th><th className="hide-sm">MSSV</th><th className="hide-sm">Đơn vị</th><th>Vai trò</th></tr></thead>
            <tbody>
              {users.map((u) => (
                <tr key={u.id}>
                  <td><div className="user-cell"><Avatar name={u.full_name} /><div>{u.full_name}<div className="muted small">@{u.username}</div></div></div></td>
                  <td className="hide-sm mono">{u.student_code ?? '–'}</td>
                  <td className="hide-sm muted small">{u.organization}</td>
                  <td style={{ width: 170 }}>
                    <select value={tierOf(u)} onChange={(e) => change(u, e.target.value as Tier)} aria-label={`Vai trò của ${u.username}`}>
                      {TIERS.map((t) => <option key={t} value={t}>{ROLE_LABEL[t]}</option>)}
                    </select>
                  </td>
                </tr>
              ))}
              {users.length === 0 && <tr className="empty-row"><td colSpan={4}>Không có người dùng nào khớp.</td></tr>}
            </tbody>
          </table>
        </div>
      </div>

      <h2>Nhật ký thay đổi vai trò</h2>
      <div className="table-card">
        <table className="table">
          <thead><tr><th>Thời gian</th><th>Người dùng</th><th>Thay đổi</th></tr></thead>
          <tbody>
            {audit.map((a, i) => (
              <tr key={i}>
                <td className="muted nowrap">{formatDateTimeSec(a.at)}</td>
                <td className="mono">{a.username}</td>
                <td>{ROLE_LABEL[a.from]} → <strong>{ROLE_LABEL[a.to]}</strong></td>
              </tr>
            ))}
            {audit.length === 0 && <tr className="empty-row"><td colSpan={3}>Chưa có thay đổi nào.</td></tr>}
          </tbody>
        </table>
      </div>
    </div>
  );
}
