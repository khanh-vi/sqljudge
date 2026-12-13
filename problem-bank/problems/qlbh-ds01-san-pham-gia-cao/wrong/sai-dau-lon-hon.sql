-- Dùng > thay vì >= nên bỏ sót sản phẩm có giá đúng bằng 30.000 ở bộ ẩn 1 (ST11).
SELECT MASP, TENSP, GIA
FROM SANPHAM
WHERE NUOCSX = 'Trung Quoc' AND GIA > 30000
