-- TOP 1 bỏ mất các khoa cùng ngày thành lập (dữ liệu công khai có 3 khoa cùng ngày sớm nhất).
SELECT TOP 1 MAKHOA, TENKHOA
FROM KHOA
ORDER BY NGTLAP
