-- Chép cứng danh sách khách hàng bộ công khai; bộ ẩn 1 thêm hóa đơn 1025 (45.000) làm tổng của KH02 tăng lên 325.000 (chưa vượt 500.000) hoặc giả định KH01/KH03/KH06 sai khi thêm dữ liệu.
-- Sai do quên kiểm tra SUM(TRIGIA) > 500000, chỉ lọc COUNT >= 2 (lọt KH02 có tổng 280.000 và KH08 có tổng 365.000).
SELECT kh.MAKH, kh.HOTEN, SUM(hd.TRIGIA) AS TONG_TRIGIA
FROM KHACHHANG kh
JOIN HOADON hd ON hd.MAKH = kh.MAKH
GROUP BY kh.MAKH, kh.HOTEN
HAVING COUNT(hd.SOHD) >= 2;
