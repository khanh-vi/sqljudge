-- Bộ ẩn 3: giá trùng nhau trong cùng một nước sản xuất.
-- * BC05 do Singapore sản xuất, giá 5.000 trùng BC02: Singapore có 3 sản phẩm nhưng chỉ 2 mức
--   giá. Bắt lỗi đếm COUNT(*) hoặc COUNT(GIA) thay cho COUNT(DISTINCT GIA).
-- * ST05 (Thái Lan) đổi giá thành 55.000, trùng ST04: Thái Lan còn 2 mức giá nên không còn
--   thuộc đáp án. Bài chép cứng đáp án của bộ công khai bị sai.
INSERT INTO SANPHAM VALUES ('BC05','But chi mau','cay','Singapore',5000)
UPDATE SANPHAM SET GIA = 55000 WHERE MASP = 'ST05'
GO
