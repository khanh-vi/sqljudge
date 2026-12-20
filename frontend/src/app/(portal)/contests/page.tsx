'use client';

import Link from 'next/link';
import { Plus, Trophy } from 'lucide-react';
import { getDataProvider } from '@/services/data-provider';
import { contestStatus, isOrganizer, useAsync, useCurrentUser, useNow, useRole } from '@/lib/ui';
import { ContestCard } from '@/components/ContestCard';
import { Empty, LoadError, Loading, PageIcon } from '@/components/ui-kit';

export default function ContestsPage() {
  const provider = getDataProvider();
  const role = useRole();
  const user = useCurrentUser();
  const now = useNow(30000);
  const { data: contests, loading, error, reload } = useAsync(() => provider.getContests(), []);

  const groups: [string, typeof contests][] = contests && now !== null
    ? [
        ['Đang diễn ra', contests.filter((c) => contestStatus(c, now) === 'running')],
        ['Sắp diễn ra', contests.filter((c) => contestStatus(c, now) === 'upcoming').sort((a, b) => Date.parse(a.start_time) - Date.parse(b.start_time))],
        ['Đã kết thúc', contests.filter((c) => contestStatus(c, now) === 'ended').sort((a, b) => Date.parse(b.start_time) - Date.parse(a.start_time))],
      ]
    : [];

  return (
    <div className="container">
      <div className="page-head">
        <div className="title-row">
          <PageIcon tone="amber"><Trophy /></PageIcon>
          <div>
            <h1>Kỳ thi</h1>
            <p className="subtitle">Thi đấu theo thể thức ICPC hoặc IOI với bảng xếp hạng trực tiếp.</p>
          </div>
        </div>
        {isOrganizer(role) && <Link className="btn btn-primary" href="/contests/create"><Plus />Tạo kỳ thi</Link>}
      </div>

      {(loading || now === null) && <Loading />}
      {!loading && error && <div className="card"><LoadError message={error} onRetry={reload} /></div>}

      {!loading && !error && !user && (
        <p className="muted small"><Link href="/login?next=%2Fcontests">Đăng nhập</Link> để thấy thêm kỳ thi của lớp bạn.</p>
      )}

      {groups.map(([heading, list]) => list && list.length > 0 && (
        <section key={heading}>
          <h2>{heading} <span className="muted" style={{ fontWeight: 400 }}>· {list.length}</span></h2>
          <div className="cards">
            {list.map((c) => <ContestCard key={c.id} contest={c} now={now!} joined={c.is_joined} />)}
          </div>
        </section>
      ))}

      {!loading && contests?.length === 0 && (
        <div className="card">
          <Empty icon={<Trophy />} title="Chưa có kỳ thi nào">Khi có kỳ thi mới, nó sẽ xuất hiện ở đây.</Empty>
        </div>
      )}
    </div>
  );
}
