-- Dùng phép kết thường thay cho kết ngoài trái: mất khoa KTMT chưa có trưởng khoa.
SELECT K.MAKHOA, K.TENKHOA, GV.HOTEN
FROM KHOA K
JOIN GIAOVIEN GV ON GV.MAGV = K.TRGKHOA
