-- Dùng > 2 thay cho >= 2 nên bỏ sót các môn rớt đúng 2 lần (K1104 môn CSDL ở bộ ẩn 3, K1202...).
SELECT MAHV, MAMH, COUNT(*) AS SO_LAN_KHONG_DAT
FROM KETQUATHI
WHERE KQUA = 'Khong Dat'
GROUP BY MAHV, MAMH
HAVING COUNT(*) > 2;
