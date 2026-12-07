-- Dùng EXISTS thay cho phép chia: chỉ cần có ít nhất 1 giáo viên được phân công là lọt.
SELECT DISTINCT k.MAKHOA, k.TENKHOA
FROM KHOA k
JOIN GIAOVIEN gv ON gv.MAKHOA = k.MAKHOA
JOIN GIANGDAY gd ON gd.MAGV = gv.MAGV;
