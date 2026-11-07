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
    <div className="space-y-5 font-sans">
      <div className="space-y-1">
        <h1 className="text-xl font-bold tracking-tight text-zinc-100 font-mono">
          University Classes & Labs
        </h1>
        <p className="text-xs text-zinc-400 font-mono">
          Manage academic sections, track weekly assignments, and export gradebook by Student ID (MSSV).
        </p>
      </div>

      <ClassGradebook classrooms={classrooms} initialGrades={initialGrades} />
    </div>
  );
}
