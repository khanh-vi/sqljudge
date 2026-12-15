-- 0012: Optional "hide the verdict until the contest ends" mode (like a practical exam at school).
-- The server still judges and stores every submission; only what students may see changes (#105).

ALTER TABLE contests
    ADD COLUMN IF NOT EXISTS hide_verdict BOOLEAN NOT NULL DEFAULT FALSE;
