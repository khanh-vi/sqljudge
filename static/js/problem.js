// Trang làm bài: editor Monaco, Chạy thử / Nộp bài, hiển thị kết quả.
(function () {
  const root = document.getElementById("judge");
  if (!root) return;

  const MONACO_BASE = "https://cdnjs.cloudflare.com/ajax/libs/monaco-editor/0.52.2/min";
  const submitUrl = root.dataset.submitUrl;
  const draftKey = root.dataset.draftKey;
  const assignmentId = root.dataset.assignment;
  const contestId = root.dataset.contest;
  const csrf = root.querySelector("input[name=csrfmiddlewaretoken]").value;
  const fallback = document.getElementById("code-fallback");
  const resultEl = document.getElementById("result");
  const buttons = root.querySelectorAll("button[data-mode]");
  let editor = null;

  // ---------- Bản nháp (chỉ lưu trên trình duyệt này) ----------
  function loadDraft() {
    try { return localStorage.getItem(draftKey) || ""; } catch (e) { return ""; }
  }
  function saveDraft(value) {
    try { localStorage.setItem(draftKey, value); } catch (e) { /* bỏ qua */ }
  }

  fallback.value = loadDraft();
  fallback.addEventListener("input", () => saveDraft(fallback.value));
  const getCode = () => (editor ? editor.getValue() : fallback.value);

  // ---------- Monaco (nếu CDN lỗi thì vẫn dùng textarea) ----------
  if (window.require) {
    window.MonacoEnvironment = {
      getWorkerUrl: () => "data:text/javascript;charset=utf-8," + encodeURIComponent(
        `self.MonacoEnvironment={baseUrl:'${MONACO_BASE}/'};` +
        `importScripts('${MONACO_BASE}/vs/base/worker/workerMain.js');`),
    };
    window.require.config({ paths: { vs: MONACO_BASE + "/vs" } });
    window.require(["vs/editor/editor.main"], () => {
      const dark = window.matchMedia("(prefers-color-scheme: dark)").matches;
      editor = monaco.editor.create(document.getElementById("editor"), {
        value: fallback.value,
        language: "sql",
        theme: dark ? "vs-dark" : "vs",
        minimap: { enabled: false },
        fontSize: 14,
        automaticLayout: true,
        scrollBeyondLastLine: false,
      });
      editor.onDidChangeModelContent(() => saveDraft(editor.getValue()));
      editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.Enter, () => send("run"));
      fallback.hidden = true;
      root.classList.add("has-monaco");
    });
  }
  fallback.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); send("run"); }
  });

  // ---------- Gửi bài và theo dõi kết quả ----------
  buttons.forEach((b) => b.addEventListener("click", () => send(b.dataset.mode)));

  async function send(mode) {
    const code = getCode();
    if (!code.trim()) { showError("Bạn chưa viết gì cả."); return; }
    setBusy(true);
    resultEl.innerHTML = `<p class="muted">${mode === "run" ? "Đang chạy thử" : "Đang chấm"}…</p>`;
    try {
      const body = new URLSearchParams({ code, mode });
      if (assignmentId) body.set("assignment", assignmentId);
      if (contestId) body.set("contest", contestId);
      const res = await fetch(submitUrl, {
        method: "POST",
        headers: { "X-CSRFToken": csrf },
        body,
      });
      const data = await res.json();
      if (!res.ok) throw new Error(data.error || "Gửi bài thất bại");
      await poll(data.status_url);
    } catch (err) {
      showError(err.message);
    } finally {
      setBusy(false);
    }
  }

  async function poll(url) {
    for (let i = 0; i < 120; i++) {
      const res = await fetch(url, { headers: { Accept: "application/json" } });
      const data = await res.json();
      if (data.done) { render(data); return; }
      await new Promise((r) => setTimeout(r, 700));
    }
    showError("Chấm quá lâu, hãy xem lại ở trang Bài nộp.");
  }

  function setBusy(busy) {
    buttons.forEach((b) => { b.disabled = busy; });
  }

  // ---------- Hiển thị ----------
  const esc = (s) => String(s).replace(/[&<>"']/g, (c) => (
    { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const cell = (v) => (v === null ? '<span class="null">NULL</span>' : esc(v));

  function table(columns, rows, caption) {
    const head = columns ? `<tr>${columns.map((c) => `<th>${esc(c)}</th>`).join("")}</tr>` : "";
    const body = rows.length
      ? rows.map((r) => `<tr>${r.map((v) => `<td>${cell(v)}</td>`).join("")}</tr>`).join("")
      : `<tr><td class="muted">(không có dòng nào)</td></tr>`;
    return `<div class="table-block"><div class="caption">${caption}</div>
      <div class="table-wrap"><table class="grid result"><thead>${head}</thead><tbody>${body}</tbody></table></div></div>`;
  }

  function render(data) {
    const d = data.detail || {};
    const tests = d.tests || [];
    let html = `<div class="summary">
      <span class="verdict v-${esc(data.verdict)}">${esc(data.verdict_label)}</span>`;
    if (d.total) html += `<span>${d.passed}/${d.total} test</span>`;
    if (data.time_ms != null) html += `<span>${data.time_ms} ms</span>`;
    if (data.mode === "submit") html += `<span>${data.score} điểm</span>`;
    html += `<a href="${esc(data.url)}">Chi tiết</a></div>`;
    if (d.error) html += `<p class="error">${esc(d.error)}</p>`;

    tests.forEach((t, i) => {
      html += `<div class="test">
        <div class="test-head">Test ${i + 1}${t.is_sample ? " (mẫu)" : ""}:
          <span class="verdict v-${esc(t.verdict)}">${esc(t.verdict)}</span>
          <span class="muted">${t.time_ms} ms</span></div>`;
      if (t.message) html += `<p class="${t.verdict === "AC" ? "muted" : "error"}">${esc(t.message)}</p>`;
      if (t.actual) {
        html += `<div class="tables">${table(t.actual.columns, t.actual.rows, "Kết quả của bạn")}`;
        if (t.expected) html += table(t.expected.columns, t.expected.rows, "Kết quả mong đợi");
        html += `</div>`;
      }
      if (t.missing && t.missing.length) html += table(null, t.missing, "Dòng bị thiếu");
      if (t.extra && t.extra.length) html += table(null, t.extra, "Dòng bị thừa");
      html += `</div>`;
    });
    resultEl.innerHTML = html;
  }

  function showError(msg) {
    resultEl.innerHTML = `<p class="error">${esc(msg)}</p>`;
  }
})();
