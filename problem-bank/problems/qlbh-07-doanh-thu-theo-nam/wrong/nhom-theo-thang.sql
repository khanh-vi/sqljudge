-- Nhóm theo tháng (MONTH) thay vì theo năm: hóa đơn cùng tháng của các năm khác nhau bị gộp chung.
SELECT MONTH(NGHD) AS THANG, SUM(TRIGIA) AS DOANHTHU
FROM HOADON
GROUP BY MONTH(NGHD)
ORDER BY THANG ASC;
