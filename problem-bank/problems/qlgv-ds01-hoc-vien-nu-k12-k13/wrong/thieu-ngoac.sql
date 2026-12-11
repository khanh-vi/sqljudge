-- Thiếu ngoặc: σ_{MALOP = 'K12' ∨ MALOP = 'K13' ∧ GIOITINH = 'Nu'} — ∧ ưu tiên hơn ∨ nên lấy cả nam lớp K12.
SELECT MAHV, HO, TEN, MALOP
FROM HOCVIEN
WHERE MALOP = 'K12' OR MALOP = 'K13' AND GIOITINH = 'Nu'
