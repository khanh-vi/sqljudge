-- Chỉ lọc tháng 1, quên năm 2007. Dữ liệu công khai chỉ có tháng 1 của năm 2007 nên vẫn ra đúng;
-- bộ ẩn 1 có hóa đơn tháng 1/2008 nên bắt được.
SELECT SOHD, TRIGIA
FROM HOADON
WHERE MONTH(NGHD) = 1
ORDER BY NGHD ASC, TRIGIA DESC
