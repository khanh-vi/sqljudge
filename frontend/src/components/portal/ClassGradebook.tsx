'use client';

import * as React from 'react';
import { Classroom, StudentGrade } from '@/types/fulgor';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Download, Search, CheckCircle2, Clock, Users } from 'lucide-react';

interface ClassGradebookProps {
  classrooms: Classroom[];
  initialGrades: StudentGrade[];
}

export function ClassGradebook({ classrooms, initialGrades }: ClassGradebookProps) {
  const [selectedClassCode, setSelectedClassCode] = React.useState<string>(classrooms[0]?.code ?? '');
  const [search, setSearch] = React.useState('');

  const currentClass = classrooms.find((c) => c.code === selectedClassCode) ?? classrooms[0];

  const filteredGrades = React.useMemo(() => {
    return initialGrades.filter((g) => {
      if (g.class_code !== selectedClassCode) return false;
      if (search.trim()) {
        const q = search.toLowerCase();
        return (
          g.student_code.toLowerCase().includes(q) ||
          g.full_name.toLowerCase().includes(q)
        );
      }
      return true;
    });
  }, [initialGrades, selectedClassCode, search]);

  // Export Gradebook Table to CSV
  const handleExportCsv = () => {
    const headers = ['MSSV', 'Họ và tên', 'Mã lớp', 'Số bài giải', 'Tổng số bài', 'Điểm thang 10', 'Số lần nộp'];
    const rows = filteredGrades.map((g) => [
      `"${g.student_code}"`,
      `"${g.full_name}"`,
      `"${g.class_code}"`,
      g.solved_problems,
      g.total_problems,
      g.grade_10.toFixed(2),
      g.submissions_count,
    ]);

    const csvContent = '\uFEFF' + [headers.join(','), ...rows.map((r) => r.join(','))].join('\n');
    const blob = new Blob([csvContent], { type: 'text/csv;charset=utf-8;' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.setAttribute('download', `bang_diem_${currentClass.code.replace(/\./g, '_')}.csv`);
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
    URL.revokeObjectURL(url);
  };

  return (
    <div className="space-y-5 font-sans">
      {/* Classroom Selection Bar */}
      <div className="flex flex-wrap gap-2">
        {classrooms.map((c) => (
          <button
            key={c.id}
            type="button"
            onClick={() => setSelectedClassCode(c.code)}
            className={`px-3 py-1.5 rounded-lg border text-xs font-mono font-semibold transition-all cursor-pointer ${
              selectedClassCode === c.code
                ? 'bg-amber-500/15 text-amber-300 border-amber-500/30 font-bold'
                : 'bg-[#121215] text-zinc-400 border-white/[0.08] hover:bg-zinc-800 hover:text-zinc-200'
            }`}
          >
            {c.code} • {c.name}
          </button>
        ))}
      </div>

      {/* Classroom Details & Weekly Assignments (Linear Bento Island) */}
      <div className="rounded-xl border border-slate-200/90 dark:border-white/[0.07] bg-white dark:bg-[#121215] p-5 shadow-sm dark:shadow-xl space-y-3.5">
        <div className="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-3 pb-3 border-b border-white/[0.06]">
          <div>
            <h2 className="text-base font-bold text-zinc-100 font-mono">
              {currentClass.name}
            </h2>
            <div className="flex flex-wrap items-center gap-3 text-xs text-zinc-400 font-mono mt-0.5">
              <span>Section: {currentClass.code}</span>
              <span>•</span>
              <span>Semester: {currentClass.semester}</span>
              <span>•</span>
              <span>Instructor: {currentClass.instructor_name}</span>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <span className="font-mono text-xs text-zinc-400 bg-[#16161a] border border-white/[0.08] px-2.5 py-1 rounded-md flex items-center gap-1.5">
              <Users className="h-3.5 w-3.5 text-blue-400" />
              {currentClass.student_count} Enrolled Students
            </span>
          </div>
        </div>

        {/* Weekly Assignments Grid */}
        <div className="space-y-2">
          <span className="text-[11px] font-mono font-bold text-zinc-400 uppercase tracking-wider block">
            Weekly Practical Assignments
          </span>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            {currentClass.assignments.map((a) => (
              <div
                key={a.id}
                className="p-3.5 rounded-lg border border-slate-200/80 dark:border-white/[0.06] bg-slate-50 dark:bg-[#16161a]/60 flex items-center justify-between gap-2"
              >
                <div className="space-y-0.5">
                  <h3 className="text-xs font-semibold text-zinc-200 font-mono">
                    {a.title}
                  </h3>
                  <span className="text-[10px] text-zinc-500 font-mono flex items-center gap-1">
                    <Clock className="h-3 w-3" />
                    Due: {new Date(a.deadline).toLocaleDateString([], { month: 'short', day: 'numeric' })}
                  </span>
                </div>
                <span className="text-[10px] font-mono px-2 py-0.5 rounded bg-zinc-800 text-zinc-300 border border-white/5 shrink-0">
                  {a.problem_count} Tasks
                </span>
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* Student Gradebook Section */}
      <div className="space-y-3">
        <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-2.5">
          <div className="relative flex-1 max-w-sm">
            <Search className="absolute left-3 top-2 h-3.5 w-3.5 text-zinc-500" />
            <input
              type="text"
              placeholder="Search by student ID (MSSV) or name..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="w-full rounded-md border border-slate-200 dark:border-white/[0.08] bg-slate-50 dark:bg-[#121215] pl-9 pr-3 py-1 text-xs text-slate-900 dark:text-zinc-200 placeholder-slate-400 dark:placeholder-zinc-500 focus:outline-none focus:border-[#005baa] dark:focus:border-amber-500/50 font-mono transition-colors"
            />
          </div>

          <Button
            size="sm"
            variant="default"
            onClick={handleExportCsv}
            className="gap-2 font-mono text-xs h-8 bg-emerald-600 hover:bg-emerald-500 text-white cursor-pointer shadow-xs font-bold"
          >
            <Download className="h-3.5 w-3.5" />
            Export Gradebook (CSV)
          </Button>
        </div>

        {/* Gradebook Table */}
        <div className="rounded-xl border border-slate-200/90 dark:border-white/[0.07] bg-white dark:bg-[#121215] overflow-hidden shadow-sm dark:shadow-2xl">
          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse font-mono text-xs">
              <thead>
                <tr className="bg-slate-50 dark:bg-[#16161a] border-b border-slate-200 dark:border-white/[0.08] text-slate-500 dark:text-zinc-400 uppercase text-[11px]">
                  <th className="p-2.5 w-10 text-center">#</th>
                  <th className="p-2.5 w-32">MSSV</th>
                  <th className="p-2.5">Full Name</th>
                  <th className="p-2.5 w-28 text-center">Solved</th>
                  <th className="p-2.5 w-28 text-center">Submissions</th>
                  <th className="p-2.5 w-28 text-right pr-6">Grade / 10</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-white/[0.04]">
                {filteredGrades.map((g, idx) => (
                  <tr
                    key={g.student_code}
                    className="hover:bg-blue-50/40 dark:hover:bg-zinc-800/30 transition-colors h-12"
                  >
                    <td className="p-2.5 text-center text-slate-400 dark:text-zinc-600">{idx + 1}</td>
                    <td className="p-2.5 font-bold text-[13.5px] text-[#005baa] dark:text-amber-400">
                      {g.student_code}
                    </td>
                    <td className="p-2.5 font-semibold text-[13.5px] text-slate-900 dark:text-zinc-200">
                      {g.full_name}
                    </td>
                    <td className="p-2.5 text-center text-zinc-300">
                      {g.solved_problems} / {g.total_problems}
                    </td>
                    <td className="p-2.5 text-center text-zinc-500">
                      {g.submissions_count}
                    </td>
                    <td className="p-2.5 text-right pr-6">
                      <span
                        className={`inline-block font-bold text-xs px-2 py-0.5 rounded font-mono ${
                          g.grade_10 >= 8.5
                            ? 'bg-emerald-500/15 text-emerald-400 border border-emerald-500/30'
                            : g.grade_10 >= 7.0
                            ? 'bg-blue-500/15 text-blue-400 border border-blue-500/30'
                            : g.grade_10 >= 5.0
                            ? 'bg-amber-500/15 text-amber-400 border border-amber-500/30'
                            : 'bg-rose-500/15 text-rose-400 border border-rose-500/30'
                        }`}
                      >
                        {g.grade_10.toFixed(2)}
                      </span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    </div>
  );
}
