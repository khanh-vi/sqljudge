# Kế hoạch nhóm SQL Judge

Cập nhật: 11/12/2026 · Nhóm trưởng: KVi

## Tổng quan

Đợt này nhóm vẫn làm 4 tính năng chính: ôn tập, chấm bài, lớp học, kỳ thi. Hạn giữ nguyên: demo nội bộ 21/11, chốt tính năng 5/12, demo cuối 14/12.

Hai thay đổi so với kế hoạch ngày 07/11:

- **Nền tảng mới.** Từ 07/11 đến 14/11, Huy viết lại dự án: server bằng Rust (`backend/`, `crates/`), giao diện bằng Next.js (`frontend/`). Bản Django chuyển vào `legacy/django`, vẫn chạy được và vẫn có trong CI.
- **Chấm bằng SQL Server.** Môn học dạy trên SSMS nên sinh viên viết T-SQL (`TOP`, `GETDATE()`, `N'...'`). Bài nộp sẽ được chấm trên SQL Server thật (Azure SQL), không chấm trên SQLite hay MySQL nữa. Huy đã làm phần chạy bài trên SQL Server, mở cho sinh viên từ 23/11.

Tình trạng ngày 26/11 ([repo](https://github.com/khanh-vi/sqljudge), việc chi tiết trên [bảng tiến độ](https://github.com/users/khanh-vi/projects/1)):

- **Chấm bài:** chấm theo dữ liệu của từng đề, đáp án tạo từ lời giải mẫu, sinh viên đã nộp và chạy thử T-SQL được. Có hàng đợi và nhóm kết nối để chấm nhiều bài cùng lúc (mặc định 4). Còn thiếu:
  - Chưa kiểm chứng trên Azure SQL thật (dừng bài quá giờ, dọn schema, cách ly, bài phá hoại), vì chưa có database Azure.
  - Chưa ghi kết quả thử tải; `column_names = "match"` chưa hỗ trợ.
- **Lưu dữ liệu:** tài khoản, đề, bài nộp, kỳ thi lưu trong Postgres; kiểm thử tắt/mở server đạt 13/13 ([kiem-thu-luu-du-lieu.md](docs/kiem-thu-luu-du-lieu.md)).
- **Đề:** đủ 10 đề T-SQL của KVi (QLBH-01…05, QLGV-01…05), mỗi môi trường có 3 bộ ẩn.
- **Giao diện:** có đăng nhập, đăng ký; Luyện tập, Làm bài, Bài nộp, Kỳ thi nối với server thật. `docker compose` mặc định chạy chế độ `live`. Có dữ liệu demo (`scripts/seed_demo.py`).
- **Lớp học:** server mới có xem danh sách lớp, bảng điểm, xuất CSV. Chưa có tạo lớp, vào lớp bằng mã, bài tập, nộp muộn; chưa có trang soạn đề.
- **Kỳ thi:** có API tạo kỳ thi, tham gia, bảng xếp hạng tính từ bài nộp thật. Chưa chạy trọn ICPC/IOI có đóng băng, chưa thử 100 thí sinh.
- **Triển khai:** chưa có bản trên mạng. Database Azure chưa tạo được (subscription bị khóa).
- **GitHub:** chưa bật được branch protection vì repo private ở gói Free ([#42](https://github.com/khanh-vi/sqljudge/issues/42)).


- **Đã xong:**
  - Thư viện dịch đại số quan hệ (ký hiệu chương 3) sang T-SQL: `frontend/src/lib/relalg.ts`. Có báo lỗi kèm dòng/cột và cho xem từng phép gán.
  - Thư viện phụ thuộc hàm: `frontend/src/lib/fd.ts`. Có bao đóng, khoá, dạng chuẩn, phủ tối thiểu, sinh đề theo số (seed) và chấm đáp án.
  - Trang `/on-thi`:
    - phần đại số quan hệ có sân tập, 7 đề và nộp bài chấm thật trên SQL Server;
    - phần phụ thuộc hàm có 4 dạng bài, tự nhập đề và xem lời giải từng bước.
  - 7 đề đại số quan hệ trên QLGV (`qlgv-ds01` … `qlgv-ds07`, tag `dai-so-quan-he`). Trang Làm bài của các đề này có link sang `/on-thi`.
- **Đã kiểm tra trên máy:**
  - `check_problem_bank.py` đạt cả 7 đề.
  - Nộp 28 trường hợp bằng `sv_demo_01`, kết quả đều đúng như dự kiến, gồm: không dùng phép gán, chuỗi 63 phép gán, phép chia, outer join, các phép sai cố ý.
  - Bài quá 64 KB bị giao diện chặn trước khi gửi.
  - `npm test` và typecheck đạt.
- **Còn lại:** xem các dòng "Ôn thi" trong bảng [Việc còn lại sau 11/12](#việc-còn-lại-sau-1112).

## Phân công

| Người | Tính năng chính | Việc cần làm | Kiểm thử | File / thư mục chính |
| --- | --- | --- | --- | --- |
| KVi | Tích hợp, demo + ôn tập | Môi trường chạy trên máy bằng một lệnh (`docker compose up`: Postgres, SQL Server, server, giao diện) kèm hướng dẫn "Chạy trên máy"; dữ liệu demo (tài khoản mẫu, đề, một lớp học, một kỳ thi có sẵn bài nộp); trang đăng nhập / đăng ký; nối trang Luyện tập và Làm bài với server thật; danh sách kiểm tra từ đầu đến cuối chạy trước mỗi mốc, kịch bản demo 14/12; cùng Huy chốt định dạng đề T-SQL và viết thành tài liệu; viết 10 đề T-SQL (SELECT, JOIN, GROUP BY, truy vấn con, INSERT/UPDATE/DELETE) có test bẫy lỗi và duyệt 10 đề của Thịnh; review mọi PR bằng cách kéo nhánh về chạy thử; giữ bảng tiến độ trên GitHub; tổng hợp báo cáo | Người mới clone repo làm theo hướng dẫn chạy được trong một lệnh; lời giải mẫu của mọi đề chạy đúng trên SSMS và trên hệ thống; danh sách kiểm tra chạy trọn trên máy; rà giao diện trên điện thoại | `deploy/docker-compose.yml`, `scripts/` (dữ liệu demo), `frontend/src/services/data-provider.ts`, trang đăng nhập và `frontend/src/app/(portal)/problems/`, `docs/`, `.github/` |
| Huy | Chấm bài SQL Server | Chấm theo dữ liệu của từng đề thay cho bảng `Employees` viết cứng; cho phép chạy lời giải mẫu để tạo đáp án (trang soạn đề của Thịnh cần, xong trước 25/11); chấm nhiều bài cùng lúc (thay giới hạn 1 bài bằng vài kết nối song song); kiểm chứng dừng bài quá giờ, dọn schema tạm và cách ly giữa các bài trên Azure; mở chấm T-SQL cho sinh viên sau khi kiểm chứng xong; chạy được cả với SQL Server trong Docker trên máy (cùng code với Azure, chỉ khác chuỗi kết nối) để demo không phụ thuộc Azure | Test với Azure SQL thật: đúng, sai, lỗi cú pháp, quá giờ, bài phá hoại (`xp_cmdshell`, `WHILE 1=1`, đụng bảng ngoài schema); thử nhiều bài nộp cùng lúc | `crates/fulgor-judge/src/sandbox/mssql.rs`, `crates/fulgor-ast/`, `backend/sqljudge-server/src/main.rs` (vòng lặp chấm), `backend/sqljudge-server/src/fixtures.rs` |
| Trí | Kỳ thi + lưu dữ liệu | Nền lưu dữ liệu xuống Postgres (Neon) trước 21/11: kết nối, chạy migration, lưu tài khoản, đề, bài nộp (phần chung cả nhóm dùng); sau 21/11 chuyển dữ liệu kỳ thi sang database; API tạo kỳ thi; bảng xếp hạng tính từ bài nộp thật, đóng băng; nối các trang kỳ thi và bảng xếp hạng trên giao diện với server thật; triển khai bản demo trên mạng (Vercel, Render, Azure); kiểm tra hạn mức miễn phí của Azure SQL | Tắt rồi mở server, dữ liệu vẫn còn; bảng xếp hạng với khoảng 100 thí sinh; chạy trọn một kỳ thi ICPC và một kỳ thi IOI có đóng băng | `backend/sqljudge-server/src/state.rs` (thay bằng tầng database), `migrations/`, `backend/sqljudge-server/src/routes/contests.rs`, `frontend/src/app/(portal)/contests/`, `deploy/Dockerfile.server` |
| Thịnh | Lớp học | API lớp học và bài tập; tự chuyển dữ liệu lớp học sang database; bảng điểm và xuất CSV từ bài nộp thật; nối các trang lớp học và bảng điểm trên giao diện với server thật; trang soạn đề và testcase cho giáo viên (cả API lẫn giao diện); viết 10 đề T-SQL bằng chính trang soạn đề này | Test bảng điểm, nộp muộn, xuất CSV; chạy trọn luồng từ tạo lớp đến xuất điểm; 10 đề nhập qua trang soạn đề chấm đúng | `backend/sqljudge-server/src/routes/` (thêm `classes.rs`), `frontend/src/app/(portal)/classes/`, trang soạn đề mới trong `frontend/src/app/(portal)/problems/` |

Nếu Trí hoặc Thịnh chưa quen Rust: PR đầu tiên làm cùng Huy (Huy hướng dẫn và review, không viết thay), các PR sau tự làm theo mẫu đó.

Chỗ có thể đụng nhau:

- **Tầng lưu dữ liệu của Trí** là nền cho mọi người. Trước 21/11 Trí chỉ làm phần chung (kết nối, migration, tài khoản, đề, bài nộp) và merge sớm nhất có thể. Sau đó mỗi người tự chuyển dữ liệu của tính năng mình sang database: Trí làm kỳ thi, Thịnh làm lớp học. Trong lúc chờ, Thịnh viết API lớp học trên kho dữ liệu trong RAM hiện có.
- **Trang soạn đề cần bộ chấm:** để tạo đáp án, trang soạn đề phải chạy lời giải mẫu trên SQL Server. Huy làm phần này trước 25/11 để Thịnh không bị chờ.
- **Định dạng đề** do KVi và Huy chốt trước 18/11. KVi và Thịnh viết đề, Huy dùng cho bộ chấm, Thịnh dùng cho trang soạn đề, nên không ai tự đổi định dạng mà không báo nhóm. Nếu trang soạn đề chưa xong trước 1/12, Thịnh viết 10 đề thẳng theo định dạng file như KVi để không trễ mốc 5/12.
- **Chạy trên máy và chạy trên mạng:** KVi giữ `deploy/docker-compose.yml` (chạy trên máy, dùng SQL Server trong Docker). Trí giữ cấu hình triển khai trên mạng (Render, Vercel, Azure). Ai thêm biến môi trường mới thì cập nhật cả hai nơi và báo nhóm.
- **Mỗi người tự nối giao diện của tính năng mình với server thật:** KVi làm đăng nhập, Luyện tập, Làm bài; Trí làm kỳ thi và bảng xếp hạng; Thịnh làm lớp học và bảng điểm. `frontend/src/services/data-provider.ts` là file chung, ai thêm API mới thì thêm hàm tương ứng vào file này trong cùng PR.
- **`frontend/src/app/globals.css`** do KVi giữ phần style chung. Style riêng của tính năng thêm vào một khối có chú thích tên tính năng.

## Việc còn lại sau 11/12

| # | Việc | Người | Ghi chú |
| --- | --- | --- | --- |
| 1 | Merge `main` vào `onthi/thu-vien` rồi mở PR | KVi | PR #52 đã merge; khi merge `main` vào nhánh này sẽ conflict ở cuối `globals.css`, xử lý bằng cách giữ cả hai khối CSS |
| 2 | Review PR Ôn thi, deploy `main` mới lên Render và Vercel ([#53](https://github.com/khanh-vi/sqljudge/issues/53)) | Huy | Render vẫn chạy bản `main` cũ |
| 3 | Thử lại `/on-thi` trên bản online (nộp đề đại số quan hệ, phụ thuộc hàm, điện thoại) | KVi | Sau khi deploy |
| 4 | Sửa bộ ẩn QLGV để bộ ẩn của các đề đại số quan hệ khác bộ công khai ([#54](https://github.com/khanh-vi/sqljudge/issues/54)) | Huy | Ảnh hưởng mọi đề QLGV, chạy lại `check_problem_bank.py` |
| 5 | Thêm đề đại số quan hệ (QLGV, QLBH) ([#55](https://github.com/khanh-vi/sqljudge/issues/55)) | Thịnh | Theo [dinh-dang-de.md](docs/dinh-dang-de.md), thêm tag `dai-so-quan-he` |
| 6 | Bộ đề phụ thuộc hàm cố định và lưu điểm ôn thi, cần API ([#56](https://github.com/khanh-vi/sqljudge/issues/56)); làm sau [#31](https://github.com/khanh-vi/sqljudge/issues/31), [#32](https://github.com/khanh-vi/sqljudge/issues/32) | Trí | Hiện phụ thuộc hàm chấm ngay trên trình duyệt, không lưu |
| 7 | Thêm đề đại số quan hệ vào dữ liệu mẫu (chế độ mock) | KVi | Chế độ mock hiện chưa có đề nào |
| 8 | Thêm luồng Ôn thi vào danh sách kiểm tra (#39) và kịch bản demo 14/12 | KVi | |
| 9 | Chốt có làm vẽ sơ đồ ER hay không | Cả nhóm | Mặc định chưa làm đợt này |
| 10 | Việc tồn: chạy seed `--copy-case` trên bản online; xoá project Vercel cũ `sqljudge` | KVi, Trí | |

## Đã cắt khỏi đợt này

- Chấm MySQL và PostgreSQL. Giao diện đã ẩn hai lựa chọn này vì bộ chấm hiện chỉ chạy chúng bằng SQLite.
- Phát hiện bài làm giống nhau (hiện chỉ trả dữ liệu mẫu).
- Đổi và quên mật khẩu.
- Sơ đồ CSDL kéo thả. Giao diện vẫn có sơ đồ bảng với khoá chính và khoá ngoại.

## Lịch trình

| Thời gian | Người | Việc |
| --- | --- | --- |
| 16/11 – 18/11 | KVi, Huy | Chốt định dạng đề T-SQL |
| 16/11 – 21/11 | Huy | Chấm theo dữ liệu từng đề |
| 16/11 – 21/11 | Trí | Tầng lưu dữ liệu, phần chung (tài khoản, đề, bài nộp) |
| 16/11 – 21/11 | KVi | Môi trường chạy trên máy bằng một lệnh, trang đăng nhập / đăng ký, nối Luyện tập và Làm bài với server |
| 16/11 – 21/11 | Trí | Kiểm tra hạn mức miễn phí Azure SQL |
| 16/11 – 21/11 | Thịnh | API lớp học và bài tập (trên RAM) |
| **21/11** | Cả nhóm | **Demo nội bộ** |
| 21/11 – 25/11 | Huy | Chạy lời giải mẫu để tạo đáp án (cho trang soạn đề) |
| 21/11 – 28/11 | Huy | Chấm nhiều bài cùng lúc, kiểm chứng an toàn trên Azure, mở cho sinh viên |
| 21/11 – 28/11 | Trí | Chuyển dữ liệu kỳ thi sang database, API tạo kỳ thi, bảng xếp hạng từ bài nộp thật, nối các trang kỳ thi |
| 21/11 – 28/11 | Thịnh | Trang soạn đề (API và giao diện), chuyển dữ liệu lớp học sang database |
| 21/11 – 5/12 | KVi | 10 đề T-SQL, duyệt đề của Thịnh, dữ liệu demo |
| **28/11** | Cả nhóm | **Kiểm tra: chấm SQL Server đã mở cho sinh viên chưa** |
| 28/11 – 5/12 | Trí | Triển khai bản demo, thử tải bảng xếp hạng |
| 28/11 – 5/12 | Huy | Thử nhiều bài nộp cùng lúc, sửa lỗi bộ chấm |
| 28/11 – 5/12 | Thịnh | Bảng điểm, CSV, nối các trang lớp học; 10 đề T-SQL nhập qua trang soạn đề |
| **5/12** | Cả nhóm | **Chốt tính năng** |
| 6/12 – 12/12 | Cả nhóm | Kiểm thử, sửa lỗi, viết báo cáo |
| 6/12 – 12/12 | KVi | Kịch bản demo 14/12, chạy thử demo trên máy |
| **14/12** | Cả nhóm | **Demo cuối đợt** |

Trước mỗi mốc (21/11, 28/11, 5/12), KVi chạy danh sách kiểm tra từ đầu đến cuối trên máy mình. Việc nào chưa chạy được thì chưa tính là xong.

Ở buổi demo nội bộ 21/11, hệ thống phải chạy trên máy KVi bằng một lệnh, với server thật, không dùng dữ liệu mẫu:

1. Đăng nhập trên giao diện.
2. Mở một đề lấy từ database.
3. Nộp bài T-SQL bằng tài khoản admin và được chấm đúng trên dữ liệu của chính đề đó.
4. Tắt rồi mở lại server, bài nộp vẫn còn.

Phương án dự phòng: nếu tới 28/11 chấm SQL Server vẫn chưa đủ an toàn để mở cho sinh viên, bản demo 14/12 tạm chấm bằng SQLite (code đã chạy được) và ghi rõ trong báo cáo. Nếu tới 21/11 server mới vẫn chưa lưu được dữ liệu, cả nhóm họp lại để quyết định có quay về bản Django trong `legacy/django` cho mốc 14/12 không.

## Quy trình làm việc chung

Mọi thay đổi vào `main` đều qua PR có người review, không ai push thẳng lên `main`.

- **Branch:** mỗi việc một branch, đặt tên `<mảng>/<việc>` bằng tiếng Anh, ví dụ `judge/per-problem-datasets`, `contests/create-api`.
- **PR:** nhỏ, mỗi PR một việc; mô tả đã làm gì và cách kiểm tra. Mở draft sớm để cả nhóm thấy tiến độ.
- **Review:** KVi review mọi PR và kéo nhánh về chạy thử trên máy trước khi merge. Huy review thêm các PR đụng vào `crates/` hoặc luồng chấm bài. Thêm một thành viên khác review chéo để ai cũng hiểu code của người khác.
- **Test:** tính năng mới kèm test. CI phải xanh mới được merge (Rust: `cargo fmt`, `cargo clippy`, `cargo test`; giao diện: typecheck, build, `npm test`). Test cần Azure SQL thật thì để chạy tay, không chạy trong CI.
- **Thay đổi lớn:** đổi công nghệ, đổi cấu trúc thư mục hay đổi định dạng dữ liệu phải bàn với cả nhóm trước khi làm.
- **Bí mật:** chuỗi kết nối Azure, mật khẩu admin, `JWT_SECRET` chỉ đặt trong biến môi trường của Render, không commit vào repo.
- **Giữ GitHub gọn gàng:** bật branch protection cho `main` ngay trong tuần này (bắt buộc 1 review + CI xanh). Mỗi việc trong bảng phân công tạo thành một GitHub Issue gán cho người phụ trách. KVi giữ bảng tiến độ (GitHub Project) với các cột Đang làm / Chờ review / Xong.

Còn chưa chốt:

- [ ] Hạn mức miễn phí của Azure SQL có đủ cho số lượt nộp của cả lớp không. Trí đã ước tính trong [azure-sql.md](docs/azure-sql.md), còn chờ kiểm chứng khi tạo được database.
