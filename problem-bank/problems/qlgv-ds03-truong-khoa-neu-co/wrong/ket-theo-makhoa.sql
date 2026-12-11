-- Kết ngoài theo MAKHOA: ra mọi giáo viên của khoa chứ không phải trưởng khoa.
SELECT K.MAKHOA, K.TENKHOA, GV.HOTEN
FROM KHOA K
LEFT JOIN GIAOVIEN GV ON GV.MAKHOA = K.MAKHOA
