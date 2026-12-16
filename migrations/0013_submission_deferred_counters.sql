-- Submissions of a running contest that hides verdicts are not added to the public counters
-- until the contest ends.
ALTER TABLE submissions ADD COLUMN IF NOT EXISTS counters_deferred BOOLEAN NOT NULL DEFAULT FALSE;
