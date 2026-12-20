'use client';

import * as React from 'react';

/**
 * State ghi kèm trong địa chỉ (?key=value): tải lại trang, hoặc mở trang khác rồi Quay lại,
 * vẫn đúng tab đang chọn. Giá trị mặc định thì không ghi.
 */
export function useUrlState<T extends string>(key: string, fallback: T): [T, (next: T) => void] {
  const [value, setValue] = React.useState<T>(fallback);
  React.useEffect(() => {
    const saved = new URLSearchParams(window.location.search).get(key);
    if (saved) setValue(saved as T);
  }, [key]);
  const set = React.useCallback(
    (next: T) => {
      setValue(next);
      const url = new URL(window.location.href);
      if (next === fallback) url.searchParams.delete(key);
      else url.searchParams.set(key, next);
      window.history.replaceState(null, '', url);
    },
    [key, fallback],
  );
  return [value, set];
}
