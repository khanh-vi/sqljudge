'use client';

import * as React from 'react';
import Link from 'next/link';
import { useSearchParams } from 'next/navigation';
import { ArrowLeft, KeyRound, Network, Sigma } from 'lucide-react';
import { Loading } from '@/components/ui-kit';
import { RelAlgPractice } from '@/components/onthi/RelAlgPractice';
import { FdPractice } from '@/components/onthi/FdPractice';
import { ErPractice } from '@/components/onthi/ErPractice';
import { useDraftOwner } from '@/lib/practice-draft';

const TITLES = { dsqh: 'Đại số quan hệ', pth: 'Phụ thuộc hàm', er: 'Sơ đồ ER' } as const;

export default function OnThiPage() {
  return (
    <React.Suspense fallback={<Loading />}>
      <OnThi />
    </React.Suspense>
  );
}

function OnThi() {
  const params = useSearchParams();
  const phan = params.get('phan');
  // Đổi đề sẽ thay địa chỉ, nên nhớ lại lớp đã mở bộ đề này từ đầu.
  const [classCode] = React.useState(() => params.get('class'));
  const owner = useDraftOwner();
  // Đổi tài khoản thì mở lại từ đầu với bài của tài khoản mới.
  const account = owner ?? '';
  const part: keyof typeof TITLES = phan === 'pth' || phan === 'er' ? phan : 'dsqh';

  React.useEffect(() => {
    document.title = `${TITLES[part]} – Ôn thi – SQL Judge`;
  }, [part]);

  return (
    <>
      <div className="onthi-bar">
        {classCode
          ? <Link className="back-btn" href={`/classes/${encodeURIComponent(classCode)}`}><ArrowLeft />Lớp {classCode}</Link>
          : <span className="kicker">{'//'} ôn thi lý thuyết</span>}
        <nav className="onthi-switch" aria-label="Phần ôn thi">
          <Link href="/on-thi" className={part === 'dsqh' ? 'active' : undefined}>
            <Sigma />
            Đại số quan hệ
          </Link>
          <Link href="/on-thi?phan=pth" className={part === 'pth' ? 'active' : undefined}>
            <KeyRound />
            Phụ thuộc hàm
          </Link>
          <Link href="/on-thi?phan=er" className={part === 'er' ? 'active' : undefined}>
            <Network />
            Sơ đồ ER
          </Link>
        </nav>
      </div>
      {owner === undefined ? <Loading />
        : part === 'pth' ? <FdPractice key={account} owner={owner} />
        : part === 'er' ? <ErPractice key={account} owner={owner} />
        : <RelAlgPractice key={account} owner={owner} />}
    </>
  );
}
