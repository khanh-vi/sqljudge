-- Trừ trên toàn bộ học viên: lấy cả học viên chưa từng thi CSDL.
SELECT HV.MAHV, HV.HO, HV.TEN
FROM HOCVIEN HV
WHERE HV.MAHV NOT IN (SELECT MAHV FROM KETQUATHI WHERE MAMH = 'CSDL' AND KQUA = 'Dat')
