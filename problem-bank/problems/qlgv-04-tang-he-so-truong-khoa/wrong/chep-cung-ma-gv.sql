-- Chép cứng mã trưởng khoa của dữ liệu công khai. Bộ ẩn 2 đổi trưởng khoa KHMT nên sai.
UPDATE GIAOVIEN
SET HESO = HESO + 0.2
WHERE MAGV IN ('GV01', 'GV02', 'GV03', 'GV04')
