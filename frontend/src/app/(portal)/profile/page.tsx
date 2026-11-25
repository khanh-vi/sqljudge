'use client';

import * as React from 'react';
import Link from 'next/link';
import { User } from 'lucide-react';
import { ProfileView } from '@/components/ProfileView';
import { Empty, Loading } from '@/components/ui-kit';
import { useCurrentUser } from '@/lib/ui';

export default function ProfilePage() {
  const currentUser = useCurrentUser();
  // Phiên đăng nhập chỉ đọc được sau khi trang chạy trên trình duyệt; chờ tới lúc đó để khỏi
  // nháy thông báo "chưa đăng nhập" với người đã đăng nhập.
  const [mounted, setMounted] = React.useState(false);
  React.useEffect(() => setMounted(true), []);

  if (!mounted) return <div className="container"><Loading /></div>;
  if (!currentUser) {
    return (
      <div className="container">
        <div className="card">
          <Empty icon={<User />} title="Bạn chưa đăng nhập">
            <Link href="/login">Đăng nhập để xem trang cá nhân →</Link>
          </Empty>
        </div>
      </div>
    );
  }
  return <ProfileView username={currentUser.username} />;
}
