# Hướng dẫn đóng góp

Đọc [KE_HOACH.md](KE_HOACH.md) để biết ai phụ trách phần nào và các mốc thời gian. Không chắc một thay đổi có thuộc phần của mình không thì hỏi KVi trước khi làm.

## Cài project lần đầu

Cần Python 3.13 (giống CI) và Git. Chạy trên máy không cần Redis, PostgreSQL hay Docker.

```bash
git clone https://github.com/khanh-vi/sqljudge.git
cd sqljudge
python -m venv .venv
.venv\Scripts\activate            # Windows  (Linux/macOS: source .venv/bin/activate)
pip install -r requirements.txt
python manage.py migrate
python manage.py seed_problems    # nạp đề mẫu
python manage.py createsuperuser  # tài khoản admin
python manage.py runserver
```

Mở http://localhost:8000. Để thử giao diện giáo viên, vào `/admin` và thêm tài khoản vào nhóm **Giáo viên**.

`db.sqlite3` không nằm trong Git, nên dữ liệu trên máy mỗi người là riêng.

## Làm một việc mới

1. Lấy `main` mới nhất rồi tạo branch. Mỗi việc một branch, đặt tên `<mảng>/<việc>`:

   ```bash
   git switch main
   git pull
   git switch -c judge/cache-loi-giai
   ```

2. Viết code và test. Tính năng mới phải có test trong `tests.py` của app đó.
3. Chạy các lệnh giống CI trước khi push:

   ```bash
   python manage.py check
   python manage.py makemigrations --check --dry-run
   python manage.py test
   ```

4. Commit, push branch và mở PR vào `main`. Việc lớn thì mở PR draft sớm để cả nhóm thấy tiến độ.
5. Sửa theo góp ý review. PR cần CI xanh và được KVi duyệt thì mới merge.

Không push thẳng lên `main`.

## Commit

Viết message bằng tiếng Anh, ngắn gọn, bắt đầu bằng động từ. Mỗi commit một thay đổi rõ ràng.

```text
Add submission rate limit
Fix late penalty in score table
```

## Pull request

- Mỗi PR một tính năng hoặc một lỗi, càng nhỏ càng dễ review.
- Mô tả đã làm gì và cách kiểm tra. Có sửa giao diện thì kèm ảnh chụp.
- Giao diện kiểm tra ở cả chế độ sáng và tối.
- Không commit `.env`, `db.sqlite3` hay mật khẩu thật.

## Migration

Sửa model thì tạo migration sau khi đã lấy `main` mới nhất, để không bị hai migration cùng số:

```bash
git switch main
git pull
git switch <branch-của-bạn>
git merge main
python manage.py makemigrations
```

Nếu `main` có migration mới trong lúc PR đang mở, merge `main` vào branch rồi tạo lại migration của mình.

## File dùng chung

- `config/settings.py`: gửi phần sửa cho KVi duyệt.
- `static/css/style.css`: thêm style của tính năng vào một khối riêng có chú thích tên tính năng. Phần màu, font, bố cục chung do KVi giữ.
- `templates/base.html`: chỉ sửa khi cần cho cả trang web.
- `Dockerfile`, `docker-compose.yml`: nhờ C sửa.
- `judge/` không được import Django, để chạy được test của judge core mà không cần cài gì.

## Viết đề mới

Xem mục "Viết đề tốt" trong [README.md](README.md). Đề mới phải có test ẩn bẫy được lỗi hay gặp, và lời giải mẫu phải chạy đúng trên mọi test.
