// Tự làm mới bảng xếp hạng mỗi 10 giây (chỉ khi kỳ thi chưa kết thúc hoặc đang đóng băng).
(function () {
  const board = document.getElementById("board");
  const url = board && board.dataset.refreshUrl;
  if (!url) return;

  async function refresh() {
    if (document.hidden) return; // tab đang ẩn thì không tải, đỡ tốn tài nguyên server
    try {
      const res = await fetch(url, { headers: { "X-Requested-With": "fetch" } });
      if (res.ok) board.innerHTML = await res.text();
    } catch (e) { /* mất mạng tạm thời: lần sau thử lại */ }
  }
  setInterval(refresh, 10000);
  document.addEventListener("visibilitychange", () => { if (!document.hidden) refresh(); });
})();
