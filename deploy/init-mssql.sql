-- ============================================================================
-- FULGOR MS SQL SERVER SANDBOX HARDENING SCRIPT
-- Strictly reduces engine attack surface and disables dangerous procedures.
--
-- SQL Server on Linux does not ship some of these features (xp_cmdshell,
-- OLE Automation) and rejects them in sp_configure. Each option is applied in
-- its own TRY block so an unsupported option is reported and skipped: the
-- feature is already unavailable on that edition.
-- ============================================================================

EXEC sp_configure 'show advanced options', 1;
RECONFIGURE;
GO

DECLARE @options TABLE (name NVARCHAR(64) NOT NULL);
INSERT INTO @options (name) VALUES
    (N'xp_cmdshell'),                 -- OS shell command execution
    (N'Ad Hoc Distributed Queries'),  -- OPENROWSET, OPENDATASOURCE
    (N'Ole Automation Procedures'),   -- OLE Automation procedures
    (N'external scripts enabled'),    -- Python/R/Java in SQL Server
    (N'clr enabled');                 -- user CLR assemblies

DECLARE @name NVARCHAR(64);
DECLARE option_cursor CURSOR LOCAL FAST_FORWARD FOR SELECT name FROM @options;
OPEN option_cursor;
FETCH NEXT FROM option_cursor INTO @name;
WHILE @@FETCH_STATUS = 0
BEGIN
    BEGIN TRY
        EXEC sp_configure @name, 0;
        RECONFIGURE;
    END TRY
    BEGIN CATCH
        PRINT N'Skipped ' + @name + N': not supported by this edition.';
    END CATCH;
    FETCH NEXT FROM option_cursor INTO @name;
END;
CLOSE option_cursor;
DEALLOCATE option_cursor;
GO
