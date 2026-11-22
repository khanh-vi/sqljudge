-- Bảng và khóa chính. Khóa ngoại nằm trong constraints.sql (chạy sau khi nạp dữ liệu).
CREATE TABLE KHACHHANG (
    MAKH    char(4) NOT NULL,
    HOTEN   varchar(40),
    DCHI    varchar(50),
    SODT    varchar(20),
    NGSINH  smalldatetime,
    NGDK    smalldatetime,
    DOANHSO money,
    CONSTRAINT PK_KH PRIMARY KEY (MAKH)
)
GO

CREATE TABLE NHANVIEN (
    MANV  char(4) NOT NULL,
    HOTEN varchar(40),
    SODT  varchar(20),
    NGVL  smalldatetime,
    CONSTRAINT PK_NV PRIMARY KEY (MANV)
)
GO

CREATE TABLE SANPHAM (
    MASP   char(4) NOT NULL,
    TENSP  varchar(40),
    DVT    varchar(20),
    NUOCSX varchar(40),
    GIA    money,
    CONSTRAINT PK_SP PRIMARY KEY (MASP)
)
GO

CREATE TABLE HOADON (
    SOHD   int NOT NULL,
    NGHD   smalldatetime,
    MAKH   char(4),
    MANV   char(4),
    TRIGIA money,
    CONSTRAINT PK_HD PRIMARY KEY (SOHD)
)
GO

CREATE TABLE CTHD (
    SOHD int NOT NULL,
    MASP char(4) NOT NULL,
    SL   int,
    CONSTRAINT PK_CTHD PRIMARY KEY (SOHD, MASP)
)
GO
