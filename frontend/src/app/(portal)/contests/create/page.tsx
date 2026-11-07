'use client';

import * as React from 'react';
import { useRouter } from 'next/navigation';
import Link from 'next/link';
import { getDataProvider } from '@/services/data-provider';
import { mockProblems } from '@/fixtures/problems.fixture';
import { SqlDialect, ScoringRule, CreateContestInput } from '@/types/fulgor';
import { Button } from '@/components/ui/button';
import { Badge } from '@/components/ui/badge';
import { Trophy, PlusCircle, ArrowLeft, Check, Clock, Database, Sparkles, Send } from 'lucide-react';

export default function CreateContestPage() {
  const router = useRouter();
  const provider = getDataProvider();

  // Form State
  const [title, setTitle] = React.useState('Kỳ thi Thực hành SQL HK1-2026');
  const [slug, setSlug] = React.useState('ky-thi-thuc-hanh-sql-hk1-2026');
  const [description, setDescription] = React.useState(
    'Kỳ thi thực hành trực tuyến dành cho sinh viên ngành Hệ thống thông tin và Khoa học máy tính UIT.'
  );
  const [ruleType, setRuleType] = React.useState<ScoringRule>('icpc');
  const [penaltyMinutes, setPenaltyMinutes] = React.useState(20);
  const [allowedDialects, setAllowedDialects] = React.useState<SqlDialect[]>([
    'mssql',
    'postgres',
    'mysql',
    'sqlite',
  ]);
  const [isFreezeEnabled, setIsFreezeEnabled] = React.useState(true);
  const [selectedProblemIds, setSelectedProblemIds] = React.useState<number[]>([1, 2, 3, 4]);
  const [isSubmitting, setIsSubmitting] = React.useState(false);
  const [successMsg, setSuccessMsg] = React.useState('');

  const toggleDialect = (d: SqlDialect) => {
    if (allowedDialects.includes(d)) {
      if (allowedDialects.length > 1) {
        setAllowedDialects(allowedDialects.filter((item) => item !== d));
      }
    } else {
      setAllowedDialects([...allowedDialects, d]);
    }
  };

  const toggleProblem = (id: number) => {
    if (selectedProblemIds.includes(id)) {
      if (selectedProblemIds.length > 1) {
        setSelectedProblemIds(selectedProblemIds.filter((item) => item !== id));
      }
    } else {
      setSelectedProblemIds([...selectedProblemIds, id]);
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim() || !slug.trim()) return;

    setIsSubmitting(true);
    try {
      const now = new Date();
      const startTime = new Date(now.getTime() + 10 * 60000).toISOString();
      const endTime = new Date(now.getTime() + 190 * 60000).toISOString();
      const freezeTime = isFreezeEnabled
        ? new Date(now.getTime() + 160 * 60000).toISOString()
        : undefined;

      const input: CreateContestInput = {
        title,
        slug,
        description_md: description,
        rule_type: ruleType,
        allowed_dialects: allowedDialects,
        start_time: startTime,
        end_time: endTime,
        freeze_time: freezeTime,
        penalty_minutes: penaltyMinutes,
        problem_ids: selectedProblemIds,
      };

      const result = await provider.createContest(input);
      setSuccessMsg('Kỳ thi đã được khởi tạo thành công! Đang chuyển hướng...');
      setTimeout(() => {
        router.push(`/contests/${result.slug}`);
      }, 1000);
    } catch (err) {
      console.error('Failed to create contest', err);
    } finally {
      setIsSubmitting(false);
    }
  };

  return (
    <div className="w-full space-y-6 font-sans">
      {/* Top Breadcrumb */}
      <div className="flex items-center gap-2 text-xs font-mono text-zinc-500">
        <Link href="/contests" className="hover:text-zinc-900 dark:hover:text-zinc-100 flex items-center gap-1">
          <ArrowLeft className="h-3.5 w-3.5" />
          Contests
        </Link>
        <span>/</span>
        <span className="text-zinc-900 dark:text-zinc-300 font-semibold">Host a Contest</span>
      </div>

      {/* Heading */}
      <div className="space-y-1">
        <h1 className="text-2xl font-bold tracking-tight text-zinc-900 dark:text-zinc-50 font-mono flex items-center gap-2">
          <PlusCircle className="h-6 w-6 text-[#005baa] dark:text-amber-400" />
          Host & Configure Contest (Subadmin Portal)
        </h1>
        <p className="text-xs text-zinc-500 dark:text-zinc-400 font-sans">
          Organize academic lab practicals, midterm examinations, and competitive ICPC/IOI SQL tournaments across the full 1600px widescreen layout.
        </p>
      </div>

      {successMsg && (
        <div className="p-4 rounded-xl bg-emerald-500/10 border border-emerald-500/30 text-emerald-600 dark:text-emerald-400 font-mono text-xs font-bold flex items-center gap-2">
          <Check className="h-4 w-4" />
          {successMsg}
        </div>
      )}

      {/* Main 2-Column Widescreen Grid (7 Cols / 5 Cols) */}
      <form onSubmit={handleSubmit}>
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
          {/* Left Column (7 cols): General Info & Problem Selection */}
          <div className="lg:col-span-7 space-y-6">
            {/* 1. General Info Card */}
            <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 space-y-4 shadow-sm">
              <h2 className="text-sm font-bold text-zinc-900 dark:text-zinc-100 font-mono flex items-center gap-2">
                <Trophy className="h-4 w-4 text-amber-500" />
                1. General Contest Information
              </h2>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                <div className="space-y-1.5">
                  <label className="text-xs font-mono text-zinc-700 dark:text-zinc-300 font-semibold block">
                    Contest Title *
                  </label>
                  <input
                    type="text"
                    required
                    value={title}
                    onChange={(e) => setTitle(e.target.value)}
                    placeholder="e.g. IT004 Database Midterm Exam"
                    className="w-full rounded-md border border-zinc-200 dark:border-white/[0.08] bg-zinc-50 dark:bg-zinc-950 px-3 py-1.5 text-xs text-zinc-900 dark:text-zinc-200 focus:outline-none focus:border-[#005baa] dark:focus:border-amber-500/50 font-mono"
                  />
                </div>

                <div className="space-y-1.5">
                  <label className="text-xs font-mono text-zinc-700 dark:text-zinc-300 font-semibold block">
                    URL Slug Identifier *
                  </label>
                  <input
                    type="text"
                    required
                    value={slug}
                    onChange={(e) => setSlug(e.target.value)}
                    placeholder="e.g. it004-midterm-2026"
                    className="w-full rounded-md border border-zinc-200 dark:border-white/[0.08] bg-zinc-50 dark:bg-zinc-950 px-3 py-1.5 text-xs text-zinc-900 dark:text-zinc-200 focus:outline-none focus:border-[#005baa] dark:focus:border-amber-500/50 font-mono"
                  />
                </div>
              </div>

              <div className="space-y-1.5">
                <label className="text-xs font-mono text-zinc-700 dark:text-zinc-300 font-semibold block">
                  Description & Student Instructions
                </label>
                <textarea
                  rows={3}
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder="Instructions, allowed materials, and notes for student participants..."
                  className="w-full rounded-md border border-zinc-200 dark:border-white/[0.08] bg-zinc-50 dark:bg-zinc-950 p-3 text-xs text-zinc-900 dark:text-zinc-200 focus:outline-none focus:border-[#005baa] dark:focus:border-amber-500/50 font-sans"
                />
              </div>
            </div>

            {/* 2. Problem Bank Selection */}
            <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 space-y-4 shadow-sm">
              <div className="flex items-center justify-between pb-2 border-b border-zinc-100 dark:border-white/[0.06]">
                <h2 className="text-sm font-bold text-zinc-900 dark:text-zinc-100 font-mono flex items-center gap-2">
                  <Database className="h-4 w-4 text-emerald-500" />
                  2. Problem Selection from Problem Bank
                </h2>
                <span className="text-xs font-mono text-zinc-500">
                  Selected: <strong className="text-amber-500">{selectedProblemIds.length}</strong> challenges
                </span>
              </div>

              <div className="space-y-2 divide-y divide-zinc-100 dark:divide-white/[0.04]">
                {mockProblems.map((p) => {
                  const isSelected = selectedProblemIds.includes(p.id);
                  return (
                    <div
                      key={p.id}
                      onClick={() => toggleProblem(p.id)}
                      className={`p-3 rounded-lg flex items-center justify-between gap-4 cursor-pointer transition-all ${
                        isSelected
                          ? 'bg-blue-50/60 dark:bg-zinc-800/60 border border-blue-200/80 dark:border-white/10'
                          : 'hover:bg-zinc-50 dark:hover:bg-zinc-800/30'
                      }`}
                    >
                      <div className="flex items-center gap-3">
                        <input
                          type="checkbox"
                          checked={isSelected}
                          onChange={() => {}}
                          className="rounded border-zinc-300 text-blue-600 focus:ring-blue-500 h-4 w-4"
                        />
                        <div>
                          <div className="flex items-center gap-2">
                            <span className="font-mono text-xs font-bold text-amber-500">
                              {p.code}
                            </span>
                            <span className="font-semibold text-xs text-zinc-900 dark:text-zinc-100">
                              {p.title}
                            </span>
                          </div>
                          <span className="text-[10px] text-zinc-500 font-mono">
                            Schema: {p.environment_slug} • Limit: {p.time_limit_ms}ms
                          </span>
                        </div>
                      </div>

                      <Badge
                        variant={
                          p.difficulty === 'easy'
                            ? 'success'
                            : p.difficulty === 'medium'
                            ? 'warning'
                            : 'danger'
                        }
                        className="capitalize font-mono text-[10px] py-0 px-2"
                      >
                        {p.difficulty}
                      </Badge>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>

          {/* Right Column (5 cols sticky): Rules, Timing, Dialects & Publish Summary */}
          <div className="lg:col-span-5 space-y-6 lg:sticky lg:top-20">
            {/* Rules & Timing Card */}
            <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 space-y-4 shadow-sm">
              <h2 className="text-sm font-bold text-zinc-900 dark:text-zinc-100 font-mono flex items-center gap-2">
                <Clock className="h-4 w-4 text-blue-500" />
                3. Rules & Freeze Settings
              </h2>

              <div className="space-y-3.5">
                <div className="space-y-1.5">
                  <label className="text-xs font-mono text-zinc-700 dark:text-zinc-300 font-semibold block">
                    Scoring Rule Format
                  </label>
                  <select
                    value={ruleType}
                    onChange={(e) => setRuleType(e.target.value as ScoringRule)}
                    className="w-full h-8 rounded-md border border-zinc-200 dark:border-white/[0.08] bg-zinc-50 dark:bg-zinc-950 px-2.5 text-xs text-zinc-900 dark:text-zinc-200 font-mono cursor-pointer"
                  >
                    <option value="icpc">ICPC (Binary AC + Time Penalty)</option>
                    <option value="ioi">IOI (Partial Testcase Scores)</option>
                  </select>
                </div>

                <div className="space-y-1.5">
                  <label className="text-xs font-mono text-zinc-700 dark:text-zinc-300 font-semibold block">
                    Penalty per Rejected Try (min)
                  </label>
                  <input
                    type="number"
                    min={0}
                    max={60}
                    value={penaltyMinutes}
                    onChange={(e) => setPenaltyMinutes(Number(e.target.value))}
                    className="w-full rounded-md border border-zinc-200 dark:border-white/[0.08] bg-zinc-50 dark:bg-zinc-950 px-3 py-1.5 text-xs text-zinc-900 dark:text-zinc-200 font-mono"
                  />
                </div>

                <div className="space-y-1.5 pt-1">
                  <label className="text-xs font-mono text-zinc-700 dark:text-zinc-300 font-semibold block">
                    Scoreboard Freeze
                  </label>
                  <label className="flex items-center gap-2 text-xs font-mono text-zinc-600 dark:text-zinc-300 cursor-pointer p-2 rounded-md bg-zinc-50 dark:bg-zinc-950 border border-zinc-200 dark:border-white/[0.06]">
                    <input
                      type="checkbox"
                      checked={isFreezeEnabled}
                      onChange={(e) => setIsFreezeEnabled(e.target.checked)}
                      className="rounded border-zinc-300 text-blue-600 focus:ring-blue-500 h-4 w-4 cursor-pointer"
                    />
                    <span>Freeze 30 minutes before end</span>
                  </label>
                </div>
              </div>

              {/* Permitted Dialects */}
              <div className="space-y-2 pt-2 border-t border-zinc-100 dark:border-white/[0.06]">
                <label className="text-xs font-mono text-zinc-700 dark:text-zinc-300 font-semibold block">
                  Permitted SQL Dialects
                </label>
                <div className="grid grid-cols-2 gap-2">
                  {[
                    { id: 'mssql', label: 'T-SQL (SQL Server)' },
                    { id: 'postgres', label: 'PostgreSQL' },
                    { id: 'mysql', label: 'MySQL 8.4' },
                    { id: 'sqlite', label: 'SQLite 3' },
                  ].map((d) => (
                    <label
                      key={d.id}
                      className="flex items-center gap-2 text-xs font-mono text-zinc-700 dark:text-zinc-300 cursor-pointer bg-zinc-50 dark:bg-zinc-950 p-2 rounded-md border border-zinc-200 dark:border-white/[0.06]"
                    >
                      <input
                        type="checkbox"
                        checked={allowedDialects.includes(d.id as SqlDialect)}
                        onChange={() => toggleDialect(d.id as SqlDialect)}
                        className="rounded border-zinc-300 text-blue-600 focus:ring-blue-500 h-4 w-4"
                      />
                      <span className="truncate">{d.label}</span>
                    </label>
                  ))}
                </div>
              </div>
            </div>

            {/* Publish Actions Summary Card */}
            <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 space-y-4 shadow-sm">
              <div className="space-y-1 text-xs font-mono text-zinc-500">
                <div className="flex justify-between">
                  <span>Problems:</span>
                  <span className="text-zinc-900 dark:text-zinc-100 font-bold">{selectedProblemIds.length}</span>
                </div>
                <div className="flex justify-between">
                  <span>Scoring:</span>
                  <span className="text-zinc-900 dark:text-zinc-100 font-bold uppercase">{ruleType}</span>
                </div>
                <div className="flex justify-between">
                  <span>Dialects:</span>
                  <span className="text-zinc-900 dark:text-zinc-100 font-bold">{allowedDialects.length} selected</span>
                </div>
              </div>

              <div className="flex items-center gap-3 pt-2 border-t border-zinc-100 dark:border-white/[0.06]">
                <Link href="/contests" className="flex-1">
                  <Button variant="outline" type="button" className="w-full text-xs font-mono h-9">
                    Cancel
                  </Button>
                </Link>
                <Button
                  type="submit"
                  disabled={isSubmitting}
                  className="flex-1 text-xs font-mono font-bold bg-[#005baa] hover:bg-[#0047b3] dark:bg-amber-500 dark:hover:bg-amber-400 text-white dark:text-black h-9 cursor-pointer gap-1.5 shadow-xs"
                >
                  <Send className="h-3.5 w-3.5" />
                  <span>{isSubmitting ? 'Publishing...' : 'Publish Contest'}</span>
                </Button>
              </div>
            </div>
          </div>
        </div>
      </form>
    </div>
  );
}
