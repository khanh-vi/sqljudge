// Đếm ngược cho mọi phần tử có data-countdown="<thời điểm ISO>".
// Hết giờ thì tải lại trang để cập nhật trạng thái (bắt đầu / kết thúc kỳ thi).
(function () {
  const els = document.querySelectorAll("[data-countdown]");
  if (!els.length) return;

  const pad = (n) => String(n).padStart(2, "0");
  function format(ms) {
    const s = Math.max(0, Math.floor(ms / 1000));
    const d = Math.floor(s / 86400);
    const hms = `${pad(Math.floor((s % 86400) / 3600))}:${pad(Math.floor((s % 3600) / 60))}:${pad(s % 60)}`;
    return d > 0 ? `${d} ngày ${hms}` : hms;
  }

  let reloaded = false;
  function tick() {
    const now = Date.now();
    els.forEach((el) => {
      const left = new Date(el.dataset.countdown).getTime() - now;
      el.textContent = format(left);
      if (left <= 0 && !reloaded) {
        reloaded = true;
        setTimeout(() => location.reload(), 1500);
      }
    });
  }
  tick();
  setInterval(tick, 1000);
})();
