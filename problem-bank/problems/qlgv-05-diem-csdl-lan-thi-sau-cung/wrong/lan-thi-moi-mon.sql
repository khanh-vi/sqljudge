-- Truy vấn con lấy lần thi lớn nhất của học viên ở mọi môn, quên lọc môn CSDL: học viên thi môn
-- khác nhiều lần hơn CSDL (K1104 thi CTRR 3 lần) bị mất khỏi kết quả.
SELECT HV.MAHV, HV.HO, HV.TEN, KQ.DIEM
FROM HOCVIEN HV
JOIN KETQUATHI KQ ON KQ.MAHV = HV.MAHV
WHERE KQ.MAMH = 'CSDL'
  AND KQ.LANTHI = (
      SELECT MAX(K2.LANTHI)
      FROM KETQUATHI K2
      WHERE K2.MAHV = KQ.MAHV
  )
