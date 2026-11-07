'use client';

import * as React from 'react';
import { UserRole } from '@/types/fulgor';
import { getStoredUserRole, setStoredUserRole } from '@/services/auth-role';
import { Shield, ChevronDown, Check, User, GraduationCap, ShieldAlert } from 'lucide-react';
import { cn } from '@/lib/utils';

export function RolePreviewSwitcher() {
  const [currentRole, setCurrentRole] = React.useState<UserRole>('admin');
  const [isOpen, setIsOpen] = React.useState(false);
  const dropdownRef = React.useRef<HTMLDivElement>(null);

  React.useEffect(() => {
    setCurrentRole(getStoredUserRole());

    const handleRoleChange = (e: Event) => {
      const customEvent = e as CustomEvent<UserRole>;
      if (customEvent.detail) {
        setCurrentRole(customEvent.detail);
      }
    };

    window.addEventListener('auth-role-changed', handleRoleChange);
    return () => window.removeEventListener('auth-role-changed', handleRoleChange);
  }, []);

  // Close dropdown on outside click
  React.useEffect(() => {
    const handleOutsideClick = (event: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(event.target as Node)) {
        setIsOpen(false);
      }
    };
    document.addEventListener('mousedown', handleOutsideClick);
    return () => document.removeEventListener('mousedown', handleOutsideClick);
  }, []);

  const roles: Array<{
    id: UserRole;
    label: string;
    sublabel: string;
    icon: React.ComponentType<{ className?: string }>;
    badgeColor: string;
  }> = [
    {
      id: 'member',
      label: 'Member',
      sublabel: 'Student / Contestant',
      icon: User,
      badgeColor: 'text-zinc-600 dark:text-zinc-400 bg-zinc-100 dark:bg-zinc-800 border-zinc-200 dark:border-white/10',
    },
    {
      id: 'subadmin',
      label: 'Subadmin',
      sublabel: 'Instructor / Host',
      icon: GraduationCap,
      badgeColor: 'text-blue-700 dark:text-blue-400 bg-blue-50 dark:bg-blue-950/50 border-blue-200 dark:border-blue-900',
    },
    {
      id: 'admin',
      label: 'Admin',
      sublabel: 'System Root Admin',
      icon: ShieldAlert,
      badgeColor: 'text-amber-700 dark:text-amber-400 bg-amber-50 dark:bg-amber-950/50 border-amber-200 dark:border-amber-900',
    },
  ];

  const activeConfig = roles.find((r) => r.id === currentRole) ?? roles[2];
  const ActiveIcon = activeConfig.icon;

  const handleSelectRole = (role: UserRole) => {
    setStoredUserRole(role);
    setCurrentRole(role);
    setIsOpen(false);
  };

  return (
    <div className="relative inline-block text-left" ref={dropdownRef}>
      <button
        type="button"
        onClick={() => setIsOpen(!isOpen)}
        className={cn(
          'inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md text-xs font-mono font-medium border transition-all cursor-pointer shadow-xs select-none',
          activeConfig.badgeColor
        )}
        title="Quick Role Preview Switcher for testing RBAC permissions"
      >
        <ActiveIcon className="h-3 w-3 shrink-0" />
        <span className="hidden sm:inline text-zinc-500 dark:text-zinc-400">View as:</span>
        <span className="font-bold">{activeConfig.label}</span>
        <ChevronDown className={cn('h-3 w-3 opacity-60 transition-transform duration-150', isOpen && 'rotate-180')} />
      </button>

      {isOpen && (
        <div className="absolute right-0 mt-1.5 w-56 rounded-lg border border-zinc-200 dark:border-white/10 bg-white dark:bg-zinc-900 shadow-xl z-50 py-1 font-mono text-xs animate-in fade-in-50 zoom-in-95">
          <div className="px-3 py-1.5 border-b border-zinc-100 dark:border-white/5 text-[10px] text-zinc-400 uppercase tracking-wider font-semibold">
            Simulate RBAC Role
          </div>
          {roles.map((r) => {
            const Icon = r.icon;
            const isSelected = r.id === currentRole;
            return (
              <button
                key={r.id}
                type="button"
                onClick={() => handleSelectRole(r.id)}
                className={cn(
                  'w-full text-left px-3 py-2 flex items-center justify-between hover:bg-zinc-50 dark:hover:bg-zinc-800/60 transition-colors cursor-pointer',
                  isSelected && 'bg-blue-50/50 dark:bg-zinc-800/40 font-bold'
                )}
              >
                <div className="flex items-center gap-2">
                  <Icon className="h-3.5 w-3.5 text-zinc-500 dark:text-zinc-400" />
                  <div>
                    <div className="text-zinc-900 dark:text-zinc-100">{r.label}</div>
                    <div className="text-[10px] text-zinc-500 font-sans">{r.sublabel}</div>
                  </div>
                </div>
                {isSelected && <Check className="h-3.5 w-3.5 text-[#005baa] dark:text-amber-400 shrink-0" />}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
