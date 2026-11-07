import { notFound } from 'next/navigation';
import { getDataProvider } from '@/services/data-provider';
import { ContestOverviewClient } from '@/components/portal/ContestOverviewClient';

interface ContestOverviewPageProps {
  params: Promise<{ slug: string }>;
}

export default async function ContestOverviewPage({ params }: ContestOverviewPageProps) {
  // Comply with Next.js 15 async params
  const { slug } = await params;
  const provider = getDataProvider();
  const contest = await provider.getContestBySlug(slug);

  if (!contest) {
    notFound();
  }

  return <ContestOverviewClient contest={contest} />;
}
