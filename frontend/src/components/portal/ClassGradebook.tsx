'use client';

import * as React from 'react';
import { Classroom, StudentGrade } from '@/types/fulgor';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Download, Search, CheckCircle2, BookOpen, Clock, Users } from 'lucide-react';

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
    <div className="space-y-6">
      {/* Classroom Selection Bar */}
      <div className="flex flex-wrap gap-2">
        {classrooms.map((c) => (
          <button
            key={c.id}
            type="button"
            onClick={() => setSelectedClassCode(c.code)}
            className={`px-4 py-2 rounded-xl border text-xs font-mono font-semibold transition-all cursor-pointer ${
              selectedClassCode === c.code
                ? 'bg-zinc-900 text-white border-zinc-900 dark:bg-zinc-100 dark:text-zinc-900 shadow-xs'
                : 'bg-white text-zinc-600 border-zinc-200 hover:bg-zinc-100 dark:bg-zinc-900/60 dark:text-zinc-400 dark:border-zinc-800'
            }`}
          >
            {c.code} • {c.name}
          </button>
        ))}
      </div>

      {/* Classroom Details & Weekly Assignments */}
      <div className="rounded-xl border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900/60 shadow-xs space-y-4">
        <div className="flex flex-col sm:flex-row items-start sm:items-center justify-between gap-3 pb-3 border-b border-zinc-100 dark:border-zinc-800">
          <div>
            <h2 className="text-lg font-bold text-zinc-900 dark:text-zinc-100 font-mono">
              {currentClass.name}
            </h2>
            <div className="flex flex-wrap items-center gap-3 text-xs text-zinc-500 font-mono mt-1">
              <span>Section: {currentClass.code}</span>
              <span>•</span>
              <span>Semester: {currentClass.semester}</span>
              <span>•</span>
              <span>Instructor: {currentClass.instructor_name}</span>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <Badge variant="outline" className="font-mono text-xs gap-1 border-zinc-300 dark:border-zinc-700">
              <Users className="h-3.5 w-3.5 text-blue-500" />
              {currentClass.student_count} Enrolled
            </Badge>
          </div>
        </div>

        {/* Weekly Assignments Grid */}
        <div className="space-y-2">
          <span className="text-xs font-mono font-semibold text-zinc-400 uppercase tracking-wider block">
            Weekly Practice Assignments
          </span>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            {currentClass.assignments.map((a) => (
              <div
                key={a.id}
                className="p-3 rounded-lg border border-zinc-200/80 bg-zinc-50 dark:border-zinc-800/80 dark:bg-zinc-950/60 flex items-center justify-between gap-2"
              >
                <div className="space-y-0.5">
                  <h3 className="text-xs font-semibold text-zinc-800 dark:text-zinc-200 font-mono">
                    {a.title}
                  </h3>
                  <span className="text-[10px] text-zinc-500 font-mono flex items-center gap-1">
                    <Clock className="h-3 w-3" />
                    Due: {new Date(a.deadline).toLocaleDateString([], { month: 'short', day: 'numeric' })}
                  </span>
                </div>
                <Badge variant="outline" className="text-[10px] font-mono shrink-0">
                  {a.problem_count} Tasks
                </Badge>
              </div>
            ))}
          </div>
        </div>
      </div>

      {/* Student Gradebook Section */}
      <div className="space-y-3">
        <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3">
          <div className="relative flex-1 max-w-sm">
            <Search className="absolute left-3 top-2.5 h-3.5 w-3.5 text-zinc-400" />
            <input
              type="text"
              placeholder="Search by student code (MSSV) or name..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="w-full rounded-md border border-zinc-200 bg-white pl-9 pr-3 py-1.5 text-xs text-zinc-900 placeholder-zinc-500 focus:outline-none dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-100 font-mono"
            />
          </div>

          <Button
            size="sm"
            variant="default"
            onClick={handleExportCsv}
            className="gap-2 font-mono text-xs h-8 bg-emerald-600 hover:bg-emerald-700 text-white cursor-pointer"
          >
            <Download className="h-3.5 w-3.5" />
            Export Gradebook (CSV)
          </Button>
        </div>

        {/* Gradebook Table */}
        <div className="rounded-xl border border-zinc-200 bg-white overflow-hidden dark:border-zinc-800 dark:bg-zinc-900/40 shadow-xs">
          <div className="overflow-x-auto">
            <table className="w-full text-left border-collapse font-mono text-xs">
              <thead>
                <tr className="bg-zinc-100/80 border-b border-zinc-200 text-zinc-600 dark:bg-zinc-900/90 dark:border-zinc-800 dark:text-zinc-400 uppercase text-[11px]">
                  <th className="p-3 w-12 text-center">#</th>
                  <th className="p-3 w-32">MSSV</th>
                  <th className="p-3">Full Name</th>
                  <th className="p-3 w-28 text-center">Solved</th>
                  <th className="p-3 w-28 text-center">Submissions</th>
                  <th className="p-3 w-28 text-right pr-6">Grade / 10</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-zinc-200 dark:divide-zinc-800">
                {filteredGrades.map((g, idx) => (
                  <tr
                    key={g.student_code}
                    className="hover:bg-zinc-50 dark:hover:bg-zinc-800/40 transition-colors"
                  >
                    <td className="p-3 text-center text-zinc-500">{idx + 1}</td>
                    <td className="p-3 font-bold text-zinc-800 dark:text-zinc-200">
                      {g.student_code}
                    </td>
                    <td className="p-3 font-semibold text-zinc-900 dark:text-zinc-100">
                      {g.full_name}
                    </td>
                    <td className="p-3 text-center text-zinc-600 dark:text-zinc-300">
                      {g.solved_problems} / {g.total_problems}
                    </td>
                    <td className="p-3 text-center text-zinc-500">
                      {g.submissions_count}
                    </td>
                    <td className="p-3 text-right pr-6">
                      <span
                        className={`inline-block font-bold text-xs px-2 py-0.5 rounded ${
                          g.grade_10 >= 8.5
                            ? 'bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 border border-emerald-500/20'
                            : g.grade_10 >= 7.0
                            ? 'bg-blue-500/10 text-blue-600 dark:text-blue-400 border border-blue-500/20'
                            : g.grade_10 >= 5.0
                            ? 'bg-amber-500/10 text-amber-600 dark:text-amber-400 border border-amber-500/20'
                            : 'bg-rose-500/10 text-rose-600 dark:text-rose-400 border border-rose-500/20'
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
