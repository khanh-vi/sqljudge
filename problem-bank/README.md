# Ngân hàng đề T-SQL

Môi trường dữ liệu (`environments/`) và đề (`problems/`) của SQL Judge. Định dạng: [docs/dinh-dang-de.md](../docs/dinh-dang-de.md).

Server tự nạp thư mục này vào database mỗi lần khởi động (mục 8 của tài liệu định dạng). File sai định dạng thì server không khởi động, nên luôn chạy bước kiểm tra dưới đây trước khi merge.

Kiểm tra trước khi mở PR (cần SQL Server của docker compose đang chạy):

```bash
python scripts/check_problem_bank.py
```
