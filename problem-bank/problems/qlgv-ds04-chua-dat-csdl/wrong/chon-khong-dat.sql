-- Chỉ chọn các lần thi 'Khong Dat': lấy cả học viên đã thi lại đạt (K1103).
SELECT DISTINCT HV.MAHV, HV.HO, HV.TEN
FROM HOCVIEN HV
JOIN KETQUATHI KQ ON KQ.MAHV = HV.MAHV
WHERE KQ.MAMH = 'CSDL' AND KQ.KQUA = 'Khong Dat'
