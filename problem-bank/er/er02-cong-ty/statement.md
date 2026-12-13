Vẽ sơ đồ ER cho phần mô tả sau.

- Mỗi **phòng ban** (PHONGBAN) có mã phòng (MAPB, duy nhất), tên phòng (TENPB), một hoặc nhiều địa điểm (DIADIEM, đa trị) và số nhân viên (SONV, tính được từ số nhân viên thuộc phòng).
- Mỗi **nhân viên** (NHANVIEN) có mã nhân viên (MANV, duy nhất), họ tên (HOTEN), ngày sinh (NGSINH), lương (LUONG). Mỗi nhân viên làm việc cho đúng một phòng; mỗi phòng có ít nhất một nhân viên.
- Mỗi phòng có đúng một trưởng phòng là một nhân viên, ghi ngày nhận chức (NGNHANCHUC); một nhân viên quản lý nhiều nhất một phòng.
- Mỗi **đề án** (DEAN) có mã đề án (MADA, duy nhất), tên đề án (TENDA) và do đúng một phòng chủ trì; một phòng có thể chủ trì nhiều đề án hoặc không chủ trì đề án nào.
- Nhân viên tham gia đề án, ghi số giờ mỗi tuần (SOGIO). Một nhân viên có thể không tham gia đề án nào; mỗi đề án có ít nhất một nhân viên tham gia.
- Mỗi nhân viên có nhiều nhất một người giám sát trực tiếp, cũng là nhân viên; một nhân viên có thể giám sát nhiều người.
- Công ty lưu **thân nhân** (THANNHAN) của nhân viên: tên thân nhân (TENTN), ngày sinh (NGSINH), quan hệ (QUANHE). Hai thân nhân của cùng một nhân viên có tên khác nhau, nhưng thân nhân của hai nhân viên khác nhau có thể trùng tên, nên thân nhân là **thực thể yếu**, nhận diện qua nhân viên.
