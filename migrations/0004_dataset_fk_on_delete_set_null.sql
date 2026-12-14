-- 0004: Safe ON DELETE SET NULL for submissions.failed_dataset_id (#67).

DO $$
DECLARE
    fk_name text;
BEGIN
    SELECT c.conname INTO fk_name
    FROM pg_constraint c
    JOIN pg_class t ON t.oid = c.conrelid
    JOIN pg_attribute a ON a.attrelid = t.oid AND a.attnum = ANY(c.conkey)
    WHERE t.relname = 'submissions'
      AND c.contype = 'f'
      AND a.attname = 'failed_dataset_id'
    LIMIT 1;

    IF fk_name IS NOT NULL THEN
        EXECUTE format('ALTER TABLE submissions DROP CONSTRAINT %I', fk_name);
    END IF;
END $$;

ALTER TABLE submissions
    DROP CONSTRAINT IF EXISTS submissions_failed_dataset_id_fkey,
    ADD CONSTRAINT submissions_failed_dataset_id_fkey
        FOREIGN KEY (failed_dataset_id) REFERENCES environment_datasets(id) ON DELETE SET NULL;
