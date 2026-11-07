// Trang làm bài: tab đề bài, editor Monaco, Chạy thử / Nộp bài, hiển thị kết quả.
(function () {
  // ---------- Tab "Đề bài / Dữ liệu mẫu" ----------
  document.querySelectorAll(".tabs").forEach((tabs) => {
    const pane = tabs.closest(".pane");
    tabs.addEventListener("click", (e) => {
      const tab = e.target.closest(".tab");
      if (!tab) return;
      tabs.querySelectorAll(".tab").forEach((t) => {
        const on = t === tab;
        t.classList.toggle("active", on);
        t.setAttribute("aria-selected", on);
      });
      pane.querySelectorAll(".tab-panel").forEach((p) => {
        p.hidden = p.dataset.panel !== tab.dataset.tab;
      });
    });
  });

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
  const setCode = (v) => { if (editor) editor.setValue(v); else fallback.value = v; saveDraft(v); };

  const resetBtn = root.querySelector("[data-reset]");
  if (resetBtn) {
    resetBtn.addEventListener("click", () => {
      if (getCode().trim() && !confirm("Xoá toàn bộ nội dung trong editor?")) return;
      setCode("");
    });
  }

  // ---------- Monaco (nếu CDN lỗi thì vẫn dùng textarea) ----------
  const isDark = () => document.documentElement.dataset.theme !== "light";

  if (window.require) {
    window.MonacoEnvironment = {
      getWorkerUrl: () => "data:text/javascript;charset=utf-8," + encodeURIComponent(
        `self.MonacoEnvironment={baseUrl:'${MONACO_BASE}/'};` +
        `importScripts('${MONACO_BASE}/vs/base/worker/workerMain.js');`),
    };
    window.require.config({ paths: { vs: MONACO_BASE + "/vs" } });
    window.require(["vs/editor/editor.main"], () => {
      // Màu nền editor khớp với màu "surface" của trang.
      monaco.editor.defineTheme("sqlj-dark", {
        base: "vs-dark", inherit: true,
        rules: [{ token: "keyword", foreground: "6ee7b7", fontStyle: "bold" },
                { token: "string", foreground: "67e8f9" }, { token: "number", foreground: "fbbf24" },
                { token: "comment", foreground: "6b7386", fontStyle: "italic" }],
        colors: { "editor.background": "#0e1117", "editor.lineHighlightBackground": "#141822",
                  "editorLineNumber.foreground": "#3d4558", "editorGutter.background": "#0e1117" },
      });
      monaco.editor.defineTheme("sqlj-light", {
        base: "vs", inherit: true,
        rules: [{ token: "keyword", foreground: "047857", fontStyle: "bold" },
                { token: "string", foreground: "0e7490" }, { token: "number", foreground: "b45309" },
                { token: "comment", foreground: "8a91a3", fontStyle: "italic" }],
        colors: { "editor.background": "#ffffff", "editor.lineHighlightBackground": "#f5f6fa",
                  "editorLineNumber.foreground": "#b3b9c7" },
      });
      editor = monaco.editor.create(document.getElementById("editor"), {
        value: fallback.value,
        language: "sql",
        theme: isDark() ? "sqlj-dark" : "sqlj-light",
        fontFamily: "'JetBrains Mono', Consolas, monospace",
        fontSize: 14,
        lineHeight: 22,
        minimap: { enabled: false },
        automaticLayout: true,
        scrollBeyondLastLine: false,
        padding: { top: 12 },
        renderLineHighlight: "line",
        overviewRulerLanes: 0,
      });
      editor.onDidChangeModelContent(() => saveDraft(editor.getValue()));
      editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.Enter, () => send("run"));
      editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyMod.Shift | monaco.KeyCode.Enter,
                        () => send("submit"));
      document.addEventListener("themechange", () =>
        monaco.editor.setTheme(isDark() ? "sqlj-dark" : "sqlj-light"));
      fallback.hidden = true;
      root.classList.add("has-monaco");
    });
  }
  fallback.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      send(e.shiftKey ? "submit" : "run");
    }
  });

  // ---------- Gửi bài và theo dõi kết quả ----------
  buttons.forEach((b) => b.addEventListener("click", () => send(b.dataset.mode)));
  let busy = false;
  let waiting = false; // đang chờ hết giới hạn tần suất gửi bài

  async function send(mode) {
    if (busy || waiting || !buttons.length) return;
    const code = getCode();
    if (!code.trim()) { showError("Bạn chưa viết câu SQL nào."); return; }
    setBusy(true);
    resultEl.innerHTML = `<div class="judging"><span class="spinner"></span>${
      mode === "run" ? "Đang chạy trên dữ liệu mẫu" : "Đang chấm trên toàn bộ test"}…</div>`;
    try {
      const body = new URLSearchParams({ code, mode });
      if (assignmentId) body.set("assignment", assignmentId);
      if (contestId) body.set("contest", contestId);
      const res = await fetch(submitUrl, { method: "POST", headers: { "X-CSRFToken": csrf }, body });
      const data = await res.json();
      if (res.status === 429) waitBeforeRetry(data.retry_after);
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

  function setBusy(on) {
    busy = on;
    buttons.forEach((b) => { b.disabled = on || waiting; });
  }

  function waitBeforeRetry(seconds) {
    waiting = true;
    setTimeout(() => {
      waiting = false;
      setBusy(busy);
    }, seconds * 1000);
  }

  // ---------- Hiển thị ----------
  const esc = (s) => String(s).replace(/[&<>"']/g, (c) => (
    { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const cell = (v) => (v === null ? '<span class="null">NULL</span>' : esc(v));
  const isNum = (v) => typeof v === "number";

  function table(columns, rows, caption, tone, total) {
    const head = columns ? `<thead><tr>${columns.map((c) => `<th>${esc(c)}</th>`).join("")}</tr></thead>` : "";
    const body = rows.length
      ? rows.map((r) => `<tr>${r.map((v) => `<td${isNum(v) ? ' class="n"' : ""}>${cell(v)}</td>`).join("")}</tr>`).join("")
      : `<tr><td class="muted">(không có dòng nào)</td></tr>`;
    const more = total && total > rows.length ? ` · hiện ${rows.length}/${total}` : ` · ${rows.length} dòng`;
    return `<div><div class="caption ${tone || ""}">${caption}<span style="text-transform:none;font-weight:400">${more}</span></div>
      <div class="data-wrap"><table class="data-table">${head}<tbody>${body}</tbody></table></div></div>`;
  }

  function render(data) {
    const d = data.detail || {};
    const tests = d.tests || [];
    const v = esc(data.verdict);

    let html = `<div class="verdict-banner v-${v}">
      <span class="title">${esc(data.verdict_label)}</span>
      <span class="facts">`;
    if (d.total) html += `<span>${d.passed}/${d.total} test</span>`;
    if (data.time_ms != null) html += `<span>${data.time_ms} ms</span>`;
    if (data.mode === "submit") html += `<span><strong>${data.score}</strong> điểm</span>`;
    else html += `<span class="muted">Chạy thử · không tính điểm</span>`;
    html += `</span><a href="${esc(data.url)}">Chi tiết →</a></div>`;
    if (d.error) html += `<p class="error">${esc(d.error)}</p>`;

    if (tests.length > 1) {
      html += `<div class="test-chips">${tests.map((t, i) =>
        `<span class="test-chip v-${esc(t.verdict)}" title="${esc(t.message || t.verdict)}"><span class="dot"></span>Test ${i + 1}${t.is_sample ? " · mẫu" : ""}</span>`).join("")}</div>`;
    }

    tests.forEach((t, i) => {
      const hasTables = t.actual || (t.missing && t.missing.length) || (t.extra && t.extra.length);
      if (t.verdict === "AC" && !hasTables) return;  // test đúng: chip ở trên là đủ
      html += `<div class="test-detail">
        <div class="test-detail-head">Test ${i + 1}${t.is_sample ? " (mẫu)" : ""}
          <span class="verdict v-${esc(t.verdict)}">${esc(t.verdict)}</span>
          <span class="muted small" style="font-weight:400">${t.time_ms} ms</span></div>`;
      if (t.message) html += `<div class="msg-line ${t.verdict === "AC" ? "muted" : "error"}">${esc(t.message)}</div>`;
      if (hasTables) {
        html += `<div class="compare">`;
        if (t.actual) html += table(t.actual.columns, t.actual.rows, "Kết quả của bạn", "", t.actual.total_rows);
        if (t.expected) html += table(t.expected.columns, t.expected.rows, "Kết quả mong đợi", "ok", t.expected.total_rows);
        if (t.missing && t.missing.length) html += table(null, t.missing, "Dòng bị thiếu", "bad");
        if (t.extra && t.extra.length) html += table(null, t.extra, "Dòng bị thừa", "bad");
        html += `</div>`;
      }
      html += `</div>`;
    });
    resultEl.innerHTML = html;
  }

  function showError(msg) {
    resultEl.innerHTML = `<div class="verdict-banner v-RE"><span class="title" style="font-size:1rem">${esc(msg)}</span></div>`;
  }
})();
