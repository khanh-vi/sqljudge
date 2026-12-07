Xóa khỏi bảng `SANPHAM` những sản phẩm chưa từng xuất hiện trong bất kỳ chi tiết hóa đơn (`CTHD`) nào.

Bài nộp là **một câu lệnh DELETE**. Hệ thống chấm bằng cách kiểm tra các cột `MASP`, `TENSP`, `GIA` còn lại của bảng `SANPHAM` sau khi chạy câu lệnh.
