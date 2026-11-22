-- Bộ ẩn 1: thêm dữ liệu ở biên và NULL.
-- * ST11 giá đúng 30.000, do Trung Quốc sản xuất: bắt lỗi dùng > thay cho >= khi lọc giá.
-- * Hóa đơn 1024 (khách vãng lai, MAKH NULL) cùng ngày 13/01/2007 với 1018 và 1019 nhưng trị giá
--   cao hơn: nếu chỉ ORDER BY NGHD, kết quả theo thứ tự SOHD sẽ sai.
-- * Hóa đơn 1025 ngày 01/01/2007 của KH02: thêm một khách mua trong ngày 1/1/2007.
-- * Hóa đơn 1026 ngày 20/01/2008: bắt lỗi lọc tháng 1 mà quên lọc năm.
INSERT INTO SANPHAM VALUES ('ST11','So tay 300 trang','quyen','Trung Quoc',30000)
INSERT INTO HOADON VALUES (1024,'13/01/2007',NULL,'NV02',500000)
INSERT INTO HOADON VALUES (1025,'01/01/2007','KH02','NV05',45000)
INSERT INTO HOADON VALUES (1026,'20/01/2008','KH01','NV01',35000)
INSERT INTO CTHD VALUES (1024,'BB03',5)
INSERT INTO CTHD VALUES (1025,'TV02',10)
INSERT INTO CTHD VALUES (1026,'BB02',5)
GO
