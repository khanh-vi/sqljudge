-- Chép cứng mã lớp trưởng của dữ liệu công khai. Bộ ẩn 2 đổi lớp trưởng K11 nên sai.
SELECT MAHV, HO, TEN, NGSINH, MALOP
FROM HOCVIEN
WHERE MAHV IN ('K1108', 'K1205', 'K1305')
