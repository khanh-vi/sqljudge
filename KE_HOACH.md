# Kế hoạch nhóm SQL Judge

Cập nhật: 07/11/2026 · Nhóm trưởng: KVi

## Tổng quan

Đợt này nhóm tập trung làm 4 tính năng chính chạy thật tốt: ôn tập, chấm bài, lớp học, kỳ thi (giống wecode, LeetCode). Nhóm làm từ 6/11 đến 14/12, mỗi người phụ trách một tính năng chính.

Tình trạng hiện tại ([repo](https://github.com/khanh-vi/sqljudge)):

- **Ôn tập:** đã có danh sách đề, bộ lọc, tiến độ theo độ khó. Mới có 3 đề mẫu, chưa có gợi ý và lời giải cho người học.
- **Chấm bài:** đã có sandbox SQLite, Chạy thử, Nộp bài, chấm lại trong admin. Mới có 10 test cho luồng nộp bài, chưa có giới hạn bộ nhớ trong sandbox, bài nộp có thể kẹt khi worker chết.
- **Lớp học:** đã có lớp, bài tập có hạn nộp, bảng điểm, xuất CSV. Giáo viên vẫn phải soạn đề trong `/admin`.
- **Kỳ thi:** đã có ICPC/IOI, đóng băng, bảng xếp hạng tự làm mới mỗi 10 giây. Giáo viên vẫn phải tạo kỳ thi trong `/admin`.
- 72 test đều chạy qua (`python manage.py test`), CI bằng GitHub Actions đã có trên `main`.

## Phân công

Mỗi người phụ trách một tính năng chính từ server đến giao diện, gồm cả kiểm thử. Tên B, C, D là tạm.

| Người | Tính năng chính | Việc cần làm | Kiểm thử | File / thư mục chính |
| --- | --- | --- | --- | --- |
| KVi | Ôn tập | Ngân hàng ít nhất 20 đề chia theo chủ đề (SELECT, JOIN, GROUP BY, truy vấn con, INSERT/UPDATE/DELETE), có test bẫy lỗi, viết bằng SQL chung để sau này chạy được trên SQL Server (tránh `LIMIT` và hàm riêng của SQLite); gợi ý và lời giải hiện sau khi AC; review và merge mọi PR; tổng hợp báo cáo | Lời giải mẫu của mọi đề chạy đúng trên mọi test; rà giao diện trên điện thoại và độ tương phản | `.github/`, `submissions/views.py`, `config/settings.py`, `problems/models.py`, `problems/sample_data.py`, `templates/base.html`, `static/css/style.css` |
| B | Chấm bài | Cache kết quả lời giải mẫu thay vì chạy lại mỗi lần chấm; đặt giới hạn độ dài và bộ nhớ trong sandbox; xử lý bài nộp bị kẹt ở trạng thái đang chấm khi worker chết; tô màu ngay trong bảng kết quả khi Chạy thử | Thêm test cho luồng nộp bài và các bài nộp phá hoại; thử nhiều bài nộp cùng lúc | `judge/`, `submissions/tasks.py`, `submissions/models.py`, `submissions/tests.py`, `templates/submissions/` |
| C | Kỳ thi | Trang tạo và sửa kỳ thi cho giáo viên ngoài `/admin`; cache bảng xếp hạng vài giây; Docker, dữ liệu demo và bản demo cuối đợt | Thử bảng xếp hạng với khoảng 100 thí sinh; chạy trọn một kỳ thi ICPC và một kỳ thi IOI có đóng băng | `contests/`, `templates/contests/`, `static/js/scoreboard.js`, `Dockerfile`, `docker-compose.yml` |
| D | Lớp học | Trang soạn đề và testcase cho giáo viên ngoài `/admin`; phát hiện bài làm giống nhau trong cùng bài tập và trang báo cáo cho giáo viên; ghi chú ngắn trên trang đề cho biết bài chấm trên SQLite và các khác biệt thường gặp với MSSQL (`TOP` → `LIMIT`, `GETDATE()` → `CURRENT_TIMESTAMP`, `ISNULL()` → `COALESCE()`) | Test bảng điểm, nộp muộn, xuất CSV; chạy trọn luồng từ tạo lớp đến xuất điểm | `classrooms/`, `templates/classrooms/`, `problems/views.py`, `problems/forms.py` (mới), `templates/problems/`, `static/js/problem.js` |

Chỗ có thể đụng nhau:

- C thêm cấu hình cache cho bảng xếp hạng vào `config/settings.py`: KVi duyệt phần sửa file này. Rate limit đếm trong database nên không phụ thuộc cache.
- KVi thêm trường gợi ý và lời giải vào model `Problem`: merge trước 23/11 rồi D mới thêm hai trường đó vào trang soạn đề.
- Nếu D trễ, phát hiện bài làm giống nhau là việc cắt đầu tiên, vì đây không phải luồng chính của lớp học.

`static/css/style.css` và `templates/base.html` là file chung của cả nhóm. Mỗi người thêm style của tính năng mình vào một khối riêng có chú thích tên tính năng; KVi giữ phần style chung (màu, font, bố cục).

## Đã cắt khỏi đợt này

Các việc sau không phục vụ trực tiếp 4 tính năng chính, để lại sau khi đợt này xong:

- Chấm bài trên SQL Server (làm đầu tiên sau đợt này, cho các đề T-SQL của ngành Hệ thống thông tin), sau đó đến PostgreSQL và MySQL
- Bảng xếp hạng qua WebSocket (polling 10 giây vẫn dùng tốt)
- Trang cá nhân học sinh
- Đường nối khóa ngoại trên sơ đồ CSDL, gợi ý tên bảng và cột trong editor
- Đổi và quên mật khẩu

## Lịch trình

| Thời gian | Người | Việc |
| --- | --- | --- |
| 6/11 – 9/11 | KVi | CI (đã xong) |
| 9/11 – 13/11 | KVi | Rate limit (đã xong) |
| 9/11 – 16/11 | B | Cache lời giải mẫu |
| 9/11 – 19/11 | D | Phát hiện bài làm giống nhau |
| 9/11 – 21/11 | C | Trang tạo kỳ thi |
| 13/11 – 5/12 | KVi | Ngân hàng 20 đề, rà giao diện |
| 16/11 – 21/11 | B | Giới hạn sandbox, bài nộp bị kẹt |
| 16/11 – 23/11 | KVi | Gợi ý và lời giải sau khi AC |
| 19/11 – 28/11 | D | Trang soạn đề, ghi chú khác biệt với MSSQL trên trang đề |
| **21/11** | Cả nhóm | **Demo nội bộ** |
| 21/11 – 28/11 | C | Thử tải bảng xếp hạng, cache |
| 21/11 – 5/12 | B | Test chấm bài, thử tải, tô màu kết quả |
| 28/11 – 5/12 | D | Test lớp học và bảng điểm |
| 28/11 – 12/12 | C | Docker, dữ liệu demo |
| **5/12** | Cả nhóm | **Chốt tính năng** |
| 6/12 – 12/12 | Cả nhóm | Kiểm thử, sửa lỗi, viết báo cáo |
| **14/12** | Cả nhóm | **Demo cuối đợt** |

Ngày 21/11 cả nhóm demo nội bộ phần đã làm để phát hiện vấn đề sớm. Chốt tính năng ngày 5/12; tuần cuối chỉ kiểm thử, sửa lỗi, viết báo cáo và chuẩn bị demo ngày 14/12. Nếu có hạn nộp môn học khác, dời các mốc theo hạn đó.

## Quy trình làm việc chung

Mọi thay đổi vào `main` đều qua PR có người review, không ai push thẳng lên `main`.

- **Branch:** mỗi việc một branch, đặt tên `<mảng>/<việc>`, ví dụ `judge/cache-loi-giai`, `contests/trang-tao-ky-thi`.
- **PR:** nhỏ, mỗi PR một tính năng; mô tả đã làm gì và cách kiểm tra. Mở draft sớm để cả nhóm thấy tiến độ.
- **Review:** KVi review mọi PR, thêm một thành viên khác review chéo để ai cũng hiểu code của người khác.
- **Test:** tính năng mới kèm test trong `tests.py` của app đó; CI phải xanh mới được merge.
- **Migration:** chỉ tạo migration sau khi đã cập nhật `main` mới nhất, để không bị hai migration cùng số.
- **Giữ GitHub gọn gàng:** bật branch protection cho `main` (bắt buộc 1 review + CI xanh), mỗi việc trong bảng phân công tạo thành một GitHub Issue gán cho người phụ trách.

Còn chưa chốt:

- [ ] Chốt hạn nộp cuối cùng để chỉnh lịch trình.
