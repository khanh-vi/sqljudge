BEGIN;
-- Serialize first-time migration across server instances, without locking submissions
-- on subsequent starts. The marker and repairs commit together.
SELECT pg_advisory_xact_lock(731617605709::bigint);
CREATE TABLE IF NOT EXISTS sqljudge_migrations (
    name text PRIMARY KEY,
    applied_at timestamptz NOT NULL DEFAULT now()
);

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM sqljudge_migrations WHERE name = '0009_reconcile_submission_counters') THEN
        LOCK TABLE submissions IN SHARE ROW EXCLUSIVE MODE;

        WITH counts AS (
            SELECT user_id,
                   count(*) FILTER (WHERE verdict NOT IN ('Pending', 'Judging', 'SystemError')) AS submissions,
                   count(DISTINCT problem_id) FILTER (WHERE verdict = 'Accepted') AS solved
            FROM submissions
            GROUP BY user_id
        )
        UPDATE users u
        SET submission_count = COALESCE(c.submissions, 0), solved_count = COALESCE(c.solved, 0)
        FROM users source LEFT JOIN counts c ON c.user_id = source.id
        WHERE u.id = source.id
          AND (u.submission_count, u.solved_count)
              IS DISTINCT FROM (COALESCE(c.submissions, 0), COALESCE(c.solved, 0));

        WITH counts AS (
            SELECT problem_id,
                   count(*) FILTER (WHERE verdict NOT IN ('Pending', 'Judging', 'SystemError')) AS submissions,
                   count(*) FILTER (WHERE verdict = 'Accepted') AS accepted
            FROM submissions
            GROUP BY problem_id
        )
        UPDATE problems p
        SET submission_count = COALESCE(c.submissions, 0), accepted_count = COALESCE(c.accepted, 0)
        FROM problems source LEFT JOIN counts c ON c.problem_id = source.id
        WHERE p.id = source.id
          AND (p.submission_count, p.accepted_count)
              IS DISTINCT FROM (COALESCE(c.submissions, 0), COALESCE(c.accepted, 0));

        INSERT INTO sqljudge_migrations (name) VALUES ('0009_reconcile_submission_counters');
    END IF;
END $$;
COMMIT;
