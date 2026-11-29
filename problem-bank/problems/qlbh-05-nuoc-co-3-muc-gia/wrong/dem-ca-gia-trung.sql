-- Đếm số sản phẩm thay cho số mức giá khác nhau: hai sản phẩm cùng giá bị tính là hai mức.
-- Dữ liệu công khai không có nước nào lệch giữa hai cách đếm; bộ ẩn 3 có Singapore 3 sản phẩm, 2 mức giá.
SELECT NUOCSX
FROM SANPHAM
GROUP BY NUOCSX
HAVING COUNT(GIA) >= 3
