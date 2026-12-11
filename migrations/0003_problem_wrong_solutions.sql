-- 0003: Persist teacher-authored sample wrong solutions (`wrong/*.sql`) for the problem editor.

CREATE TABLE IF NOT EXISTS problem_wrong_solutions (
    id          BIGSERIAL PRIMARY KEY,
    problem_id  BIGINT NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
    name        VARCHAR(120) NOT NULL,
    sql_code    TEXT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (problem_id, name)
);

CREATE INDEX IF NOT EXISTS idx_problem_wrong_solutions_problem
    ON problem_wrong_solutions(problem_id);
