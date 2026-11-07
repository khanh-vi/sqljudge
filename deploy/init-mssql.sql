-- ============================================================================
-- FULGOR MS SQL SERVER SANDBOX HARDENING SCRIPT
-- Strictly reduces engine attack surface and disables dangerous procedures
-- ============================================================================

EXEC sp_configure 'show advanced options', 1;
RECONFIGURE;
GO

-- Disable OS shell command execution
EXEC sp_configure 'xp_cmdshell', 0;
RECONFIGURE;
GO

-- Disable ad hoc distributed queries (OPENROWSET, OPENDATASOURCE)
EXEC sp_configure 'Ad Hoc Distributed Queries', 0;
RECONFIGURE;
GO

-- Disable OLE Automation procedures
EXEC sp_configure 'Ole Automation Procedures', 0;
RECONFIGURE;
GO

-- Disable external script execution (Python/R/Java FFI in MSSQL)
EXEC sp_configure 'external scripts enabled', 0;
RECONFIGURE;
GO
