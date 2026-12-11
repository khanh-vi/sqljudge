Thêm một kết quả thi mới vào bảng `KETQUATHI` với đầy đủ thông tin sau:
- `MAHV = 'K1106'`
- `MAMH = 'CSDL'`
- `LANTHI = 1`
- `NGTHI = '20/07/2006'` (ngày 20 tháng 7 năm 2006)
- `DIEM = 8.5`
- `KQUA = 'Dat'`

Viết ngày theo dạng `dd/mm/yyyy` như trên lớp (hệ thống chạy `SET DATEFORMAT dmy`); dạng `yyyy-mm-dd` sẽ bị hiểu sai.

Bài nộp là **một câu lệnh INSERT**. Hệ thống chấm bằng cách kiểm tra các cột `MAHV`, `MAMH`, `LANTHI`, `NGTHI`, `DIEM`, `KQUA` của bảng `KETQUATHI` sau khi chạy câu lệnh.
