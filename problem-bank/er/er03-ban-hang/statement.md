Vẽ sơ đồ ER cho cửa hàng trong bộ đề QLBH.

- Mỗi **khách hàng** (KHACHHANG) có mã khách hàng (MAKH, duy nhất), họ tên (HOTEN), địa chỉ (DCHI), số điện thoại (SODT), ngày đăng ký thành viên (NGDK).
- Mỗi **nhân viên** (NHANVIEN) có mã nhân viên (MANV, duy nhất), họ tên (HOTEN), số điện thoại (SODT), ngày vào làm (NGVL).
- Mỗi **sản phẩm** (SANPHAM) có mã sản phẩm (MASP, duy nhất), tên sản phẩm (TENSP), đơn vị tính (DVT), nước sản xuất (NUOCSX), giá (GIA).
- Mỗi **hoá đơn** (HOADON) có số hoá đơn (SOHD, duy nhất), ngày lập (NGHD) và trị giá (TRIGIA). Trị giá tính được từ các sản phẩm trên hoá đơn.
- Mỗi hoá đơn do đúng một nhân viên lập. Nhân viên mới có thể chưa lập hoá đơn nào.
- Hoá đơn của khách thành viên ghi khách hàng đã mua; hoá đơn của khách vãng lai thì không ghi. Khách hàng mới đăng ký có thể chưa mua lần nào.
- Mỗi hoá đơn có ít nhất một sản phẩm, mỗi sản phẩm trên hoá đơn ghi số lượng mua (SL). Một sản phẩm có thể chưa bán được lần nào.
