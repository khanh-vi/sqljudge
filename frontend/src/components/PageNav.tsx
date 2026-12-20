'use client';

import * as React from 'react';
import { useRouter } from 'next/navigation';
import { ArrowLeft } from 'lucide-react';
import { canGoBackTo } from '@/lib/nav';

interface HistoryEntryLike { url: string | null }
interface NavigationLike { currentEntry: { index: number } | null; entries(): HistoryEntryLike[] }

/** Đường dẫn của trang liền trước trong tab này, null nếu không có hoặc trình duyệt không cho biết. */
function previousPath(): string | null {
  const nav = (window as unknown as { navigation?: NavigationLike }).navigation;
  const index = nav?.currentEntry?.index ?? 0;
  const url = index > 0 ? nav?.entries()[index - 1]?.url : null;
  return url ? new URL(url).pathname : null;
}

/**
 * Dòng đầu trang: nút Quay lại và đường dẫn (breadcrumb) tới các trang cha.
 * Nút Quay lại về đúng trang vừa xem (giữ bộ lọc, vị trí cuộn); mở thẳng bằng đường dẫn thì về `parent`.
 */
export function PageNav({
  parent,
  skip,
  confirmLeave,
  children,
}: {
  parent: string;
  /** Không lùi về các trang khớp mẫu này, ví dụ câu trước trong cùng kỳ thi. */
  skip?: RegExp;
  /** Trả true khi còn nội dung chưa lưu: hỏi lại trước khi rời trang. */
  confirmLeave?: () => boolean;
  children?: React.ReactNode;
}) {
  const router = useRouter();
  const back = () => {
    if (confirmLeave?.() && !window.confirm('Nội dung đang nhập chưa được lưu. Vẫn rời trang?')) return;
    if (canGoBackTo(previousPath(), window.location.pathname, skip)) router.back();
    else router.push(parent);
  };
  return (
    <div className="page-nav">
      <button type="button" className="back-btn" onClick={back}><ArrowLeft />Quay lại</button>
      {children && <nav className="breadcrumb" aria-label="Đường dẫn trang">{children}</nav>}
    </div>
  );
}
