'use client';

import * as React from 'react';

// Cửa sổ mô phỏng ở trang chủ: gõ câu SQL sai (JOIN) → WA, rồi sửa thành LEFT JOIN → AC, lặp lại.
const WRONG = 'SELECT d.name, COUNT(*) AS so_nv\nFROM departments d\nJOIN employees e\n  ON e.department_id = d.id\nGROUP BY d.id;';
const RIGHT = 'SELECT d.name, COUNT(e.id) AS so_nv\nFROM departments d\nLEFT JOIN employees e\n  ON e.department_id = d.id\nGROUP BY d.id;';
const KEYWORDS = /^(SELECT|FROM|LEFT|JOIN|ON|GROUP|BY|AS|ORDER|WHERE)$/;

function Highlighted({ code }: { code: string }) {
  return (
    <>
      {code.split('\n').map((line, i) => (
        <React.Fragment key={i}>
          {i > 0 && '\n'}
          <span className="ln">{i + 1}</span>
          {line.split(/(\b\w+\b)/).map((tok, j) =>
            KEYWORDS.test(tok) ? <span key={j} className="k">{tok}</span>
              : tok === 'COUNT' ? <span key={j} className="f">{tok}</span>
                : /^\d+$/.test(tok) ? <span key={j} className="n">{tok}</span>
                  : tok,
          )}
        </React.Fragment>
      ))}
    </>
  );
}

type Phase = { typed: string; judging: boolean; result: 'ac' | 'wa' | null; press: boolean };

export function HomeMockup() {
  const [s, setS] = React.useState<Phase>({ typed: RIGHT, judging: false, result: 'ac', press: false });
  const editorRef = React.useRef<HTMLDivElement>(null);

  React.useEffect(() => {
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    let alive = true;
    let visible = true;
    const io = new IntersectionObserver(([e]) => { visible = e.isIntersecting; });
    if (editorRef.current) io.observe(editorRef.current);
    const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

    async function type(code: string) {
      for (let i = 0; i <= code.length && alive; i++) {
        setS({ typed: code.slice(0, i), judging: false, result: null, press: false });
        await sleep(code[i] === '\n' ? 120 : 28);
      }
    }
    async function judge(code: string, ok: boolean) {
      setS({ typed: code, judging: false, result: null, press: true });
      await sleep(160);
      setS({ typed: code, judging: true, result: null, press: false });
      await sleep(900);
      setS({ typed: code, judging: false, result: ok ? 'ac' : 'wa', press: false });
    }
    (async () => {
      while (alive) {
        while (alive && (!visible || document.hidden)) await sleep(500);
        await type(WRONG);
        if (!alive) break;
        await judge(WRONG, false);
        await sleep(2600);
        await type(RIGHT);
        if (!alive) break;
        await judge(RIGHT, true);
        await sleep(4200);
      }
    })();
    return () => { alive = false; io.disconnect(); };
  }, []);

  const typing = !s.judging && s.result === null && !s.press;

  return (
    <div className="mockup-stage" aria-hidden="true">
      <div className="mockup">
        <div className="mockup-bar"><i /><i /><i /><span className="url">sqljudge / problems / so-nhan-vien-moi-phong</span></div>
        <div className="mockup-body">
          <div className="mockup-left">
            <div className="tagrow"><span>Trung bình</span><span>JOIN</span><span>GROUP BY</span></div>
            <h4>Số nhân viên mỗi phòng ban</h4>
            <p>Với <b>mỗi phòng ban</b>, cho biết tên và số nhân viên. Phòng ban không có ai vẫn phải xuất hiện với số <b>0</b>.</p>
            <div className="mini-schema">
              <div><b>departments</b><span><em>PK</em>id</span><span>name</span></div>
              <div><b>employees</b><span><em>PK</em>id</span><span>name</span><span><em className="fk">FK</em>department_id</span><span>salary</span></div>
            </div>
          </div>
          <div className="mockup-right">
            <div className="mockup-editor" ref={editorRef}>
              <Highlighted code={s.typed} />
              {typing && <span className="caret" />}
            </div>
            <div className="mockup-actions"><span>▶ Chạy thử</span><span className={`go${s.press ? ' press' : ''}`}>Nộp bài</span></div>
            <div className="mockup-result">
              <div className={`mockup-judging${s.judging ? ' show' : ''}`}><span className="spinner" />Đang chấm trên 4 bộ test…</div>
              <div className={`mockup-verdict${s.result ? ` show ${s.result}` : ''}`}>
                {s.result === 'ac' && <>✓ Chính xác <small>4/4 test · 2 ms · 100 điểm</small></>}
                {s.result === 'wa' && <>✗ Sai kết quả <small>2/4 test · thiếu 1 dòng ở test mẫu</small></>}
              </div>
              <table className={`mockup-table${s.result ? ' show' : ''}`}>
                <tbody>
                  <tr><th>name</th><th>so_nv</th></tr>
                  <tr><td>IT</td><td>2</td></tr>
                  <tr><td>Kế toán</td><td>1</td></tr>
                  {s.result === 'wa'
                    ? <tr className="miss"><td>Marketing</td><td>0  ← thiếu</td></tr>
                    : <tr><td>Marketing</td><td>0</td></tr>}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
