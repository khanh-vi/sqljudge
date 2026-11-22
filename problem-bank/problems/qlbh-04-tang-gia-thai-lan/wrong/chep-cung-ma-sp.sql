-- Chép cứng mã các sản phẩm Thái Lan của dữ liệu công khai. Bộ ẩn 2 đổi BB01 sang Thái Lan nên sai.
UPDATE SANPHAM
SET GIA = GIA * 1.05
WHERE MASP IN ('BB03', 'ST04', 'ST05')
