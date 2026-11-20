# ⚡ SQL Judge Backend Interactive Test Suite

Tài liệu hướng dẫn sử dụng Jupyter Notebook để kiểm thử và benchmark toàn diện backend **SQL Judge** và Compiler / Grader Engine **Fulgor (輝煌) v1.0**.

---

## 📁 Tệp Tin Có Sẵn

1. **Jupyter Notebook:** [`sqljudge_backend_testing.ipynb`](file:///G:/GIAHUY/sqljudge/notebooks/sqljudge_backend_testing.ipynb)
2. **Terminal Script (Chạy trực tiếp không cần notebook):** [`scripts/test_backend.py`](file:///G:/GIAHUY/sqljudge/scripts/test_backend.py)

---

## 🚀 Cách Chạy Cho Bạn Bè / Sinh Viên

### Cách 1: Chạy trên Google Colab (Khuyên dùng — Không cần cài đặt gì)
1. Mở [Google Colab](https://colab.research.google.com).
2. Chọn thẻ **Upload** (Tải lên) và chọn file [`notebooks/sqljudge_backend_testing.ipynb`](file:///G:/GIAHUY/sqljudge/notebooks/sqljudge_backend_testing.ipynb).
3. Nhấn **Runtime** $\rightarrow$ **Run all** (hoặc chạy từng ô `Shift + Enter`).
4. Xem kết quả trả về trực tiếp theo thời gian thực từ server Render!

### Cách 2: Chạy trong Visual Studio Code
1. Mở thư mục dự án `sqljudge` trong VS Code.
2. Cài extension **Jupyter** (của Microsoft) nếu chưa có.
3. Mở file [`notebooks/sqljudge_backend_testing.ipynb`](file:///G:/GIAHUY/sqljudge/notebooks/sqljudge_backend_testing.ipynb).
4. Chọn Python Kernel (Python 3.10+) và nhấn **Run All**.

### Cách 3: Chạy nhanh qua Terminal
Nếu không muốn mở giao diện Notebook, bạn có thể chạy file script:
```bash
python scripts/test_backend.py
```

---

## 🧪 Các Bài Test Trong Notebook

| STT | Bài Test | Mô Tả | Trạng Thái |
|:---:|:---|:---|:---:|
| **1** | **Health Check & Latency** | Kiểm tra độ trễ mạng đến Render node (`GET /health`) | `OK (~200ms)` |
| **2** | **Auth & Registration** | Tự động đăng ký tài khoản sinh viên mới kèm MSSV (`POST /api/v1/auth/register`) và lấy JWT token | `Accepted (Role: member)` |
| **3** | **Sandbox Cluster Probe** | Kiểm tra trạng thái 3 cụm CSDL (`sqlite`, `postgres`, `mssql`) | `Connected (3 active)` |
| **4** | **Problem Bank** | Liệt kê bài tập, xem đề bài Markdown, gợi ý, bảng được phép | `3 Problems Ready` |
| **5** | **Safe Dry-Run** | Chạy thử query trên public dataset không trừ điểm (SQLite, PostgreSQL, Azure SQL) | `100% Passed` |
| **6** | **Auto-Grading** | Nộp bài chính thức, chấm điểm tự động (Test ca đúng `AC 100đ` và ca sai `WA 0đ`) | `100% Passed` |
| **7** | **Fulgor AST Firewall** | Thử nghiệm chặn SQL Injection (`DROP`, `; DELETE`, `EXEC xp_cmdshell`) | `100% Blocked` |
| **8** | **Anti-Spam Rate Limit** | Thử nghiệm gửi burst query liên tục để kích hoạt HTTP 429 Token-Bucket | `Protected` |

---

> **Lưu ý:** Mặc định notebook kết nối đến backend đám mây `https://sqljudge.onrender.com`. Nếu bạn tự chạy backend local trên máy, chỉ cần đổi `BASE_URL = "http://localhost:8080"` ở ô đầu tiên.
