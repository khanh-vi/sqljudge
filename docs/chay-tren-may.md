# Chạy SQL Judge trên máy

Một lệnh dựng đủ bốn phần: giao diện Next.js, server Rust, SQL Server 2022 (chấm T-SQL) và Postgres. Không cần cài Rust, Node hay SQL Server lên máy.

## 1. Cần có

- [Docker Desktop](https://www.docker.com/products/docker-desktop/) (Windows/macOS) hoặc Docker Engine + Compose v2 (Linux). Kiểm tra: `docker compose version`.
- Docker được cấp **ít nhất 4 GB RAM** (SQL Server cần khoảng 2 GB). Docker Desktop: *Settings → Resources*. Trên Windows dùng WSL 2 thì RAM do WSL quyết định, xem `%UserProfile%\.wslconfig`.
- Khoảng 6 GB ổ đĩa trống cho image.
- Các cổng `3000`, `8080`, `1433`, `5432`, `3306` còn trống (đổi được, xem mục 6).

## 2. Lần chạy đầu

Mọi lệnh chạy ở thư mục gốc repo.

```bash
git clone https://github.com/khanh-vi/sqljudge.git
cd sqljudge

# Tạo file cấu hình rồi đổi hết mật khẩu trong đó
cp deploy/.env.example deploy/.env        # PowerShell: Copy-Item deploy/.env.example deploy/.env

docker compose -f deploy/docker-compose.yml up --build
```

Lần đầu mất khoảng 10–20 phút: tải image SQL Server (~1,5 GB) và build server Rust ở chế độ release. Những lần sau chỉ vài giây.

Quy tắc mật khẩu trong `deploy/.env`:

| Biến | Yêu cầu |
| --- | --- |
| `JWT_SECRET` | Ít nhất 32 ký tự, ngẫu nhiên |
| `INITIAL_ADMIN_PASSWORD` | Ít nhất 16 ký tự. Là mật khẩu tài khoản `admin` của SQL Judge |
| `MSSQL_SA_PASSWORD`, `MSSQL_SANDBOX_PASSWORD` | Ít nhất 8 ký tự, có đủ 3 trong 4 loại: hoa, thường, số, ký tự đặc biệt |
| `MYSQL_ROOT_PASSWORD`, `MYSQL_SANDBOX_PASSWORD` | Mật khẩu tài khoản root và sandbox MySQL |
| `POSTGRES_PASSWORD`, `POSTGRES_SANDBOX_PASSWORD` | Mật khẩu tài khoản chính và sandbox Postgres |
| Mọi mật khẩu | Không dùng `'` `;` `"` `$` |

Tạo chuỗi ngẫu nhiên cho `JWT_SECRET`: `openssl rand -hex 32`, hoặc trong PowerShell `-join ((48..57)+(97..102) | Get-Random -Count 32 | % {[char]$_})`.

## 3. Mở và kiểm tra

Khi log có dòng `SQL Judge API listening on 0.0.0.0:8080`:

| Thành phần | Địa chỉ |
| --- | --- |
| Giao diện | <http://localhost:3000> |
| API | <http://localhost:8080/health> (trả về `OK`) |
| SQL Server (SSMS, Azure Data Studio) | `localhost,1433`, login `sa`, mật khẩu `MSSQL_SA_PASSWORD` |
| Postgres | `localhost:5432`, user/database `sqljudge`, mật khẩu `POSTGRES_PASSWORD` |
| MySQL (MySQL Workbench, DBeaver) | `localhost:3306`, user/database `sqljudge_sandbox`, mật khẩu `MYSQL_SANDBOX_PASSWORD` |

Kết nối SSMS: tick **Trust server certificate** (chứng chỉ của SQL Server trong Docker là tự ký). Database chấm bài là `SQLJUDGE_SANDBOX`.

Thử chấm một câu T-SQL thật qua SQL Server trong Docker (PowerShell):

```powershell
$login = Invoke-RestMethod -Method Post -Uri http://localhost:8080/api/v1/auth/login `
  -ContentType application/json `
  -Body (@{ username = "admin"; password = "<INITIAL_ADMIN_PASSWORD>" } | ConvertTo-Json)
$h = @{ Authorization = "Bearer $($login.token)" }

# Kiểm tra server kết nối được SQL Server
Invoke-RestMethod -Method Post -Uri http://localhost:8080/api/v1/admin/sandboxes -Headers $h

# Chạy thử một lời giải, kết quả mong đợi: Accepted
$body = @{ dialect = "mssql"; source_code = "SELECT id, name, Department FROM Employees WHERE Department = N'Engineering';" } | ConvertTo-Json -Compress
Invoke-RestMethod -Method Post -Uri http://localhost:8080/api/v1/admin/sandboxes/engineering-staff-roster/run `
  -Headers $h -ContentType application/json -Body $body
```

## 4. Lệnh hằng ngày

Để gõ ngắn hơn, đặt biến `COMPOSE_FILE` một lần cho cửa sổ terminal (bash: `export COMPOSE_FILE=deploy/docker-compose.yml`, PowerShell: `$env:COMPOSE_FILE="deploy/docker-compose.yml"`), sau đó bỏ được `-f deploy/docker-compose.yml`.

```bash
docker compose -f deploy/docker-compose.yml up -d              # chạy nền
docker compose -f deploy/docker-compose.yml ps                 # trạng thái
docker compose -f deploy/docker-compose.yml logs -f server     # xem log một phần
docker compose -f deploy/docker-compose.yml up -d --build server     # build lại sau khi sửa code Rust
docker compose -f deploy/docker-compose.yml up -d --build frontend   # build lại sau khi sửa giao diện
docker compose -f deploy/docker-compose.yml down               # tắt, giữ dữ liệu
docker compose -f deploy/docker-compose.yml down -v            # tắt và XOÁ dữ liệu Postgres + SQL Server
```

Khi đang sửa giao diện, chạy `npm run dev` trong `frontend/` cho nhanh (tự tải lại), chỉ để Docker chạy phần còn lại: `docker compose -f deploy/docker-compose.yml up -d server`.

## 5. Dữ liệu demo

Server tự tạo tài khoản `admin` và nạp 10 đề trong `problem-bank/` mỗi lần khởi động. Để có thêm sinh viên mẫu, một kỳ thi có sẵn bài nộp đã chấm và một lớp học, chạy (cần Python 3.10 trở lên, không cần cài thư viện):

```powershell
python scripts/seed_demo.py
```

Script tạo:

- 6 sinh viên `sv_demo_01` … `sv_demo_06`, mật khẩu `SinhVienDemo@2026` (đổi bằng `--student-password`);
- kỳ thi ICPC `it004-thuc-hanh-demo` gồm 5 đề QLBH/QLGV, mỗi sinh viên nộp vài bài đúng và sai lấy từ `solution.sql` và `wrong/` của đề, nên bảng xếp hạng tính từ bài nộp thật;
- lớp `IT004.DEMO` gồm 6 sinh viên trên, giảng viên `instructor_khanhvi`. Server chưa có API tạo lớp nên bước này ghi thẳng vào Postgres qua `docker compose exec postgres psql`.

Chạy lại không tạo trùng. Mất khoảng 2 phút vì mỗi bài nộp được chấm trên SQL Server thật.

## 6. Tuỳ chỉnh trong `deploy/.env`

- `FRONTEND_API_MODE=live` (mặc định): giao diện gọi server Rust. `mock`: dùng dữ liệu mẫu trong `frontend/src/fixtures`, không cần server. Đổi xong phải build lại frontend. Ở chế độ `live`, trang lớp học mới xem được danh sách lớp và bảng điểm; tạo lớp, vào lớp bằng mã và bài tập chưa có API.
- `MSSQL_JUDGE_ENABLED=false`: tắt chấm T-SQL.
- `FRONTEND_PORT`, `SERVER_PORT`, `POSTGRES_PORT`, `MSSQL_PORT`: đổi cổng trên máy nếu bị trùng.

## 7. Bên trong có gì

| Service | Việc |
| --- | --- |
| `postgres` | Postgres 16, tạo bảng từ `migrations/0001_sqljudge_genesis.sql` ở lần chạy đầu. Server lưu tài khoản, đề, bài nộp, kỳ thi, lớp học vào đây; tắt server dữ liệu vẫn còn (xem [kiem-thu-luu-du-lieu.md](kiem-thu-luu-du-lieu.md)). Dữ liệu giữ trong volume `pgdata`. |
| `mssql` | SQL Server 2022 Developer. Dữ liệu giữ trong volume `mssqldata`. |
| `mssql-init` | Chạy một lần rồi thoát: `deploy/init-mssql.sql` (tắt truy vấn phân tán, CLR, script ngoài; bản Linux vốn không có `xp_cmdshell` và OLE nên script bỏ qua hai mục này) và `deploy/mssql/init-sandbox.sql` (tạo database `SQLJUDGE_SANDBOX`, login `sqljudge_sandbox` chỉ có quyền tạo schema và bảng). Server chấm bài bằng login này, không dùng `sa`. |
| `mysql` | MySQL 8.4 LTS, chạy bài nộp MySQL trong database `sqljudge_sandbox`. Khởi tạo từ `deploy/mysql/init-sandbox.sql`. Dữ liệu giữ trong volume `mysqldata`. |
| `server` | Server Rust build từ `deploy/Dockerfile.server`. Cùng code chấm như bản Azure, chỉ khác chuỗi kết nối. |
| `frontend` | Next.js build từ `frontend/Dockerfile`. |

Mọi cổng chỉ mở trên `127.0.0.1`, máy khác trong mạng không truy cập được. File này chỉ dùng cho máy cá nhân; bản trên mạng (Render, Vercel, Azure SQL) cấu hình riêng, xem [README](../README.md#4-internal-azure-sql-judging-trial).

## 8. Gặp lỗi

| Hiện tượng | Cách xử lý |
| --- | --- |
| `required variable ... is missing` | Chưa tạo `deploy/.env` hoặc thiếu biến. Làm lại bước `cp deploy/.env.example deploy/.env`. |
| `mssql` thoát ngay, log có `password does not meet ... policy` | `MSSQL_SA_PASSWORD` quá yếu. Đổi mật khẩu rồi `docker compose -f deploy/docker-compose.yml down -v` và chạy lại. |
| `mssql` bị kill hoặc khởi động lại liên tục | Docker thiếu RAM, tăng lên ít nhất 4 GB. |
| `mssql-init` báo lỗi đăng nhập sau khi đổi `MSSQL_SA_PASSWORD` | Mật khẩu `sa` đã lưu trong volume từ lần đầu. Đổi lại như cũ, hoặc `down -v` để tạo mới. |
| Server thoát với `JWT_SECRET must contain at least 32 bytes` hoặc `INITIAL_ADMIN_PASSWORD must contain at least 16 bytes` | Mật khẩu quá ngắn, xem bảng ở mục 2. |
| `port is already allocated` / `bind: address already in use` | Có dịch vụ khác chiếm cổng (thường là SQL Server hoặc Postgres cài sẵn trên máy). Đổi `MSSQL_PORT`, `POSTGRES_PORT`… trong `deploy/.env`. |
| Docker Desktop báo `failed to connect to the docker API` | Docker Desktop chưa bật. Mở nó và đợi biểu tượng chuyển xanh. |
