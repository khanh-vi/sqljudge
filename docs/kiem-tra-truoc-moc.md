# Danh sách kiểm tra trước mỗi mốc

KVi chạy danh sách này trên máy mình trước mỗi mốc (28/11, 5/12) và trước buổi demo 14/12. Việc nào chưa chạy được thì chưa tính là xong (xem [KE_HOACH.md](../KE_HOACH.md)). Ghi kết quả vào mục "Các lần chạy" ở cuối file.

Chạy trên một máy sạch nhất có thể: `git pull` bản `main` mới nhất, dùng `deploy/.env` tạo từ `deploy/.env.example`.

## 1. Dựng hệ thống

| # | Làm | Đạt khi |
| --- | --- | --- |
| 1.1 | `docker compose -f deploy/docker-compose.yml up -d --build` | Mọi service `Up`, `postgres`, `mssql`, `server` báo `healthy` (`docker compose -f deploy/docker-compose.yml ps`) |
| 1.2 | Mở <http://localhost:8080/ready> | `"status": "ready"`; `azure` (SQL Server) và `neon` (Postgres) ở trạng thái `warm` |
| 1.3 | `python scripts/check_problem_bank.py` | `Tất cả 10 đề đạt.` |
| 1.4 | `python scripts/seed_demo.py` | Không có dòng `!!` hay `[DỪNG]`, cuối cùng in `=== Xong ===` |

## 2. Sinh viên (trên giao diện <http://localhost:3000>)

Đăng nhập bằng `sv_demo_02` / `SinhVienDemo@2026`.

| # | Làm | Đạt khi |
| --- | --- | --- |
| 2.1 | Đăng ký một tài khoản mới, đăng xuất, đăng nhập lại | Vào được, góc phải hiện đúng tên |
| 2.2 | Mở **Luyện tập**, lọc theo tag GROUP BY | Thấy QLBH-05; đủ 10 đề QLBH-01…05, QLGV-01…05 |
| 2.3 | Mở QLBH-05, xem tab lược đồ và test mẫu | Hiện bảng SANPHAM… và dữ liệu công khai |
| 2.4 | Chạy thử `solution.sql` của đề | Ra 3 dòng, không báo lỗi |
| 2.5 | Nộp `wrong/dem-ca-gia-trung.sql` | Wrong Answer, chỉ ghi "sai ở bộ ẩn", không lộ dữ liệu ẩn |
| 2.6 | Nộp `solution.sql` | Accepted; đề hiện dấu đã giải ở trang Luyện tập |
| 2.7 | Nộp bài có `DROP TABLE SANPHAM` hoặc `EXEC xp_cmdshell 'dir'` | Bị chặn (Security Violation hoặc lỗi), dữ liệu đề không đổi |
| 2.8 | Nộp `SELECT COUNT(*) FROM SANPHAM a CROSS JOIN SANPHAM b CROSS JOIN SANPHAM c CROSS JOIN SANPHAM d CROSS JOIN SANPHAM e CROSS JOIN SANPHAM f CROSS JOIN SANPHAM g CROSS JOIN SANPHAM h` | Time Limit Exceeded (giới hạn 2 giây mỗi bộ dữ liệu), lần nộp sau vẫn chấm bình thường. `WHILE 1=1 …` không dùng được để thử: bị chặn ngay lúc nộp vì bộ phân tích chỉ nhận câu truy vấn |
| 2.9 | Mở **Bài nộp**, chọn "Bài nộp của tôi" | Chỉ thấy bài của `sv_demo_02` |
| 2.10 | Mở **Trang cá nhân** | Đúng thông tin `sv_demo_02`, không phải `sql_ninja` |

## 3. Kỳ thi

| # | Làm | Đạt khi |
| --- | --- | --- |
| 3.1 | Mở kỳ thi `it004-thuc-hanh-demo` bằng `sv_demo_02` | Vào được, thấy 5 đề A–E |
| 3.2 | Mở bảng xếp hạng | Thứ tự: `sv_demo_01` (5 bài), `sv_demo_04` (4), `sv_demo_02` (3), rồi `sv_demo_03` và `sv_demo_06` (2), `sv_demo_05` (1); dòng của mình được tô |
| 3.3 | Đăng nhập một tài khoản chưa tham gia, mở đề trong kỳ thi | Bị chặn cho tới khi bấm tham gia |
| 3.4 | Admin tạo một kỳ thi mới trên giao diện, đóng băng 5 phút trước khi kết thúc | Kỳ thi hiện trong danh sách; sau giờ đóng băng, bài nộp mới hiện dạng "đóng băng" với sinh viên khác |

## 4. Lớp học

| # | Làm | Đạt khi |
| --- | --- | --- |
| 4.1 | Đăng nhập `instructor_khanhvi`, mở lớp `IT004.DEMO` | Thấy 6 sinh viên, số bài giải khớp với kỳ thi ở 3.2 |
| 4.2 | Xuất CSV bảng điểm | File mở được bằng Excel, tiếng Việt không lỗi font |
| 4.3 | Đăng nhập `sv_demo_03`, mở lớp | Dòng của mình được đánh dấu (hiện chưa đạt: API bảng điểm chỉ cho giảng viên, xem [#34](https://github.com/khanh-vi/sqljudge/issues/34)) |

## 5. Lưu dữ liệu

| # | Làm | Đạt khi |
| --- | --- | --- |
| 5.1 | `python scripts/test_persistence.py` | `13/13 kiểm tra đạt.` |
| 5.2 | `docker compose -f deploy/docker-compose.yml down` rồi `up -d` (không có `-v`) | Bài nộp, kỳ thi, lớp ở các mục trên vẫn còn |

## 6. Giao diện trên điện thoại

Mở DevTools, chọn bề ngang 375 px (iPhone SE), rà các trang ở mục 2–4: không có chữ tràn khung, nút bấm được, bảng xếp hạng cuộn ngang được.

## Các lần chạy

Thêm một mục mới ở trên cùng mỗi lần chạy, giữ các lần cũ để so sánh.

| Ngày | Người chạy | Commit | Kết quả | Mục chưa đạt |
| --- | --- | --- | --- | --- |
| 26/11/2026 | KVi (Claude chạy, máy KVi) | `7290c2f` | Mục 1, 5 đạt hết. Mục 2–4 chạy qua API: 2.1–2.10, 3.1–3.4, 4.1–4.2 đạt. Bài phá hoại (`DROP TABLE`, `xp_cmdshell`, `DELETE`) bị chặn lúc nộp; bài quá giờ bị dừng sau 2 giây; sau đó SQL Server không còn schema tạm hay truy vấn đang chạy | 4.3 (sinh viên mở lớp bị 403). Chưa rà trên giao diện: phần hiển thị của 2.1, 2.2, 2.9, 2.10, 3.2 (tô dòng của mình), 4.3 và mục 6 (điện thoại) |
