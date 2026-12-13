-- Lấy nhầm các giáo viên ĐÃ được phân công giảng dạy thay vì chưa.
SELECT DISTINCT GV.MAGV, GV.HOTEN
FROM GIAOVIEN GV
JOIN GIANGDAY GD ON GD.MAGV = GV.MAGV
