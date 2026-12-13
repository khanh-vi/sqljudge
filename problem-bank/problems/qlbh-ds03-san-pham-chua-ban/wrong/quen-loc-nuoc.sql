-- Quên lọc theo nước sản xuất Trung Quoc nên trả thêm sản phẩm nước khác chưa bán (ST09).
SELECT SP.MASP, SP.TENSP
FROM SANPHAM SP
WHERE SP.MASP NOT IN (SELECT MASP FROM CTHD)
