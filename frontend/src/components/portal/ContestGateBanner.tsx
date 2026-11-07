'use client';

import * as React from 'react';
import { Button } from '@/components/ui/button';
import { Lock, Unlock, ShieldCheck, CheckCircle2 } from 'lucide-react';
import { sleep } from '@/lib/utils';
import { getStoredUserRole, isContestJoinedLocally, markContestJoinedLocally } from '@/services/auth-role';
import { UserRole } from '@/types/fulgor';

interface ContestGateBannerProps {
  contestSlug: string;
  contestTitle: string;
  onJoined?: () => void;
}

export function ContestGateBanner({ contestSlug, contestTitle, onJoined }: ContestGateBannerProps) {
  const [role, setRole] = React.useState<UserRole>('admin');
  const [isJoined, setIsJoined] = React.useState(false);
  const [isJoining, setIsJoining] = React.useState(false);

  React.useEffect(() => {
    setRole(getStoredUserRole());
    setIsJoined(isContestJoinedLocally(contestSlug));

    const handleRoleChange = (e: Event) => {
      const customEvent = e as CustomEvent<UserRole>;
      if (customEvent.detail) {
        setRole(customEvent.detail);
      }
    };

    const handleJoined = (e: Event) => {
      const customEvent = e as CustomEvent<string>;
      if (customEvent.detail === contestSlug) {
        setIsJoined(true);
      }
    };

    window.addEventListener('auth-role-changed', handleRoleChange);
    window.addEventListener('contest-joined', handleJoined);
    return () => {
      window.removeEventListener('auth-role-changed', handleRoleChange);
      window.removeEventListener('contest-joined', handleJoined);
    };
  }, [contestSlug]);

  const isPrivileged = role === 'subadmin' || role === 'admin';

  if (isPrivileged) {
    return (
      <div className="flex items-center justify-between p-3 rounded-lg border border-blue-200 dark:border-blue-900/50 bg-blue-50/70 dark:bg-blue-950/20 text-xs font-mono text-blue-800 dark:text-blue-300 shadow-xs">
        <div className="flex items-center gap-2">
          <ShieldCheck className="h-4 w-4 text-[#005baa] dark:text-blue-400 shrink-0" />
          <span>
            <strong className="font-bold uppercase tracking-wider">{role} Bypass Active:</strong> You have full unmasked access to all contest problems, submissions, and god-view standings.
          </span>
        </div>
      </div>
    );
  }

  if (isJoined) {
    return (
      <div className="flex items-center justify-between p-3 rounded-lg border border-emerald-200 dark:border-emerald-900/50 bg-emerald-50/70 dark:bg-emerald-950/20 text-xs font-mono text-emerald-800 dark:text-emerald-300 shadow-xs">
        <div className="flex items-center gap-2">
          <CheckCircle2 className="h-4 w-4 text-emerald-600 dark:text-emerald-400 shrink-0" />
          <span>
            <strong>Contest Registration Confirmed:</strong> You are an official contestant in <em>{contestTitle}</em>. Problems and live scoreboard unlocked.
          </span>
        </div>
      </div>
    );
  }

  const handleJoin = async () => {
    setIsJoining(true);
    await sleep(200);
    markContestJoinedLocally(contestSlug);
    setIsJoined(true);
    setIsJoining(false);
    onJoined?.();
  };

  return (
    <div className="rounded-xl border border-amber-300 dark:border-amber-500/30 bg-amber-50/80 dark:bg-amber-950/25 p-5 shadow-lg font-mono space-y-3">
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
        <div className="flex items-start gap-3">
          <div className="p-2 rounded-lg bg-amber-500/10 text-amber-600 dark:text-amber-400 border border-amber-500/20 shrink-0 mt-0.5">
            <Lock className="h-5 w-5" />
          </div>
          <div>
            <h3 className="text-sm font-bold text-amber-950 dark:text-amber-200">
              Contest Registration Required (Strict Gate)
            </h3>
            <p className="text-xs text-amber-800/80 dark:text-amber-300/80 font-sans mt-0.5">
              Under 3-tier RBAC rules, contestants with the <strong>Member</strong> role must register and join <em>{contestTitle}</em> before accessing problem statements or the live scoreboard.
            </p>
          </div>
        </div>

        <Button
          onClick={handleJoin}
          disabled={isJoining}
          className="bg-amber-600 hover:bg-amber-500 text-white font-bold font-mono text-xs h-9 px-4 shrink-0 shadow-sm gap-1.5 cursor-pointer"
        >
          <Unlock className="h-3.5 w-3.5" />
          <span>{isJoining ? 'Registering...' : 'Join Contest Now'}</span>
        </Button>
      </div>
    </div>
  );
}
