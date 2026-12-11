Vẽ sơ đồ ER cho phần mô tả sau.

- Mỗi **khoa** (KHOA) có mã khoa (MAKHOA, duy nhất), tên khoa (TENKHOA), ngày thành lập (NGTLAP).
- Mỗi **giáo viên** (GIAOVIEN) có mã giáo viên (MAGV, duy nhất), họ tên (HOTEN), học vị (HOCVI), ngày sinh (NGSINH). Mỗi giáo viên thuộc đúng một khoa; mỗi khoa có ít nhất một giáo viên.
- Mỗi khoa có đúng một trưởng khoa là một giáo viên; một giáo viên làm trưởng nhiều nhất một khoa.
- Mỗi **môn học** (MONHOC) có mã môn (MAMH, duy nhất), tên môn (TENMH), số tín chỉ lý thuyết (TCLT), số tín chỉ thực hành (TCTH). Mỗi môn do đúng một khoa phụ trách; một khoa có thể chưa phụ trách môn nào hoặc phụ trách nhiều môn.
- Mỗi **lớp** (LOP) có mã lớp (MALOP, duy nhất), tên lớp (TENLOP), sĩ số (SISO).
- Mỗi **học viên** (HOCVIEN) có mã học viên (MAHV, duy nhất), họ (HO), tên (TEN), ngày sinh (NGSINH) và thuộc đúng một lớp; mỗi lớp có ít nhất một học viên.
- Học viên thi các môn học. Mỗi lần thi ghi ngày thi (NGTHI) và điểm (DIEM); giả sử mỗi học viên thi một môn nhiều nhất một lần. Học viên có thể chưa thi môn nào, môn có thể chưa ai thi.

Tên mối kết hợp đặt tuỳ ý. Bản số ghi theo kiểu (min,max) cạnh thực thể.
