# Định dạng đề T-SQL

Bản đề xuất ngày 17/11/2026, chốt cùng Huy trước 18/11. Ai đổi định dạng phải báo cả nhóm (xem [KE_HOACH.md](../KE_HOACH.md)).

Đề viết thành file trong thư mục `problem-bank/`, review qua PR như code. Sau này trang soạn đề của Thịnh và tầng lưu dữ liệu của Trí đọc và ghi đúng các trường dưới đây. Ví dụ đầy đủ: hai môi trường [`qlbh`](../problem-bank/environments/qlbh) và [`qlgv`](../problem-bank/environments/qlgv) chuyển từ tài liệu thực hành trên lớp, cùng 8 đề mẫu trong [`problem-bank/problems`](../problem-bank/problems).

## 1. Tóm tắt

| Quyết định | Chọn | Lý do |
| --- | --- | --- |
| Dữ liệu đề | **Môi trường dùng chung** (QLBH, QLGV…), nhiều đề cùng một môi trường | Trên lớp một database dùng cho 45 câu. Migration Postgres đã có sẵn `db_environments`, `environment_datasets` |
| Dữ liệu ẩn | Mỗi môi trường có vài **bản vá** (INSERT/UPDATE/DELETE) chạy sau dữ liệu công khai | Viết bản vá dễ hơn viết lại cả bộ dữ liệu; bắt được bài chép cứng đáp án |
| Đáp án | Không viết tay. Bộ chấm chạy `solution.sql` trên từng bộ dữ liệu để tạo đáp án | Khớp việc "chạy lời giải mẫu để tạo đáp án" của Huy |
| Bài sai mẫu | Mỗi đề có `wrong/*.sql`, mỗi file phải bị chấm sai ở ít nhất một bộ dữ liệu | Đây là "test bẫy lỗi" trong kế hoạch, kiểm tra tự động được |
| So cột | **Theo vị trí**, mặc định không so tên cột | Câu kiểu "Có bao nhiêu…" ra cột không tên; sinh viên đặt bí danh tùy ý |
| Thứ tự dòng | Mặc định không quan trọng, đề nào yêu cầu sắp xếp thì đặt `order = "exact"` | |
| Ngày tháng | Bộ chấm chạy `SET DATEFORMAT dmy` cho mọi phiên | Giống trên lớp, sinh viên viết `'1/1/2007'` theo ngày/tháng |
| Kiểu bài đợt này | `query` (SELECT) và `dml` (INSERT/UPDATE/DELETE) | Đúng phạm vi 10 đề trong kế hoạch. DDL, ràng buộc, trigger để sau |

## 2. Cấu trúc thư mục

```text
problem-bank/
├── environments/
│   └── qlbh/
│       ├── environment.toml      # tên, mô tả
│       ├── schema.sql            # CREATE TABLE + khóa chính
│       ├── data.sql              # dữ liệu công khai (giống trên lớp)
│       ├── constraints.sql       # khóa ngoại, CHECK (tùy chọn)
│       └── hidden/
│           ├── 01-bien-va-null.sql   # bản vá dữ liệu ẩn
│           └── 02-doi-du-lieu.sql
└── problems/
    └── qlbh-01-san-pham-trung-quoc/  # tên thư mục = slug
        ├── problem.toml
        ├── statement.md          # đề bài
        ├── solution.sql          # lời giải mẫu, đúng một câu lệnh
        └── wrong/                # bài sai mẫu, ít nhất một file
            ├── chep-cung-ma-sp.sql
            └── thieu-cot.sql
```

## 3. Môi trường

**`environment.toml`**

```toml
slug = "qlbh"                    # trùng tên thư mục
name = "Quản lý bán hàng"
description = """..."""          # Markdown, hiện ở trang làm bài
source = "Tài liệu thực hành CSDL, Bài tập 1"
```

**Thứ tự dựng một bộ dữ liệu:** `schema.sql` → `data.sql` → (bản vá trong `hidden/`, nếu là bộ ẩn) → `constraints.sql`. Bộ công khai là bộ không có bản vá. Một môi trường có N file trong `hidden/` thì có N+1 bộ dữ liệu, và mọi đề của môi trường đều chấm trên đủ N+1 bộ.

Khóa ngoại để trong `constraints.sql` vì chạy sau dữ liệu. Nhờ vậy không cần `NOCHECK` cho các khóa vòng (QLGV có KHOA↔GIAOVIEN, LOP↔HOCVIEN), và bản vá nào làm sai khóa ngoại sẽ báo lỗi ngay.

**Quy tắc viết script môi trường:**

- T-SQL của SQL Server. Các lô cách nhau bằng dòng `GO` (giống SSMS/sqlcmd). Dấu `;` cuối câu có hay không đều được.
- Không viết `CREATE DATABASE`, `USE`, `dbo.` hay tên schema. Bộ chấm tự đặt bảng vào chỗ riêng.
- Tên bảng và cột viết HOA như tài liệu trên lớp.
- Ngày viết dạng `dd/mm/yyyy` (đã có `SET DATEFORMAT dmy`). Đừng viết `yyyy-mm-dd`: với dmy, kiểu `smalldatetime` sẽ hiểu thành năm-ngày-tháng.
- Giá trị thiếu là `NULL` thật, không phải chuỗi `'Null'`. Script QLGV trên lớp ghi `'Null'` ở TRGKHOA và HOCHAM (5 chỗ). Bản trong `problem-bank` đã sửa thành NULL thật, nhờ đó thêm được khóa ngoại mà không cần `NOCHECK`, và đề có thể bẫy lỗi `NOT IN` gặp NULL.
- Giữ nguyên ngày như script trên lớp để kết quả khớp với SSMS của sinh viên, kể cả chỗ lệch với bảng in trong đề. Trong cả hai script, một số ngày viết có số 0 đứng đầu bị đảo ngày/tháng so với bản in: QLBH ở NGDK của KH03, KH04, KH07; QLGV ở nhiều chỗ, ví dụ K1102 thi CTDLGT lần 2 ghi `'01/05/2007'` trong khi bản in là 5/1/2007. Đề nào dựa vào các ngày này thì kiểm tra kỹ lời giải.
- Câu INSERT liệt kê tên cột khi bảng có thêm cột so với script trên lớp (QLGV: HOCVIEN có sẵn GHICHU, DIEMTB, XEPLOAI cho các câu cập nhật).
- Dữ liệu chữ không dấu, kiểu `varchar`, giống tài liệu lớp. Nếu cần tiếng Việt có dấu thì dùng `nvarchar` và `N'...'`.
- Mỗi file trong `hidden/` mở đầu bằng chú thích: bản vá này bắt lỗi gì.

**Bộ ẩn nên có:** dữ liệu ở biên (giá đúng bằng mốc lọc), NULL ở cột khóa ngoại, các dòng hòa nhau khi sắp xếp, ngày ở năm/tháng khác, và thay đổi dữ liệu có sẵn để đáp án khác bộ công khai.

## 4. Đề

**`problem.toml`**

```toml
code = "QLBH-01"                 # mã ngắn, duy nhất, ≤ 30 ký tự
title = "Sản phẩm do Trung Quốc sản xuất"
environment = "qlbh"
difficulty = "easy"              # easy | medium | hard
mode = "query"                   # query | dml
tags = ["select", "where"]
source = "QlyBanHang III.1"      # câu tương ứng trong tài liệu lớp, nếu có

[judge]                          # cả bảng có thể bỏ, dùng mặc định
order = "any"                    # any | exact
column_names = "ignore"          # ignore | match
float_epsilon = 1e-6
time_limit_ms = 2000
check_query = "..."              # bắt buộc khi mode = "dml", cấm khi mode = "query"
forbidden = []                   # từ khóa cấm thêm, ví dụ ["TOP"] cho đề bắt dùng hàm xếp hạng
```

| Trường | Mặc định | Ý nghĩa |
| --- | --- | --- |
| `judge.order` | `any` | `exact`: so cả thứ tự dòng. Chỉ dùng khi đề yêu cầu sắp xếp, và đề phải nói rõ sắp theo gì |
| `judge.column_names` | `ignore` | `ignore`: chỉ so số cột và giá trị theo vị trí. `match`: tên cột cũng phải khớp (không phân biệt hoa thường), đề phải ghi rõ tên cột |
| `judge.float_epsilon` | `1e-6` | Sai số khi so số. Đề có trung bình, phần trăm thì cân nhắc `0.01` và ghi trong đề "làm tròn 2 chữ số" |
| `judge.time_limit_ms` | `2000` | |
| `judge.check_query` | | Đề `dml`: câu SELECT chạy sau câu lệnh của bài nộp và sau lời giải mẫu, rồi so hai kết quả |

Mã đề (`code`) đặt theo môi trường: `QLBH-01`, `QLGV-01`… Slug là tên thư mục: `<môi trường>-<số>-<mô tả không dấu>`.

**`tags`**: ghi chi tiết bằng các slug dưới đây. Khi hiện cho sinh viên, server gộp chúng về 8 chủ đề, mỗi chủ đề một màu ([`tags.rs`](../backend/sqljudge-server/src/tags.rs)), nên một đề ghi `["group-by", "having", "aggregate"]` chỉ hiện một thẻ "GROUP BY & HAVING". Slug không có trong bảng vẫn hiện nguyên văn, màu mặc định: muốn thêm chủ đề mới thì sửa `tags.rs` và bảng này trong cùng PR.

| Chủ đề hiển thị | Slug ghi trong `problem.toml` |
| --- | --- |
| SELECT & WHERE | `select`, `where`, `distinct`, `order-by` |
| JOIN | `join` |
| GROUP BY & HAVING | `group-by`, `having`, `aggregate` |
| Subquery | `subquery`, `cte`, `exists`, `not-exists`, `in` |
| Relational Division | `division` |
| NULL | `null` |
| Date & Time | `date` |
| INSERT / UPDATE / DELETE | `insert`, `update`, `delete` |

Trang Luyện tập gộp đề theo môi trường (`environment`), dùng `name` trong `environment.toml` làm tên nhóm và phần chữ của mã đề (`QLBH`) làm nhãn nhóm.

**`statement.md`**: Markdown tiếng Việt. Câu cuối luôn nói rõ kết quả gồm những cột nào, theo thứ tự nào, và thứ tự dòng có được chấm không. Không chép bảng đáp án vào đề: giao diện tự hiện kết quả mong đợi trên bộ công khai.

Tránh bắt sinh viên tự định dạng giá trị khi đề không dạy điều đó. Ví dụ "họ tên" trong QLGV nằm ở hai cột HO và TEN: đề nên yêu cầu trả hai cột riêng thay vì ghép chuỗi, nếu không thì phải ghi rõ cách ghép (`HO + ' ' + TEN`). Tương tự, đề nên trả cột ngày nguyên gốc thay vì bắt `CONVERT` theo một kiểu hiển thị.

**`solution.sql`**: đúng một câu lệnh (SELECT, có thể có CTE; hoặc một INSERT/UPDATE/DELETE), không có `GO`. Bài nộp của sinh viên cũng chỉ được một câu lệnh, nên lời giải mẫu theo cùng luật. Phải chạy đúng trên SSMS với database của lớp.

**`wrong/*.sql`**: mỗi file là một lỗi hay gặp, dòng đầu là chú thích mô tả lỗi. Mỗi file phải bị chấm sai ở ít nhất một bộ dữ liệu. Nên có ít nhất một bài chép cứng đáp án (chỉ bộ ẩn mới bắt được).

## 5. Cách chấm

Với mỗi bộ dữ liệu của môi trường:

1. Dựng dữ liệu (mục 3), mở phiên với `SET DATEFORMAT dmy`.
2. `query`: chạy bài nộp, lấy result set đầu tiên. `dml`: trong một transaction, chạy bài nộp rồi chạy `check_query`, lấy kết quả của `check_query`, rồi rollback.
3. So với kết quả của `solution.sql` trên cùng bộ dữ liệu:
   - số cột bằng nhau (và tên cột nếu `column_names = "match"`);
   - từng ô so theo vị trí: chuỗi bỏ khoảng trắng cuối (cột `char(n)` có đệm), số so với sai số `float_epsilon`, NULL chỉ bằng NULL, ngày giờ so theo giá trị;
   - `order = "any"` thì so như hai tập có lặp (multiset), `exact` thì so cả thứ tự.

Bài nộp **Accepted** khi đúng trên mọi bộ. Sai bộ nào thì chỉ bộ công khai hiện chi tiết (dòng thừa/thiếu); bộ ẩn chỉ báo "sai ở bộ ẩn N". Với kỳ thi IOI, mỗi bộ có trọng số bằng nhau.

## 6. Kiểm tra trước khi mở PR

```bash
docker compose -f deploy/docker-compose.yml up -d mssql
python scripts/check_problem_bank.py            # hoặc thêm slug để kiểm một đề
```

[Script](../scripts/check_problem_bank.py) dựng từng bộ dữ liệu trên SQL Server trong Docker. Đề đạt khi:

- `problem.toml` đúng định dạng;
- lời giải chạy được trên mọi bộ;
- mọi bài trong `wrong/` đều bị bắt.

Script cảnh báo khi lời giải ra 0 dòng trên bộ công khai, hoặc khi mọi bộ ẩn cho cùng kết quả với bộ công khai (bộ ẩn chưa kiểm tra được đề đó). Script cũng là bản cài đặt mẫu của luật so khớp ở mục 5.

Ngoài script, người viết đề tự chạy `solution.sql` trên SSMS với database của lớp. Người duyệt đề đọc `statement.md` và hỏi: sinh viên đọc đề có biết phải trả về cột gì, thứ tự gì không.

## 7. Việc bộ chấm cần làm (Huy)

Cập nhật 22/11: nộp `solution.sql` và mọi bài trong `wrong/` của 8 đề qua `POST /api/v1/submissions` (T-SQL), server và SQL Server chạy trong Docker.

Đã xong (bản `main` ngày 20/11):

- Đọc được `smalldatetime`, `datetime`, `date`; dòng dài không còn lỗi băm.
- `SET DATEFORMAT dmy` đầu mỗi phiên.
- So cột theo vị trí làm mặc định, không so tên cột.
- Script môi trường tách lô theo dòng `GO`.
- Đề `dml` chạy trong schema riêng của từng lần chấm, trong transaction rồi rollback, không còn dùng bảng `#temp`.
- Chấm trên nhiều bộ dữ liệu, tạo đáp án bằng lời giải mẫu.

Sửa thêm ngày 22/11 (nhánh `problems/bank-import`):

- `check_query` của đề `dml` được đổi tên bảng sang schema riêng giống bài nộp (`fulgor_ast::rewrite_trusted_query`). Trước đó nó chạy nguyên văn nên báo `Invalid object name 'SANPHAM'`.
- API đề trả `supported_dialects`, là các loại SQL đề có dữ liệu. Chạy thử hoặc nộp bằng loại khác thì trả lỗi `DIALECT_NOT_AVAILABLE_FOR_PROBLEM` thay vì rơi về bảng mẫu `Employees`. Giao diện chỉ hiện loại SQL đề có.

Kết quả: cả 8 đề đạt. Lời giải Accepted trên cả 3 bộ, mọi bài sai mẫu đều bị bắt, kể cả QLBH-04 và QLGV-04 (`dml`).

Việc còn lại (Huy):

| Việc | Hiện tại | Cần |
| --- | --- | --- |
| Sinh viên nộp T-SQL | Chỉ admin nộp được (`MSSQL_INTERNAL_ADMIN_ONLY`); nút chạy thử chặn cả admin, đường admin trên Render bị hết thời gian chờ | Mở cho sinh viên, sửa chạy thử |
| `column_names = "match"` | Database chỉ có `case_sensitive_cols` | Thêm chế độ so tên không phân biệt hoa thường |
| Mật khẩu sandbox Postgres trong docker compose | Container `postgres` không nhận `POSTGRES_SANDBOX_PASSWORD`, nên tài khoản sandbox luôn dùng mật khẩu mặc định, còn server dùng mật khẩu trong `.env` | Truyền biến này vào service `postgres` |

## 8. Nạp vào server

Server đọc `problem-bank/` mỗi lần khởi động ([`problem_bank.rs`](../backend/sqljudge-server/src/problem_bank.rs)) và ghi vào Postgres trong một transaction. Nếu có file sai định dạng, server dừng khởi động để bản deploy lỗi không lên được. Thư mục lấy từ biến `PROBLEM_BANK_DIR`, mặc định là `./problem-bank` (trong Docker là `/app/problem-bank`).

| File | Bảng / cột trong `migrations/0001_sqljudge_genesis.sql` |
| --- | --- |
| `environment.toml` | `db_environments` (`slug`, `name`, `description_md`); `allowed_tables` và `schema_metadata` (tab lược đồ, ERD) lấy từ `schema.sql`, `constraints.sql` và dữ liệu công khai trong `data.sql` (tab test mẫu hiện đủ, tối đa 200 dòng mỗi bảng) |
| `schema.sql` + `data.sql` + bản vá + `constraints.sql` | `environment_datasets` (`dialect = mssql`): `ddl_script` là `schema.sql`, `seed_script` là `data.sql` + bản vá + `constraints.sql`. Bộ công khai có `is_public = true`. Điểm chia đều 100 cho các bộ |
| `problem.toml` | `problems`: `code`, `title`, `difficulty`, `mode` (`query` → `query_only`, `dml` → `dml_mutation`), `strict_order` (= `order == "exact"`), `float_epsilon`, `time_limit_ms`, `forbidden_ast_keywords`; `tags` vào `tags` + `problem_tags` |
| `statement.md` | `problems.statement_md` |
| `solution.sql` | `problems.solution_queries` = `{"mssql": "..."}` |
| `judge.check_query` | `problems.verification_queries` = `{"mssql": "..."}` |
| Đáp án | Không lưu. Bộ chấm chạy `solution.sql` trên từng bộ dữ liệu rồi giữ kết quả trong bộ nhớ |

Script môi trường viết tên bảng trần như trên SSMS. Khi nạp, server tự thêm `[{namespace}].` trước mỗi tên bảng (bỏ qua chuỗi, chú thích và tên đã có dấu chấm), để mỗi lần chấm dựng dữ liệu trong schema riêng. Vì vậy không được đặt tên cột trùng tên bảng; server báo lỗi nếu gặp.

Nạp lại là cập nhật theo `slug`: sửa đề thì đề trên server đổi theo. Bộ ẩn bị xóa khỏi thư mục thì bị xóa khỏi server. Đề bị xóa khỏi thư mục thì bị ẩn (`is_visible = false`), không xóa, để bài nộp cũ vẫn xem được.

Khi đã nạp `problem-bank/`, ba đề mẫu có sẵn trong server (QLGV00–02: `engineering-staff-roster`, `student-highest-gpa-by-class`, `high-gpa-students`) không còn trong danh sách Luyện tập. Chúng vẫn mở được bằng slug, dùng được trong kỳ thi và nộp bài được, vì `scripts/test_persistence.py`, `test_contest.py` và `test_backend.py` dùng chúng để thử mà không cần SQL Server.

Chưa hỗ trợ: `column_names = "match"` (database mới có `case_sensitive_cols`, tức so đúng từng chữ hoa thường), nên server từ chối đề dùng giá trị này. Bài sai mẫu `wrong/` chưa lưu vào database, chỉ dùng cho script kiểm tra.

## 9. Chưa làm đợt này

- Đề DDL và ràng buộc (phần I của tài liệu lớp: `ALTER TABLE`, `CHECK`, khóa ngoại). Cần chấm bằng cách thử chèn dữ liệu vi phạm, khác hẳn cách so kết quả.
- Trigger, function, stored procedure (tài liệu `Trigger.pdf`).
- Nhiều câu lệnh trong một bài nộp (ví dụ `SELECT INTO` rồi `UPDATE` như câu II.2 QLBH).

## 10. Đã chốt với Huy

1. So cột theo vị trí làm mặc định: Huy đã làm.
2. `SET DATEFORMAT dmy` cho mọi phiên: Huy đã làm.
3. Đề `dml`: Huy dùng schema riêng cho từng lần chấm, chạy trong transaction rồi rollback. Còn lỗi `check_query` ở mục 7.
4. Nạp `problem-bank/`: server đọc thư mục lúc khởi động rồi ghi vào Postgres (mục 8).

## 11. Định dạng đề sơ đồ ER (`problem-bank/er/`)

Đề vẽ sơ đồ ER không có môi trường CSDL và `solution.sql`, nên đặt riêng trong `problem-bank/er/<slug>/`:

```text
problem-bank/er/
└── er01-qlgv-rut-gon/            # tên thư mục = slug
    ├── problem.toml              # code, title, difficulty, tags
    ├── statement.md              # đề bài Markdown, ghi rõ tên thực thể / thuộc tính trong ngoặc
    └── key.er                    # đáp án theo cú pháp văn bản của frontend/src/lib/er.ts
```

**`problem.toml`**

```toml
code = "ER01"                     # mã ngắn, duy nhất
title = "Quản lý giáo vụ (rút gọn)"
difficulty = "easy"               # easy | medium | hard
tags = ["er", "cardinality"]
```

**`key.er`** — mỗi dòng một thực thể hoặc mối kết hợp (tên thay thế ngăn bởi `|`):

- `ENTITY TEN|TEN_KHAC: KHOA*, THUOC_TINH, {DA_TRI}, /DAN_XUAT`
- `WEAK ENTITY THANNHAN: KHOA_BO_PHAN*, THUOC_TINH`
- `REL TEN: THUCTHE_A(min,max), THUCTHE_B(min,max); THUOC_TINH_MKH`
- `IDENTIFYING REL TEN: THUCTHE_MANH(0,n), THUCTHE_YEU(1,1)`

Đáp án hợp lệ khi đọc được bằng `parseEr` và không có lỗi nặng (`level === "error"`) từ `validateEr`.

**Hợp đồng API trang soạn đề ER (phối hợp với server của Huy):**

- `GET /api/v1/er-problems` — danh sách đề ER công khai (không kèm `key_text`).
- `GET /api/v1/subadmin/er-problems/:slug` — tải chi tiết đề ER kèm `key_text` cho giáo viên chỉnh sửa.
- `POST /api/v1/subadmin/er-problems` và `PUT /api/v1/subadmin/er-problems/:slug` — lưu đề ER với JSON `{ code, slug, title, difficulty, tags, statement_md, key_text }`.
