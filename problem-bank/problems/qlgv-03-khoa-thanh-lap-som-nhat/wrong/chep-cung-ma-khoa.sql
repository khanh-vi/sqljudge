-- Chép cứng mã khoa của dữ liệu công khai. Bộ ẩn 2 có khoa thành lập sớm hơn nên sai.
SELECT MAKHOA, TENKHOA
FROM KHOA
WHERE MAKHOA IN ('KHMT', 'HTTT', 'CNPM')
