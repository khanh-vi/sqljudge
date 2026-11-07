import { getDataProvider } from '@/services/data-provider';
import { ClassGradebook } from '@/components/portal/ClassGradebook';

export const metadata = {
  title: 'Classes & Gradebook — SQL Judge Platform',
  description: 'University course section management, assignments, and MSSV grade CSV export.',
};

export default async function ClassesPage() {
  const provider = getDataProvider();
  const [classrooms, initialGrades] = await Promise.all([
    provider.getClassrooms(),
    provider.getStudentGrades('IT004.O21.1'),
  ]);

  return (
    <div className="space-y-6">
      <div className="space-y-1">
        <h1 className="text-2xl font-bold tracking-tight text-zinc-900 dark:text-zinc-50 font-mono">
          University Classes & Practical Labs
        </h1>
        <p className="text-xs text-zinc-500 font-mono">
          Manage academic sections, monitor weekly lab submissions, and export gradebook by Student ID (MSSV).
        </p>
      </div>

      <ClassGradebook classrooms={classrooms} initialGrades={initialGrades} />
    </div>
  );
}
