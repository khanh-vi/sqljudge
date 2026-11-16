'use client';

import Link from 'next/link';
import { ArrowRight, CircleCheck, Database, ListChecks, Send, Shield, Table, Target, Trophy, Users, Zap } from 'lucide-react';
import { getDataProvider } from '@/services/data-provider';
import { contestStatus, useAsync, useNow } from '@/lib/ui';
import { isContestJoinedLocally } from '@/services/auth-role';
import { HomeMockup } from '@/components/HomeMockup';
import { ContestCard } from '@/components/ContestCard';

export default function HomePage() {
  const provider = getDataProvider();
  const now = useNow(30000);
  const { data } = useAsync(async () => {
    const [problems, contests, submissions] = await Promise.all([
      provider.getProblems(),
      provider.getContests(),
      provider.getSubmissions(1000),
    ]);
    return { problems, contests, submissions };
  }, []);

  const live = data && now !== null
    ? data.contests
        .filter((c) => contestStatus(c, now) !== 'ended')
        .sort((a, b) => Date.parse(a.start_time) - Date.parse(b.start_time))
    : [];
  const first = live[0];
  const solved = data?.problems.filter((p) => p.is_solved).length ?? 0;
  const accepted = data?.submissions.filter((s) => s.verdict === 'Accepted').length ?? 0;

  return (
    <>
      <section className="hero">
        {first && now !== null ? (
          <Link className="pill" href={`/contests/${first.slug}`}>
            <b>{contestStatus(first, now) === 'running' ? 'Đang thi' : 'Sắp thi'}</b>{first.title} <ArrowRight />
          </Link>
        ) : (
          <Link className="pill" href="/problems"><b>Mới</b>Sơ đồ CSDL &amp; so sánh bảng kết quả <ArrowRight /></Link>
        )}

        <h1>Viết SQL. Chấm ngay.<br /><span className="grad-text">Biết chính xác sai ở đâu.</span></h1>
        <p className="lead">
          Nền tảng luyện và thi SQL cho học sinh, sinh viên: đề có test ẩn, bài tập của lớp,
          kỳ thi với bảng xếp hạng trực tiếp. Mỗi bài nộp chạy trên dữ liệu thật trong chưa đầy một giây.
        </p>
        <div className="hero-actions">
          <Link className="btn btn-glow btn-lg" href="/problems">Bắt đầu luyện tập <ArrowRight /></Link>
          <Link className="btn btn-lg" href="/contests"><Trophy /> Vào kỳ thi</Link>
        </div>
        <p className="hero-note">Miễn phí · Không cần cài đặt · Chạy ngay trên trình duyệt</p>

        <HomeMockup />
      </section>

      <div className="stats-band">
        <div className="stats">
          <div className="stat"><div className="ico"><ListChecks /></div><div className="value grad-text">{data?.problems.length ?? '–'}</div><div className="label">Đề luyện tập</div></div>
          <div className="stat"><div className="ico"><Send /></div><div className="value">{data?.submissions.length ?? '–'}</div><div className="label">Lượt nộp bài</div></div>
          <div className="stat"><div className="ico"><CircleCheck /></div><div className="value">{data ? accepted : '–'}</div><div className="label">Bài được chấp nhận</div></div>
          <div className="stat">
            <div className="ico"><Target /></div>
            <div className="value">{data ? solved : '–'}<span className="muted" style={{ fontSize: '1.1rem' }}>/{data?.problems.length ?? '–'}</span></div>
            <div className="label">Đề bạn đã giải</div>
          </div>
        </div>
      </div>

      <div className="container">
        <section className="section" style={{ paddingTop: 56 }}>
          <div className="section-head">
            <span className="kicker">// tính năng</span>
            <h2>Mọi thứ để học SQL <span className="grad-text">thật sự hiểu</span></h2>
            <p>Không chỉ báo đúng hay sai. SQL Judge cho bạn thấy bảng kết quả, dòng thiếu, dòng thừa, và vì sao.</p>
          </div>

          <div className="bento">
            <div className="card glow-border b-4"><div className="card-body">
              <div className="ico"><Table /></div>
              <h3>So sánh bảng kết quả từng dòng</h3>
              <p>Sai ở test mẫu? Bạn thấy ngay dòng nào bị thiếu, dòng nào thừa, sai thứ tự hay sai số cột.</p>
              <div className="visual diff-demo">
                <div><div className="cap">Kết quả của bạn</div>
                  <table><tbody><tr><th>name</th><th>so_nv</th></tr><tr><td>IT</td><td>2</td></tr><tr><td>Kế toán</td><td>1</td></tr></tbody></table></div>
                <div><div className="cap">Mong đợi</div>
                  <table><tbody><tr><th>name</th><th>so_nv</th></tr><tr><td>IT</td><td>2</td></tr><tr><td>Kế toán</td><td>1</td></tr><tr className="bad"><td>Marketing</td><td>0</td></tr></tbody></table></div>
              </div>
            </div></div>

            <div className="card glow-border b-2"><div className="card-body">
              <div className="ico violet"><Shield /></div>
              <h3>Test ẩn bắt lỗi kinh điển</h3>
              <p>NULL, bảng rỗng, giá trị trùng, JOIN thay vì LEFT JOIN, viết cứng id…</p>
              <div className="visual test-row"><span>#1 AC</span><span className="x">#2 WA</span><span>#3 AC</span><span className="x">#4 WA</span></div>
            </div></div>

            <div className="card glow-border b-2"><div className="card-body">
              <div className="ico amber"><Users /></div>
              <h3>Lớp học &amp; bài tập</h3>
              <p>Giáo viên tạo lớp, giao bài có hạn nộp, xuất bảng điểm ra Excel.</p>
              <div className="visual join-demo grad-text">K7M2XQ9P</div>
            </div></div>

            <div className="card glow-border b-4"><div className="card-body">
              <div className="ico"><Trophy /></div>
              <h3>Kỳ thi với bảng xếp hạng trực tiếp</h3>
              <p>Thể thức ICPC hoặc IOI, penalty, người giải đầu tiên, đóng băng phút cuối, mở băng khi trao giải.</p>
              <div className="visual mini-board">
                <div><span className="r">1</span><span>thisinh_a</span><span className="c first">+</span><span className="c ac">+1</span><span className="c q">?1</span></div>
                <div><span className="r">2</span><span>thisinh_b</span><span className="c ac">+</span><span className="c first">+2</span><span /></div>
                <div><span className="r">3</span><span>hocsinh</span><span className="c ac">+</span><span className="c wa">−3</span><span /></div>
              </div>
            </div></div>

            <div className="card glow-border b-3"><div className="card-body">
              <div className="ico violet"><Database /></div>
              <h3>Sơ đồ CSDL ngay trên đề</h3>
              <p>Bảng, cột, kiểu dữ liệu, khoá chính và khoá ngoại hiển thị trực quan. Không cần đọc CREATE TABLE.</p>
              <div className="visual schema" style={{ gridTemplateColumns: 'repeat(2,minmax(0,1fr))' }}>
                <div className="schema-table"><header><Table />departments</header><ul>
                  <li><span><span className="key key-pk">PK</span></span><span>id</span><span className="type">integer</span></li>
                  <li><span /><span>name</span><span className="type">text</span></li></ul></div>
                <div className="schema-table"><header><Table />employees</header><ul>
                  <li><span><span className="key key-pk">PK</span></span><span>id</span><span className="type">integer</span></li>
                  <li><span><span className="key key-fk">FK</span></span><span>department_id</span><span className="type">integer</span><span className="fk-ref">→ departments.id</span></li></ul></div>
              </div>
            </div></div>

            <div className="card glow-border b-3"><div className="card-body">
              <div className="ico amber"><Zap /></div>
              <h3>An toàn &amp; nhanh</h3>
              <p>Mỗi bài nộp chạy trong một CSDL riêng, có giới hạn thời gian, chặn lệnh nguy hiểm.</p>
              <div className="visual" style={{ display: 'grid', gap: '.5rem' }}>
                <div className="test-detail" style={{ margin: 0, display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}><span className="mono small">WITH RECURSIVE c(x) AS (… vô hạn …)</span><span className="verdict v-TLE">TLE</span></div>
                <div className="test-detail" style={{ margin: 0, display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}><span className="mono small">ATTACH DATABASE &apos;/etc/passwd&apos; …</span><span className="verdict v-RE">Bị chặn</span></div>
                <div className="test-detail" style={{ margin: 0, display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}><span className="mono small">DROP TABLE employees;</span><span className="verdict v-AC">Chỉ CSDL tạm</span></div>
              </div>
            </div></div>
          </div>
        </section>

        {live.length > 0 && now !== null && (
          <section className="section">
            <div className="page-head">
              <div><span className="kicker">// kỳ thi</span><h2 style={{ margin: '.3rem 0 0', fontSize: '1.6rem', fontWeight: 800 }}>Đang và sắp diễn ra</h2></div>
              <Link href="/contests">Xem tất cả <ArrowRight /></Link>
            </div>
            <div className="cards">
              {live.map((c) => <ContestCard key={c.id} contest={c} now={now} joined={isContestJoinedLocally(c.slug)} />)}
            </div>
          </section>
        )}

        <div className="cta">
          <h2>Sẵn sàng viết câu <span className="grad-text">SELECT</span> đầu tiên?</h2>
          <p>Chọn một đề dễ, viết truy vấn và bấm Nộp bài. Mất chưa tới một phút để biết bạn đúng hay sai.</p>
          <div className="hero-actions">
            <Link className="btn btn-glow btn-lg" href="/problems">Vào trang luyện tập <ArrowRight /></Link>
          </div>
        </div>
      </div>
    </>
  );
}
