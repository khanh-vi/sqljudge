/**
 * Tiện ích xử lý chuỗi tiếng Việt và đường dẫn chuyển hướng nội bộ.
 */

/** Chuẩn hoá chuỗi để tìm kiếm không phân biệt dấu tiếng Việt và chữ hoa/thường. */
export function normalizeVietnamese(input: string): string {
  return input
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/đ/g, 'd')
    .replace(/Đ/g, 'D')
    .toLowerCase();
}

/** Chỉ cho phép chuyển hướng tới đường dẫn nội bộ hợp lệ bắt đầu bằng `/` (chặn open redirect). */
export function safeNextPath(next: string | null | undefined, fallback = '/problems'): string {
  if (!next) return fallback;
  const trimmed = next.trim();
  if (!trimmed.startsWith('/') || trimmed.startsWith('//') || trimmed.startsWith('/\\')) {
    return fallback;
  }
  return trimmed;
}
