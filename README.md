# SQL Judge

[![CI](https://github.com/khanh-vi/sqljudge/actions/workflows/ci.yml/badge.svg)](https://github.com/khanh-vi/sqljudge/actions/workflows/ci.yml)

Hệ thống chấm bài SQL trực tuyến (kiểu LQDOJ/VNOJ/wecode nhưng dành cho SQL).
Stack: **Django** + **Celery/Redis** (hàng đợi chấm) + **PostgreSQL** (DB chính) + **judge core**
chạy bài nộp trên **SQLite in-memory**.

## Cấu trúc

```
sqljudge/
├── judge/                 # Judge core – Python thuần, KHÔNG phụ thuộc Django
│   ├── runner.py          #   Sandbox SQLite: timeout, giới hạn dòng, chặn ATTACH/PRAGMA
│   ├── compare.py         #   So sánh bảng kết quả (thứ tự, NULL, số thực, diff)
│   ├── grader.py          #   Chấm qua nhiều testcase -> verdict
│   ├── verdicts.py        #   AC / WA / TLE / OLE / RE / IE
│   └── test_judge.py      #   Unit test cho judge
├── problems/              # App đề bài: Problem, TestCase, Tag, trang admin, seed đề mẫu
├── submissions/           # App bài nộp: model, Celery task chấm, API nộp/xem trạng thái
├── classrooms/            # App lớp học: lớp, thành viên, bài tập có hạn nộp, bảng điểm
│   └── scoring.py         #   Tính điểm (điểm cao nhất, trừ điểm nộp muộn)
├── contests/              # App kỳ thi: đăng ký, đề A/B/C, bảng xếp hạng, đóng băng
│   └── scoreboard.py      #   Bảng xếp hạng ICPC / IOI
├── accounts/              # Đăng ký
├── config/                # settings, urls, celery
├── templates/, static/    # Giao diện (Monaco editor qua CDN, có fallback textarea)
├── Dockerfile, docker-compose.yml
└── requirements.txt
```

## Chạy trên máy (dev, không cần Redis/Postgres)

Mặc định dùng SQLite cho DB chính và `JUDGE_EAGER=1` (chấm ngay trong tiến trình web).

```bash
python -m venv .venv
.venv\Scripts\activate            # Windows  (Linux/macOS: source .venv/bin/activate)
pip install -r requirements.txt
python manage.py migrate
python manage.py seed_problems    # nạp 3 đề mẫu
python manage.py createsuperuser  # tài khoản admin để tạo đề
python manage.py runserver
```

Mở http://localhost:8000 (trang làm bài) và http://localhost:8000/admin (tạo đề).

## Chạy test

```bash
python -m unittest judge.test_judge   # chỉ judge core, không cần cài gì
python manage.py test                 # toàn bộ (judge + luồng nộp bài)
```

CI (GitHub Actions) tự chạy `check`, kiểm tra migration và toàn bộ test khi push lên `main` và trên mọi PR vào `main`.

## Chạy bằng Docker (gần với production)

```bash
cp .env.example .env    # rồi sửa SECRET_KEY, mật khẩu
docker compose up --build
docker compose exec web python manage.py seed_problems
docker compose exec web python manage.py createsuperuser
```

Judge worker chạy trong container riêng, giới hạn 512MB RAM / 1 CPU.

## Cách chấm một bài

1. Mỗi testcase = `schema_sql` (của đề) + `data_sql` (của test) → một CSDL SQLite mới trong RAM.
2. Chạy **lời giải mẫu** → bảng kết quả mong đợi.
3. Chạy **bài nộp** trên một CSDL mới khác → bảng kết quả thực tế.
   - Bài `SELECT`: chạy đúng một câu truy vấn.
   - Bài `MODIFY` (INSERT/UPDATE/DELETE): chạy script, sau đó chạy `check_sql` để lấy trạng thái cuối.
4. So sánh: số cột, giá trị (làm tròn số thực, NULL), thứ tự dòng nếu `order_matters`.
5. Verdict tổng = verdict của test sai đầu tiên. Điểm = `points × số test đúng / tổng số test`.

**Chạy thử** chỉ dùng test mẫu và hiện cả hai bảng kết quả. **Nộp bài** chạy mọi test và không
hiện dữ liệu test ẩn.

## Lớp học

**Cấp quyền giáo viên:** vào `/admin` → *Users* → chọn tài khoản → thêm vào nhóm **"Giáo viên"**
(nhóm này được tạo tự động khi `migrate`). Muốn giáo viên tự soạn đề trong admin thì bật thêm
**Staff status**.

Luồng sử dụng:

1. Giáo viên vào **Lớp học → + Tạo lớp**, hệ thống sinh **mã tham gia** 8 ký tự (có thể đổi mã, khoá lớp).
2. Học sinh vào **Lớp học**, nhập mã để tham gia (không phân biệt hoa/thường).
3. Giáo viên **tạo bài tập**: chọn đề, thời điểm mở, hạn nộp, có cho nộp muộn không và trừ bao nhiêu %.
   - Đề **không công khai** chỉ làm được qua bài tập, không hiện ở trang Luyện tập.
   - Bài tập chưa đến giờ mở hoặc đang ẩn thì học sinh không vào được.
4. **Bảng điểm**: mỗi ô là điểm cao nhất của học sinh cho đề đó (bài muộn đã bị trừ %),
   bấm vào để xem bài nộp. Nút **Tải CSV** xuất ra file mở được bằng Excel.

Bài nộp ở trang Luyện tập không được tính vào điểm bài tập.

## Kỳ thi

Tạo kỳ thi trong `/admin` → *Kỳ thi* (giáo viên trong nhóm "Giáo viên" + Staff status làm được;
mỗi giáo viên chỉ thấy kỳ thi của mình). Chọn đề, ký hiệu A, B, C... được đặt tự động.

- **Công khai** hoặc **chỉ dành cho một lớp** (trường "Chỉ dành cho lớp").
  Giáo viên của lớp đó là ban tổ chức.
- Thí sinh **đăng ký** trước hoặc trong giờ thi. Đề chỉ hiện khi kỳ thi bắt đầu.
- Hết giờ: ai xem được kỳ thi đều làm lại được, nhưng không tính vào bảng xếp hạng.
- Ban tổ chức không đăng ký được, bài nộp của họ không lên bảng.

**Thể thức ICPC:** xếp theo số bài đúng, rồi penalty = phút AC + `penalty_minutes` × số lần sai
trước đó. Lỗi SQL (RE) giống lỗi biên dịch nên **không bị phạt**. Nộp lại sau khi AC không ảnh hưởng.
Ô tô đậm là người giải đầu tiên.

**Thể thức IOI:** mỗi đề lấy điểm cao nhất (điểm tính theo số test đúng), xếp theo tổng điểm.

**Đóng băng:** đặt `freeze_minutes` > 0. Trong N phút cuối, bài nộp mới hiện là `?` với thí sinh
(ban tổ chức vẫn thấy bảng thật). Sau khi kết thúc, ban tổ chức bấm **Mở băng** trên bảng xếp hạng.

Bảng xếp hạng tự làm mới mỗi 10 giây (chỉ khi tab đang mở và kỳ thi chưa xong).

## Viết đề tốt

Test ẩn phải "bẫy" được các lỗi hay gặp, nếu không lời giải sai vẫn AC:

- giá trị `NULL`, bảng rỗng, phòng ban không có nhân viên (`JOIN` vs `LEFT JOIN`);
- giá trị bằng nhau ở biên (`>` vs `>=`), lương trùng nhau (tie-break khi `ORDER BY`);
- id khác với test mẫu (chặn viết cứng `WHERE id = 1`).

Trong admin, chọn đề → action **"Kiểm tra lời giải mẫu"** để chắc lời giải mẫu chạy được trên mọi test.

## Việc tiếp theo (roadmap)

- [x] Giới hạn tần suất nộp bài (rate limit)
- [x] Lớp học + bài tập có hạn nộp + xuất bảng điểm
- [ ] Phát hiện bài làm giống nhau trong cùng bài tập
- [x] Contest + bảng xếp hạng (ICPC/IOI, đóng băng, tự làm mới)
- [ ] Bảng xếp hạng qua WebSocket khi số thí sinh lớn (hiện tại: polling 10 giây)
- [ ] Cache bảng xếp hạng vài giây để giảm tải khi nhiều người cùng xem
- [ ] Hiển thị sơ đồ ERD từ schema
- [ ] Hỗ trợ SQL Server/PostgreSQL/MySQL làm dialect chấm bài
- [ ] Cache kết quả lời giải mẫu thay vì chạy lại mỗi lần chấm
