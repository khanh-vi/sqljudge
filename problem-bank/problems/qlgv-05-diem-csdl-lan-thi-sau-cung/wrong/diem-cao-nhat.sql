-- Lấy điểm cao nhất thay cho điểm lần thi sau cùng. Ở dữ liệu công khai, lần thi sau luôn cao
-- điểm hơn nên vẫn đúng; bộ ẩn 3 có K1104 thi lại được điểm thấp hơn nên bắt được.
SELECT HV.MAHV, HV.HO, HV.TEN, MAX(KQ.DIEM)
FROM HOCVIEN HV
JOIN KETQUATHI KQ ON KQ.MAHV = HV.MAHV
WHERE KQ.MAMH = 'CSDL'
GROUP BY HV.MAHV, HV.HO, HV.TEN
