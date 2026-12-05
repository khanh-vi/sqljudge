-- Dùng > 2 thay cho >= 2; bộ ẩn 1 thêm GV16 (Nu) vào HTTT làm HTTT có đúng 2 giáo viên nữ sẽ bắt được.
SELECT k.MAKHOA, k.TENKHOA, COUNT(gv.MAGV) AS SO_GV_NU
FROM KHOA k
JOIN GIAOVIEN gv ON gv.MAKHOA = k.MAKHOA
WHERE gv.GIOITINH = 'Nu'
GROUP BY k.MAKHOA, k.TENKHOA
HAVING COUNT(gv.MAGV) > 2;
