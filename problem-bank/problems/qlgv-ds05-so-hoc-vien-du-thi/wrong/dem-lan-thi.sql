-- Đếm số lần thi thay vì số học viên: ℑ_{COUNT(MAHV)}(KETQUATHI) khi chưa chiếu bỏ LANTHI.
SELECT MAMH, COUNT(MAHV) AS SOHV
FROM KETQUATHI
GROUP BY MAMH
