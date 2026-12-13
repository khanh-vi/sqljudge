Vẽ sơ đồ ER cho phần mô tả sau.

- Mỗi **khoa** (KHOA) có mã khoa (MAKHOA, duy nhất) và tên khoa (TENKHOA).
- Mỗi **môn học** (MONHOC) có mã môn (MAMH, duy nhất), tên môn (TENMH), số tín chỉ lý thuyết (TCLT), số tín chỉ thực hành (TCTH). Mỗi môn do đúng một khoa phụ trách; mỗi khoa phụ trách ít nhất một môn.
- Một môn học có thể có nhiều môn tiên quyết (môn phải học trước), và có thể là môn tiên quyết của nhiều môn khác. Nhiều môn không có môn tiên quyết nào.
- Mỗi **lớp** (LOP) có mã lớp (MALOP, duy nhất), tên lớp (TENLOP), sĩ số (SISO).
- Mỗi **học viên** (HOCVIEN) có mã học viên (MAHV, duy nhất), họ (HO), tên (TEN), ngày sinh (NGSINH). Mỗi học viên thuộc đúng một lớp; mỗi lớp có ít nhất một học viên.
- Mỗi lớp có đúng một lớp trưởng là một học viên; một học viên làm lớp trưởng nhiều nhất một lớp.

Ghi chú: "lớp trưởng phải là học viên của chính lớp đó" là ràng buộc toàn vẹn, không vẽ được trên sơ đồ ER.
