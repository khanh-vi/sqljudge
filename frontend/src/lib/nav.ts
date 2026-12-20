/**
 * Một trang có thể mở từ nhiều nơi: đề mở từ kỳ thi, lớp học hay Ngân hàng đề đều nằm ở /problems/….
 * Nơi mở được ghi trong địa chỉ (?contest=…, ?class=…, ?from=bank) để menu và đường dẫn trên trang
 * vẫn chỉ đúng mục người dùng đang ở.
 */
export type QueryParams = { get(name: string): string | null };

/** Mục trên thanh điều hướng ứng với trang đang xem, hoặc null nếu trang không thuộc mục nào. */
export function navSection(pathname: string, params: QueryParams, organizer: boolean): string | null {
  const under = (href: string) => pathname === href || pathname.startsWith(`${href}/`);
  if (under('/ngan-hang-de') || under('/problems/editor')) return '/ngan-hang-de';
  if (under('/problems')) {
    if (params.get('contest')) return '/contests';
    if (params.get('class')) return '/classes';
    // Sinh viên không có mục Ngân hàng đề: mở đường dẫn giảng viên gửi thì đề thuộc Luyện tập.
    return params.get('from') === 'bank' && organizer ? '/ngan-hang-de' : '/problems';
  }
  if (under('/submissions')) return params.get('class') ? '/classes' : null;
  return ['/contests', '/classes', '/on-thi'].find(under) ?? null;
}

/** Thêm nơi mở vào địa chỉ, bỏ qua các tham số trống. */
export function withOrigin(href: string, origin: Record<string, string | null | undefined>): string {
  const qs = new URLSearchParams();
  for (const [key, value] of Object.entries(origin)) if (value) qs.set(key, value);
  const text = qs.toString();
  return text ? `${href}${href.includes('?') ? '&' : '?'}${text}` : href;
}

/** Trang không nên quay lại: biểu mẫu đã gửi xong. */
const DONE_FORMS = /^\/(login|register|contests\/create)(\/|$)/;

/** Có nên lùi lịch sử về `prev` không, hay đi thẳng tới trang cha. */
export function canGoBackTo(prev: string | null, current: string, skip?: RegExp): boolean {
  return prev !== null && prev !== current && !DONE_FORMS.test(prev) && !skip?.test(prev);
}
