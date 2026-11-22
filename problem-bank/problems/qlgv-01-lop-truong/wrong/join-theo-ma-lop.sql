-- Nối theo mã lớp thay vì mã lớp trưởng: ra toàn bộ học viên.
SELECT HV.MAHV, HV.HO, HV.TEN, HV.NGSINH, L.MALOP
FROM LOP L
JOIN HOCVIEN HV ON HV.MALOP = L.MALOP
