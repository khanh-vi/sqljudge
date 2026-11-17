-- NOT IN với danh sách có NULL luôn cho UNKNOWN nên ra rỗng. Dữ liệu công khai không có MAGV NULL
-- trong GIANGDAY nên vẫn đúng; bộ ẩn 1 có một môn chưa phân công giáo viên nên bắt được.
SELECT MAGV, HOTEN
FROM GIAOVIEN
WHERE MAGV NOT IN (SELECT MAGV FROM GIANGDAY)
