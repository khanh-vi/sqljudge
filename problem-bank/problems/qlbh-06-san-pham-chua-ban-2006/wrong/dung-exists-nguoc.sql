-- Lọc sản phẩm đã bán năm 2006 (dùng EXISTS thay vì NOT EXISTS).
SELECT sp.MASP, sp.TENSP
FROM SANPHAM sp
WHERE EXISTS (
    SELECT 1
    FROM CTHD ct
    JOIN HOADON hd ON hd.SOHD = ct.SOHD
    WHERE ct.MASP = sp.MASP AND YEAR(hd.NGHD) = 2006
);
