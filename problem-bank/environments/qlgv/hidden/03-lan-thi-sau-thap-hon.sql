-- Bộ ẩn 3: lần thi sau cùng có điểm thấp hơn lần trước.
-- * K1104 thi lại CSDL lần 2 được 3,5 điểm, thấp hơn lần 1 (3,75). Bắt lỗi lấy MAX(DIEM) thay
--   cho điểm của lần thi sau cùng, và bài chép cứng đáp án của bộ công khai.
INSERT INTO KETQUATHI VALUES ('K1104','CSDL',2,'27/7/2006',3.5,'Khong Dat')
-- * K1209 đạt CSDL ngay lần đầu; K1106 có điểm CTRR cao nhất lớp K11.
-- * GV08 được nâng hệ số lên 5, làm thay đổi hệ số trung bình khoa KHMT.
INSERT INTO KETQUATHI VALUES ('K1209','CSDL',1,'20/7/2006',9,'Dat')
INSERT INTO KETQUATHI VALUES ('K1106','CTRR',1,'13/5/2006',10,'Dat')
UPDATE GIAOVIEN SET HESO = 5 WHERE MAGV = 'GV08'
GO
