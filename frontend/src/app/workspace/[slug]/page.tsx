import { notFound } from 'next/navigation';
import { getDataProvider } from '@/services/data-provider';
import { SqlWorkspaceShell } from '@/components/workspace/SqlWorkspaceShell';

interface WorkspacePageProps {
  params: Promise<{ slug: string }>;
}

export default async function WorkspacePage({ params }: WorkspacePageProps) {
  // Comply strictly with Next.js 15 async params invariant
  const { slug } = await params;
  const provider = getDataProvider();

  const problem = await provider.getProblemBySlug(slug);
  if (!problem) {
    notFound();
  }

  const schema = await provider.getSchemaMetadata(problem.environment_slug);
  if (!schema) {
    notFound();
  }

  return <SqlWorkspaceShell problem={problem} schema={schema} />;
}
