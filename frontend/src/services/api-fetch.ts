/** Tên miền của đường hầm ngrok gói miễn phí (backend chạy trên máy của một thành viên). */
const NGROK_HOST = /\.(ngrok-free\.(dev|app)|ngrok\.(io|app|dev))$/i;

/**
 * `fetch` dùng cho mọi lời gọi API. Khi API nằm sau ngrok gói miễn phí, trình duyệt nhận trang cảnh
 * báo HTML thay vì dữ liệu nếu thiếu header này. Server khác thì gửi y như `fetch`, vì CORS của
 * Render không cho phép header lạ.
 */
export function apiFetch(url: string, init: RequestInit = {}): Promise<Response> {
  if (!NGROK_HOST.test(new URL(url).hostname)) return fetch(url, init);
  const headers = new Headers(init.headers);
  headers.set('ngrok-skip-browser-warning', '1');
  return fetch(url, { ...init, headers });
}
