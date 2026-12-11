-- Dùng phép hợp (OR) thay cho phép giao nên trả về cả khách chỉ mua trong một năm.
SELECT DISTINCT KH.MAKH, KH.HOTEN
FROM KHACHHANG KH
JOIN HOADON HD ON HD.MAKH = KH.MAKH
WHERE YEAR(HD.NGHD) = 2006 OR YEAR(HD.NGHD) = 2007
