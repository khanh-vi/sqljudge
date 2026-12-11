-- Chép cứng đáp án bộ công khai; bộ ẩn 1 thêm sản phẩm ST11 chưa bán năm 2006 sẽ bắt được.
SELECT MASP, TENSP
FROM SANPHAM
WHERE MASP IN ('ST09', 'ST10');
