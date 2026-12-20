-- 0016: What the teacher decided about near-identical submissions in a contest, and the points
-- taken off a student's answer. Submissions and contest_standings keep the judged result: the
-- deduction is applied when the scoreboard is read, so removing it restores the original score.

CREATE TABLE IF NOT EXISTS contest_case_decisions (
    contest_id BIGINT NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
    case_id TEXT NOT NULL,
    decision TEXT NOT NULL CHECK (decision IN ('meet', 'ok')),
    decided_by BIGINT REFERENCES users(id) ON DELETE SET NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (contest_id, case_id)
);

CREATE TABLE IF NOT EXISTS contest_deductions (
    contest_id BIGINT NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    problem_id BIGINT NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
    percent INT NOT NULL CHECK (percent BETWEEN 1 AND 100),
    decided_by BIGINT REFERENCES users(id) ON DELETE SET NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (contest_id, user_id, problem_id)
);
