'use client';

import Link from 'next/link';
import { Trophy } from 'lucide-react';
import { useCurrentUser } from '@/lib/ui';
import { Empty } from '@/components/ui-kit';

/** Server trả lời giống nhau khi kỳ thi không tồn tại và khi kỳ thi của một lớp mà người xem không học. */
export function ContestNotFound({ path }: { path: string }) {
  const user = useCurrentUser();
  return (
    <div className="container">
      <div className="card">
        <Empty icon={<Trophy />} title="Không tìm thấy kỳ thi">
          <p className="muted">
            {user
              ? 'Kỳ thi không tồn tại, hoặc chỉ dành cho một lớp bạn chưa tham gia.'
              : 'Nếu đây là kỳ thi của lớp, bạn cần đăng nhập để xem.'}
          </p>
          {user
            ? <Link href="/contests">Quay lại danh sách kỳ thi →</Link>
            : <Link href={`/login?next=${encodeURIComponent(path)}`}>Đăng nhập →</Link>}
        </Empty>
      </div>
    </div>
  );
}
