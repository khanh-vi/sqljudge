# Hướng dẫn đóng góp

*This guide is in Vietnamese, the team's working language. Issues and pull requests in English are welcome.*

Báo lỗi hoặc đề xuất tính năng ở [Issues](https://github.com/khanh-vi/sqljudge/issues). Thành viên nhóm xem phân công ở [KE_HOACH.md](KE_HOACH.md). Với thay đổi lớn, hãy mở issue trao đổi trước khi viết code.

## Cài đặt

Cách nhanh nhất là dùng Docker, không cần cài Rust, Node hay SQL Server:

```bash
git clone https://github.com/khanh-vi/sqljudge.git
cd sqljudge
cp deploy/.env.example deploy/.env    # rồi đổi hết mật khẩu
docker compose -f deploy/docker-compose.yml up --build
```

Hướng dẫn chi tiết và cách xử lý lỗi: [docs/chay-tren-may.md](docs/chay-tren-may.md).

Để sửa code và chạy kiểm tra trên máy, cài thêm:

| Phần | Cần có |
| --- | --- |
| Server và bộ chấm | Rust bản stable, target `wasm32-unknown-unknown` |
| Giao diện | Node.js 20 trở lên |
| Script và ngân hàng đề | Python 3.13 (giống CI) |

Chỉ sửa giao diện thì không cần server: chạy `npm ci` rồi `npm run dev` trong `frontend/`, trang web dùng dữ liệu mẫu.

## Quy trình

Nhánh `main` được bảo vệ: không push thẳng được, mọi thay đổi phải qua pull request và CI phải xanh.

1. Tạo nhánh từ `main` mới nhất, đặt tên `<mảng>/<việc>`:

   ```bash
   git switch main
   git pull
   git switch -c contests/sua-bang-xep-hang
   ```

2. Viết code và test. Sửa lỗi thì thêm test tái hiện lỗi đó nếu được.
3. Chạy các [lệnh kiểm tra](#kiểm-tra-trước-khi-push) của phần mình sửa.
4. Push nhánh và mở pull request vào `main`. Việc lớn thì mở PR nháp sớm để mọi người theo dõi.
5. Sửa theo góp ý. Khi CI xanh, PR có thể được merge.

Người ngoài nhóm thì fork repo, rồi mở PR từ bản fork.

## Kiểm tra trước khi push

**Server và bộ chấm** (chạy ở thư mục gốc):

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings -D clippy::unwrap_used -D clippy::expect_used
cargo test --workspace --all-targets
cargo check -p fulgor-wasm --target wasm32-unknown-unknown
```

**Giao diện** (chạy trong `frontend/`):

```bash
npm run typecheck
npm test
npm run build
```

CI chưa chạy `npm test`, nên nhớ tự chạy trên máy.

**Ngân hàng đề** (cần SQL Server trong Docker đang chạy):

```bash
python scripts/check_problem_bank.py
```

CI cũng kiểm tra bản Django cũ trong `legacy/django/`. Bản này chỉ giữ để tham khảo, không thêm tính năng mới vào đó.

## Commit

Viết bằng tiếng Anh, ngắn gọn, có tiền tố cho biết loại thay đổi. Mỗi commit một thay đổi rõ ràng.

```text
feat: add late submission penalty
fix: keep the standings order on ties
docs: explain the problem format
```

Các tiền tố thường dùng: `feat`, `fix`, `docs`, `test`, `refactor`, `chore`.

## Pull request

- Mỗi PR một tính năng hoặc một lỗi. PR càng nhỏ càng dễ xem.
- Ghi rõ đã đổi gì, vì sao và cách kiểm tra. Gắn issue liên quan bằng `Closes #123`.
- Có sửa giao diện thì kèm ảnh chụp, và thử ở cả nền sáng lẫn nền tối.

## Thay đổi database

- Thêm file mới vào `migrations/` với số thứ tự tiếp theo, rồi đăng ký trong [db.rs](backend/sqljudge-server/src/db.rs).
- Không sửa migration đã có trên `main`, vì các database đang chạy đã áp dụng nó.
- Nếu `main` có thêm migration trong lúc PR đang mở, merge `main` vào nhánh của mình rồi đổi số cho khỏi trùng.

## Thêm đề

Đề nằm trong `problem-bank/`, theo [định dạng đề](docs/dinh-dang-de.md). Mỗi đề cần lời giải mẫu chạy đúng trên mọi bộ dữ liệu và ít nhất một bài sai mẫu bị bắt.

## Bảo mật

- Không commit file `.env`, mật khẩu, token hay chuỗi kết nối. Repo này công khai.
- Lỡ push một bí mật thì đổi nó ngay và báo nhóm. Xóa khỏi code là chưa đủ, vì nó vẫn còn trong lịch sử Git.
- Thêm biến môi trường mới thì cập nhật [deploy/.env.example](deploy/.env.example) với giá trị mẫu.
