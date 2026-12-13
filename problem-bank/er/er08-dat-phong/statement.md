Vẽ sơ đồ ER cho phần mô tả sau.

- Mỗi **khách sạn** (KHACHSAN) có mã khách sạn (MAKS, duy nhất), tên (TENKS), địa chỉ (DIACHI).
- Mỗi khách sạn có ít nhất một **phòng** (PHONG). Phòng được đánh số (SOPHONG) riêng trong từng khách sạn, có loại phòng (LOAIPHONG) và giá (GIA).
- Mỗi **khách** (KHACH) có mã khách (MAKH, duy nhất), họ tên (HOTEN) và một hoặc nhiều số điện thoại (SODT).
- Mỗi **lần đặt phòng** (DATPHONG) có mã đặt phòng (MADP, duy nhất), ngày đến (NGDEN), ngày đi (NGDI) và số đêm (SODEM, tính được từ ngày đến và ngày đi). Mỗi lần đặt do đúng một khách đặt, cho đúng một phòng.
- Một khách có thể đặt cùng một phòng nhiều lần vào những dịp khác nhau. Khách có thể chưa đặt lần nào; phòng có thể chưa ai đặt.

So sánh với đề ER01: vì sao ở đây không vẽ đặt phòng thành một mối kết hợp n-n giữa khách và phòng như "thi" ở ER01?
