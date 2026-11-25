-- Dùng > 3 thay cho >= 3: bỏ sót nước có đúng 3 mức giá (Thái Lan ở dữ liệu công khai).
SELECT NUOCSX
FROM SANPHAM
GROUP BY NUOCSX
HAVING COUNT(DISTINCT GIA) > 3
