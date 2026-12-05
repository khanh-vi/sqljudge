-- ============================================================================
-- MODULE 6: CLASSROOM ASSIGNMENTS & LATE SUBMISSION POLICY
-- ============================================================================

CREATE TABLE IF NOT EXISTS class_assignments (
    id                  BIGSERIAL PRIMARY KEY,
    class_id            BIGINT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    title               VARCHAR(255) NOT NULL,
    description_md      TEXT,
    deadline            TIMESTAMPTZ NOT NULL,
    allow_late          BOOLEAN NOT NULL DEFAULT FALSE,
    late_penalty_pct    INTEGER NOT NULL DEFAULT 0 CHECK (late_penalty_pct BETWEEN 0 AND 100),
    created_by          BIGINT REFERENCES users(id),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_class_assignments_class ON class_assignments(class_id, deadline ASC);

CREATE TABLE IF NOT EXISTS assignment_problems (
    assignment_id       BIGINT NOT NULL REFERENCES class_assignments(id) ON DELETE CASCADE,
    problem_id          BIGINT NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
    sort_order          INTEGER NOT NULL DEFAULT 0,
    points              INTEGER NOT NULL DEFAULT 100,
    PRIMARY KEY (assignment_id, problem_id)
);
