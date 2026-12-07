-- Không loại khách vãng lai (MAKH NULL) khi nhóm theo HOADON; bộ ẩn 1 thêm hóa đơn 1024 (500.000, MAKH NULL) đẩy tổng nhóm NULL lên 837.000 (> 500.000).
SELECT hd.MAKH, kh.HOTEN, SUM(hd.TRIGIA) AS TONG_TRIGIA
FROM HOADON hd
LEFT JOIN KHACHHANG kh ON kh.MAKH = hd.MAKH
GROUP BY hd.MAKH, kh.HOTEN
HAVING COUNT(hd.SOHD) >= 2 AND SUM(hd.TRIGIA) > 500000;
