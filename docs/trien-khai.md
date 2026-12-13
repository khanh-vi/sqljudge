# Triển khai bản trên mạng (Neon + Render + Azure SQL + Vercel)

Phụ trách: Trí. Tài liệu này hướng dẫn từng bước, chạy theo thứ tự từ trên xuống.

**Canonical deployment for release acceptance:**

| Phần | Địa chỉ |
| --- | --- |
| Web (Vercel) | <https://sqljudge-98ne.vercel.app> |
| API (Render) | <https://sqljudge.onrender.com> (`/health`, `/ready`) |
| Application database | Neon PostgreSQL configured on this Render service |
| T-SQL sandbox | Azure SQL configured on this Render service |

Set `CORS_ALLOWED_ORIGINS=https://sqljudge-98ne.vercel.app`. Allow the Render service's current outbound addresses in the Azure SQL firewall. Run the student and admin acceptance flows against this same pair. Accounts, contests and results on the older `alpha` deployment do not verify a release here.

Historical persistence results for the November deployment: [kiem-thu-luu-du-lieu.md](kiem-thu-luu-du-lieu.md).

| Phần | Dịch vụ | Vai trò |
| --- | --- | --- |
| Database chính | **Neon** (Postgres) | Lưu tài khoản, đề, bài nộp, kỳ thi, bảng xếp hạng (`DATABASE_URL`) |
| Server | **Render** (Docker, `deploy/Dockerfile.server`) | API và phần chấm bài |
| Sandbox chấm T-SQL | **Azure SQL** (`sqljudge-sandbox`) | Chạy bài nộp T-SQL (`MSSQL_CONNECTION_STRING`), xem [azure-sql.md](azure-sql.md) |
| Giao diện | **Vercel** (Next.js, thư mục `frontend`) | Trang web, chế độ live |

Trình duyệt gọi thẳng server trên Render (không qua Vercel), nên server phải cho phép tên miền Vercel trong `CORS_ALLOWED_ORIGINS`.

**Bí mật** (`DATABASE_URL`, `MSSQL_CONNECTION_STRING`, `JWT_SECRET`, `INITIAL_ADMIN_PASSWORD`) chỉ đặt trong Environment của Render. Không commit, không gửi vào nhóm chat chung. Giao diện trên Vercel không cần bí mật nào.

**Chọn vùng gần nhau:** Azure SQL đang ở Southeast Asia (Singapore), nên Neon và Render cũng chọn **Singapore** để giảm độ trễ.

Trước khi tạo mới, hỏi nhóm xem đã có service Render nào chưa (README có nhắc `sqljudge.onrender.com`). Nếu có thì dùng lại, chỉ cập nhật biến môi trường.

---

## Bước 1. Neon (database chính)

1. Vào <https://neon.tech>, đăng nhập, **New project**. Postgres 16 hoặc mới hơn, vùng **AWS Asia Pacific (Singapore)**.
2. Mở **Connect**, chọn database mặc định, **tắt "Connection pooling"** để lấy chuỗi kết nối trực tiếp (host không có `-pooler`). Server đã có pool riêng và dùng prepared statement, nên không đi qua PgBouncer của Neon.
3. Chuỗi có dạng:

   ```text
   postgresql://<user>:<password>@ep-xxxx.ap-southeast-1.aws.neon.tech/<db>?sslmode=require
   ```

   Giữ `sslmode=require`: server tự bật TLS khi chuỗi không có `sslmode=disable`. Nếu chuỗi có thêm `&channel_binding=require` mà server báo lỗi kết nối, bỏ phần đó.
4. Không cần tạo bảng: server tự chạy migration và nạp `problem-bank/` khi khởi động lần đầu.

## Bước 2. Render (server)

1. <https://render.com> → **New → Web Service** → kết nối repo GitHub `khanh-vi/sqljudge`, nhánh `main`.
2. Cấu hình:

   | Mục | Giá trị |
   | --- | --- |
   | Language / Runtime | **Docker** |
   | Dockerfile Path | `deploy/Dockerfile.server` |
   | Docker Build Context | `.` (gốc repo) |
   | Region | **Singapore** |
   | Instance | Free (xem lưu ý ở cuối) |
   | Health Check Path | `/health` |
   | Số instance | **1** |

3. **Environment**, thêm các biến dưới đây. Đánh dấu bí mật cho bốn biến đầu.

   | Biến | Giá trị |
   | --- | --- |
   | `DATABASE_URL` | Chuỗi Neon ở bước 1 |
   | `JWT_SECRET` | Chuỗi ngẫu nhiên ít nhất 32 ký tự (xem lệnh tạo bên dưới) |
   | `INITIAL_ADMIN_PASSWORD` | Mật khẩu tài khoản `admin` của SQL Judge, ít nhất 16 ký tự, **khác** mật khẩu dùng trên máy |
   | `MSSQL_CONNECTION_STRING` | Chuỗi của user `sqljudge_sandbox` (azure-sql.md mục 9), **không** dùng `sqljudgeadmin`. Trên Render dán nguyên văn, không cần nháy |
   | `MSSQL_JUDGE_ENABLED` | `false` lúc đầu, đổi thành `true` ở bước 4 |
   | `MSSQL_POOL_MIN_IDLE` | `0` (để Azure SQL được tự tạm dừng, đỡ tốn hạn mức) |
   | `MSSQL_MAX_CONCURRENCY` | `4` |
   | `JUDGE_WORKERS` | `2` |
   | `CORS_ALLOWED_ORIGINS` | Tạm để trống; điền tên miền Vercel ở bước 3 |
   | `PORT` | `8080` (server luôn nghe cổng 8080) |
   | `RUST_LOG` | `info` |

   Tạo `JWT_SECRET` trong PowerShell:

   ```powershell
   [Convert]::ToBase64String((1..48 | ForEach-Object { Get-Random -Maximum 256 }))
   ```

   Không đặt `POSTGRES_SANDBOX_URL`, `MYSQL_SANDBOX_URL`: bản trên mạng chỉ chấm T-SQL (và SQLite chạy sẵn trong server).

4. **Create Web Service**. Lần build đầu biên dịch Rust nên mất khoảng 10–20 phút. Xem tab **Logs**: xong khi thấy server nghe cổng 8080 và chạy migration không lỗi.
5. Ghi lại địa chỉ, ví dụ `https://sqljudge-xxxx.onrender.com`. Kiểm tra:

   ```powershell
   curl.exe https://<render-url>/health
   ```

   Phải in `OK`.

### Mở firewall Azure cho Render

1. Render → service → **Connect** → tab **Outbound**: danh sách dải IP Render dùng để gọi ra ngoài (dạng CIDR, ví dụ `74.220.48.0/24`).
2. Azure Portal → SQL server `sqljudge` → **Security → Networking** → **+ Add a firewall rule** cho **từng dải**: Azure cần IP đầu và IP cuối. Với `/24`, ví dụ `74.220.48.0/24` thì Start `74.220.48.0`, End `74.220.48.255`. Với dải khác `/24`, dùng công cụ "CIDR to IP range" để đổi.
3. **Save**. Không bật "Allow Azure services…" và không mở `0.0.0.0–255.255.255.255`.

## Bước 3. Vercel (giao diện)

1. <https://vercel.com> → **Add New → Project** → chọn repo `khanh-vi/sqljudge`.
2. Cấu hình:

   | Mục | Giá trị |
   | --- | --- |
   | Root Directory | `frontend` |
   | Framework | Next.js (tự nhận) |
   | Node.js version (Settings → General) | 22.x |

3. **Environment Variables** (đều là công khai, được nhúng vào mã lúc build):

   | Biến | Giá trị |
   | --- | --- |
   | `NEXT_PUBLIC_API_MODE` | `live` |
   | `NEXT_PUBLIC_API_URL` | `https://<render-url>` (không có `/` ở cuối) |

4. **Deploy**. Ghi lại tên miền chính, ví dụ `https://sqljudge-xxxx.vercel.app`.
5. Quay lại Render, đặt `CORS_ALLOWED_ORIGINS=https://sqljudge-xxxx.vercel.app` (đúng tên miền chính, không có `/` ở cuối; nhiều tên miền thì ngăn bằng dấu phẩy). Render tự triển khai lại.

Đổi biến `NEXT_PUBLIC_*` thì phải **Redeploy** trên Vercel mới có tác dụng. Bản preview của Vercel có tên miền khác nên sẽ bị CORS chặn; chỉ dùng tên miền chính.

## Bước 4. Bật chấm T-SQL và kiểm tra

1. Đăng nhập admin, kiểm tra kết nối Azure:

   ```powershell
   $api = "https://<render-url>"
   $login = Invoke-RestMethod -Method Post -Uri "$api/api/v1/auth/login" -ContentType application/json `
     -Body (@{ username = "admin"; password = Read-Host "Mật khẩu admin" } | ConvertTo-Json)
   $h = @{ Authorization = "Bearer $($login.token)" }
   Invoke-RestMethod -Method Post -Uri "$api/api/v1/admin/sandboxes" -Headers $h
   ```

   `mssql_status` phải là `connected`. Nếu `connection_failed`: xem Logs của Render, thường do firewall (bước 2) hoặc sai mật khẩu. Lần đầu có thể mất khoảng 1 phút vì Azure SQL đang thức dậy.
2. Trên Render đặt `MSSQL_JUDGE_ENABLED=true`, chờ triển khai lại.
3. Chạy thử một câu T-SQL:

   ```powershell
   $body = @{ dialect = "mssql"; source_code = "SELECT id, name, Department FROM Employees WHERE Department = N'Engineering';" } | ConvertTo-Json -Compress
   Invoke-RestMethod -Method Post -Uri "$api/api/v1/admin/sandboxes/engineering-staff-roster/run" -Headers $h -ContentType application/json -Body $body
   ```

   Phải ra `verdict: Accepted`.
4. Mở `/ready`: `"status":"ready"`, `"azure":{"state":"warm"}`.

## Bước 5. Kiểm tra 

**Trên giao diện** (tên miền Vercel):
- [ ] Đăng nhập được (tài khoản `admin`, hoặc đăng ký một sinh viên mới).
- [ ] Mở danh sách đề và một đề bất kỳ.
- [ ] Nộp một bài T-SQL, xem được kết quả chấm (Accepted hoặc WrongAnswer, không phải lỗi).

**Test lưu dữ liệu** trên server thật, chạy từ thư mục gốc repo:

```powershell
$env:SQLJUDGE_ADMIN_PASSWORD = Read-Host "Mật khẩu admin trên Render"
python scripts/test_persistence.py --base-url https://<render-url> --restart manual --timeout 300
```

Khi script dừng ở "Nhấn Enter…", vào Render → service → **Manual Deploy → Restart service** (hoặc menu ⋯ → Restart). Chờ Logs báo server chạy lại, rồi nhấn Enter. Phải đạt 20/20. Ghi kết quả vào [kiem-thu-luu-du-lieu.md](kiem-thu-luu-du-lieu.md) thành một mục "Lần chạy" mới.

---

## Lưu ý

- **Render Free ngủ sau 15 phút không có request**, lần gọi đầu sau đó mất khoảng 1 phút để thức dậy. Khi ngủ, phần chấm bài cũng dừng. Trước buổi học hoặc kỳ thi, mở `/health` trước vài phút. Nếu cần chạy liên tục cho kỳ thi thì cân nhắc gói trả phí của Render (hỏi nhóm trước).
- **Render Free có 512 MB RAM.** Nếu Logs báo hết bộ nhớ, giảm `JUDGE_WORKERS` và `MSSQL_MAX_CONCURRENCY`.
- **Giới hạn số lần đăng nhập/nộp bài theo IP:** sau proxy của Render, server thấy IP của proxy chứ không phải IP sinh viên, nên cả lớp có thể dùng chung một giới hạn. Biến `TRUSTED_PROXY_CIDRS` cho server tin header `X-Forwarded-For` từ proxy. Dải IP nội bộ của proxy Render cần kiểm chứng (thường là `10.0.0.0/8`) trước khi đặt; đặt sai dải thì người dùng có thể giả IP.
- **Hạn mức Azure:** Render chỉ chạm Azure khi có bài T-SQL (và lần làm nóng lúc khởi động). Theo dõi "Free monthly vCore amount" trên Portal, xem [azure-sql.md](azure-sql.md).
- **Lộ bí mật:** đổi ngay ở nơi gốc (Neon: reset password; Azure: `ALTER USER`; JWT: đặt chuỗi mới, mọi người phải đăng nhập lại), rồi cập nhật trên Render.
