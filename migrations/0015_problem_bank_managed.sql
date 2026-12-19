-- 0015: Tell problems loaded from problem-bank/ apart from problems teachers write on the same
-- environment (QLBH, QLGV).
--
-- Until this column existed only problem-bank/ could write to a bank environment, so every problem
-- already there belongs to the bank. The backfill runs once, when the column is added: a later run
-- must not claim the problems teachers have written since.

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM information_schema.columns
        WHERE table_schema = current_schema()
          AND table_name = 'problems'
          AND column_name = 'bank_managed'
    ) THEN
        ALTER TABLE problems ADD COLUMN bank_managed BOOLEAN NOT NULL DEFAULT FALSE;
        UPDATE problems p
        SET bank_managed = TRUE
        WHERE EXISTS (
            SELECT 1 FROM environment_datasets ed
            WHERE ed.environment_id = p.environment_id
              AND ed.schema_namespace LIKE 'bank!_%' ESCAPE '!'
        );
    END IF;
END $$;
