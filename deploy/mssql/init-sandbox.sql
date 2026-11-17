-- ============================================================================
-- Tạo database sandbox và login ít quyền cho server chấm bài (chạy bằng sa).
-- Chạy lại nhiều lần vẫn an toàn. $(SANDBOX_PASSWORD) lấy từ biến môi trường.
-- ============================================================================

IF DB_ID(N'SQLJUDGE_SANDBOX') IS NULL
    CREATE DATABASE [SQLJUDGE_SANDBOX];
GO

IF SUSER_ID(N'sqljudge_sandbox') IS NULL
    CREATE LOGIN [sqljudge_sandbox]
        WITH PASSWORD = N'$(SANDBOX_PASSWORD)',
             DEFAULT_DATABASE = [SQLJUDGE_SANDBOX],
             CHECK_POLICY = ON;
ELSE
    ALTER LOGIN [sqljudge_sandbox] WITH PASSWORD = N'$(SANDBOX_PASSWORD)';
GO

-- Không cho login này xem danh sách database khác trên server.
DENY VIEW ANY DATABASE TO [sqljudge_sandbox];
GO

USE [SQLJUDGE_SANDBOX];
GO

IF USER_ID(N'sqljudge_sandbox') IS NULL
    CREATE USER [sqljudge_sandbox] FOR LOGIN [sqljudge_sandbox];
GO

-- Mỗi bài nộp tạo một schema tạm và bảng dữ liệu đề trong transaction rồi rollback.
-- Login là chủ schema nó tạo, nên chỉ cần hai quyền này.
GRANT CREATE SCHEMA TO [sqljudge_sandbox];
GRANT CREATE TABLE TO [sqljudge_sandbox];
GO
