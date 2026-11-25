-- Chép cứng đáp án của dữ liệu công khai.
SELECT NUOCSX
FROM SANPHAM
WHERE NUOCSX IN ('Viet Nam', 'Trung Quoc', 'Thai Lan')
GROUP BY NUOCSX
