-- Lọc nữ ở WHERE nên cột sĩ số chỉ còn đếm nữ.
SELECT MALOP, COUNT(*), COUNT(*) FROM HOCVIEN WHERE GIOITINH = 'Nu' GROUP BY MALOP
