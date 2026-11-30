# Kiểm thử tầng lưu dữ liệu (Postgres)

Cập nhật: 23/11/2026

Script [`scripts/test_persistence.py`](../scripts/test_persistence.py) kiểm tra yêu cầu trong kế hoạch: **tắt rồi mở lại server, dữ liệu vẫn còn**. Nó kiểm tra tầng lưu dữ liệu Huy đã viết ([`db.rs`](../backend/sqljudge-server/src/db.rs)) qua API, giống như giao diện gọi.

## Script làm gì

**1. Ghi dữ liệu** vào server đang chạy:
- Đăng ký một tài khoản sinh viên mới (tên `sv_luu_<số>`, mỗi lần chạy một tên khác).
- Ghi lại id của mọi đề trong `problem-bank/`.
- Nộp một bài SQLite cho đề mẫu `engineering-staff-roster` và chờ chấm xong.
- **Kỳ thi** (cần mật khẩu admin): admin tạo một kỳ thi ICPC có giờ đóng băng, sinh viên tham gia và nộp một bài trong kỳ thi, rồi ghi lại thông tin kỳ thi, danh sách đề và dòng bảng xếp hạng.

**2. Khởi động lại server**, rồi chờ `/health` trả 200.

**3. Kiểm tra:**

| Kiểm tra | Nếu lỗi nghĩa là |
| --- | --- |
| Đăng nhập lại bằng mật khẩu cũ, cùng id; `/auth/me` trả đúng thông tin | Tài khoản không được lưu, hoặc seed chạy lại ghi đè mật khẩu |
| Bài nộp vẫn còn: đúng người, đúng đề, đúng dialect, đúng code | Bài nộp chỉ nằm trong RAM |
| Id các đề không đổi sau khi server nạp lại `problem-bank/` | Nạp lại đề làm đổi id, bài nộp cũ sẽ trỏ sai đề |
| Mỗi đề chỉ có một bản | Nạp lại đề tạo đề trùng |
| Tài khoản mới có trong danh sách người dùng | Seed chạy lại xóa người dùng |
| Kỳ thi còn, cùng id, thông tin không đổi (tên, luật, dialect, giờ, phạt) | Kỳ thi chỉ nằm trong RAM |
| Sinh viên vẫn là thí sinh; danh sách đề của kỳ thi không đổi | Thí sinh hoặc đề của kỳ thi không được lưu |
| Bài nộp trong kỳ thi vẫn gắn với kỳ thi | `contest_id` của bài nộp bị mất |
| Dòng bảng xếp hạng của sinh viên không đổi | Bảng xếp hạng chỉ tính trong RAM |

**Mật khẩu admin cho phần kỳ thi** lấy theo thứ tự: `--admin-password`, biến môi trường `SQLJUDGE_ADMIN_PASSWORD`, hoặc `INITIAL_ADMIN_PASSWORD` trong `deploy/.env` (chỉ khi chạy trên máy). Script không in mật khẩu ra. Không có mật khẩu thì phần kỳ thi được bỏ qua.

**Mã thoát:** `0` = tất cả đạt, `1` = có kiểm tra không đạt, `2` = không chạy tiếp được (server chưa chạy, đăng ký thất bại…).

---

## Cần cài trước

| Công cụ | Ghi chú | Kiểm tra |
| --- | --- | --- |
| Python 3.10 trở lên | Không cần cài thư viện nào, script chỉ dùng thư viện chuẩn | `python --version` |
| Docker Desktop | Để chạy cả hệ thống trên máy. Mở Docker Desktop và chờ nó báo "running" | `docker ps` không báo lỗi |

---

## Cách 1: Chạy trên máy bằng docker compose (khuyên dùng)

Mọi lệnh chạy trong PowerShell, tại thư mục gốc repo `sqljudge`.

**Bước 1.** Chuẩn bị `deploy/.env` theo [chay-tren-may.md](chay-tren-may.md) (nếu chưa làm).

**Bước 2.** Bật cả hệ thống:

```powershell
docker compose -f deploy/docker-compose.yml up -d --build
```

Lần đầu mất vài phút để build. Kiểm tra server đã chạy:

```powershell
curl.exe http://127.0.0.1:8080/health
```

Phải in ra `OK`.

**Bước 3.** Chạy script:

```powershell
python scripts/test_persistence.py
```

Script tự chạy `docker compose restart server` ở giữa chừng.

**Kết quả mong đợi** (rút gọn):

```text
=== 1. Ghi dữ liệu trước khi khởi động lại ===
  Đã đăng ký sv_luu_1763870000000 (id 12).
  [ĐẠT]  Mọi đề trong problem-bank/ có trong database
  Đã nộp bài #34 cho đề engineering-staff-roster.

=== 2. Khởi động lại server ===
  Chạy: docker compose -f ... restart server
  Server đã lên lại.

=== 3. Kiểm tra sau khi khởi động lại ===
  [ĐẠT]  Đăng nhập lại được bằng mật khẩu cũ
  [ĐẠT]  Bài nộp #34 vẫn còn
  ...

=== Kết quả ===
  13/13 kiểm tra đạt.
  Dữ liệu được lưu đúng qua lần khởi động lại.
```

**Bước 4. Thử mạnh hơn (tùy chọn):** tắt toàn bộ hệ thống thay vì chỉ khởi động lại server. Chạy script ở chế độ `manual`:

```powershell
python scripts/test_persistence.py --restart manual
```

Khi script yêu cầu, mở một cửa sổ PowerShell khác và chạy hai lệnh sau, rồi quay lại nhấn Enter. **Không** dùng `down -v`, vì `-v` xóa luôn dữ liệu Postgres.

```powershell
docker compose -f deploy/docker-compose.yml down
```

```powershell
docker compose -f deploy/docker-compose.yml up -d
```

Chạy script bao nhiêu lần cũng được, không cần xóa dữ liệu giữa các lần.

---

## Cách 2: Server trên mạng (Render)

Dùng sau khi Trí deploy bản demo. Lưu ý script sẽ tạo một tài khoản và một bài nộp thật trên server đó.

```powershell
python scripts/test_persistence.py --base-url https://<địa chỉ server> --restart manual
```

Khi script yêu cầu, vào Render dashboard, bấm **Manual Deploy → Restart service** (hoặc nút Restart), chờ xong rồi nhấn Enter. Server miễn phí trên Render có thể mất hơn 2 phút để lên lại, khi đó thêm `--timeout 300`.

---

## Các tùy chọn

| Tùy chọn | Mặc định | Ý nghĩa |
| --- | --- | --- |
| `--base-url` | `http://127.0.0.1:8080` | Địa chỉ server |
| `--restart` | `compose` | `compose`: script tự chạy `docker compose restart`; `manual`: bạn tự khởi động lại rồi nhấn Enter |
| `--compose-file` | `deploy/docker-compose.yml` | File docker compose |
| `--service` | `server` | Tên service server trong file compose |
| `--timeout` | `120` | Số giây tối đa chờ server lên lại |
| `--admin-user` | `admin` | Tài khoản admin để tạo kỳ thi |
| `--admin-password` | (đọc tự động, xem trên) | Mật khẩu admin |
| `--skip-contest` | tắt | Bỏ qua phần kỳ thi |

Xem nhanh: `python scripts/test_persistence.py --help`.

---

## Lỗi thường gặp

| Thông báo | Cách xử lý |
| --- | --- |
| `[DỪNG] Không gọi được .../health` | Server chưa chạy hoặc sai cổng. Chạy bước 2, kiểm tra `docker compose -f deploy/docker-compose.yml ps` |
| `[DỪNG] Lệnh khởi động lại thất bại` | Docker Desktop chưa mở, hoặc chạy script không phải từ máy đang chạy docker compose. Dùng `--restart manual` |
| `[DỪNG] Đăng ký tài khoản thất bại (429)` | Bị giới hạn số lần đăng nhập/đăng ký. Chờ một lúc rồi chạy lại |
| `[DỪNG] Không thấy đề mẫu engineering-staff-roster` | Database chưa được seed, hoặc server đang chạy không có `DATABASE_URL` |
| `[LỖI] Bài nộp ... vẫn còn` hoặc `Đăng nhập lại được...` | Lỗi thật: server có thể đang chạy **không có** `DATABASE_URL` (dữ liệu chỉ nằm trong RAM). Xem log: `docker compose -f deploy/docker-compose.yml logs server`, tìm dòng `DATABASE_URL is unset`. Nếu có `DATABASE_URL` mà vẫn mất, báo Huy / Trí |
| `[LỖI] Id các đề không đổi...` | Lỗi thật trong `sync_problem_bank`: báo Huy |


---

## Kết quả kiểm thử

### Lần chạy 29/11/2026 trên bản trên mạng (Render + Neon + Azure SQL): **ĐẠT (20/20)**

| Mục | Giá trị |
| --- | --- |
| Người chạy | Trí |
| Server | `https://sqljudge-r2wh.onrender.com` (Render Free, Singapore, build từ commit `f431030`), database chính trên Neon, chấm T-SQL trên Azure SQL `sqljudge-sandbox` |
| Lệnh | `python scripts/test_persistence.py --base-url https://sqljudge-r2wh.onrender.com --restart manual --timeout 300`, mật khẩu admin qua `SQLJUDGE_ADMIN_PASSWORD` |
| Khởi động lại | Render → Manual Deploy → Restart service, chờ Live rồi nhấn Enter |

| Lần | Kết quả |
| --- | --- |
| 1 | **17/18**. Không đạt: "Đăng nhập lại được bằng mật khẩu cũ". Hai kiểm tra phụ thuộc ("Tài khoản giữ nguyên id", "/auth/me") bị bỏ qua nên tổng là 18. Mọi kiểm tra còn lại (dùng token cũ) đều đạt: bài nộp, đề, tài khoản, kỳ thi, bảng xếp hạng vẫn còn. Không ghi lại mã HTTP của lần lỗi |
| 2 | **20/20**, không sửa gì |

Lỗi ở lần 1 là tạm thời: dữ liệu vẫn còn và lần 2 đạt đủ. Nguyên nhân có thể là lần đăng nhập rơi vào lúc server vừa khởi động lại chưa sẵn sàng (Neon đang thức dậy), hoặc giới hạn đăng nhập theo IP: sau proxy của Render mọi request có thể bị tính chung một IP (xem `TRUSTED_PROXY_CIDRS` trong [trien-khai.md](trien-khai.md)). Khả năng thứ hai cần kiểm tra khi load test nhiều người đăng nhập cùng lúc.

Kiểm tra trên giao diện (`https://sqljudge-alpha.vercel.app`): đăng nhập admin được, mở đề `engineering-staff-roster`, chạy câu T-SQL trên Azure SQL (thông báo lỗi cú pháp có "on server sqljudge" cho thấy câu đã chạy trên Azure).

### Lần chạy 29/11/2026 (`main` tại `7290c2f`, có tắt toàn bộ hệ thống): **ĐẠT (20/20, cả hai cách khởi động lại)**

| Mục | Giá trị |
| --- | --- |
| Người chạy | Trí |
| Môi trường | Máy cá nhân (Windows), `docker compose -f deploy/docker-compose.yml`, SQL Server trong Docker (không dùng Azure) |
| Code | Nhánh `contests/db-only`, đã chứa `main` tại `7290c2f` (Merge PR #43, 26/11). Phần backend giống hệt `main`; nhánh chỉ khác ở frontend, tài liệu và script test |
| Image server | Build lại ngày 29/11 bằng `docker compose -f deploy/docker-compose.yml up -d --build server` (image cũ build từ 23/11, chưa có code mới) |
| Mã thoát | `0` cả hai lần |

| Lần | Cách khởi động lại | Dữ liệu tạo ra | Kết quả |
| --- | --- | --- | --- |
| 1 | `python scripts/test_persistence.py`: script tự chạy `docker compose restart server` (chỉ server khởi động lại, Postgres vẫn chạy) | Sinh viên `sv_luu_1795945991530` (id 53), bài nộp #6 (Accepted), kỳ thi `kt-luu-1795945991530` (id 15), bài nộp trong kỳ thi #7 (WrongAnswer) | **20/20** |
| 2 | `python scripts/test_persistence.py --restart manual`: khi script dừng chờ, chạy `docker compose -f deploy/docker-compose.yml down` (**không** `-v`, mất 8 giây) rồi `up -d` (12 giây), sau đó nhấn Enter. Mọi container bị xóa và tạo lại, **kể cả Postgres** | Sinh viên `sv_luu_1795946004493` (id 58), bài nộp #8 (Accepted), kỳ thi `kt-luu-1795946004493` (id 17), bài nộp trong kỳ thi #9 (WrongAnswer) | **20/20** |

Ở lần 2, ngay sau `up -d` cả 5 service đều chạy lại (`postgres`, `mssql`, `mysql` healthy; `server` đang khởi động). Server lên lại trong thời gian chờ của script.

**Kết luận:**
- Tài khoản, đề, bài nộp, kỳ thi, thí sinh, đề của kỳ thi và bảng xếp hạng được giữ nguyên trên code `main` mới nhất.
- Dữ liệu còn nguyên **cả khi tắt toàn bộ hệ thống**, vì Postgres lưu trong volume `pgdata`. Volume này chỉ mất khi chạy `docker compose down -v`.
- Hai mục "Chưa kiểm tra" của lần chạy 23/11 (tắt toàn bộ hệ thống; chạy trên code `main` mới) đã xong. Còn lại: chạy trên server thật (Render), chờ deploy.

### Lần chạy 23/11/2026 (sau khi pull `8a3ace4`, thêm phần kỳ thi): **ĐẠT (20/20)**

| Mục | Giá trị |
| --- | --- |
| Người chạy | Trí |
| Môi trường | Máy cá nhân (Windows), docker compose; server build lại từ nhánh `contests/db-only` (gồm 9 commit mới của Huy ngày 23/11) |
| Lệnh | `python scripts/test_persistence.py` |
| Mã thoát | `0` |

- 13 kiểm tra cũ: đều ĐẠT trên code mới.
- 7 kiểm tra kỳ thi mới: đều ĐẠT. Kỳ thi `kt-luu-1795423386053` (id 7, ICPC, có đóng băng), sinh viên `sv_luu_1795423386053` (id 27), bài nộp trong kỳ thi #5 (WrongAnswer). Sau khi khởi động lại: kỳ thi, thí sinh, đề của kỳ thi, `contest_id` của bài nộp và dòng bảng xếp hạng đều giữ nguyên.

**Kết luận:** dữ liệu kỳ thi đã được lưu trong Postgres. Việc "chuyển dữ liệu kỳ thi sang database" ở phía server đã xong (Huy viết, test này xác nhận).

**Lỗi tìm thấy khi đọc code (chưa sửa, thuộc các việc sau của Trí):**
- Bảng xếp hạng luôn tính kiểu ICPC, kể cả kỳ thi IOI (`upsert_contest_standing_on_submission` trong `db.rs`).
- Nộp bài trong kỳ thi không kiểm tra đề có thuộc kỳ thi và dialect có được phép không.
- Tạo kỳ thi với id đề không tồn tại trả 409 thay vì 400; chưa kiểm tra giờ đóng băng nằm giữa giờ bắt đầu và kết thúc.
- Trang tạo kỳ thi còn dùng `mockProblems`, `mockClassrooms`; gửi `class_code` nhưng server bỏ qua.

### Lần chạy 23/11/2026: **ĐẠT (13/13)**

| Mục | Giá trị |
| --- | --- |
| Người chạy | Trí |
| Môi trường | Máy cá nhân (Windows), `docker compose -f deploy/docker-compose.yml`, Postgres 16 trong Docker |
| Code | `main` tại commit `0e4684f` (Merge PR #22, 22/11) |
| Lệnh | `python scripts/test_persistence.py` (khởi động lại bằng `docker compose restart server`) |
| Mã thoát | `0` |

Kết quả từng kiểm tra:

| # | Kiểm tra | Kết quả |
| --- | --- | --- |
| 1 | Mọi đề trong `problem-bank/` (8 đề) có trong database | ĐẠT |
| 2 | Đăng nhập lại được bằng mật khẩu cũ | ĐẠT |
| 3 | Tài khoản giữ nguyên id | ĐẠT |
| 4 | `/auth/me` trả đúng thông tin tài khoản | ĐẠT |
| 5 | Bài nộp vẫn còn | ĐẠT |
| 6 | Bài nộp đúng người nộp | ĐẠT |
| 7 | Bài nộp đúng đề | ĐẠT |
| 8 | Bài nộp đúng dialect | ĐẠT |
| 9 | Bài nộp giữ nguyên code | ĐẠT |
| 10 | Id các đề không đổi sau khi server nạp lại `problem-bank/` | ĐẠT |
| 11 | Lấy được danh sách đề | ĐẠT |
| 12 | Mỗi đề chỉ có một bản (không bị nhân đôi) | ĐẠT |
| 13 | Tài khoản mới có trong danh sách người dùng | ĐẠT |

Script được chạy hai lần liên tiếp trên cùng database:

| Lần | Tài khoản tạo ra | Bài nộp |
| --- | --- | --- |
| 1 | `sv_luu_1795418176766` (id 13) | #2 |
| 2 | `sv_luu_1795421400411` (id 18) | #3 |

Id tài khoản và bài nộp tăng tiếp từ lần trước thay vì bắt đầu lại từ đầu. Đây là bằng chứng thêm rằng dữ liệu lần 1 vẫn nằm trong database khi chạy lần 2.

**Kết luận:** tầng lưu dữ liệu Postgres giữ đúng tài khoản, đề và bài nộp qua lần khởi động lại server. Bước 4 của demo nội bộ 21/11 ("tắt rồi mở lại server, bài nộp vẫn còn") **đạt**.

**Chưa kiểm tra:**
- Tắt toàn bộ hệ thống (`docker compose down` rồi `up -d`, cả Postgres khởi động lại). Chạy với `--restart manual` như bước 4 ở trên.
- Bản code mới hơn trên `origin/main` (Huy đẩy thêm 9 commit ngày 23/11). Nên chạy lại sau khi `git pull`.
- Server trên mạng (Render), chờ Trí deploy.

Lần chạy sau: thêm một mục `### Lần chạy <ngày>` ở trên mục này, giữ các lần cũ để so sánh.
