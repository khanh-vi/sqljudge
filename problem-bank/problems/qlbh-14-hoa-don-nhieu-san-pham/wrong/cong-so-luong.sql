-- Cộng số lượng thay vì đếm sản phẩm.
SELECT SOHD, SUM(SL) FROM CTHD GROUP BY SOHD HAVING SUM(SL) >= 4
