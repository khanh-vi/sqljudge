-- #56: lưu kết quả ôn thi (phụ thuộc hàm, sơ đồ ER) và bộ đề cố định theo lớp.
CREATE TABLE IF NOT EXISTS practice_results (
    id BIGSERIAL PRIMARY KEY,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('fd', 'er')),
    exercise TEXT NOT NULL,
    seed BIGINT NOT NULL DEFAULT 0,
    passed INT NOT NULL,
    total INT NOT NULL,
    diagram JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS practice_results_user ON practice_results (user_id, kind, exercise, seed);

CREATE TABLE IF NOT EXISTS practice_sets (
    id BIGSERIAL PRIMARY KEY,
    class_id BIGINT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    items JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
