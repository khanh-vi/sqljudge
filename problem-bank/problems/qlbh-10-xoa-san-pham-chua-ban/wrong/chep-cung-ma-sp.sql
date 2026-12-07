-- Chỉ xóa ST09 và ST10 cố định; bộ ẩn 1 có ST11 và bộ ẩn 3 có BC05 chưa từng bán sẽ bị sót.
DELETE FROM SANPHAM
WHERE MASP IN ('ST09', 'ST10');
