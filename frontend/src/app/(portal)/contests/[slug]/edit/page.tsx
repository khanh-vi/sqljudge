'use client';

import { useParams } from 'next/navigation';
import { ContestForm } from '@/components/ContestForm';

export default function EditContestPage() {
  const { slug } = useParams<{ slug: string }>();
  return <ContestForm editSlug={slug} />;
}
