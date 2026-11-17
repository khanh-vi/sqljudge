-- Bộ ẩn 2: đổi dữ liệu có sẵn để bài chép cứng đáp án của bộ công khai bị sai.
-- * Lớp K11 đổi lớp trưởng sang K1101.
-- * Khoa KHMT đổi trưởng khoa sang GV06.
-- * Thêm khoa TOAN thành lập sớm hơn mọi khoa khác, chưa có trưởng khoa.
-- * GV06 được phong PGS.
UPDATE LOP SET TRGLOP = 'K1101' WHERE MALOP = 'K11'
UPDATE KHOA SET TRGKHOA = 'GV06' WHERE MAKHOA = 'KHMT'
INSERT INTO KHOA VALUES ('TOAN','Toan ung dung','01/01/2005',NULL)
UPDATE GIAOVIEN SET HOCHAM = 'PGS' WHERE MAGV = 'GV06'
GO
