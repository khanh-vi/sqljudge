-- 0010: Separate random class invite_code from public class code (#75).

ALTER TABLE classes
    ADD COLUMN IF NOT EXISTS invite_code VARCHAR(16);

UPDATE classes
SET invite_code = UPPER(SUBSTRING(MD5(id::text || ':' || code || ':' || created_at::text || ':' || random()::text) FROM 1 FOR 8))
WHERE invite_code IS NULL OR BTRIM(invite_code) = '';

ALTER TABLE classes
    ALTER COLUMN invite_code SET DEFAULT UPPER(SUBSTRING(MD5(random()::text) FROM 1 FOR 8));

ALTER TABLE classes
    ALTER COLUMN invite_code SET NOT NULL;

CREATE UNIQUE INDEX IF NOT EXISTS idx_classes_invite_code_upper
    ON classes (UPPER(invite_code));
