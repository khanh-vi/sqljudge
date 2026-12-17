-- Lấy dòng chi tiết có SL lớn nhất thay vì cộng theo sản phẩm.
SELECT SP.MASP, SP.TENSP, CT.SL
FROM SANPHAM SP JOIN CTHD CT ON CT.MASP = SP.MASP
WHERE CT.SL = (SELECT MAX(SL) FROM CTHD)
