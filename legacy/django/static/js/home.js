// Cửa sổ mô phỏng ở trang chủ: gõ câu SQL sai (JOIN) -> WA, rồi sửa thành LEFT JOIN -> AC, lặp lại.
(function () {
  const editor = document.getElementById("mock-editor");
  if (!editor) return;
  const judging = document.getElementById("mock-judging");
  const verdict = document.getElementById("mock-verdict");
  const table = document.getElementById("mock-table");
  const submit = document.getElementById("mock-submit");

  const WRONG = "SELECT d.name, COUNT(*) AS so_nv\nFROM departments d\nJOIN employees e\n  ON e.department_id = d.id\nGROUP BY d.id;";
  const RIGHT = "SELECT d.name, COUNT(e.id) AS so_nv\nFROM departments d\nLEFT JOIN employees e\n  ON e.department_id = d.id\nGROUP BY d.id;";

  const KEYWORDS = /\b(SELECT|FROM|LEFT|JOIN|ON|GROUP|BY|AS|ORDER|WHERE)\b/g;
  const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");

  function highlight(code) {
    return code.split("\n").map((line, i) => {
      const html = esc(line)
        .replace(KEYWORDS, '<span class="k">$1</span>')
        .replace(/\b(COUNT)\b/g, '<span class="f">$1</span>')
        .replace(/\b(\d+)\b/g, '<span class="n">$1</span>');
      return `<span class="ln">${i + 1}</span>${html}`;
    }).join("\n");
  }

  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  async function type(code) {
    for (let i = 0; i <= code.length; i++) {
      editor.innerHTML = highlight(code.slice(0, i)) + '<span class="caret"></span>';
      await sleep(code[i] === "\n" ? 120 : 28);
    }
  }

  function showResult(ok) {
    verdict.className = "mockup-verdict show " + (ok ? "ac" : "wa");
    verdict.innerHTML = ok
      ? "✓ Chính xác <small>4/4 test · 2 ms · 100 điểm</small>"
      : "✗ Sai kết quả <small>2/4 test · thiếu 1 dòng ở test mẫu</small>";
    table.innerHTML = "<tr><th>name</th><th>so_nv</th></tr><tr><td>IT</td><td>2</td></tr>" +
      "<tr><td>Kế toán</td><td>1</td></tr>" +
      (ok ? "<tr><td>Marketing</td><td>0</td></tr>"
          : '<tr class="miss"><td>Marketing</td><td>0  ← thiếu</td></tr>');
    table.className = "mockup-table show";
  }

  function clearResult() {
    verdict.className = "mockup-verdict";
    table.className = "mockup-table";
  }

  async function judge(ok) {
    submit.classList.add("press");
    await sleep(160);
    submit.classList.remove("press");
    judging.classList.add("show");
    await sleep(900);
    judging.classList.remove("show");
    showResult(ok);
  }

  if (reduced) {
    editor.innerHTML = highlight(RIGHT);
    showResult(true);
    return;
  }

  (async function loop() {
    // Chỉ chạy khi cửa sổ mô phỏng đang hiện trên màn hình.
    let visible = true;
    new IntersectionObserver(([e]) => { visible = e.isIntersecting; }).observe(editor);
    for (;;) {
      while (!visible || document.hidden) await sleep(500);
      clearResult();
      await type(WRONG);
      await judge(false);
      await sleep(2600);
      clearResult();
      await type(RIGHT);
      await judge(true);
      await sleep(4200);
    }
  })();
})();
