CREATE TABLE IF NOT EXISTS er_problems (
    slug TEXT PRIMARY KEY,
    code TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    difficulty TEXT NOT NULL,
    tags TEXT[] NOT NULL DEFAULT '{}',
    statement TEXT NOT NULL,
    answer_key TEXT NOT NULL,
    bank_managed BOOLEAN NOT NULL DEFAULT FALSE,
    is_visible BOOLEAN NOT NULL DEFAULT TRUE
);

CREATE TABLE IF NOT EXISTS er_attempts (
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    problem_slug TEXT NOT NULL REFERENCES er_problems(slug) ON DELETE CASCADE,
    PRIMARY KEY (user_id, problem_slug)
);
