'use client';

import * as React from 'react';

/**
 * Cuộn tới hộp thông báo mỗi khi có thông báo mới. Nút Lưu/Tạo nằm cuối trang dài còn thông báo
 * lỗi nằm trên cùng, nên không cuộn thì người dùng bấm xong không thấy gì xảy ra (#111).
 *
 * `message` phải là giá trị mới sau mỗi lần bấm (mảng hoặc object mới), kể cả khi nội dung giống lần trước.
 */
export function useScrollIntoView<T extends HTMLElement>(message: unknown) {
  const ref = React.useRef<T>(null);
  React.useEffect(() => {
    const empty = !message || (Array.isArray(message) && message.length === 0);
    if (empty) return;
    ref.current?.scrollIntoView({ behavior: 'smooth', block: 'center' });
  }, [message]);
  return ref;
}
