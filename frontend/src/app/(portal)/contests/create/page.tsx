'use client';

import * as React from 'react';
import { useRouter } from 'next/navigation';
import Link from 'next/link';
import { getDataProvider } from '@/services/data-provider';
import { mockProblems } from '@/fixtures/problems.fixture';
import { mockClassrooms } from '@/fixtures/classes.fixture';
import { SqlDialect, ScoringRule, CreateContestInput } from '@/types/fulgor';
import { Button } from '@/components/ui/button';
import { Badge } from '@/components/ui/badge';
import {
  Trophy,
  PlusCircle,
  ArrowLeft,
  Check,
  Clock,
  Database,
  Send,
  Lock,
  Globe,
  School,
  Snowflake,
  ShieldCheck,
  HelpCircle,
  Sliders,
  ChevronUp,
  ChevronDown,
  Sparkles,
  Info,
} from 'lucide-react';

export default function CreateContestPage() {
  const router = useRouter();
  const provider = getDataProvider();

  // Basic Information State
  const [title, setTitle] = React.useState('Kỳ thi Thực hành SQL HK1-2026');
  const [slug, setSlug] = React.useState('ky-thi-thuc-hanh-sql-hk1-2026');
  const [description, setDescription] = React.useState(
    'Kỳ thi thực hành trực tuyến dành cho sinh viên ngành Hệ thống thông tin và Khoa học máy tính UIT.'
  );

  // Scoring Rule & Penalty
  const [ruleType, setRuleType] = React.useState<ScoringRule>('icpc');
  const [penaltyMinutes, setPenaltyMinutes] = React.useState(20);

  // Scoreboard Freeze Options (Key Requirement)
  const [isFreezeEnabled, setIsFreezeEnabled] = React.useState(true);
  const [freezeMinutesBeforeEnd, setFreezeMinutesBeforeEnd] = React.useState(30);
  const [autoUnfreeze, setAutoUnfreeze] = React.useState(true);

  // Privacy & Access Control
  const [privacyMode, setPrivacyMode] = React.useState<'public' | 'password' | 'classroom'>('public');
  const [accessPassword, setAccessPassword] = React.useState('');
  const [selectedClassCode, setSelectedClassCode] = React.useState('IT004.O21.1');

  // Permitted Dialects
  const [allowedDialects, setAllowedDialects] = React.useState<SqlDialect[]>([
    'mssql',
    'postgres',
    'mysql',
    'sqlite',
  ]);

  // Anti-Cheating & Clarifications
  const [enablePlagiarismDetection, setEnablePlagiarismDetection] = React.useState(true);
  const [enableClarifications, setEnableClarifications] = React.useState(true);
  const [submissionCooldownSec, setSubmissionCooldownSec] = React.useState(10);

  // Problem Suite Selection & Customization (Labels & Points)
  const [selectedProblemIds, setSelectedProblemIds] = React.useState<number[]>([1, 2, 3, 4]);
  const [problemCustomizations, setProblemCustomizations] = React.useState<
    Record<number, { label: string; points: number }>
  >({
    1: { label: 'A', points: 100 },
    2: { label: 'B', points: 100 },
    3: { label: 'C', points: 100 },
    4: { label: 'D', points: 100 },
  });

  const [isSubmitting, setIsSubmitting] = React.useState(false);
  const [successMsg, setSuccessMsg] = React.useState('');

  // Auto-generate slug when title changes
  const handleTitleChange = (newTitle: string) => {
    setTitle(newTitle);
    const generatedSlug = newTitle
      .toLowerCase()
      .normalize('NFD')
      .replace(/[\u0300-\u036f]/g, '')
      .replace(/đ/g, 'd')
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/(^-|-$)+/g, '');
    setSlug(generatedSlug || 'new-contest');
  };

  // Quick Preset Templates (Codeforces / VNOI style)
  const applyPreset = (preset: 'icpc-standard' | 'ioi-lab' | 'speedrun') => {
    if (preset === 'icpc-standard') {
      setTitle('Fulgor National SQL Cup 2026 (ICPC Format)');
      setSlug('fulgor-national-sql-cup-2026-preset');
      setDescription('Giải thi đấu lập trình SQL sinh viên toàn quốc theo thể thức ICPC.');
      setRuleType('icpc');
      setPenaltyMinutes(20);
      setIsFreezeEnabled(true);
      setFreezeMinutesBeforeEnd(30);
      setAutoUnfreeze(true);
      setPrivacyMode('public');
    } else if (preset === 'ioi-lab') {
      setTitle('Kiểm tra Thực hành Cơ sở dữ liệu (IOI Scoring)');
      setSlug('kiem-tra-thuc-hanh-csdl-ioi');
      setDescription('Bài kiểm tra thực hành phòng máy tính điểm từng phần cho sinh viên.');
      setRuleType('ioi');
      setPenaltyMinutes(0);
      setIsFreezeEnabled(false);
      setPrivacyMode('classroom');
    } else if (preset === 'speedrun') {
      setTitle('SQL Speedrun Sprint 60m');
      setSlug('sql-speedrun-sprint-60m');
      setDescription('Thử thách giải nhanh 4 câu truy vấn tốc độ cao trong 60 phút.');
      setRuleType('icpc');
      setPenaltyMinutes(10);
      setIsFreezeEnabled(true);
      setFreezeMinutesBeforeEnd(15);
      setAutoUnfreeze(true);
      setPrivacyMode('public');
    }
  };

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
        const nextIds = selectedProblemIds.filter((item) => item !== id);
        setSelectedProblemIds(nextIds);
        // Re-index remaining labels
        const nextCustom: Record<number, { label: string; points: number }> = {};
        nextIds.forEach((pid, idx) => {
          nextCustom[pid] = {
            label: String.fromCharCode(65 + idx),
            points: problemCustomizations[pid]?.points || 100,
          };
        });
        setProblemCustomizations(nextCustom);
      }
    } else {
      const nextIds = [...selectedProblemIds, id];
      setSelectedProblemIds(nextIds);
      const nextCustom = { ...problemCustomizations };
      nextCustom[id] = {
        label: String.fromCharCode(65 + nextIds.length - 1),
        points: 100,
      };
      setProblemCustomizations(nextCustom);
    }
  };

  const updateProblemPoints = (id: number, points: number) => {
    setProblemCustomizations((prev) => ({
      ...prev,
      [id]: {
        label: prev[id]?.label || 'A',
        points: Math.max(10, points),
      },
    }));
  };

  const moveProblem = (index: number, direction: 'up' | 'down') => {
    const targetIndex = direction === 'up' ? index - 1 : index + 1;
    if (targetIndex < 0 || targetIndex >= selectedProblemIds.length) return;

    const copy = [...selectedProblemIds];
    const temp = copy[index];
    copy[index] = copy[targetIndex];
    copy[targetIndex] = temp;

    setSelectedProblemIds(copy);
    // Re-assign A, B, C labels in new order
    const nextCustom: Record<number, { label: string; points: number }> = {};
    copy.forEach((pid, idx) => {
      nextCustom[pid] = {
        label: String.fromCharCode(65 + idx),
        points: problemCustomizations[pid]?.points || 100,
      };
    });
    setProblemCustomizations(nextCustom);
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim() || !slug.trim()) return;

    setIsSubmitting(true);
    try {
      const now = new Date();
      const startTime = new Date(now.getTime() + 10 * 60000).toISOString();
      const durationMin = 180;
      const endTime = new Date(now.getTime() + (durationMin + 10) * 60000).toISOString();
      const freezeTime = isFreezeEnabled
        ? new Date(now.getTime() + (durationMin + 10 - freezeMinutesBeforeEnd) * 60000).toISOString()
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
        penalty_minutes: ruleType === 'icpc' ? penaltyMinutes : 0,
        problem_ids: selectedProblemIds,
        is_freeze_enabled: isFreezeEnabled,
        freeze_minutes_before_end: isFreezeEnabled ? freezeMinutesBeforeEnd : undefined,
        auto_unfreeze: autoUnfreeze,
        privacy_mode: privacyMode,
        access_password: privacyMode === 'password' ? accessPassword : undefined,
        class_code: privacyMode === 'classroom' ? selectedClassCode : undefined,
        enable_plagiarism_detection: enablePlagiarismDetection,
        enable_clarifications: enableClarifications,
        problem_customizations: problemCustomizations,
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
        <span className="text-zinc-900 dark:text-zinc-300 font-semibold">Subadmin Contest Management</span>
      </div>

      {/* Header Bar with Subadmin Identity */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 pb-2 border-b border-zinc-200/80 dark:border-white/[0.08]">
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <h1 className="text-xl font-bold tracking-tight text-zinc-900 dark:text-zinc-50 font-mono flex items-center gap-2">
              <PlusCircle className="h-5 w-5 text-[#005baa] dark:text-amber-400" />
              Tổ chức Kỳ thi (Subadmin Contest Setter)
            </h1>
            <span className="text-[10px] font-mono px-2 py-0.5 rounded-full bg-amber-500/10 text-amber-600 dark:text-amber-400 border border-amber-500/20 font-bold">
              Subadmin Role
            </span>
          </div>
          <p className="text-xs text-zinc-500 dark:text-zinc-400 font-sans">
            Thiết lập thể lệ thi đấu, cơ chế đóng băng bảng điểm, quyền truy cập phòng máy và chống gian lận.
          </p>
        </div>

        {/* Quick Presets (VNOI / Codeforces templates) */}
        <div className="flex items-center gap-1.5 shrink-0">
          <span className="text-xs font-mono text-zinc-400 mr-1 hidden md:inline">Mẫu có sẵn:</span>
          <button
            type="button"
            onClick={() => applyPreset('icpc-standard')}
            className="px-2.5 py-1 rounded-md text-[11px] font-mono border border-zinc-200 dark:border-white/10 hover:bg-zinc-100 dark:hover:bg-zinc-800 text-zinc-700 dark:text-zinc-300 transition-colors cursor-pointer"
          >
            ICPC Chuẩn
          </button>
          <button
            type="button"
            onClick={() => applyPreset('ioi-lab')}
            className="px-2.5 py-1 rounded-md text-[11px] font-mono border border-zinc-200 dark:border-white/10 hover:bg-zinc-100 dark:hover:bg-zinc-800 text-zinc-700 dark:text-zinc-300 transition-colors cursor-pointer"
          >
            Lab IOI Điểm từng phần
          </button>
          <button
            type="button"
            onClick={() => applyPreset('speedrun')}
            className="px-2.5 py-1 rounded-md text-[11px] font-mono border border-zinc-200 dark:border-white/10 hover:bg-zinc-100 dark:hover:bg-zinc-800 text-zinc-700 dark:text-zinc-300 transition-colors cursor-pointer hidden sm:inline"
          >
            Speedrun 60m
          </button>
        </div>
      </div>

      {successMsg && (
        <div className="p-4 rounded-xl bg-emerald-500/10 border border-emerald-500/30 text-emerald-600 dark:text-emerald-400 font-mono text-xs font-bold flex items-center gap-2">
          <Check className="h-4 w-4" />
          {successMsg}
        </div>
      )}

      {/* Main 2-Column Widescreen Form (7 Cols / 5 Cols) */}
      <form onSubmit={handleSubmit}>
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
          {/* ========================================================= */}
          {/* LEFT COLUMN (7 Cols): General Info & Problem Bank Picker  */}
          {/* ========================================================= */}
          <div className="lg:col-span-7 space-y-6">
            {/* 1. General Information Card */}
            <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 space-y-4 shadow-sm">
              <h2 className="text-sm font-bold text-zinc-900 dark:text-zinc-100 font-mono flex items-center gap-2">
                <Trophy className="h-4 w-4 text-amber-500" />
                1. Thông tin Kỳ thi
              </h2>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                <div className="space-y-1.5">
                  <label className="text-xs font-mono text-zinc-700 dark:text-zinc-300 font-semibold block">
                    Tên Kỳ thi / Bài thi *
                  </label>
                  <input
                    type="text"
                    required
                    value={title}
                    onChange={(e) => handleTitleChange(e.target.value)}
                    placeholder="VD: Kỳ thi Thực hành SQL HK1-2026"
                    className="w-full rounded-md border border-zinc-200 dark:border-white/[0.08] bg-zinc-50 dark:bg-zinc-950 px-3 py-1.5 text-xs text-zinc-900 dark:text-zinc-200 focus:outline-none focus:border-[#005baa] dark:focus:border-amber-500/50 font-mono"
                  />
                </div>

                <div className="space-y-1.5">
                  <label className="text-xs font-mono text-zinc-700 dark:text-zinc-300 font-semibold block">
                    Định danh URL Slug *
                  </label>
                  <input
                    type="text"
                    required
                    value={slug}
                    onChange={(e) => setSlug(e.target.value)}
                    placeholder="ky-thi-thuc-hanh-sql"
                    className="w-full rounded-md border border-zinc-200 dark:border-white/[0.08] bg-zinc-50 dark:bg-zinc-950 px-3 py-1.5 text-xs text-zinc-900 dark:text-zinc-200 focus:outline-none focus:border-[#005baa] dark:focus:border-amber-500/50 font-mono"
                  />
                </div>
              </div>

              <div className="space-y-1.5">
                <label className="text-xs font-mono text-zinc-700 dark:text-zinc-300 font-semibold block">
                  Mô tả & Hướng dẫn cho Thí sinh
                </label>
                <textarea
                  rows={3}
                  value={description}
                  onChange={(e) => setDescription(e.target.value)}
                  placeholder="Quy định làm bài, tài liệu được sử dụng, ghi chú phương ngữ..."
                  className="w-full rounded-md border border-zinc-200 dark:border-white/[0.08] bg-zinc-50 dark:bg-zinc-950 p-3 text-xs text-zinc-900 dark:text-zinc-200 focus:outline-none focus:border-[#005baa] dark:focus:border-amber-500/50 font-sans"
                />
              </div>
            </div>

            {/* 2. Problem Bank Selection & Point Customization */}
            <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 space-y-4 shadow-sm">
              <div className="flex items-center justify-between pb-2 border-b border-zinc-100 dark:border-white/[0.06]">
                <h2 className="text-sm font-bold text-zinc-900 dark:text-zinc-100 font-mono flex items-center gap-2">
                  <Database className="h-4 w-4 text-emerald-500" />
                  2. Chọn Đề thi từ Ngân hàng Bài tập
                </h2>
                <span className="text-xs font-mono text-zinc-500">
                  Đã chọn: <strong className="text-amber-500">{selectedProblemIds.length}</strong> bài thi
                </span>
              </div>

              <div className="space-y-2">
                {mockProblems.map((p) => {
                  const isSelected = selectedProblemIds.includes(p.id);
                  const selectedIndex = selectedProblemIds.indexOf(p.id);
                  const custom = problemCustomizations[p.id];

                  return (
                    <div
                      key={p.id}
                      className={`p-3 rounded-lg border transition-all ${
                        isSelected
                          ? 'bg-blue-50/50 dark:bg-zinc-800/60 border-blue-200 dark:border-white/10'
                          : 'bg-zinc-50/50 dark:bg-zinc-950/40 border-zinc-200/60 dark:border-white/[0.04] opacity-80'
                      }`}
                    >
                      <div className="flex items-center justify-between gap-3">
                        <div
                          onClick={() => toggleProblem(p.id)}
                          className="flex items-center gap-3 cursor-pointer flex-1"
                        >
                          <input
                            type="checkbox"
                            checked={isSelected}
                            onChange={() => {}}
                            className="rounded border-zinc-300 text-blue-600 focus:ring-blue-500 h-4 w-4 shrink-0"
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

                        {/* Selected Problem Controls: Points & Re-ordering */}
                        {isSelected ? (
                          <div className="flex items-center gap-2">
                            {/* Problem Label Pill */}
                            <span className="h-7 w-7 rounded bg-amber-500 text-black font-bold font-mono text-xs flex items-center justify-center shrink-0">
                              {custom?.label || String.fromCharCode(65 + selectedIndex)}
                            </span>

                            {/* Points Input */}
                            <div className="flex items-center gap-1 font-mono text-xs">
                              <input
                                type="number"
                                min={10}
                                step={10}
                                value={custom?.points || 100}
                                onChange={(e) => updateProblemPoints(p.id, Number(e.target.value))}
                                className="w-16 h-7 rounded border border-zinc-200 dark:border-white/10 bg-white dark:bg-zinc-900 px-1.5 text-center text-xs font-bold text-zinc-800 dark:text-zinc-200 focus:outline-none"
                              />
                              <span className="text-[10px] text-zinc-500">đ</span>
                            </div>

                            {/* Move Up/Down buttons */}
                            <div className="flex flex-col gap-0.5">
                              <button
                                type="button"
                                disabled={selectedIndex === 0}
                                onClick={() => moveProblem(selectedIndex, 'up')}
                                className="p-0.5 text-zinc-400 hover:text-zinc-100 disabled:opacity-20 cursor-pointer"
                                title="Move up"
                              >
                                <ChevronUp className="h-3 w-3" />
                              </button>
                              <button
                                type="button"
                                disabled={selectedIndex === selectedProblemIds.length - 1}
                                onClick={() => moveProblem(selectedIndex, 'down')}
                                className="p-0.5 text-zinc-400 hover:text-zinc-100 disabled:opacity-20 cursor-pointer"
                                title="Move down"
                              >
                                <ChevronDown className="h-3 w-3" />
                              </button>
                            </div>
                          </div>
                        ) : (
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
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>

          {/* ========================================================= */}
          {/* RIGHT COLUMN (5 Cols Sticky): Freeze, Scoring & Rules    */}
          {/* ========================================================= */}
          <div className="lg:col-span-5 space-y-6 lg:sticky lg:top-20">
            {/* 3. Scoreboard Freeze Options (Key User Directive) */}
            <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 space-y-4 shadow-sm">
              <div className="flex items-center justify-between pb-2 border-b border-zinc-100 dark:border-white/[0.06]">
                <h2 className="text-sm font-bold text-zinc-900 dark:text-zinc-100 font-mono flex items-center gap-2">
                  <Snowflake className="h-4 w-4 text-blue-500" />
                  3. Đóng băng Bảng xếp hạng (Scoreboard Freeze)
                </h2>
              </div>

              <div className="space-y-3.5">
                {/* Main Freeze Toggle Checkbox */}
                <label className="flex items-start gap-2.5 p-3 rounded-lg border border-blue-200 dark:border-blue-500/25 bg-blue-50/50 dark:bg-blue-500/10 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={isFreezeEnabled}
                    onChange={(e) => setIsFreezeEnabled(e.target.checked)}
                    className="mt-0.5 rounded border-blue-400 text-blue-600 focus:ring-blue-500 h-4 w-4 cursor-pointer"
                  />
                  <div className="space-y-0.5">
                    <span className="text-xs font-mono font-bold text-blue-900 dark:text-blue-300 block">
                      Kích hoạt Đóng băng Scoreboard (Freeze)
                    </span>
                    <span className="text-[11px] text-zinc-600 dark:text-zinc-400 leading-relaxed block font-sans">
                      Ẩn kết quả nộp bài của thí sinh trong giai đoạn cuối để tạo kịch tính (hiển thị ký hiệu ❄️ ?k).
                    </span>
                  </div>
                </label>

                {/* Sub-options if freeze is enabled */}
                {isFreezeEnabled && (
                  <div className="space-y-3 pl-2 border-l-2 border-blue-400 dark:border-blue-500/40 pt-1">
                    {/* Freeze Timing Presets */}
                    <div className="space-y-1.5">
                      <label className="text-[11px] font-mono text-zinc-600 dark:text-zinc-400 font-semibold block">
                        Thời gian đóng băng trước khi hết giờ:
                      </label>
                      <div className="grid grid-cols-3 gap-2">
                        {[15, 30, 60].map((mins) => (
                          <button
                            key={mins}
                            type="button"
                            onClick={() => setFreezeMinutesBeforeEnd(mins)}
                            className={`py-1.5 px-2 rounded-md font-mono text-xs font-bold transition-all cursor-pointer ${
                              freezeMinutesBeforeEnd === mins
                                ? 'bg-blue-600 text-white shadow-xs'
                                : 'bg-zinc-100 dark:bg-zinc-800 text-zinc-600 dark:text-zinc-300 border border-zinc-200 dark:border-white/5'
                            }`}
                          >
                            {mins} phút cuối
                          </button>
                        ))}
                      </div>
                    </div>

                    {/* Auto-unfreeze or Reveal Ceremony */}
                    <div className="space-y-1 pt-1">
                      <label className="flex items-center gap-2 text-xs font-mono text-zinc-700 dark:text-zinc-300 cursor-pointer">
                        <input
                          type="checkbox"
                          checked={autoUnfreeze}
                          onChange={(e) => setAutoUnfreeze(e.target.checked)}
                          className="rounded border-zinc-300 text-blue-600 focus:ring-blue-500 h-3.5 w-3.5"
                        />
                        <span>Tự động mở băng ngay khi hết giờ</span>
                      </label>
                    </div>

                    {/* Subadmin Special Privilege Notice */}
                    <div className="p-2.5 rounded bg-zinc-50 dark:bg-zinc-950/80 border border-zinc-200 dark:border-white/[0.06] text-[11px] text-zinc-500 dark:text-zinc-400 font-sans flex items-start gap-1.5">
                      <Info className="h-3.5 w-3.5 text-amber-500 shrink-0 mt-0.5" />
                      <span>
                        Là người tạo kỳ thi, bạn có quyền bật tính năng <strong>xem bảng điểm thật (unmasked)</strong> bất kỳ lúc nào trong phòng thi.
                      </span>
                    </div>
                  </div>
                )}
              </div>
            </div>

            {/* 4. Scoring Rules & Timing */}
            <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 space-y-4 shadow-sm">
              <h2 className="text-sm font-bold text-zinc-900 dark:text-zinc-100 font-mono flex items-center gap-2">
                <Clock className="h-4 w-4 text-blue-500" />
                4. Thể lệ & Tính điểm
              </h2>

              <div className="space-y-3">
                <div className="space-y-1.5">
                  <label className="text-xs font-mono text-zinc-700 dark:text-zinc-300 font-semibold block">
                    Định dạng Thể lệ (Scoring Rule)
                  </label>
                  <select
                    value={ruleType}
                    onChange={(e) => setRuleType(e.target.value as ScoringRule)}
                    className="w-full h-8 rounded-md border border-zinc-200 dark:border-white/[0.08] bg-zinc-50 dark:bg-zinc-950 px-2.5 text-xs text-zinc-900 dark:text-zinc-200 font-mono cursor-pointer"
                  >
                    <option value="icpc">ICPC (Binary AC + Thời gian phạt)</option>
                    <option value="ioi">IOI (Chấm điểm theo bộ test case)</option>
                  </select>
                </div>

                {ruleType === 'icpc' && (
                  <div className="space-y-1.5">
                    <label className="text-xs font-mono text-zinc-700 dark:text-zinc-300 font-semibold block">
                      Thời gian phạt mỗi lần nộp sai (phút)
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
                )}

                {/* Privacy & Access Restriction */}
                <div className="space-y-1.5 pt-2 border-t border-zinc-100 dark:border-white/[0.06]">
                  <label className="text-xs font-mono text-zinc-700 dark:text-zinc-300 font-semibold block">
                    Quyền Tham gia (Access Mode)
                  </label>
                  <div className="grid grid-cols-3 gap-2">
                    {[
                      { id: 'public', label: 'Công khai', icon: Globe },
                      { id: 'password', label: 'Mã phòng', icon: Lock },
                      { id: 'classroom', label: 'Lớp học', icon: School },
                    ].map((mode) => {
                      const Icon = mode.icon;
                      return (
                        <button
                          key={mode.id}
                          type="button"
                          onClick={() => setPrivacyMode(mode.id as 'public' | 'password' | 'classroom')}
                          className={`py-1.5 px-2 rounded-md font-mono text-xs flex items-center justify-center gap-1.5 transition-all cursor-pointer ${
                            privacyMode === mode.id
                              ? 'bg-[#005baa] text-white dark:bg-amber-500 dark:text-black font-bold shadow-xs'
                              : 'bg-zinc-100 dark:bg-zinc-800 text-zinc-600 dark:text-zinc-300 border border-zinc-200 dark:border-white/5'
                          }`}
                        >
                          <Icon className="h-3 w-3" />
                          <span>{mode.label}</span>
                        </button>
                      );
                    })}
                  </div>

                  {privacyMode === 'password' && (
                    <input
                      type="password"
                      value={accessPassword}
                      onChange={(e) => setAccessPassword(e.target.value)}
                      placeholder="Nhập mã PIN / mật khẩu phòng thi..."
                      className="w-full mt-2 rounded-md border border-zinc-200 dark:border-white/[0.08] bg-zinc-50 dark:bg-zinc-950 px-3 py-1.5 text-xs text-zinc-900 dark:text-zinc-200 font-mono"
                    />
                  )}

                  {privacyMode === 'classroom' && (
                    <select
                      value={selectedClassCode}
                      onChange={(e) => setSelectedClassCode(e.target.value)}
                      className="w-full mt-2 h-8 rounded-md border border-zinc-200 dark:border-white/[0.08] bg-zinc-50 dark:bg-zinc-950 px-2.5 text-xs text-zinc-900 dark:text-zinc-200 font-mono cursor-pointer"
                    >
                      {mockClassrooms.map((c) => (
                        <option key={c.code} value={c.code}>
                          {c.code} • {c.name}
                        </option>
                      ))}
                    </select>
                  )}
                </div>

                {/* Dialects Checklist */}
                <div className="space-y-1.5 pt-2 border-t border-zinc-100 dark:border-white/[0.06]">
                  <label className="text-xs font-mono text-zinc-700 dark:text-zinc-300 font-semibold block">
                    Phương ngữ SQL được phép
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
                          className="rounded border-zinc-300 text-blue-600 focus:ring-blue-500 h-3.5 w-3.5"
                        />
                        <span className="truncate">{d.label}</span>
                      </label>
                    ))}
                  </div>
                </div>

                {/* Integrity & Clarification Toggles */}
                <div className="space-y-2 pt-2 border-t border-zinc-100 dark:border-white/[0.06] text-xs font-mono text-zinc-700 dark:text-zinc-300">
                  <label className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={enablePlagiarismDetection}
                      onChange={(e) => setEnablePlagiarismDetection(e.target.checked)}
                      className="rounded border-zinc-300 text-blue-600 focus:ring-blue-500 h-3.5 w-3.5"
                    />
                    <span className="flex items-center gap-1">
                      <ShieldCheck className="h-3.5 w-3.5 text-emerald-500" />
                      Phát hiện sao chép AST xxHash3
                    </span>
                  </label>

                  <label className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={enableClarifications}
                      onChange={(e) => setEnableClarifications(e.target.checked)}
                      className="rounded border-zinc-300 text-blue-600 focus:ring-blue-500 h-3.5 w-3.5"
                    />
                    <span className="flex items-center gap-1">
                      <HelpCircle className="h-3.5 w-3.5 text-blue-500" />
                      Cho phép thí sinh hỏi đáp (Q&A)
                    </span>
                  </label>
                </div>
              </div>
            </div>

            {/* Publish Actions Summary Card */}
            <div className="rounded-xl border border-zinc-200/80 dark:border-white/[0.08] bg-white dark:bg-zinc-900/40 backdrop-blur-sm p-5 space-y-3.5 shadow-sm">
              <div className="space-y-1.5 text-xs font-mono text-zinc-500">
                <div className="flex justify-between">
                  <span>Số bài thi:</span>
                  <span className="text-zinc-900 dark:text-zinc-100 font-bold">{selectedProblemIds.length} bài</span>
                </div>
                <div className="flex justify-between">
                  <span>Thể lệ:</span>
                  <span className="text-zinc-900 dark:text-zinc-100 font-bold uppercase">{ruleType}</span>
                </div>
                <div className="flex justify-between">
                  <span>Đóng băng Scoreboard:</span>
                  <span className={isFreezeEnabled ? 'text-blue-500 font-bold' : 'text-zinc-400'}>
                    {isFreezeEnabled ? `${freezeMinutesBeforeEnd} phút cuối` : 'Không đóng băng'}
                  </span>
                </div>
                <div className="flex justify-between">
                  <span>Phương ngữ:</span>
                  <span className="text-zinc-900 dark:text-zinc-100 font-bold">{allowedDialects.length} hệ CSDL</span>
                </div>
              </div>

              <div className="flex items-center gap-3 pt-2 border-t border-zinc-100 dark:border-white/[0.06]">
                <Link href="/contests" className="flex-1">
                  <Button variant="outline" type="button" className="w-full text-xs font-mono h-9">
                    Hủy bỏ
                  </Button>
                </Link>
                <Button
                  type="submit"
                  disabled={isSubmitting}
                  className="flex-1 text-xs font-mono font-bold bg-[#005baa] hover:bg-[#0047b3] dark:bg-amber-500 dark:hover:bg-amber-400 text-white dark:text-black h-9 cursor-pointer gap-1.5 shadow-xs"
                >
                  <Send className="h-3.5 w-3.5" />
                  <span>{isSubmitting ? 'Đang tạo...' : 'Xuất bản Kỳ thi'}</span>
                </Button>
              </div>
            </div>
          </div>
        </div>
      </form>
    </div>
  );
}
