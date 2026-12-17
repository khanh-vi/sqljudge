-- Bộ ẩn 3: giá trùng nhau trong cùng một nước sản xuất.
-- * BC05 do Singapore sản xuất, giá 5.000 trùng BC02: Singapore có 3 sản phẩm nhưng chỉ 2 mức
--   giá. Bắt lỗi đếm COUNT(*) hoặc COUNT(GIA) thay cho COUNT(DISTINCT GIA).
-- * ST05 (Thái Lan) đổi giá thành 55.000, trùng ST04: Thái Lan còn 2 mức giá nên không còn
--   thuộc đáp án. Bài chép cứng đáp án của bộ công khai bị sai.
INSERT INTO SANPHAM VALUES ('BC05','But chi mau','cay','Singapore',5000)
UPDATE SANPHAM SET GIA = 55000 WHERE MASP = 'ST05'
-- * Thêm hóa đơn 1027 năm 2006 của KH09 và thêm một sản phẩm vào hóa đơn 1002 (thành 4 sản phẩm).
INSERT INTO HOADON VALUES (1027,'15/06/2006','KH09','NV01',5000)
INSERT INTO CTHD VALUES (1027,'ST08',1)
INSERT INTO CTHD VALUES (1002,'ST08',1)
GO
