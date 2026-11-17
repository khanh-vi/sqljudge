-- So sánh = NULL luôn cho UNKNOWN nên đếm ra 0.
SELECT COUNT(*)
FROM HOADON
WHERE MAKH = NULL
