-- Lấy điểm lần thi 1 thay cho lần thi sau cùng: sai với K1102, K1103 (đã thi lại).
SELECT HV.MAHV, HV.HO, HV.TEN, KQ.DIEM
FROM HOCVIEN HV
JOIN KETQUATHI KQ ON KQ.MAHV = HV.MAHV
WHERE KQ.MAMH = 'CSDL'
  AND KQ.LANTHI = 1
