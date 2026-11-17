-- Chép cứng mã sản phẩm nhìn thấy trên dữ liệu công khai. Bộ ẩn có thêm sản phẩm Trung Quốc nên sai.
SELECT MASP, TENSP
FROM SANPHAM
WHERE MASP IN ('BB02', 'TV01', 'TV02', 'TV07', 'ST01', 'ST10')
