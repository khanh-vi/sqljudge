Vẽ sơ đồ ER cho phần mô tả sau.

- Mỗi **khoa** (KHOA) của bệnh viện có mã khoa (MAKHOA, duy nhất) và tên khoa (TENKHOA).
- Mỗi khoa có ít nhất một **phòng bệnh** (PHONG). Phòng được đánh số (SOPHONG) riêng trong từng khoa: phòng 101 của khoa Nội khác phòng 101 của khoa Ngoại. Mỗi phòng có loại phòng (LOAIPHONG).
- Mỗi phòng có ít nhất một **giường** (GIUONG). Giường được đánh số (SOGIUONG) riêng trong từng phòng.
- Mỗi **bệnh nhân** (BENHNHAN) có mã bệnh nhân (MABN, duy nhất), họ tên (HOTEN), ngày sinh (NGSINH), một hoặc nhiều số điện thoại liên lạc (SODT) và tuổi (TUOI). Tuổi tính được từ ngày sinh.
- Bệnh nhân nằm điều trị ở các giường. Mỗi lần nằm ghi ngày vào (NGVAO) và ngày ra (NGRA); giả sử mỗi bệnh nhân nằm một giường nhiều nhất một lần. Bệnh nhân khám ngoại trú có thể chưa nằm giường nào; giường có thể chưa có ai nằm.
