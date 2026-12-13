-- A monotonically increasing generation fences workers after their lease expires.
ALTER TABLE submissions ADD COLUMN IF NOT EXISTS judge_generation BIGINT NOT NULL DEFAULT 0;
ALTER TABLE submissions ADD COLUMN IF NOT EXISTS judge_lease_until TIMESTAMPTZ;
CREATE INDEX IF NOT EXISTS idx_submissions_judge_recovery
    ON submissions (created_at, id) WHERE verdict IN ('Pending', 'Judging');
