-- 0005: Persisted custom environment sources for teacher re-editing (#70).

ALTER TABLE db_environments
    ADD COLUMN IF NOT EXISTS schema_sql TEXT,
    ADD COLUMN IF NOT EXISTS data_sql TEXT,
    ADD COLUMN IF NOT EXISTS constraints_sql TEXT,
    ADD COLUMN IF NOT EXISTS hidden_patches JSONB NOT NULL DEFAULT '[]'::jsonb;
