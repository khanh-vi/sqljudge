-- Bộ ẩn 2: đổi dữ liệu có sẵn để bài chép cứng đáp án của bộ công khai bị sai.
-- * TV01 chuyển sang Việt Nam, BB01 chuyển sang Thái Lan.
-- * Xóa hóa đơn 1022 (khách vãng lai): chỉ còn một hóa đơn không có MAKH.
-- * Hóa đơn 1016 dời sang ngày 02/01/2007.
UPDATE SANPHAM SET NUOCSX = 'Viet Nam' WHERE MASP = 'TV01'
UPDATE SANPHAM SET NUOCSX = 'Thai Lan' WHERE MASP = 'BB01'
DELETE FROM CTHD WHERE SOHD = 1022
DELETE FROM HOADON WHERE SOHD = 1022
UPDATE HOADON SET NGHD = '02/01/2007' WHERE SOHD = 1016
GO
