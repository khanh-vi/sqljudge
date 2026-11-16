'use client';

import * as React from 'react';
import Link from 'next/link';
import { useParams, useSearchParams } from 'next/navigation';
import { FileText } from 'lucide-react';
import { getDataProvider } from '@/services/data-provider';
import { useAsync } from '@/lib/ui';
import { Empty, Loading } from '@/components/ui-kit';
import { Workspace } from '@/components/Workspace';

export default function ProblemPage() {
  return (
    <React.Suspense fallback={<Loading />}>
      <ProblemLoader />
    </React.Suspense>
  );
}

function ProblemLoader() {
  const { slug } = useParams<{ slug: string }>();
  const contestSlug = useSearchParams().get('contest');
  const provider = getDataProvider();

  const { data, loading, error } = useAsync(async () => {
    const problem = await provider.getProblemBySlug(slug);
    if (!problem) return null;
    const [schema, contest] = await Promise.all([
      provider.getSchemaMetadata(problem.environment_slug),
      contestSlug ? provider.getContestBySlug(contestSlug) : Promise.resolve(null),
    ]);
    return { problem, schema, contest };
  }, [slug, contestSlug]);

  React.useEffect(() => {
    if (data?.problem) document.title = `${data.problem.title} – SQL Judge`;
  }, [data]);

  if (loading) return <Loading />;
  if (error || !data) {
    return (
      <div className="container">
        <div className="card">
          <Empty icon={<FileText />} title="Không tìm thấy đề">
            {error ?? <>Đề <span className="mono">{slug}</span> không tồn tại. <Link href="/problems">Quay lại danh sách đề →</Link></>}
          </Empty>
        </div>
      </div>
    );
  }
  return <Workspace key={data.problem.slug} problem={data.problem} schema={data.schema} contest={data.contest} />;
}
