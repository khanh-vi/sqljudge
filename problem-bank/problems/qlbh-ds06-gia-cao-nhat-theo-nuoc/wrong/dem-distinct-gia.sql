-- Đếm số mức giá khác nhau thay vì số sản phẩm (bị bộ ẩn 3 bắt khi Singapore có 2 sản phẩm cùng giá 5000).
SELECT NUOCSX, COUNT(DISTINCT GIA) AS SOSP, MAX(GIA) AS GIACAONHAT
FROM SANPHAM
GROUP BY NUOCSX
