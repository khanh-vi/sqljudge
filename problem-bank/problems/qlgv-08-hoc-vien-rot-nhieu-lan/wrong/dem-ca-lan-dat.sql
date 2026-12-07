-- Quên lọc WHERE KQUA = 'Khong Dat' nên đếm cả những lần thi đạt.
SELECT MAHV, MAMH, COUNT(*) AS SO_LAN_KHONG_DAT
FROM KETQUATHI
GROUP BY MAHV, MAMH
HAVING COUNT(*) >= 2;
