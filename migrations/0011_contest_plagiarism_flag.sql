-- 0004: Let the teacher turn the "similar submissions" report off per contest.

ALTER TABLE contests
    ADD COLUMN IF NOT EXISTS enable_plagiarism_detection BOOLEAN NOT NULL DEFAULT TRUE;
