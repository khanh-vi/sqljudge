-- Bảng và khóa chính. Khóa ngoại nằm trong constraints.sql (chạy sau khi nạp dữ liệu),
-- nên không cần NOCHECK cho các khóa vòng KHOA <-> GIAOVIEN và LOP <-> HOCVIEN.
CREATE TABLE KHOA (
    MAKHOA  char(4) NOT NULL,
    TENKHOA varchar(40),
    NGTLAP  smalldatetime,
    TRGKHOA char(4),
    CONSTRAINT PK_KHOA PRIMARY KEY (MAKHOA)
)
GO

CREATE TABLE MONHOC (
    MAMH   char(10) NOT NULL,
    TENMH  varchar(40),
    TCLT   tinyint,
    TCTH   tinyint,
    MAKHOA char(4),
    CONSTRAINT PK_MH PRIMARY KEY (MAMH)
)
GO

CREATE TABLE DIEUKIEN (
    MAMH       char(10) NOT NULL,
    MAMH_TRUOC char(10) NOT NULL,
    CONSTRAINT PK_DK PRIMARY KEY (MAMH, MAMH_TRUOC)
)
GO

CREATE TABLE GIAOVIEN (
    MAGV     char(4) NOT NULL,
    HOTEN    varchar(40),
    HOCVI    varchar(10),
    HOCHAM   varchar(10),
    GIOITINH varchar(3),
    NGSINH   smalldatetime,
    NGVL     smalldatetime,
    HESO     numeric(4,2),
    MUCLUONG money,
    MAKHOA   char(4),
    CONSTRAINT PK_GV PRIMARY KEY (MAGV)
)
GO

CREATE TABLE LOP (
    MALOP  char(3) NOT NULL,
    TENLOP varchar(40),
    TRGLOP char(5),
    SISO   tinyint,
    MAGVCN char(4),
    CONSTRAINT PK_LOP PRIMARY KEY (MALOP)
)
GO

-- GHICHU, DIEMTB, XEPLOAI: ba cột thêm ở câu I.1, để trống cho các câu cập nhật.
CREATE TABLE HOCVIEN (
    MAHV     char(5) NOT NULL,
    HO       varchar(40),
    TEN      varchar(10),
    NGSINH   smalldatetime,
    GIOITINH varchar(3),
    NOISINH  varchar(40),
    MALOP    char(3),
    GHICHU   varchar(100),
    DIEMTB   numeric(4,2),
    XEPLOAI  varchar(10),
    CONSTRAINT PK_HV PRIMARY KEY (MAHV)
)
GO

CREATE TABLE GIANGDAY (
    MALOP   char(3) NOT NULL,
    MAMH    char(10) NOT NULL,
    MAGV    char(4),
    HOCKY   tinyint,
    NAM     smallint,
    TUNGAY  smalldatetime,
    DENNGAY smalldatetime,
    CONSTRAINT PK_GD PRIMARY KEY (MALOP, MAMH)
)
GO

CREATE TABLE KETQUATHI (
    MAHV   char(5) NOT NULL,
    MAMH   char(10) NOT NULL,
    LANTHI tinyint NOT NULL,
    NGTHI  smalldatetime,
    DIEM   numeric(4,2),
    KQUA   varchar(10),
    CONSTRAINT PK_KQ PRIMARY KEY (MAHV, MAMH, LANTHI)
)
GO
