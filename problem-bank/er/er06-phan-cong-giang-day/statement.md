Vẽ sơ đồ ER cho phần mô tả sau.

- Mỗi **khoa** (KHOA) có mã khoa (MAKHOA, duy nhất) và tên khoa (TENKHOA).
- Mỗi **giáo viên** (GIAOVIEN) có mã giáo viên (MAGV, duy nhất), họ tên (HOTEN), học vị (HOCVI) và thuộc đúng một khoa; mỗi khoa có ít nhất một giáo viên.
- Mỗi **môn học** (MONHOC) có mã môn (MAMH, duy nhất) và tên môn (TENMH).
- Mỗi **lớp** (LOP) có mã lớp (MALOP, duy nhất) và tên lớp (TENLOP).
- Phòng giáo vụ phân công giảng dạy: mỗi phân công cho biết **giáo viên nào dạy môn nào cho lớp nào**, kèm học kỳ (HOCKY), năm (NAM), từ ngày (TUNGAY), đến ngày (DENNGAY). Giả sử một giáo viên dạy một môn cho một lớp nhiều nhất một lần. Giáo viên có thể chưa được phân công; môn học có thể chưa mở; mỗi lớp được phân công ít nhất một lần.

Gợi ý: một phân công liên quan cùng lúc tới ba thực thể.
