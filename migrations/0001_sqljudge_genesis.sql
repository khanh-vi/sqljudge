CREATE EXTENSION IF NOT EXISTS "pgcrypto";

-- ----------------------------------------------------------------------------
-- 0. ENUMERATION TYPES
-- ----------------------------------------------------------------------------
CREATE TYPE user_role AS ENUM ('member', 'subadmin', 'admin');
CREATE TYPE sql_dialect AS ENUM ('mssql', 'postgres', 'mysql', 'sqlite');
CREATE TYPE problem_difficulty AS ENUM ('easy', 'medium', 'hard');
CREATE TYPE problem_mode AS ENUM (
    'query_only',     -- Only allows SELECT / CTE queries
    'dml_mutation'    -- Grades INSERT / UPDATE / DELETE on isolated #Temp tables
);
CREATE TYPE scoring_rule AS ENUM (
    'icpc',           -- Entire test suite must pass for AC + penalty time
    'ioi'             -- Partial points awarded per testcase weight
);
CREATE TYPE submission_verdict AS ENUM (
    'Pending',              -- Queued for evaluation
    'Judging',              -- Currently being evaluated by Rust Worker
    'Accepted',             -- Correct solution (AC)
    'PartialAccepted',      -- Partially correct (used in IOI scoring mode)
    'WrongAnswer',          -- Incorrect output, row count, or column ordering (WA)
    'TimeLimitExceeded',    -- Exceeded time_limit_ms, cancelled via TDS Attention (TLE)
    'MemoryLimitExceeded',  -- Exceeded max allowed rows / output buffer limit (MLE / OLE)
    'RuntimeError',         -- Database runtime error such as division by zero (RE)
    'SyntaxError',          -- SQL syntax error caught at AST stage (CE)
    'SecurityViolation',    -- AST firewall violation: banned keywords or unauthorized table access
    'SystemError'           -- Infrastructure or database connection failure (SE)
);

-- ============================================================================
-- MODULE 1: IDENTITY, RBAC, USERS & ACADEMIC CLASSES
-- ============================================================================

-- 1. Users Table (3-Tier RBAC)
CREATE TABLE users (
    id                  BIGSERIAL PRIMARY KEY,
    username            VARCHAR(50) UNIQUE NOT NULL,
    email               VARCHAR(120) UNIQUE NOT NULL,
    student_code        VARCHAR(30) UNIQUE,             -- University Student ID (MSSV)
    full_name           VARCHAR(120) NOT NULL,
    organization        VARCHAR(255) DEFAULT 'University of Information Technology (UIT)',
    password_hash       TEXT NOT NULL,                  -- Hashed using Argon2id
    role                user_role NOT NULL DEFAULT 'member',
    promoted_by         BIGINT REFERENCES users(id),    -- Audit trail when Admin promotes Member -> Subadmin
    promoted_at         TIMESTAMPTZ,
    rating              INTEGER NOT NULL DEFAULT 1500,  -- Elo rating score (Codeforces / VNOI style)
    max_rating          INTEGER NOT NULL DEFAULT 1500,
    solved_count        INTEGER NOT NULL DEFAULT 0,
    submission_count    INTEGER NOT NULL DEFAULT 0,
    is_active           BOOLEAN NOT NULL DEFAULT TRUE,
    last_login_at       TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_users_rating ON users(rating DESC);
CREATE INDEX idx_users_student_code ON users(student_code) WHERE student_code IS NOT NULL;
CREATE INDEX idx_users_role ON users(role);

-- 2. Role Audit Logs Table
CREATE TABLE role_audit_logs (
    id                  BIGSERIAL PRIMARY KEY,
    target_user_id      BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    actor_admin_id      BIGINT NOT NULL REFERENCES users(id),
    old_role            user_role NOT NULL,
    new_role            user_role NOT NULL,
    reason              TEXT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_role_audit_target ON role_audit_logs(target_user_id);

-- 3. User Sessions & Refresh Tokens
CREATE TABLE user_sessions (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id             BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash          TEXT UNIQUE NOT NULL,
    ip_address          INET NOT NULL,
    user_agent          TEXT,
    expires_at          TIMESTAMPTZ NOT NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_sessions_user_id ON user_sessions(user_id);

-- 4. Academic Classes Table (Classroom / Lab section management)
CREATE TABLE classes (
    id                  BIGSERIAL PRIMARY KEY,
    code                VARCHAR(50) UNIQUE NOT NULL,    -- e.g. 'IT004.O21.1' (Database Systems)
    name                VARCHAR(255) NOT NULL,
    semester            VARCHAR(30) NOT NULL,           -- e.g. 'HK1-2026'
    instructor_id       BIGINT NOT NULL REFERENCES users(id),
    is_archived         BOOLEAN NOT NULL DEFAULT FALSE,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 5. Class Memberships Table
CREATE TABLE class_members (
    class_id            BIGINT NOT NULL REFERENCES classes(id) ON DELETE CASCADE,
    user_id             BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    joined_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (class_id, user_id)
);

-- ============================================================================
-- MODULE 2: SANDBOX INFRASTRUCTURE & REUSABLE ENVIRONMENTS
-- ============================================================================

-- 6. Sandbox Database Servers
CREATE TABLE sandbox_servers (
    id                  SERIAL PRIMARY KEY,
    name                VARCHAR(100) NOT NULL,          -- e.g. 'mssql-sandbox-node-01'
    dialect             sql_dialect NOT NULL,
    host                VARCHAR(255) NOT NULL,
    port                INTEGER NOT NULL,
    admin_username      VARCHAR(100) NOT NULL,          -- For provisioning schema and seed datasets
    admin_password_enc  BYTEA NOT NULL,                 -- Encrypted via AES-256-GCM
    runner_username     VARCHAR(100) NOT NULL,          -- Restricted, read-only runner account for Workers
    runner_password_enc BYTEA NOT NULL,
    max_pool_size       INTEGER NOT NULL DEFAULT 32,
    is_healthy          BOOLEAN NOT NULL DEFAULT TRUE,
    last_ping_ms        INTEGER,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 7. Database Environments / Base Schemas
CREATE TABLE db_environments (
    id                  BIGSERIAL PRIMARY KEY,
    slug                VARCHAR(100) UNIQUE NOT NULL,   -- e.g. 'academic-management'
    name                VARCHAR(255) NOT NULL,          -- e.g. 'Academic Management Schema (8 Tables)'
    description_md      TEXT,
    allowed_tables      TEXT[] NOT NULL,                -- ['STUDENTS', 'CLASSES', 'COURSES', 'EXAM_RESULTS']
    schema_metadata     JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_by          BIGINT REFERENCES users(id),
    is_public           BOOLEAN NOT NULL DEFAULT TRUE,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 8. Physical Environment Datasets
CREATE TABLE environment_datasets (
    id                  BIGSERIAL PRIMARY KEY,
    environment_id      BIGINT NOT NULL REFERENCES db_environments(id) ON DELETE CASCADE,
    dialect             sql_dialect NOT NULL,
    dataset_name        VARCHAR(100) NOT NULL,          -- e.g. 'Public Test #1', 'Hidden Test #2 (Edge & NULL)'
    schema_namespace    VARCHAR(64) NOT NULL,           -- Schema name on MSSQL/PG: e.g. 'env12_ds1_pub'
    is_public           BOOLEAN NOT NULL DEFAULT FALSE,
    weight_score        INTEGER NOT NULL DEFAULT 25,    -- Partial score weighting in IOI mode
    ddl_script          TEXT NOT NULL,                  -- Dialect-specific CREATE TABLE script
    seed_script         TEXT NOT NULL,                  -- Dialect-specific INSERT dataset script
    is_provisioned      BOOLEAN NOT NULL DEFAULT FALSE, -- TRUE if provisioned onto Sandbox Servers
    provisioned_at      TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (dialect, schema_namespace)
);
CREATE INDEX idx_env_datasets_lookup ON environment_datasets(environment_id, dialect);

-- ============================================================================
-- MODULE 3: PROBLEM BANK & PRE-COMPUTED EXPECTED HASHES
-- ============================================================================

-- 9. Skill & Category Tags
CREATE TABLE tags (
    id                  SERIAL PRIMARY KEY,
    slug                VARCHAR(60) UNIQUE NOT NULL,
    name                VARCHAR(100) NOT NULL,
    color_hex           VARCHAR(7) NOT NULL DEFAULT '#3B82F6'
);

-- 10. Problems Table
CREATE TABLE problems (
    id                  BIGSERIAL PRIMARY KEY,
    code                VARCHAR(30) UNIQUE NOT NULL,    -- Short problem identifier: e.g. 'QLGV01', 'NW_TOP10'
    slug                VARCHAR(120) UNIQUE NOT NULL,
    title               VARCHAR(255) NOT NULL,
    environment_id      BIGINT NOT NULL REFERENCES db_environments(id) ON DELETE RESTRICT,
    difficulty          problem_difficulty NOT NULL DEFAULT 'easy',
    mode                problem_mode NOT NULL DEFAULT 'query_only',
    statement_md        TEXT NOT NULL,                  -- Markdown & LaTeX problem description
    hint_md             TEXT,                           -- Hints
    editorial_md        TEXT,                           -- Detailed solution editorial
    strict_order        BOOLEAN NOT NULL DEFAULT FALSE, -- TRUE requires strict ORDER BY
    case_sensitive_cols BOOLEAN NOT NULL DEFAULT FALSE, -- Enforce column name case sensitivity
    trim_trailing_space BOOLEAN NOT NULL DEFAULT TRUE,  -- Automatically trim trailing spaces for CHAR(n)
    float_epsilon       DOUBLE PRECISION NOT NULL DEFAULT 1e-6,
    time_limit_ms       INTEGER NOT NULL DEFAULT 2000,
    max_rows_limit      INTEGER NOT NULL DEFAULT 100000,
    override_allowed_tables TEXT[],                     -- Restrict to subset of environment tables if set
    forbidden_ast_keywords  TEXT[] NOT NULL DEFAULT '{}', -- AST forbidden keywords
    solution_queries    JSONB NOT NULL,                 -- Instructor solutions: {"mssql": "SELECT...", "postgres": "..."}
    verification_queries JSONB,                         -- State verification query when mode = 'dml_mutation'
    total_points        INTEGER NOT NULL DEFAULT 100,
    accepted_count      INTEGER NOT NULL DEFAULT 0,
    submission_count    INTEGER NOT NULL DEFAULT 0,
    is_visible          BOOLEAN NOT NULL DEFAULT FALSE,
    created_by          BIGINT REFERENCES users(id),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_problems_env ON problems(environment_id);
CREATE INDEX idx_problems_visible ON problems(is_visible, difficulty);

-- 11. Problem Tags Junction
CREATE TABLE problem_tags (
    problem_id          BIGINT NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
    tag_id              INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (problem_id, tag_id)
);

-- 12. Pre-Computed Expected Outputs per Dataset (SIMD xxHash3)
CREATE TABLE problem_expected_outputs (
    id                  BIGSERIAL PRIMARY KEY,
    problem_id          BIGINT NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
    dataset_id          BIGINT NOT NULL REFERENCES environment_datasets(id) ON DELETE CASCADE,
    dialect             sql_dialect NOT NULL,
    expected_columns    TEXT[] NOT NULL,
    expected_row_count  INTEGER NOT NULL,
    expected_hashes     BYTEA NOT NULL,                 -- Pre-computed Little-Endian u64 hashes via SIMD xxHash3 (8 bytes/row)
    expected_preview    JSONB NOT NULL,                 -- First 20 rows matrix (for diagnostic public diff view)
    computed_time_ms    INTEGER NOT NULL,
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (problem_id, dataset_id, dialect)
);
CREATE INDEX idx_expected_outputs_lookup ON problem_expected_outputs(problem_id, dialect);

-- ============================================================================
-- MODULE 4: CONTESTS & REAL-TIME STANDINGS
-- ============================================================================

-- 13. Contests Table
CREATE TABLE contests (
    id                  BIGSERIAL PRIMARY KEY,
    slug                VARCHAR(120) UNIQUE NOT NULL,
    title               VARCHAR(255) NOT NULL,
    description_md      TEXT,
    class_id            BIGINT REFERENCES classes(id) ON DELETE SET NULL,
    rule_type           scoring_rule NOT NULL DEFAULT 'icpc',
    allowed_dialects    sql_dialect[] NOT NULL DEFAULT '{mssql,postgres,mysql,sqlite}',
    start_time          TIMESTAMPTZ NOT NULL,
    end_time            TIMESTAMPTZ NOT NULL,
    freeze_time         TIMESTAMPTZ,                    -- Scoreboard freeze timestamp
    penalty_minutes     INTEGER NOT NULL DEFAULT 20,    -- Penalty minutes per rejected submission in ICPC mode
    access_password_hash TEXT,                          -- Contest access room password
    allowed_ip_cidrs    CIDR[],                         -- IP restriction for university lab environments
    is_published        BOOLEAN NOT NULL DEFAULT FALSE,
    created_by          BIGINT REFERENCES users(id),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_contests_time ON contests(start_time, end_time);

-- 14. Contest Problems Junction
CREATE TABLE contest_problems (
    contest_id          BIGINT NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
    problem_id          BIGINT NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
    display_label       VARCHAR(10) NOT NULL,           -- Contest problem label: 'A', 'B', 'C'
    points              INTEGER NOT NULL DEFAULT 100,
    sort_order          INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (contest_id, problem_id),
    UNIQUE (contest_id, display_label)
);

-- 15. Contest Participants (Registration Gate)
CREATE TABLE contest_participants (
    contest_id          BIGINT NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
    user_id             BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    is_official         BOOLEAN NOT NULL DEFAULT TRUE,
    registered_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_active_ip      INET,
    PRIMARY KEY (contest_id, user_id)
);

-- 16. Real-Time Contest Standings
CREATE TABLE contest_standings (
    contest_id          BIGINT NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
    user_id             BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    total_score         INTEGER NOT NULL DEFAULT 0,     -- Problems solved (ICPC) or Total score (IOI)
    total_penalty_sec   BIGINT NOT NULL DEFAULT 0,      -- Total time + penalty in seconds
    problem_breakdown   JSONB NOT NULL DEFAULT '{}'::jsonb,
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (contest_id, user_id)
);
CREATE INDEX idx_standings_rank ON contest_standings(contest_id, total_score DESC, total_penalty_sec ASC);

-- 17. Contest Clarifications / Q&A
CREATE TABLE contest_clarifications (
    id                  BIGSERIAL PRIMARY KEY,
    contest_id          BIGINT NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
    problem_id          BIGINT REFERENCES problems(id) ON DELETE SET NULL,
    author_id           BIGINT NOT NULL REFERENCES users(id),
    question_text       TEXT NOT NULL,
    answer_text         TEXT,
    answered_by         BIGINT REFERENCES users(id),
    is_public_broadcast BOOLEAN NOT NULL DEFAULT FALSE,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    answered_at         TIMESTAMPTZ
);

-- ============================================================================
-- MODULE 5: SUBMISSIONS & TEST EXECUTION TELEMETRY
-- ============================================================================

-- 18. Submissions Table
CREATE TABLE submissions (
    id                  BIGSERIAL PRIMARY KEY,
    user_id             BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    problem_id          BIGINT NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
    contest_id          BIGINT REFERENCES contests(id) ON DELETE CASCADE,
    dialect             sql_dialect NOT NULL,
    source_code         TEXT NOT NULL,
    ast_fingerprint     BIGINT,                         -- Normalized AST structure hash for plagiarism detection
    verdict             submission_verdict NOT NULL DEFAULT 'Pending',
    score               INTEGER NOT NULL DEFAULT 0,
    passed_test_count   INTEGER NOT NULL DEFAULT 0,
    total_test_count    INTEGER NOT NULL DEFAULT 0,
    execution_time_ms   INTEGER,
    failed_dataset_id   BIGINT REFERENCES environment_datasets(id),
    error_message       TEXT,
    diff_payload        JSONB,
    submitter_ip        INET,
    judged_by_worker    VARCHAR(64),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    judged_at           TIMESTAMPTZ
);
CREATE INDEX idx_submissions_user_prob ON submissions(user_id, problem_id, created_at DESC);
CREATE INDEX idx_submissions_contest ON submissions(contest_id, created_at DESC) WHERE contest_id IS NOT NULL;
CREATE INDEX idx_submissions_verdict_pending ON submissions(created_at ASC) WHERE verdict IN ('Pending', 'Judging');
CREATE INDEX idx_submissions_plagiarism ON submissions(contest_id, problem_id, ast_fingerprint) WHERE contest_id IS NOT NULL;

-- 19. Per-Testcase Submission Results Table
CREATE TABLE submission_test_results (
    id                  BIGSERIAL PRIMARY KEY,
    submission_id       BIGINT NOT NULL REFERENCES submissions(id) ON DELETE CASCADE,
    dataset_id          BIGINT NOT NULL REFERENCES environment_datasets(id) ON DELETE CASCADE,
    verdict             submission_verdict NOT NULL,
    execution_time_ms   INTEGER NOT NULL,
    actual_row_count    INTEGER,
    score_awarded       INTEGER NOT NULL DEFAULT 0,
    UNIQUE (submission_id, dataset_id)
);
