/**
 * Đề vẽ sơ đồ ER. Đáp án viết bằng cú pháp văn bản của `er.ts`.
 * Đề ghi rõ tên thực thể / thuộc tính (trong ngoặc) để chấm theo tên; tên mối kết hợp được đặt tự do
 * (chấm theo cặp thực thể mà mối kết hợp nối), đáp án có thể liệt kê vài cách viết bằng dấu |.
 */
export interface ErExercise {
  slug: string;
  code: string;
  title: string;
  statement: string;
  key: string;
}

export const ER_EXERCISES: ErExercise[] = [
  {
    slug: 'er01-qlgv-rut-gon',
    code: 'ER01',
    title: 'Quản lý giáo vụ (rút gọn)',
    statement: `Vẽ sơ đồ ER cho phần mô tả sau.

- Mỗi **khoa** (KHOA) có mã khoa (MAKHOA, duy nhất), tên khoa (TENKHOA), ngày thành lập (NGTLAP).
- Mỗi **giáo viên** (GIAOVIEN) có mã giáo viên (MAGV, duy nhất), họ tên (HOTEN), học vị (HOCVI), ngày sinh (NGSINH). Mỗi giáo viên thuộc đúng một khoa; mỗi khoa có ít nhất một giáo viên.
- Mỗi khoa có đúng một trưởng khoa là một giáo viên; một giáo viên làm trưởng nhiều nhất một khoa.
- Mỗi **môn học** (MONHOC) có mã môn (MAMH, duy nhất), tên môn (TENMH), số tín chỉ lý thuyết (TCLT), số tín chỉ thực hành (TCTH). Mỗi môn do đúng một khoa phụ trách; một khoa có thể chưa phụ trách môn nào hoặc phụ trách nhiều môn.
- Mỗi **lớp** (LOP) có mã lớp (MALOP, duy nhất), tên lớp (TENLOP), sĩ số (SISO).
- Mỗi **học viên** (HOCVIEN) có mã học viên (MAHV, duy nhất), họ (HO), tên (TEN), ngày sinh (NGSINH) và thuộc đúng một lớp; mỗi lớp có ít nhất một học viên.
- Học viên thi các môn học. Mỗi lần thi ghi ngày thi (NGTHI) và điểm (DIEM); giả sử mỗi học viên thi một môn nhiều nhất một lần. Học viên có thể chưa thi môn nào, môn có thể chưa ai thi.

Tên mối kết hợp đặt tuỳ ý. Bản số ghi theo kiểu (min,max) cạnh thực thể.`,
    key: `ENTITY KHOA: MAKHOA*, TENKHOA, NGTLAP
ENTITY GIAOVIEN|GIANGVIEN|GV: MAGV*, HOTEN, HOCVI, NGSINH
ENTITY MONHOC|MON: MAMH*, TENMH, TCLT, TCTH
ENTITY LOP: MALOP*, TENLOP, SISO
ENTITY HOCVIEN|HV: MAHV*, HO, TEN, NGSINH
REL THUOC|THUOCKHOA: GIAOVIEN(1,1), KHOA(1,n)
REL LAMTRUONG|TRUONGKHOA|LATRUONGKHOA: KHOA(1,1), GIAOVIEN(0,1)
REL PHUTRACH: MONHOC(1,1), KHOA(0,n)
REL GOM|THUOCLOP|HOC: HOCVIEN(1,1), LOP(1,n)
REL THI|KETQUATHI|DUTHI: HOCVIEN(0,n), MONHOC(0,n); NGTHI, DIEM`,
  },
  {
    slug: 'er02-cong-ty',
    code: 'ER02',
    title: 'Công ty: thực thể yếu, đa trị, đệ quy',
    statement: `Vẽ sơ đồ ER cho phần mô tả sau.

- Mỗi **phòng ban** (PHONGBAN) có mã phòng (MAPB, duy nhất), tên phòng (TENPB), một hoặc nhiều địa điểm (DIADIEM, đa trị) và số nhân viên (SONV, tính được từ số nhân viên thuộc phòng).
- Mỗi **nhân viên** (NHANVIEN) có mã nhân viên (MANV, duy nhất), họ tên (HOTEN), ngày sinh (NGSINH), lương (LUONG). Mỗi nhân viên làm việc cho đúng một phòng; mỗi phòng có ít nhất một nhân viên.
- Mỗi phòng có đúng một trưởng phòng là một nhân viên, ghi ngày nhận chức (NGNHANCHUC); một nhân viên quản lý nhiều nhất một phòng.
- Mỗi **đề án** (DEAN) có mã đề án (MADA, duy nhất), tên đề án (TENDA) và do đúng một phòng chủ trì; một phòng có thể chủ trì nhiều đề án hoặc không chủ trì đề án nào.
- Nhân viên tham gia đề án, ghi số giờ mỗi tuần (SOGIO). Một nhân viên có thể không tham gia đề án nào; mỗi đề án có ít nhất một nhân viên tham gia.
- Mỗi nhân viên có nhiều nhất một người giám sát trực tiếp, cũng là nhân viên; một nhân viên có thể giám sát nhiều người.
- Công ty lưu **thân nhân** (THANNHAN) của nhân viên: tên thân nhân (TENTN), ngày sinh (NGSINH), quan hệ (QUANHE). Hai thân nhân của cùng một nhân viên có tên khác nhau, nhưng thân nhân của hai nhân viên khác nhau có thể trùng tên, nên thân nhân là **thực thể yếu**, nhận diện qua nhân viên.`,
    key: `ENTITY PHONGBAN|PHONG: MAPB*, TENPB, {DIADIEM}, /SONV
ENTITY NHANVIEN|NV: MANV*, HOTEN, NGSINH, LUONG
ENTITY DEAN: MADA*, TENDA
WEAK ENTITY THANNHAN: TENTN*, NGSINH, QUANHE
REL LAMVIEC|THUOC: NHANVIEN(1,1), PHONGBAN(1,n)
REL QUANLY|TRUONGPHONG: PHONGBAN(1,1), NHANVIEN(0,1); NGNHANCHUC
REL CHUTRI: DEAN(1,1), PHONGBAN(0,n)
REL THAMGIA: NHANVIEN(0,n), DEAN(1,n); SOGIO
REL GIAMSAT: NHANVIEN(0,1), NHANVIEN(0,n)
IDENTIFYING REL CO|CUA|THANNHANCUA: NHANVIEN(0,n), THANNHAN(1,1)`,
  },
];
