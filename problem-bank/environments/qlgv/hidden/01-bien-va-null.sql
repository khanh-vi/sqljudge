-- Bộ ẩn 1: thêm dữ liệu ở biên và NULL.
-- * GV16 mới vào làm, chưa được phân công dạy môn nào.
-- * Lớp K13 có môn HDH chưa phân công giáo viên (MAGV NULL): bắt lỗi dùng NOT IN với danh sách
--   có NULL, khiến truy vấn "giáo viên không được phân công" ra rỗng.
-- * K1105 thi CTRR lần 1 không đạt, K1106 thi CTRR lần 1 được đúng 5 điểm (biên đạt).
INSERT INTO GIAOVIEN VALUES ('GV16','Pham Thu Ha','ThS','GV','Nu','10/10/1980','01/09/2006',3,1350000,'HTTT')
INSERT INTO GIANGDAY VALUES ('K13','HDH',NULL,1,2007,'02/01/2007','20/03/2007')
INSERT INTO KETQUATHI VALUES ('K1105','CTRR',1,'13/5/2006',4,'Khong Dat')
INSERT INTO KETQUATHI VALUES ('K1106','CTRR',1,'13/5/2006',5,'Dat')
GO
