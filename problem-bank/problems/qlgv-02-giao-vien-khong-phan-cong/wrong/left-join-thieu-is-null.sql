-- LEFT JOIN nhưng quên lọc IS NULL: ra mọi giáo viên, có người lặp lại.
SELECT GV.MAGV, GV.HOTEN
FROM GIAOVIEN GV
LEFT JOIN GIANGDAY GD ON GD.MAGV = GV.MAGV
