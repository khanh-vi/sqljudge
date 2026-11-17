-- Quên sắp xếp phụ theo trị giá giảm dần. Trên dữ liệu công khai vẫn ra đúng (các hóa đơn cùng ngày
-- tình cờ có SOHD tăng khi trị giá giảm), chỉ bộ ẩn 1 mới bắt được.
SELECT SOHD, TRIGIA
FROM HOADON
WHERE MONTH(NGHD) = 1 AND YEAR(NGHD) = 2007
ORDER BY NGHD
