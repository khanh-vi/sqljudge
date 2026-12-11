'use client';

import * as React from 'react';
import Link from 'next/link';
import { useSearchParams } from 'next/navigation';
import { KeyRound, Sigma } from 'lucide-react';
import { Loading } from '@/components/ui-kit';
import { RelAlgPractice } from '@/components/onthi/RelAlgPractice';
import { FdPractice } from '@/components/onthi/FdPractice';

export default function OnThiPage() {
  return (
    <React.Suspense fallback={<Loading />}>
      <OnThi />
    </React.Suspense>
  );
}

function OnThi() {
  const part = useSearchParams().get('phan') === 'pth' ? 'pth' : 'dsqh';

  React.useEffect(() => {
    document.title = `${part === 'pth' ? 'Phụ thuộc hàm' : 'Đại số quan hệ'} – Ôn thi – SQL Judge`;
  }, [part]);

  return (
    <>
      <div className="onthi-bar">
        <span className="kicker">{'//'} ôn thi lý thuyết</span>
        <nav className="onthi-switch" aria-label="Phần ôn thi">
          <Link href="/on-thi" className={part === 'dsqh' ? 'active' : undefined}>
            <Sigma />
            Đại số quan hệ
          </Link>
          <Link href="/on-thi?phan=pth" className={part === 'pth' ? 'active' : undefined}>
            <KeyRound />
            Phụ thuộc hàm
          </Link>
        </nav>
      </div>
      {part === 'pth' ? <FdPractice /> : <RelAlgPractice />}
    </>
  );
}
