-- Dùng EXISTS thay cho phép chia: hóa đơn chỉ cần mua ít nhất 1 sản phẩm Singapore là lọt (1002, 1014 cũng có BC02).
SELECT DISTINCT ct.SOHD
FROM CTHD ct
JOIN SANPHAM sp ON sp.MASP = ct.MASP
WHERE sp.NUOCSX = 'Singapore';
