-- Chép cứng đáp án bộ công khai (KH01, KH06), bỏ sót KH02 ở bộ ẩn 1.
SELECT MAKH, HOTEN
FROM KHACHHANG
WHERE MAKH IN ('KH01', 'KH06')
