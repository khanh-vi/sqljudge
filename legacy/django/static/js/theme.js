// Chuyển theme sáng/tối. Mặc định là tối; lựa chọn của người dùng lưu trong
// localStorage (chỉ trên trình duyệt này). Script được nạp sớm trong <head> để không nháy màn hình.
(function () {
  const KEY = "sqljudge-theme";
  const root = document.documentElement;

  function stored() {
    try { return localStorage.getItem(KEY); } catch (e) { return null; }
  }
  function store(v) {
    try { localStorage.setItem(KEY, v); } catch (e) { /* bỏ qua */ }
  }
  function current() {
    return root.dataset.theme === "light" ? "light" : "dark";
  }

  const saved = stored();
  if (saved === "light") root.dataset.theme = "light";

  document.addEventListener("click", (e) => {
    const btn = e.target.closest("[data-theme-toggle]");
    if (!btn) return;
    const next = current() === "dark" ? "light" : "dark";
    if (next === "dark") delete root.dataset.theme; else root.dataset.theme = "light";
    store(next);
    document.dispatchEvent(new CustomEvent("themechange", { detail: next }));
  });

  // Đóng menu người dùng khi bấm ra ngoài.
  document.addEventListener("click", (e) => {
    document.querySelectorAll("details.user-menu[open]").forEach((d) => {
      if (!d.contains(e.target)) d.removeAttribute("open");
    });
  });
})();
