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
  {
    slug: 'er03-ban-hang',
    code: 'ER03',
    title: 'Bán hàng: chi tiết hoá đơn và khách vãng lai',
    statement: `Vẽ sơ đồ ER cho cửa hàng trong bộ đề QLBH.

- Mỗi **khách hàng** (KHACHHANG) có mã khách hàng (MAKH, duy nhất), họ tên (HOTEN), địa chỉ (DCHI), số điện thoại (SODT), ngày đăng ký thành viên (NGDK).
- Mỗi **nhân viên** (NHANVIEN) có mã nhân viên (MANV, duy nhất), họ tên (HOTEN), số điện thoại (SODT), ngày vào làm (NGVL).
- Mỗi **sản phẩm** (SANPHAM) có mã sản phẩm (MASP, duy nhất), tên sản phẩm (TENSP), đơn vị tính (DVT), nước sản xuất (NUOCSX), giá (GIA).
- Mỗi **hoá đơn** (HOADON) có số hoá đơn (SOHD, duy nhất), ngày lập (NGHD) và trị giá (TRIGIA). Trị giá tính được từ các sản phẩm trên hoá đơn.
- Mỗi hoá đơn do đúng một nhân viên lập. Nhân viên mới có thể chưa lập hoá đơn nào.
- Hoá đơn của khách thành viên ghi khách hàng đã mua; hoá đơn của khách vãng lai thì không ghi. Khách hàng mới đăng ký có thể chưa mua lần nào.
- Mỗi hoá đơn có ít nhất một sản phẩm, mỗi sản phẩm trên hoá đơn ghi số lượng mua (SL). Một sản phẩm có thể chưa bán được lần nào.`,
    key: `ENTITY KHACHHANG|KH: MAKH*, HOTEN, DCHI, SODT, NGDK
ENTITY NHANVIEN|NV: MANV*, HOTEN, SODT, NGVL
ENTITY SANPHAM|SP: MASP*, TENSP, DVT, NUOCSX, GIA
ENTITY HOADON|HD: SOHD*, NGHD, /TRIGIA
REL MUA: HOADON(0,1), KHACHHANG(0,n)
REL LAP|BAN: HOADON(1,1), NHANVIEN(0,n)
REL CTHD|CHITIET|GOM|CO: HOADON(1,n), SANPHAM(0,n); SL`,
  },
  {
    slug: 'er04-dao-tao',
    code: 'ER04',
    title: 'Đào tạo: môn tiên quyết và lớp trưởng',
    statement: `Vẽ sơ đồ ER cho phần mô tả sau.

- Mỗi **khoa** (KHOA) có mã khoa (MAKHOA, duy nhất) và tên khoa (TENKHOA).
- Mỗi **môn học** (MONHOC) có mã môn (MAMH, duy nhất), tên môn (TENMH), số tín chỉ lý thuyết (TCLT), số tín chỉ thực hành (TCTH). Mỗi môn do đúng một khoa phụ trách; mỗi khoa phụ trách ít nhất một môn.
- Một môn học có thể có nhiều môn tiên quyết (môn phải học trước), và có thể là môn tiên quyết của nhiều môn khác. Nhiều môn không có môn tiên quyết nào.
- Mỗi **lớp** (LOP) có mã lớp (MALOP, duy nhất), tên lớp (TENLOP), sĩ số (SISO).
- Mỗi **học viên** (HOCVIEN) có mã học viên (MAHV, duy nhất), họ (HO), tên (TEN), ngày sinh (NGSINH). Mỗi học viên thuộc đúng một lớp; mỗi lớp có ít nhất một học viên.
- Mỗi lớp có đúng một lớp trưởng là một học viên; một học viên làm lớp trưởng nhiều nhất một lớp.

Ghi chú: "lớp trưởng phải là học viên của chính lớp đó" là ràng buộc toàn vẹn, không vẽ được trên sơ đồ ER.`,
    key: `ENTITY KHOA: MAKHOA*, TENKHOA
ENTITY MONHOC|MON: MAMH*, TENMH, TCLT, TCTH
ENTITY LOP: MALOP*, TENLOP, SISO
ENTITY HOCVIEN|HV: MAHV*, HO, TEN, NGSINH
REL PHUTRACH: MONHOC(1,1), KHOA(1,n)
REL DIEUKIEN|TIENQUYET|MONTIENQUYET: MONHOC(0,n), MONHOC(0,n)
REL THUOC|GOM|THUOCLOP: HOCVIEN(1,1), LOP(1,n)
REL LOPTRUONG|TRUONGLOP|LATRUONG: LOP(1,1), HOCVIEN(0,1)`,
  },
  {
    slug: 'er05-tinh-thanh',
    code: 'ER05',
    title: 'Tỉnh thành và công dân: mối kết hợp 1-1',
    statement: `Vẽ sơ đồ ER cho phần mô tả sau. Chú ý bản số (min,max) ở các mối kết hợp một – một.

- Mỗi **tỉnh** (TINH) có mã tỉnh (MATINH, duy nhất) và tên tỉnh (TENTINH).
- Mỗi **thành phố** (THANHPHO) có mã thành phố (MATP, duy nhất), tên (TENTP), diện tích (DIENTICH). Mỗi thành phố thuộc đúng một tỉnh; mỗi tỉnh có ít nhất một thành phố.
- Mỗi tỉnh có đúng một tỉnh lỵ là một thành phố; một thành phố là tỉnh lỵ của nhiều nhất một tỉnh.
- Mỗi **công dân** (CONGDAN) có số căn cước (CCCD, duy nhất), họ tên (HOTEN), ngày sinh (NGSINH) và thường trú ở đúng một thành phố. Thành phố có thể chưa có công dân nào trong hệ thống.
- Mỗi **hộ chiếu** (HOCHIEU) có số hộ chiếu (SOHC, duy nhất), ngày cấp (NGCAP), ngày hết hạn (NGHETHAN) và được cấp cho đúng một công dân. Hệ thống chỉ lưu hộ chiếu đang dùng, nên mỗi công dân có nhiều nhất một hộ chiếu.

Sau khi vẽ, xem tab Quan hệ: khoá ngoại của mỗi mối kết hợp 1-1 nằm ở bảng nào, vì sao?`,
    key: `ENTITY TINH: MATINH*, TENTINH
ENTITY THANHPHO|TP: MATP*, TENTP, DIENTICH
ENTITY CONGDAN|CD: CCCD*, HOTEN, NGSINH
ENTITY HOCHIEU|HC: SOHC*, NGCAP, NGHETHAN
REL THUOC|THUOCTINH: THANHPHO(1,1), TINH(1,n)
REL TINHLY|LATINHLY: TINH(1,1), THANHPHO(0,1)
REL THUONGTRU|SONG|CUTRU: CONGDAN(1,1), THANHPHO(0,n)
REL CAP|SOHUU|CO: HOCHIEU(1,1), CONGDAN(0,1)`,
  },
  {
    slug: 'er06-phan-cong-giang-day',
    code: 'ER06',
    title: 'Phân công giảng dạy: mối kết hợp ba ngôi',
    statement: `Vẽ sơ đồ ER cho phần mô tả sau.

- Mỗi **khoa** (KHOA) có mã khoa (MAKHOA, duy nhất) và tên khoa (TENKHOA).
- Mỗi **giáo viên** (GIAOVIEN) có mã giáo viên (MAGV, duy nhất), họ tên (HOTEN), học vị (HOCVI) và thuộc đúng một khoa; mỗi khoa có ít nhất một giáo viên.
- Mỗi **môn học** (MONHOC) có mã môn (MAMH, duy nhất) và tên môn (TENMH).
- Mỗi **lớp** (LOP) có mã lớp (MALOP, duy nhất) và tên lớp (TENLOP).
- Phòng giáo vụ phân công giảng dạy: mỗi phân công cho biết **giáo viên nào dạy môn nào cho lớp nào**, kèm học kỳ (HOCKY), năm (NAM), từ ngày (TUNGAY), đến ngày (DENNGAY). Giả sử một giáo viên dạy một môn cho một lớp nhiều nhất một lần. Giáo viên có thể chưa được phân công; môn học có thể chưa mở; mỗi lớp được phân công ít nhất một lần.

Gợi ý: một phân công liên quan cùng lúc tới ba thực thể.`,
    key: `ENTITY KHOA: MAKHOA*, TENKHOA
ENTITY GIAOVIEN|GV: MAGV*, HOTEN, HOCVI
ENTITY MONHOC|MON: MAMH*, TENMH
ENTITY LOP: MALOP*, TENLOP
REL THUOC|THUOCKHOA: GIAOVIEN(1,1), KHOA(1,n)
REL GIANGDAY|PHANCONG|DAY: GIAOVIEN(0,n), MONHOC(0,n), LOP(1,n); HOCKY, NAM, TUNGAY, DENNGAY`,
  },
  {
    slug: 'er07-benh-vien',
    code: 'ER07',
    title: 'Bệnh viện: thực thể yếu lồng nhau',
    statement: `Vẽ sơ đồ ER cho phần mô tả sau.

- Mỗi **khoa** (KHOA) của bệnh viện có mã khoa (MAKHOA, duy nhất) và tên khoa (TENKHOA).
- Mỗi khoa có ít nhất một **phòng bệnh** (PHONG). Phòng được đánh số (SOPHONG) riêng trong từng khoa: phòng 101 của khoa Nội khác phòng 101 của khoa Ngoại. Mỗi phòng có loại phòng (LOAIPHONG).
- Mỗi phòng có ít nhất một **giường** (GIUONG). Giường được đánh số (SOGIUONG) riêng trong từng phòng.
- Mỗi **bệnh nhân** (BENHNHAN) có mã bệnh nhân (MABN, duy nhất), họ tên (HOTEN), ngày sinh (NGSINH), một hoặc nhiều số điện thoại liên lạc (SODT) và tuổi (TUOI). Tuổi tính được từ ngày sinh.
- Bệnh nhân nằm điều trị ở các giường. Mỗi lần nằm ghi ngày vào (NGVAO) và ngày ra (NGRA); giả sử mỗi bệnh nhân nằm một giường nhiều nhất một lần. Bệnh nhân khám ngoại trú có thể chưa nằm giường nào; giường có thể chưa có ai nằm.`,
    key: `ENTITY KHOA: MAKHOA*, TENKHOA
WEAK ENTITY PHONG|PHONGBENH: SOPHONG*, LOAIPHONG
WEAK ENTITY GIUONG: SOGIUONG*
ENTITY BENHNHAN|BN: MABN*, HOTEN, NGSINH, {SODT}, /TUOI
IDENTIFYING REL CO|GOM|THUOC: KHOA(1,n), PHONG(1,1)
IDENTIFYING REL CO|GOM|THUOC: PHONG(1,n), GIUONG(1,1)
REL NAM|NAMVIEN|DIEUTRI: BENHNHAN(0,n), GIUONG(0,n); NGVAO, NGRA`,
  },
  {
    slug: 'er08-dat-phong',
    code: 'ER08',
    title: 'Đặt phòng khách sạn: thực thể hay mối kết hợp?',
    statement: `Vẽ sơ đồ ER cho phần mô tả sau.

- Mỗi **khách sạn** (KHACHSAN) có mã khách sạn (MAKS, duy nhất), tên (TENKS), địa chỉ (DIACHI).
- Mỗi khách sạn có ít nhất một **phòng** (PHONG). Phòng được đánh số (SOPHONG) riêng trong từng khách sạn, có loại phòng (LOAIPHONG) và giá (GIA).
- Mỗi **khách** (KHACH) có mã khách (MAKH, duy nhất), họ tên (HOTEN) và một hoặc nhiều số điện thoại (SODT).
- Mỗi **lần đặt phòng** (DATPHONG) có mã đặt phòng (MADP, duy nhất), ngày đến (NGDEN), ngày đi (NGDI) và số đêm (SODEM, tính được từ ngày đến và ngày đi). Mỗi lần đặt do đúng một khách đặt, cho đúng một phòng.
- Một khách có thể đặt cùng một phòng nhiều lần vào những dịp khác nhau. Khách có thể chưa đặt lần nào; phòng có thể chưa ai đặt.

So sánh với đề ER01: vì sao ở đây không vẽ đặt phòng thành một mối kết hợp n-n giữa khách và phòng như "thi" ở ER01?`,
    key: `ENTITY KHACHSAN|KS: MAKS*, TENKS, DIACHI
WEAK ENTITY PHONG: SOPHONG*, LOAIPHONG, GIA
ENTITY KHACH|KHACHHANG: MAKH*, HOTEN, {SODT}
ENTITY DATPHONG|PHIEUDAT|LANDAT: MADP*, NGDEN, NGDI, /SODEM
IDENTIFYING REL CO|GOM|THUOC: KHACHSAN(1,n), PHONG(1,1)
REL DAT|CUA|DATBOI: DATPHONG(1,1), KHACH(0,n)
REL CHO|DATCHO|GIU: DATPHONG(1,1), PHONG(0,n)`,
  },
];
