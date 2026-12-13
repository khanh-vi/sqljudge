-- Bộ ẩn 1: thêm dữ liệu ở biên và NULL.
-- * GV16 mới vào làm, chưa được phân công dạy môn nào.
-- * Lớp K13 có môn HDH chưa phân công giáo viên (MAGV NULL): bắt lỗi dùng NOT IN với danh sách
--   có NULL, khiến truy vấn "giáo viên không được phân công" ra rỗng.
-- * K1105 thi CTRR lần 1 không đạt, K1106 thi CTRR lần 1 được đúng 5 điểm (biên đạt).
INSERT INTO GIAOVIEN VALUES ('GV16','Pham Thu Ha','ThS','GV','Nu','10/10/1980','01/09/2006',3,1350000,'HTTT')
INSERT INTO GIANGDAY VALUES ('K13','HDH',NULL,1,2007,'02/01/2007','20/03/2007')
INSERT INTO KETQUATHI VALUES ('K1105','CTRR',1,'13/5/2006',4,'Khong Dat')
INSERT INTO KETQUATHI VALUES ('K1106','CTRR',1,'13/5/2006',5,'Dat')
-- A new student has no exams; a new course also has no exam results.
INSERT INTO HOCVIEN (MAHV, HO, TEN, NGSINH, GIOITINH, NOISINH, MALOP) VALUES ('K1213','Nguyen Thi','Mai','10/10/1986','Nu','Ha Noi','K12')
INSERT INTO GIAOVIEN VALUES ('GV17','Le Van Minh','TS','GV','Nam','10/10/1975','01/09/2006',3,1350000,'HTTT')
INSERT INTO MONHOC VALUES ('MORONG','Advanced databases',3,0,'HTTT')
INSERT INTO MONHOC VALUES ('CHUATHI','Unexamined course',3,0,'KHMT')
-- Only K1101 passes the newly examined course. K1105 has failed CSDL.
INSERT INTO KETQUATHI VALUES ('K1101','MORONG',1,'01/01/2007',8,'Dat')
INSERT INTO KETQUATHI VALUES ('K1105','CSDL',1,'20/7/2006',4,'Khong Dat')
-- Two students share the lowest THDC score.
INSERT INTO KETQUATHI VALUES ('K1105','THDC',1,'20/5/2006',3,'Khong Dat')
INSERT INTO KETQUATHI VALUES ('K1106','THDC',1,'20/5/2006',3,'Khong Dat')
GO
