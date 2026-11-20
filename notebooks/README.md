# ⚡ SQL Judge Backend & Fulgor Engine Full-Stack Test Suite

Bộ công cụ kiểm thử toàn diện dành cho các thành viên phát triển các phân hệ:
1. **Chức năng Đề Bài (Problem Bank, Workspace & Query Execution)**
2. **Chức năng Đề Thi / Kỳ Thi (Contests, Gatekeeper, Submissions & Scoreboard)**
3. **Chức năng Quản Lý Lớp Học & Bảng Điểm (Classrooms & Gradebook CSV)**
4. **Bảo Mật & Giám Sát Chống Gian Lận (AST Semantic Firewall & Anti-Cheating)**

---

## 📁 Tệp Tin Có Sẵn

* **Jupyter Notebook Tương Tác:** [`sqljudge_backend_testing.ipynb`](file:///G:/GIAHUY/sqljudge/notebooks/sqljudge_backend_testing.ipynb) (25 cells chi tiết, có biểu đồ và bảng Pandas)
* **Script Chạy Trực Tiếp Bằng Terminal:** [`scripts/test_backend.py`](file:///G:/GIAHUY/sqljudge/scripts/test_backend.py)
* **Script Tự Động Tạo/Cập Nhật Notebook:** [`scripts/generate_notebook.py`](file:///G:/GIAHUY/sqljudge/scripts/generate_notebook.py)

---

## 🚀 Hướng Dẫn Chạy

### Cách 1: Chạy Trên Google Colab (Tiện lợi nhất — Mọi thành viên đều mở được)
1. Truy cập [Google Colab](https://colab.research.google.com).
2. Chọn thẻ **Upload** và tải tệp [`sqljudge_backend_testing.ipynb`](file:///G:/GIAHUY/sqljudge/notebooks/sqljudge_backend_testing.ipynb) lên.
3. Chọn **Runtime $\rightarrow$ Run all** (hoặc bấm `Shift + Enter` từng ô). Mọi kết quả, bảng điểm và kịch bản lỗi sẽ hiển thị trực quan.

### Cách 2: Chạy Trong Visual Studio Code
1. Mở thư mục dự án `sqljudge` trong VS Code.
2. Mở file [`sqljudge_backend_testing.ipynb`](file:///G:/GIAHUY/sqljudge/notebooks/sqljudge_backend_testing.ipynb) và chọn Kernel Python 3.10+.
3. Bấm **Run All**.

### Cách 3: Chạy Nhanh Bằng Terminal
```bash
python scripts/test_backend.py
```

---

## 🧪 Ma Trận Kịch Bản Kiểm Thử Cho Từng Phân Hệ

### 1. Dành Cho Bạn Làm "Chức Năng Đề Bài" (Problem Management & Workspace)
* **Ngân hàng đề bài (`GET /api/v1/problems`):** Lọc bài tập theo độ khó, danh mục, tags, điểm số.
* **Chi tiết đề bài (`GET /api/v1/problems/{slug}`):** Đề bài Markdown, gợi ý, danh mục bảng được phép truy vấn (`allowed_tables`), starter code cho 3 phương ngữ SQL (`sqlite`, `postgres`, `mssql`).
* **Lược đồ CSDL (`GET /api/v1/environments/{slug}/schema`):** Xem DDL và metadata các cột (PK, FK, data types).
* **Ràng buộc bảng (`allowed_tables`):** Thử truy vấn bảng ngoài danh mục cho phép $\rightarrow$ Tường lửa Fulgor AST chặn ngay với mã `UNAUTHORIZED_TABLE`.
* **Ràng buộc câu lệnh (`query_only`):** Thử gửi câu lệnh phá hủy CSDL (`DELETE`, `UPDATE`, `DROP`) $\rightarrow$ Tường lửa Fulgor AST chặn với mã `QUERY_ONLY_VIOLATION`.
* **Chạy thử an toàn (Dry-Run):** Chạy thử query trên public dataset không bị trừ điểm trên cả 3 cụm CSDL.

### 2. Dành Cho Bạn Làm "Chức Năng Đề Thi / Kỳ Thi" (Contests & Arena)
* **Danh sách kỳ thi (`GET /api/v1/contests`):** Xem các kỳ thi đang diễn ra, luật chấm (`icpc` / `total_points`), thời gian đóng băng điểm.
* **Cổng soát vé thi cử (Contest Gatekeeper):**
  - Sinh viên chưa ấn Join $\rightarrow$ Cố tình vào xem đề thi bị chặn với **HTTP 403 `CONTEST_NOT_JOINED`**.
  - Sinh viên gọi API Join $\rightarrow$ **HTTP 200 OK** mở khóa toàn bộ đề thi kỳ thi.
  - Chưa tới giờ thi $\rightarrow$ Chặn với **HTTP 403 `CONTEST_NOT_STARTED`**.
* **Nộp bài thi gắn `contest_id` (`POST /api/v1/submissions`):** Nộp bài và tính điểm trực tiếp vào bảng điểm kỳ thi.
* **Bảng xếp hạng & Đóng băng điểm (`GET /api/v1/contests/{slug}/standings`):** Thể hiện sự khác biệt giữa quyền sinh viên (nhận ô `FROZEN` khi đóng băng) và quyền Giảng viên/Admin (xem điểm thật unmasked).
* **Tạo đề thi mới (`POST /api/v1/contests`):** Dành cho Giảng viên thiết lập kỳ thi mới.

### 3. Dành Cho Bạn Làm "Quản Lý Lớp Học & Bảng Điểm" (Classrooms & Gradebook)
* **Danh sách lớp học phần (`GET /api/v1/classes`):** Xem mã lớp học phần, tên môn học, học kỳ.
* **Bảng điểm theo lớp (`GET /api/v1/classes/{code}/grades`):** Xem danh sách sinh viên trong lớp, số bài giải được và điểm hệ 10.
* **Xuất file CSV bảng điểm MSSV (`GET /api/v1/subadmin/classes/{id}/gradebook/export`):** Định dạng UTF-8 kèm BOM, tương thích 100% với Excel tiếng Việt.

### 4. Dành Cho Bảo Mật & Chống Gian Lận (Security & Anti-Cheating)
* **Báo cáo đạo văn (`GET /api/v1/subadmin/contests/{slug}/plagiarism`):** Quét các cụm nộp bài trùng khớp cấu trúc AST Fingerprint và Winnowing fuzzy similarity.
* **Token-Bucket Rate Limiter:** Kiểm tra cơ chế tự động chặn spam submission (HTTP 429).
