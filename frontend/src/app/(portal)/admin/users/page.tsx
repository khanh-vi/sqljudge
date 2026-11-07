'use client';

import * as React from 'react';
import Link from 'next/link';
import { UserProfile, UserRole } from '@/types/fulgor';
import { mockUsers } from '@/fixtures/users.fixture';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { getStoredUserRole } from '@/services/auth-role';
import {
  ShieldAlert,
  Search,
  User,
  GraduationCap,
  Shield,
  ArrowRight,
  CheckCircle2,
  AlertTriangle,
  History,
} from 'lucide-react';

interface RoleAuditItem {
  id: number;
  username: string;
  previousRole: UserRole;
  newRole: UserRole;
  changedAt: string;
  reason: string;
}

export default function AdminUsersPage() {
  const [users, setUsers] = React.useState<UserProfile[]>(() => {
    // Standardize mock user roles to 3-tier: member, subadmin, admin
    return mockUsers.map((u) => {
      let role: UserRole = 'member';
      if (u.role === 'admin') role = 'admin';
      else if (u.role === 'instructor') role = 'subadmin';
      return { ...u, role };
    });
  });

  const [search, setSearch] = React.useState('');
  const [selectedRole, setSelectedRole] = React.useState<string>('all');
  const [currentViewerRole, setCurrentViewerRole] = React.useState<UserRole>('admin');
  const [auditLogs, setAuditLogs] = React.useState<RoleAuditItem[]>([
    {
      id: 1,
      username: 'instructor_khanhvi',
      previousRole: 'member',
      newRole: 'subadmin',
      changedAt: '2026-11-07 08:30:12',
      reason: 'Assigned as Course Instructor for IT004',
    },
  ]);
  const [toastMessage, setToastMessage] = React.useState<string | null>(null);

  React.useEffect(() => {
    setCurrentViewerRole(getStoredUserRole());
    const handleRole = (e: Event) => {
      const customEvent = e as CustomEvent<UserRole>;
      if (customEvent.detail) setCurrentViewerRole(customEvent.detail);
    };
    window.addEventListener('auth-role-changed', handleRole);
    return () => window.removeEventListener('auth-role-changed', handleRole);
  }, []);

  const filteredUsers = React.useMemo(() => {
    return users.filter((u) => {
      if (selectedRole !== 'all' && u.role !== selectedRole) {
        return false;
      }
      if (search.trim()) {
        const q = search.toLowerCase();
        return (
          u.username.toLowerCase().includes(q) ||
          u.full_name.toLowerCase().includes(q) ||
          u.student_code?.toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [users, search, selectedRole]);

  const handleUpdateRole = (userId: number, newRole: UserRole) => {
    setUsers((prev) =>
      prev.map((u) => {
        if (u.id === userId) {
          const oldRole = u.role;
          const newLog: RoleAuditItem = {
            id: Date.now(),
            username: u.username,
            previousRole: oldRole,
            newRole,
            changedAt: new Date().toISOString().replace('T', ' ').substring(0, 19),
            reason: `Role updated via Admin Role Management Console`,
          };
          setAuditLogs((logs) => [newLog, ...logs]);
          setToastMessage(`Updated ${u.username} from ${oldRole} to ${newRole}`);
          setTimeout(() => setToastMessage(null), 4000);
          return { ...u, role: newRole };
        }
        return u;
      })
    );
  };

  if (currentViewerRole !== 'admin') {
    return (
      <div className="max-w-xl mx-auto my-12 p-6 rounded-xl border border-amber-300 dark:border-amber-500/30 bg-amber-50 dark:bg-amber-950/20 font-mono text-center space-y-3">
        <div className="inline-flex p-3 rounded-full bg-amber-500/10 text-amber-600 dark:text-amber-400">
          <AlertTriangle className="h-6 w-6" />
        </div>
        <h2 className="text-base font-bold text-zinc-900 dark:text-zinc-100">
          403 Forbidden — Admin Privileges Required
        </h2>
        <p className="text-xs text-zinc-600 dark:text-zinc-400 font-sans">
          You are currently viewing as <strong>{currentViewerRole}</strong>. Use the Role Switcher in the top navbar to switch to <strong>Admin</strong> to manage platform user roles.
        </p>
      </div>
    );
  }

  return (
    <div className="space-y-6 font-sans">
      {/* Header */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-2 border-b border-zinc-200/80 dark:border-white/[0.07]">
        <div className="space-y-0.5">
          <div className="flex items-center gap-2">
            <span className="p-1 rounded bg-amber-500/10 text-amber-600 dark:text-amber-400 border border-amber-500/20">
              <ShieldAlert className="h-4 w-4" />
            </span>
            <h1 className="text-xl font-bold tracking-tight text-zinc-900 dark:text-zinc-100 font-mono">
              Admin Role Management
            </h1>
          </div>
          <p className="text-xs text-zinc-500 dark:text-zinc-400 font-sans">
            Promote platform members to subadmin instructors with 1 click. Immutable audit logging enforced.
          </p>
        </div>

        <Link href="/users">
          <Button variant="outline" size="sm" className="font-mono text-xs border-zinc-200 dark:border-white/10 gap-1.5">
            <span>Back to Members</span>
            <ArrowRight className="h-3.5 w-3.5" />
          </Button>
        </Link>
      </div>

      {/* Toast Alert */}
      {toastMessage && (
        <div className="p-3 rounded-lg bg-emerald-50 dark:bg-emerald-950/40 border border-emerald-300 dark:border-emerald-800 text-xs font-mono text-emerald-800 dark:text-emerald-300 flex items-center gap-2 animate-in fade-in-50">
          <CheckCircle2 className="h-4 w-4 text-emerald-500 shrink-0" />
          <span>{toastMessage}</span>
        </div>
      )}

      {/* Filters */}
      <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3 p-2.5 rounded-lg border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm shadow-xs">
        <div className="relative flex-1 max-w-md">
          <Search className="absolute left-3 top-2 h-3.5 w-3.5 text-zinc-400" />
          <input
            type="text"
            placeholder="Search handle, name, or MSSV..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            className="w-full rounded-md border border-zinc-200 dark:border-white/10 bg-zinc-50 dark:bg-zinc-950/60 pl-9 pr-3 py-1 text-xs text-zinc-900 dark:text-zinc-200 placeholder-zinc-400 font-mono focus:outline-none focus:border-[#005baa]"
          />
        </div>

        <div className="flex items-center gap-1.5 font-mono text-xs">
          {['all', 'member', 'subadmin', 'admin'].map((r) => (
            <button
              key={r}
              type="button"
              onClick={() => setSelectedRole(r)}
              className={`px-2.5 py-1 rounded text-xs transition-colors cursor-pointer capitalize ${
                selectedRole === r
                  ? 'bg-zinc-900 text-white dark:bg-zinc-100 dark:text-zinc-900 font-bold'
                  : 'text-zinc-600 dark:text-zinc-400 hover:bg-zinc-100 dark:hover:bg-zinc-800'
              }`}
            >
              {r}
            </button>
          ))}
        </div>
      </div>

      {/* User Management Table */}
      <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm overflow-hidden shadow-xl">
        <div className="overflow-x-auto">
          <table className="w-full text-left border-collapse text-xs font-mono">
            <thead>
              <tr className="bg-zinc-50 dark:bg-zinc-950/60 border-b border-zinc-200 dark:border-white/[0.08] text-zinc-500 uppercase text-[11px]">
                <th className="p-3">User</th>
                <th className="p-3">Student Code</th>
                <th className="p-3">Organization</th>
                <th className="p-3 text-center">Current Role</th>
                <th className="p-3 text-right">RBAC Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-zinc-200/60 dark:divide-white/[0.04]">
              {filteredUsers.map((u) => {
                const isMember = u.role === 'member';
                const isSubadmin = u.role === 'subadmin';
                const isAdmin = u.role === 'admin';

                return (
                  <tr key={u.id} className="hover:bg-zinc-50 dark:hover:bg-zinc-800/30 transition-colors">
                    <td className="p-3">
                      <div className="flex items-center gap-2">
                        <div className="h-7 w-7 rounded bg-zinc-100 dark:bg-zinc-800 border border-zinc-200 dark:border-white/10 flex items-center justify-center font-bold text-xs shrink-0">
                          {u.username.slice(0, 2).toUpperCase()}
                        </div>
                        <div>
                          <div className="font-bold text-zinc-900 dark:text-zinc-100">{u.username}</div>
                          <div className="text-[10px] text-zinc-500 font-sans">{u.full_name}</div>
                        </div>
                      </div>
                    </td>
                    <td className="p-3 text-zinc-600 dark:text-zinc-400">
                      {u.student_code || '—'}
                    </td>
                    <td className="p-3 text-zinc-600 dark:text-zinc-400 font-sans truncate max-w-[200px]">
                      {u.organization}
                    </td>
                    <td className="p-3 text-center">
                      <Badge
                        variant="outline"
                        className={
                          isAdmin
                            ? 'bg-amber-500/10 text-amber-700 dark:text-amber-400 border-amber-500/20'
                            : isSubadmin
                            ? 'bg-blue-500/10 text-blue-700 dark:text-blue-400 border-blue-500/20'
                            : 'bg-zinc-100 dark:bg-zinc-800 text-zinc-600 dark:text-zinc-400 border-zinc-200 dark:border-white/10'
                        }
                      >
                        {u.role.toUpperCase()}
                      </Badge>
                    </td>
                    <td className="p-3 text-right">
                      {isAdmin ? (
                        <span className="text-[10px] text-zinc-400 uppercase tracking-wider font-semibold">Root Protected</span>
                      ) : isMember ? (
                        <Button
                          size="sm"
                          onClick={() => handleUpdateRole(u.id, 'subadmin')}
                          className="h-7 text-xs font-mono bg-blue-600 hover:bg-blue-500 text-white font-bold gap-1 cursor-pointer"
                        >
                          <GraduationCap className="h-3 w-3" />
                          <span>Promote to Subadmin</span>
                        </Button>
                      ) : (
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => handleUpdateRole(u.id, 'member')}
                          className="h-7 text-xs font-mono border-rose-300 dark:border-rose-900/50 text-rose-600 dark:text-rose-400 hover:bg-rose-50 dark:hover:bg-rose-950/30 gap-1 cursor-pointer"
                        >
                          <User className="h-3 w-3" />
                          <span>Demote to Member</span>
                        </Button>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>

      {/* Role Audit Trail */}
      <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 p-5 shadow-sm space-y-3 font-mono">
        <div className="flex items-center gap-2 text-sm font-bold text-zinc-900 dark:text-zinc-100">
          <History className="h-4 w-4 text-zinc-500" />
          <span>Role Modification Audit Trail (`role_audit_logs`)</span>
        </div>
        <div className="divide-y divide-zinc-100 dark:divide-white/[0.04] text-xs">
          {auditLogs.map((log) => (
            <div key={log.id} className="py-2.5 flex flex-col sm:flex-row sm:items-center justify-between gap-1">
              <div>
                <span className="font-bold text-zinc-900 dark:text-zinc-100">{log.username}</span>
                <span className="text-zinc-500 mx-2">changed from</span>
                <Badge variant="outline" className="text-[10px] uppercase">{log.previousRole}</Badge>
                <span className="text-zinc-500 mx-1.5">→</span>
                <Badge variant="outline" className="text-[10px] uppercase font-bold text-blue-600 dark:text-blue-400 border-blue-500/30">
                  {log.newRole}
                </Badge>
                <span className="text-zinc-400 text-[11px] ml-2 italic">({log.reason})</span>
              </div>
              <span className="text-[11px] text-zinc-400 shrink-0">{log.changedAt}</span>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
