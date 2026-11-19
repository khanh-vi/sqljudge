# Engineering Handover & Architectural Mission Brief

> **Confidential & Operational Briefing Document**  
> **Platform:** SQL Judge  
> **Compiler & Grading Engine:** Fulgor (輝煌)  
> **Current Working Branch:** `feat/backend-dev` (Rebased on `main` @ `5d33326`)  
> **Date:** November 20, 2026  
> **Target Audience:** Incoming Autonomous Engineering Agents & Backend Architects

---

## 1. Executive Summary & Core Mission

**SQL Judge** is an enterprise-grade competitive SQL programming and university database grading platform powered by **Fulgor (輝煌)**—a zero-allocation, high-throughput SQL compiler, AST semantic firewall, and multi-dialect sandbox grading engine.

### The Immediate Objective: The 4-Dialect Bedrock (3–4 Hour Rapid Sprint)
Our primary engineer (**Huy**) has mandated a **rock-solid, non-mock, production-grade foundation for ALL 4 SQL engines**:
- **`mssql` (T-SQL):** Native wire execution via Tiberius over TLS on Docker SQL Server 2022 & Azure SQL Database.
- **`postgres`:** Native wire execution via `tokio-postgres` in isolated schema sandboxes (`sj_<uuid>`) with `CancelToken` query abortion.
- **`mysql`:** Native wire execution via `mysql_async` against dedicated sandbox databases/worker scratch tables with `KILL QUERY` supervision.
- **`sqlite`:** In-process in-memory execution with sub-millisecond VDBE `progress_handler` timeout and custom authorizer.

### Deployment Topology & Target Environments
To satisfy the *"an cư lập nghiệp"* philosophy, the deployment targets for the platform and all four database engines are strictly defined across two environments:

| Component / Engine | Local Environment (`deploy/docker-compose.yml`) | Cloud Production Environment (Public Demo & Online Grading) |
|---|---|---|
| **Frontend UI** | Next.js 15 container (`http://localhost:3000`) | **Vercel** (Edge App Router deployment) |
| **Backend & Judge Workers** | Axum container (`http://localhost:8080`) | **Render Web Service** (Docker multi-stage via `deploy/Dockerfile.server`) |
| **System Metadata DB** | PostgreSQL 16 Alpine (`localhost:5432`) | **Neon Serverless PostgreSQL** (`DATABASE_URL`) |
| **MSSQL Sandbox (T-SQL)** | `mcr.microsoft.com/mssql/server:2022-latest` (`localhost:1433`) | **Azure SQL Database** (Dedicated sandbox DB `SQL-JUDGE-SANDBOX`) |
| **PostgreSQL Sandbox** | PostgreSQL 16 isolated DB/schema (`localhost:5432`) | **Neon Isolated Sandbox Branch / Database** (`POSTGRES_SANDBOX_URL`) |
| **MySQL Sandbox** | MySQL 8.4 LTS container (`localhost:3306`) | **Aiven / Railway / Render Private Service** (`MYSQL_SANDBOX_URL`) |
| **SQLite Sandbox** | In-process in-memory (inside Rust binary) | **In-process in-memory** (inside Render Rust container, zero hosting cost) |

**Seamless Portability Guarantee:** The engine connects strictly via standard connection strings. Transitioning from local Docker to cloud production requires **zero code modifications**—only swapping environment variables in Render/Vercel.

**Sprint Timeline:** This entire 4-dialect foundational deployment must be delivered rapidly in a **3 to 4-hour window**.

Any incoming agent reading this document has full context to draft or refine a hyper-granular **`PLAN.md`** and **`SPEC.md`** broken into crisp, verifiable checkpoints.

---

## 2. Non-Negotiable Engineering Directives (`AGENTS.md`)

All modifications must adhere strictly to the project constitution:

1. **Brand & Nomenclature Separation:**
   - **Web Platform:** **`SQL Judge`** (the web UI, portal, student gradebook, contest arena).
   - **Grading & Compiler Engine:** **`Fulgor (輝煌)`** (the AST firewall, WASM pre-flight validator, SIMD `xxHash3` comparator, sandbox runner).
   - Never mix these brandings in user-facing banners, crate names, or telemetry.
2. **100% Pure Rust Backend & Compiler:**
   - Zero Python/Node/JVM runtime in backend execution paths.
   - **Absolute Zero Panics Invariant:** Never call `.unwrap()`, `.expect()`, `panic!()`, or `todo!()` in non-test Rust code (`-D clippy::unwrap_used -D clippy::expect_used`). All fallible boundaries must return explicit `Result<T, E>`.
3. **Zero-`any` TypeScript & Next.js 15 App Router:**
   - No `any`, `@ts-ignore`, or `@ts-expect-error`. Dynamic route parameters must be unwrapped as `Promise<T>`.
4. **Zero-Trust Sandbox Perimeter:**
   - All student queries must pass AST pre-lexing (stripping `GO`), semantic firewall checks (banning administrative procedures like `xp_cmdshell`, `sp_configure`, `WAITFOR`, `OPENROWSET`), and table namespace rewriting before reaching any database engine.
   - Enforce hard limits: 64 KiB source code cap, 100,000 maximum row buffer, bounded execution timeouts with socket dropping / wire cancellation.
5. **English-Only Source Code:**
   - All code, identifiers, comments, logs, and commit messages must be strictly in English. (Realistic Vietnamese university dataset fixtures in `fixtures/` or `problem-bank/` are the sole permitted exception).

---

## 3. Team Division of Labor & Delivery Milestones

From [KE_HOACH.md](file:///G:/GIAHUY/sqljudge/KE_HOACH.md) (Team Master Plan updated Nov 16, 2026):

| Member | Primary Ownership | Key Responsibilities | Focus Files / Crates |
|---|---|---|---|
| **Huy** *(You)* | **Judge Engine & Core Sandboxes** | Per-problem datasets; reference solution runner (`solution.sql` $\rightarrow$ golden hashes); concurrent T-SQL execution; timeout & sandbox isolation; multi-dialect engine parity. | `crates/fulgor-*`, `backend/sqljudge-server/src/main.rs`, `backend/sqljudge-server/src/fixtures.rs` |
| **KVi** *(Lead)* | **Integration, Demo & Problems** | One-command local Docker Compose setup (`deploy/docker-compose.yml`); login/register UI; 10 curated T-SQL problems with error-trap tests; end-to-end demo scripts. | `deploy/`, `frontend/src/app/(portal)/problems/`, `docs/dinh-dang-de.md` |
| **Trí** | **Persistence & Contests** | PostgreSQL (Neon) database migration layer (`migrations/`); persisting users, problems, and submissions; live contest scoreboard calculation; cloud deployment to Render/Vercel. | `backend/sqljudge-server/src/state.rs`, `migrations/`, `backend/sqljudge-server/src/routes/contests.rs` |
| **Thịnh** | **Classroom & Problem Creator** | University class and assignment APIs; MSSV gradebook CSV export; instructor problem authoring UI & testcase builder. | `backend/sqljudge-server/src/routes/classes.rs`, `frontend/src/app/(portal)/classes/` |

### Critical Target Milestones
- **Nov 21, 2026:** Internal Team Demo (Single-command deployment, real database, T-SQL evaluated on problem-specific datasets).
- **Nov 25, 2026:** Reference solution runner completed (enables Thịnh's problem creator UI).
- **Nov 28, 2026:** SQL Server judging verified safe and unlocked for general student submissions.
- **Dec 05, 2026:** Feature freeze across all modules.
- **Dec 14, 2026:** Final Capstone Demonstration.

### Architectural Autonomy: Why This Sprint Does NOT Depend on `KE_HOACH.md`
`KE_HOACH.md` defines higher-level application coordination (classroom gradebooks, contest frontend views, and Postgres metadata migration). 
By contrast, **this 3–4 hour sprint is 100% self-contained within the core grading engine layer (`crates/fulgor-*`, `backend/sqljudge-server`, and `deploy/`)**:
1. **Zero Upstream Blockers:** We do not wait for Trí's Postgres metadata migration (our engine state evaluates grading jobs independently via `flume` queues and connection strings).
2. **Zero Downstream Breaking Changes:** Building the true 4-dialect wire runners (`mssql`, `postgres`, `mysql`, `sqlite`) first creates a permanent foundation that Trí, Thịnh, and KVi can plug into seamlessly.
3. **Execution Freedom:** An incoming agent or developer does **not** need to reconcile application-level task lists in `KE_HOACH.md` to execute this roadmap. This sprint strictly owns the database sandbox execution layer.

---

## 4. Current Codebase Architecture & Verified State

As of **Commit `5d33326` on branch `feat/backend-dev`**, all workspace tests pass 100% (`cargo test --workspace --all-targets` exits 0 with 0 failures):

```text
sql-judge/
├── crates/
│   ├── fulgor-core/          # Shared domain models: Dialect, Verdict, ProblemSpec, DatasetSpec,
│   │                         # ColumnNameMode, ReferenceOutput, canonicalization (f64, i128, str, date)
│   ├── fulgor-ast/           # Sub-25µs pre-lexer, sqlparser AST firewall, table namespace rewriter,
│   │                         # SIMD xxHash3 structural AST plagiarism fingerprinter
│   └── fulgor-judge/         # Execution sandboxes:
│                             # • sandbox/mssql.rs: Dedicated TLS session runner for Azure/Docker SQL Server
│                             # • sandbox/sqlite.rs: In-process SQLite with progress_handler timeout
│                             # • sandbox/network.rs: TDS/PG/MySQL cancellation probes
│                             # • diff.rs: SIMD xxHash3 + Fulgor Grandmaster multiset fingerprinting
├── compiler/
│   └── fulgor-wasm/          # WebAssembly wrapper of fulgor-ast for Monaco Editor Web Worker
├── backend/
│   └── sqljudge-server/      # Axum HTTP/SSE server, multi-tier rate limiter (token & leaky buckets),
│                             # 3-tier RBAC (admin/subadmin/member), flume MPMC worker dispatch loop
├── frontend/                 # Next.js 15 App Router (light UI restored in PR #12, React 19, Monaco)
├── deploy/                   # Docker Compose local stack (Postgres 16, MSSQL 2022, Axum server, Next.js)
├── migrations/               # PostgreSQL genesis migration (0001_sqljudge_genesis.sql)
└── problem-bank/ (on remote) # Standardized problem packages for QLBH and QLGV
```

### 4.1. Exhaustive Backend Technical Inventory (Zero-Code-Access Blueprint)
*Note for incoming agents: Even if you cannot inspect the raw Rust source files directly, this section reflects 100% of the data structures, function contracts, and runtime states currently present in the repository.*

#### A. `crates/fulgor-core` (Domain Models & Invariants)
- **`Dialect` enum:** `Mssql`, `Postgres`, `Mysql`, `Sqlite`. Provides `nulls_are_first_on_asc()` (returns `false` only for `Postgres`) and `is_default_case_insensitive()` (returns `true` for `Mssql` & `Mysql`).
- **`ProblemMode` enum:** `QueryOnly` (read-only queries/CTEs) vs. `DmlMutation` (INSERT, UPDATE, DELETE).
- **`ColumnNameMode` enum:** `Ignore` (default: matches columns strictly by index position, ignoring aliases), `Match` (case-insensitive name match), `CaseSensitive` (strict case match).
- **`Verdict` enum:** `Pending`, `Judging`, `Accepted` ("AC"), `PartialAccepted` ("PAC"), `WrongAnswer` ("WA"), `TimeLimitExceeded` ("TLE"), `MemoryLimitExceeded` ("MLE"), `RuntimeError` ("RE"), `SyntaxError` ("CE"), `SecurityViolation` ("SV"), `SystemError` ("SE"). Helper: `verdict.is_final()` returns true once out of `Pending`/`Judging`.
- **`ProblemSpec` struct:**
  ```rust
  pub struct ProblemSpec {
      pub id: i64,
      pub slug: String,
      pub title: String,
      pub mode: ProblemMode,
      pub strict_order: bool,
      pub case_sensitive_cols: bool,
      pub column_name_mode: ColumnNameMode,
      pub trim_trailing_space: bool,
      pub float_epsilon: f64,
      pub time_limit_ms: u64,
      pub max_rows_limit: usize,
      pub allowed_tables: Vec<String>,
      pub forbidden_ast_keywords: Vec<String>,
      pub solution_queries: HashMap<String, String>,
      pub verification_queries: Option<HashMap<String, String>>,
  }
  ```
- **`DatasetSpec` struct:**
  ```rust
  pub struct DatasetSpec {
      pub id: i64,
      pub problem_id: i64,
      pub dialect: Dialect,
      pub schema_namespace: String,
      pub is_public: bool,
      pub weight_score: i32,
      pub ddl_script: String,
      pub seed_script: String,
      pub expected_columns: Vec<String>,
      pub expected_row_count: usize,
      pub expected_hashes: Vec<u64>,
      pub expected_preview: Option<Vec<Vec<String>>>,
  }
  ```
- **`VerificationOutput` struct:** `verdict`, `matched`, `actual_row_count`, `actual_columns`, `actual_preview`, `execution_time_ms`, `message`.
- **`ReferenceOutput` struct:** `columns`, `row_count`, `hashes`, `preview`, `execution_time_ms`.
- **Canonicalization primitives:**
  - `canonicalize_i128(val)`: 16-byte Little-Endian slice.
  - `canonicalize_f64(val, epsilon)`: Epsilon-quantized float converted to Little-Endian integer bytes if fractional part is within epsilon (ensures SQLite `100` matches MSSQL `100.00`).
  - `canonicalize_str(s, trim_trailing)`: Trims trailing whitespace to eliminate fixed-width `CHAR(n)` padding discrepancies.
  - `format_canonical_date(y, m, d)`: Formats as `YYYY-MM-DD`.
  - `format_canonical_datetime(y, m, d, h, min, s)`: Formats as `YYYY-MM-DD HH:MM:SS`.

#### B. `crates/fulgor-ast` (Compiler, Pre-Lexer & Firewall)
- **`sanitize_sql(raw_sql)`:** Pre-lexer stage; strips standalone `GO` lines (case-insensitive) used by T-SQL developers/SSMS.
- **`inspect_statement(stmt, problem)`:**
  1. Enforces single statement invariant (rejects `;`-separated query injection).
  2. Enforces statement type matches `ProblemMode` (`QueryOnly` rejects non-SELECT; `DmlMutation` requires INSERT/UPDATE/DELETE; `SELECT INTO` is strictly forbidden).
  3. Anti-hardcoding check: extracts referenced tables (excluding CTE aliases), rejects queries referencing zero tables (e.g. `SELECT 1, 'hardcoded'`).
  4. Whitelists referenced tables against `problem.allowed_tables`.
  5. Bans dangerous administrative procedures (`xp_cmdshell`, `sp_configure`, `sp_oacreate`, `WAITFOR`, `pg_sleep`, `load_file`, `ATTACH`, `PRAGMA`).
- **`rewrite_statement_tables(stmt, mode, dialect, schema_namespace)`:**
  - `QueryOnly`: Qualifies table names with isolated schema: `[schema_namespace].[Table]` (MSSQL), `schema_namespace.table` (PG/MySQL), unchanged for SQLite.
  - `DmlMutation`: Rewrites target tables to `#Table` (MSSQL temp table convention), `sandbox_scratch.wXX_Table` (MySQL scratch table), or `temp_Table` (Postgres/SQLite).
- **`compute_ast_fingerprint(sql, dialect)`:** Normalizes tokens (strips literals to `?`, normalizes whitespace/keywords) and hashes AST with SIMD `xxHash3` for $O(1)$ plagiarism detection.

#### C. `crates/fulgor-judge` (Sandboxes & SIMD Verification)
- **SIMD Comparator (`diff.rs`):**
  - `FastRowBuffer`: Stack-allocated 64-byte aligned scratchpad (currently 128 bytes, needs expansion to 512 bytes).
  - `RowHasher`: Streaming xxHash3 register.
  - `FulgorGrandmasterFingerprint`: Accumulates 3 algebraic invariants over SplitMix64 pseudo-random bijection (`xor_sum`, `add_sum`, `sqr_sum`) across multiset rows. Provides $O(1)$ RAM, $O(N)$ single-pass equality verification. Benchmarked at **1,000,000 rows in 3.14 ms** via multi-core parallel Rayon.
  - `radix_sort_u64`: In-place 8-pass linear LSD radix sort for datasets under 10,000 rows.
  - `verify_hashes`: Compares actual rows against expected. Currently checks column count, names, row count, and multiset hashes.
- **Sandboxes (`sandbox/`):**
  - **`sqlite.rs` (Status: 100% COMPLETE):** Spawns sync SQLite on `tokio::task::spawn_blocking`. In-memory DB with DDL/seed setup. Registers `conn.authorizer` (denies ATTACH, DETACH, PRAGMA) and `conn.progress_handler` (atomic bool timeout check every 1,000 VDBE instructions, <1ms interrupt).
  - **`mssql.rs` (Status: OPERATIONAL, NEEDS TYPE HARDENING):** Validates schema identifier (`sj_<uuid>`). Connects via `tiberius` with required TLS. Executes inside dedicated `BEGIN TRANSACTION` $\rightarrow$ applies DDL and seed scripts $\rightarrow$ executes student `VerifiedSql` $\rightarrow$ collects column metadata and row cells $\rightarrow$ executes `ROLLBACK TRANSACTION`. Socket is dropped on timeout (closing the transaction).
  - **`postgres.rs` (Status: MISSING - CURRENTLY FALLS BACK TO SQLITE):** Needs dedicated wire runner using `tokio-postgres` and `deadpool-postgres`. Must create isolated schema `sj_<uuid>`, set `search_path`, execute DDL/seed, run student query, and rollback/drop schema. Must hook `CancelToken::cancel_query`.
  - **`mysql.rs` (Status: MISSING - CURRENTLY FALLS BACK TO SQLITE):** Needs dedicated wire runner using `mysql_async`. Must isolate execution, stream results, and hook supervisor `KILL QUERY <connection_id>`.
  - **`network.rs`:** Implements `check_mssql_connection(&connection_string)` (`SELECT 1` health probe) and `WireCancellationHandler`.

#### D. `backend/sqljudge-server` (Axum API & Queue Architecture)
- **Startup (`main.rs`):**
  - Validates `JWT_SECRET` (at least 32 bytes) and `INITIAL_ADMIN_PASSWORD` (at least 16 bytes) at boot.
  - Spawns background worker loop tasks (1 worker when `MSSQL_JUDGE_ENABLED=true`, 4 workers otherwise).
  - Listens on `0.0.0.0:8080`.
- **State & Queue (`state.rs`):**
  - Job queue: `flume::bounded::<SubmissionJob>(10_000)`.
  - SSE Event broadcaster: `tokio::sync::broadcast::channel::<SubmissionEvent>(10_000)`.
  - Global MSSQL Semaphore: `Arc<Semaphore>` (currently initialized with 1 permit).
  - In-memory entity stores: `Arc<RwLock<HashMap<...>>>` for `users`, `users_by_username`, `audit_logs`, `contests`, `contest_participants`, `contest_standings`, `problems`, `submissions`.
- **Rate Limiter (`security/rate_limit.rs`):**
  - Identity Token-Bucket: Max 1 submission per 5 seconds, burst capacity 2.
  - Subnet Leaky-Bucket: Normalizes IPv4 to `/24` and IPv6 to `/48`, capped at 60 requests/minute.
  - Concurrency Semaphore: Max 1 active in-flight submission in `Judging` state per user (returns `429 ACTIVE_JUDGING_IN_PROGRESS`).
- **Endpoints:**
  - `POST /api/v1/auth/register`, `POST /api/v1/auth/login`, `GET /api/v1/auth/me`.
  - `GET /api/v1/admin/users`, `PATCH /api/v1/admin/users/:id/role`, `GET /api/v1/admin/audit-logs`.
  - `POST /api/v1/admin/sandboxes` (health probe of MSSQL connection).
  - `POST /api/v1/admin/sandboxes/:slug/run` (admin-only internal dry run for MSSQL).
  - `GET /api/v1/problems`, `GET /api/v1/problems/:slug`, `POST /api/v1/problems/:slug/run` (public dry-run for non-MSSQL).
  - `POST /api/v1/submissions` (queues formal grading job), `GET /api/v1/submissions/:id/stream` (SSE stream).
  - `GET /api/v1/contests`, `POST /api/v1/contests/:slug/join`, `GET /api/v1/contests/:slug/problems`, `GET /api/v1/contests/:slug/standings` (with freeze masking).

#### E. `deploy/` Infrastructure Current Status
- `deploy/docker-compose.yml`:
  - `postgres`: PostgreSQL 16 Alpine (`localhost:5432`), healthy with `pg_isready`.
  - `mssql`: SQL Server 2022 Developer (`localhost:1433`), limits: 2.0 CPUs, 3072 MB RAM.
  - `mssql-init`: Runs `init-mssql.sql` (hardening) and `mssql/init-sandbox.sql` (creates `SQLJUDGE_SANDBOX` and `sqljudge_sandbox` user).
  - `server`: Axum server container on port 8080.
  - `frontend`: Next.js 15 container on port 3000.
  - **Deficit:** MySQL service is missing from Docker Compose.
- `deploy/.env.example`: Provides variables for JWT, admin credentials, Postgres, MSSQL SA & sandbox passwords, `FRONTEND_API_MODE`, and port mappings.

### 4.2. Implementation Status Scorecard

| Component / Feature | Current Implementation State | Blockers / Deficits |
|---|---|---|
| **SQLite 3 Sandbox** | **100% COMPLETE** (In-memory, progress timeout, authorizer) | None. |
| **MSSQL (T-SQL) Sandbox** | **85% OPERATIONAL** (Dedicated TLS session, transaction rollback, schema namespace) | Missing temporal types (`smalldatetime`, `date`), needs `SET DATEFORMAT dmy;`, 128B buffer causes overflow, naive `;` splitting breaks on scripts with `GO`. |
| **PostgreSQL Sandbox** | **0% IMPLEMENTED** (Code routes `Dialect::Postgres` directly to SQLite) | Needs native `tokio-postgres` runner with `CREATE SCHEMA sj_<uuid>`, `search_path`, and `CancelToken`. |
| **MySQL Sandbox** | **0% IMPLEMENTED** (Code routes `Dialect::Mysql` directly to SQLite) | Needs native `mysql_async` runner with worker scratch schema and `KILL QUERY` supervision. Missing MySQL in `docker-compose.yml`. |
| **Result Comparator** | **90% OPERATIONAL** (Radix sort + Fulgor Grandmaster SIMD accumulator) | Strict column name matching breaks queries with aliases or unnamed `COUNT(*)`; `FastRowBuffer` needs expansion to 512 bytes. |
| **Problem Datasets** | **30% STATIC** (Single hardcoded `Employees` table in `fixtures.rs`) | Needs dynamic multi-table environment loader matching `QLBH` and `QLGV`. |
| **Golden Hash Generation** | **0% MANUAL** (Hashes pre-written by hand) | Needs automated `solution.sql` runner to generate expected output. |

### Verified Benchmark Capabilities
The Fulgor Grandmaster multiset comparator benchmark (`benches/diff_bench.rs`) proves:
- **1,000,000 rows verified in 3.14 ms** via multi-core parallel Rayon accumulation.
- 597x faster than legacy heap-allocated hash maps.
- Zero memory allocation during result verification.

---

## 5. The Core Technical Deficits to Address

While the foundation is exceptionally fast, six architectural deficits currently block the transition to production-ready multi-problem grading:

### Deficit 1: Hardcoded Synthetic Dataset (`Employees`)
- **Current State:** [fixtures.rs](file:///G:/GIAHUY/sqljudge/backend/sqljudge-server/src/fixtures.rs) hardcodes a single table `CREATE TABLE [{namespace}].[Employees]` with Alice and Bob.
- **Requirement:** Dynamic dataset provisioning. Each problem must define its own schema, base public seed, and optional hidden test patches (e.g., `KHACHHANG`, `HOADON`, `SANPHAM` for QLBH; `HOCVIEN`, `GIAOVIEN`, `LOP` for QLGV).

### Deficit 2: Alignment with Remote Problem Bank Format (`origin/problems/tsql-format`)
- **Current State:** Datasets require manual pre-computed hash arrays.
- **Requirement:** Integrate with the standardized structure defined in [docs/dinh-dang-de.md](file:///G:/GIAHUY/sqljudge/docs/dinh-dang-de.md) and `problem-bank/`:
  - `environment.toml` (Environment metadata: `qlbh`, `qlgv`).
  - `schema.sql` (Tables + primary keys).
  - `data.sql` (Public base seed data).
  - `constraints.sql` (Foreign keys & check constraints).
  - `hidden/*.sql` (Hidden mutation patches: edge cases, NULL injection, boundary records).
  - `solution.sql` (Authoritative reference solution).
  - `problem.toml` (Problem constraints, scoring mode, time limit).

### Deficit 3: Dynamic Golden Hash Generation via Reference Solution Runner
- **Current State:** Expected hashes are manually constructed.
- **Requirement:** The engine must execute `solution.sql` inside the sandbox against the generated dataset prior to grading student submissions, automatically capturing:
  - `expected_columns`
  - `expected_row_count`
  - `expected_hashes` (or `expected_grandmaster_fingerprint`)
  - `expected_preview`

### Deficit 4: MSSQL Data Type & Wire Quirks
Testing against SQL Server 2022 revealed several engine-specific behaviors that must be handled:
1. **Date & Time Types:** `ColumnData::SmallDateTime`, `DateTime`, `DateTime2`, and `Date` in Tiberius must be formatted canonically into `YYYY-MM-DD` or `YYYY-MM-DD HH:MM:SS` (functions now provided in `fulgor_core::canonical`).
2. **Vietnamese Date Format:** University problems write dates as `'23/07/2006'`. Every MSSQL connection session must execute `SET DATEFORMAT dmy;` immediately upon connection.
3. **Hash Scratchpad Expansion:** The stack-allocated `FastRowBuffer` (128 bytes) caused `OutputLimitExceeded` on wider tables (e.g., `KHACHHANG`). It must be expanded to 512 bytes with graceful multi-chunk streaming.
4. **Column Matching Strategy:** Student queries like `SELECT COUNT(*) ...` produce unnamed columns or aliases (`MASP AS ma`). Result comparison must default to position-based matching (`ColumnNameMode::Ignore`), only checking names when `ColumnNameMode::Match` or `CaseSensitive` is explicitly requested.
5. **Multi-Batch `GO` Splitting:** Environment DDL/DML scripts contain `GO` separators. Splitting by `;` corrupts statements containing string literals with semicolons. The runner must split on `^\s*GO\s*$` boundaries.

### Deficit 5: Scalable Concurrency & Isolation
- **Current State:** A single global permit semaphore (`Semaphore::new(1)`) limits MSSQL execution to exactly 1 query system-wide.
- **Requirement:** Multi-worker concurrency pool (e.g., 4–8 concurrent workers) where each worker operates inside a cryptographically unique schema namespace (`sj_<uuid>`), completely isolated from parallel executions on the same database.

### Deficit 6: DML Mutation Grading
- **Current State:** DML mutations are tested by rewriting tables to `#TempTable`.
- **Requirement:** For curriculum DML problems, student statements (`INSERT`, `UPDATE`, `DELETE`) must execute inside an active transaction on the real schema tables, followed immediately by running the problem's `verification_query` (`check_query`), capturing its output, and rolling back the transaction.

---

## 6. Actionable Roadmap: The 3–4 Hour Rapid 4-Dialect Bedrock Sprint

Incoming agents and developers must execute the following time-boxed 4-phase sprint to establish the permanent 4-engine execution bedrock:

```mermaid
flowchart TD
    P1["Hour 1: Native Postgres & MySQL Wire Runners<br/>(tokio-postgres & mysql_async sandboxes + Docker Compose MySQL)"] --> P2["Hour 2: MSSQL Wire Hardening & Buffer Expansion<br/>(smalldatetime/date canonicalization, SET DATEFORMAT dmy, 512B buffer)"]
    P2 --> P3["Hour 3: Unified Engine Dispatch & Multi-Dialect Parity<br/>(Position-based column match, reference runner, multi-dialect matrix)"]
    P3 --> P4["Hour 4: Full Stack Docker Compose & Smoke Verification<br/>(Postgres + MSSQL + MySQL + Axum + Next.js end-to-end userflow)"]
```

### Phase-by-Phase Execution Plan (3–4 Hours Total)

#### Phase 1 (Hour 1): Native PostgreSQL & MySQL Sandbox Runners
- **PostgreSQL Sandbox (`crates/fulgor-judge/src/sandbox/postgres.rs`):**
  - Implement native wire runner using `tokio-postgres` and `deadpool-postgres`.
  - Enforce per-job schema isolation: `CREATE SCHEMA [sj_<uuid>]`, set `search_path`, apply DDL/seed.
  - Wire cancellation support via `CancelToken::cancel_query`.
  - Transaction rollback upon completion.
- **MySQL Sandbox (`crates/fulgor-judge/src/sandbox/mysql.rs`):**
  - Implement native wire runner using `mysql_async`.
  - Isolate via worker scratch schemas/databases or tables (`sandbox_scratch.wXX_table` to avoid MySQL Error 1137 temporary table reopening issues).
  - Supervision connection with `KILL QUERY <id>` timeout cancellation.
- **Infrastructure:**
  - Add `mysql` (MySQL 8.4 LTS) service to [deploy/docker-compose.yml](file:///G:/GIAHUY/sqljudge/deploy/docker-compose.yml) with healthcheck and isolated sandbox credentials.
  - Add `POSTGRES_SANDBOX_URL` and `MYSQL_SANDBOX_URL` to [deploy/.env.example](file:///G:/GIAHUY/sqljudge/deploy/.env.example).

#### Phase 2 (Hour 2): MSSQL Wire Hardening & Scratchpad Expansion
- **Temporal & Type Parity (`crates/fulgor-judge/src/sandbox/mssql.rs`):**
  - Read Tiberius `ColumnData::Date`, `DateTime`, `SmallDateTime`, and `Time`.
  - Canonicalize to standard `YYYY-MM-DD` and `YYYY-MM-DD HH:MM:SS` strings via `fulgor_core::canonical`.
  - Issue `SET DATEFORMAT dmy;` on session startup to prevent Vietnamese curriculum dates (`'23/07/2006'`) from failing.
- **Scratchpad Buffer Expansion (`crates/fulgor-judge/src/diff.rs`):**
  - Expand `FastRowBuffer` from 128 bytes to 512 bytes with streaming multi-chunk support for wide tables.
- **Batch Splitting:**
  - Split multi-statement DDL/seed scripts on regex `^\s*GO\s*$` lines rather than naive `;` splitting.

#### Phase 3 (Hour 3): Unified Sandbox Dispatch & Multi-Dialect Parity
- **Eliminate SQLite Fallbacks (`crates/fulgor-judge/src/sandbox/mod.rs`):**
  - Update `execute_sandbox` to dispatch `Dialect::Postgres` $\rightarrow$ `postgres::run_postgres_sandbox` and `Dialect::Mysql` $\rightarrow$ `mysql::run_mysql_sandbox`.
- **Column Matching Flexibility:**
  - Default result set comparison to position-based (`ColumnNameMode::Ignore`), permitting unnamed columns (`COUNT(*)`) and aliases.
  - Honor `ColumnNameMode::Match` and `CaseSensitive` only when explicitly specified by the problem.
- **Authoritative Reference Solution Runner:**
  - Support executing `solution.sql` across datasets to dynamically generate `ReferenceOutput` (golden hashes and preview) on demand.
- **Multi-Dialect Test Suite:**
  - Expand `tests/multi_dialect_matrix_tests.rs` with live execution testcases verifying that all 4 dialects pass identical problem logic.

#### Phase 4 (Hour 4): Full Stack Deployment & Real Userflow Smoke Test
- **Local Docker Compose Verification:**
  - Spin up all 4 services: Postgres + MSSQL 2022 + MySQL 8.4 + Axum API server.
- **Automated Verification Script (`scripts/smoke_test_e2e.ps1` or `.sh`):**
  - Register & login a test user (Argon2id + JWT).
  - Verify admin sandbox connection endpoint (`POST /api/v1/admin/sandboxes`).
  - Submit dry-run query (`POST /api/v1/problems/:slug/run`) in SQLite, Postgres, MySQL, and MSSQL.
  - Submit formal solution (`POST /api/v1/submissions`) and subscribe to SSE verdict stream (`GET /api/v1/submissions/:id/stream`).
  - Confirm terminal `Accepted` verdict and clean database teardown (zero leaking schemas or tables).
- **Production Readiness Check:**
  - Verify that switching environment variables to Render + Azure SQL Database works seamlessly with zero code modifications.

---

## 7. Required Deliverable 1: The Master `PLAN.md` Specification

When an agent is tasked to create or update **`PLAN.md`**, it must strictly adhere to the following structure and granular requirements:

### Structure of `PLAN.md`
1. **Executive Sprint Summary:** Scope (3–4 Hour 4-Dialect Bedrock), target commit hash, target branch (`feat/backend-dev`), and strict DoD (Definition of Done).
2. **Micro-Checkpoint Hierarchy:** Every phase (Hour 1 to Hour 4) must be subdivided into 3–5 **atomic micro-tasks** with interactive markdown status toggles:
   - `[ ]` Pending
   - `[-]` In Progress
   - `[x]` Completed & Verified
3. **Per-Task Specification Fields:** Every micro-task must document:
   - **Target File(s):** Exact file paths to create or modify.
   - **Input / Interface:** Function signatures, structs, or configurations being implemented.
   - **Failure Modes & Edge Cases:** What can go wrong (e.g., MySQL Error 1137, Tiberius timeout without Attention packet, date parsing ambiguity).
   - **Verification Command:** The exact deterministic command proving the task is complete.
4. **Dependency Graph:** Visual Mermaid diagram illustrating critical-path dependencies between tasks.
5. **Rollback & Contingency Plan:** Mitigation strategy if any database engine or wire connection fails.

---

## 8. Required Deliverable 2: The Technical `SPEC.md` Specification

When an agent is tasked to create or update **`SPEC.md`**, it must document the exact technical contracts down to the byte level:

### Structure of `SPEC.md`
1. **Dialect Wire Sandbox Protocols:**
   - **MSSQL (T-SQL):** Tiberius config (EncryptionLevel::Required), TLS handshake, `SET DATEFORMAT dmy;`, isolated schema creation (`CREATE SCHEMA [sj_<uuid>]`), batch splitting on `^\s*GO\s*$`, row streaming with 512-byte `FastRowBuffer`.
   - **PostgreSQL:** `tokio-postgres` connection, isolated schema (`CREATE SCHEMA sj_<uuid>`), search_path assignment, query execution within transaction, `CancelToken` query abortion on timeout.
   - **MySQL 8.4:** `mysql_async` pool, dedicated sandbox database or worker scratch schema (`sandbox_scratch.wXX_table`), `KILL QUERY <id>` via supervisor connection.
   - **SQLite 3:** In-process memory DB, VDBE `progress_handler` timeout (<1ms interrupt), authorizer denying `ATTACH`/`DETACH`/`PRAGMA`.
2. **Result Set Comparator & Canonicalization:**
   - Epsilon-quantized float-to-integer hashing parity (`canonicalize_f64`).
   - Fixed-length `CHAR(n)` space trimming (`canonicalize_str`).
   - ISO-8601 Date (`YYYY-MM-DD`) and Timestamp (`YYYY-MM-DD HH:MM:SS`) formatting.
   - Exact matching policy: `ColumnNameMode::Ignore` (default: position-based), `Match`, `CaseSensitive`.
   - Fulgor Grandmaster multiset invariants: SplitMix64 pseudo-random bijection feeding dual 128-bit modular ring sums (`xor_sum`, `add_sum`, `sqr_sum`).
3. **Machine-Readable API Error Contracts:**
   - Standardized JSON error response envelope: `{"error_code": "STRING", "message": "STRING", "details": ...}`.
   - Exhaustive error code registry: `AST_FIREWALL_VIOLATION`, `UNAUTHORIZED_TABLE_ACCESS`, `OUTPUT_LIMIT_EXCEEDED`, `EXECUTION_TIMEOUT`, `MSSQL_SANDBOX_BUSY`, `ACTIVE_JUDGING_IN_PROGRESS`, `RATE_LIMIT_EXCEEDED`.
4. **Environment Configuration Schema:** Complete table of all environment variables, default values, security constraints, and example values.

---

## 9. Multi-Agent Orchestrator Architecture & Collaboration Protocol

For complex, multi-agent workflows (e.g., using `run_workflow`, `swarm`, or multiple delegated subagents), agents must adhere to the **Orchestrator-Worker Protocol**:

```mermaid
flowchart TD
    ORCH["Master Orchestrator Agent<br/>(Owns PLAN.md, Worktree, Git Commits & Quality Gates)"]
    ORCH -->|"Dispatches Hour 1"| W1["Worker Agent 1: PG & MySQL Wire Runners<br/>(crates/fulgor-judge/src/sandbox/)"]
    ORCH -->|"Dispatches Hour 2"| W2["Worker Agent 2: MSSQL Wire & Buffer Hardening<br/>(crates/fulgor-judge/src/sandbox/mssql.rs & diff.rs)"]
    ORCH -->|"Dispatches Hour 3"| W3["Worker Agent 3: Dispatch & Reference Runner<br/>(sandbox/mod.rs & multi_dialect_matrix_tests.rs)"]
    ORCH -->|"Dispatches Hour 4"| W4["Worker Agent 4: Docker Compose & E2E Smoke<br/>(deploy/docker-compose.yml & smoke_test_e2e.ps1)"]
    W1 -->|"Reports Result & Code"| ORCH
    W2 -->|"Reports Result & Code"| ORCH
    W3 -->|"Reports Result & Code"| ORCH
    W4 -->|"Reports Result & Code"| ORCH
```

### Orchestrator Rules of Engagement
1. **Single Source of Truth:** Only the Orchestrator updates `PLAN.md` status checkboxes (`[ ]` $\rightarrow$ `[x]`). Workers report task completion with verification logs.
2. **Context Delivery:** The Orchestrator briefs workers using sections of this document. Workers operate strictly within their assigned crate/file boundaries.
3. **Atomic Commit Cadence:** After each phase is verified green by the quality gates, the Orchestrator creates an atomic Git commit with a standardized message (e.g., `feat(judge): implement native postgres and mysql wire runners`).
4. **Deadlock & Bottleneck Resolution:** If a worker stalls (e.g. driver connection timeout or compilation error), the Orchestrator intervenes, kills the stuck task, isolates the minimal reproducible testcase, and re-dispatches with targeted debugging guidance.

---

## 10. Exhaustive Code Quality Assurance Protocol (5-Tier Quality Gate)

Every code modification must pass the **5-Tier Quality Gate** before being committed or merged into `main`:

```mermaid
flowchart LR
    G1["Gate 1: Static Hygiene<br/>(cargo fmt)"] --> G2["Gate 2: Compiler & Linter<br/>(Strict Clippy Zero-Warnings)"]
    G2 --> G3["Gate 3: Unit & Property Tests<br/>(Core, AST, Judge Tests)"]
    G3 --> G4["Gate 4: Multi-Dialect Integration<br/>(Live Wire Sandbox Matrix)"]
    G4 --> G5["Gate 5: End-to-End Smoke Test<br/>(Docker Compose Userflow)"]
```

### Tier 1: Static Formatting & Style Hygiene
```bash
cargo fmt --all -- --check
```
- Zero formatting diffs allowed.

### Tier 2: Strict Clippy Linter Inspection
```bash
cargo clippy --workspace --all-targets -- -D warnings -D clippy::unwrap_used -D clippy::expect_used
```
- **Zero Warnings Tolerated:** All warnings treated as fatal errors (`-D warnings`).
- **Zero Unwraps / Expects:** Production code (`crates/`, `backend/`) must never invoke `.unwrap()` or `.expect()`.

### Tier 3: Unit, WASM & Domain Property Tests
```bash
# Workspace unit tests
cargo test --workspace --all-targets

# WebAssembly target compilation check
cargo check -p fulgor-wasm --target wasm32-unknown-unknown

# Frontend TypeScript check
cd frontend && npm run typecheck
```
- All tests must pass with 0 failures and 0 panics.

### Tier 4: Multi-Dialect Wire Sandbox Integration Matrix
```bash
cargo test -p fulgor-judge --test multi_dialect_matrix_tests
```
- Verifies that identical query problems executed across SQLite, PostgreSQL, MySQL, and MSSQL produce identical `Accepted` verdicts and canonical hashes.
- Verifies timeout cancellation terminates infinite loops and runaway CTEs within the configured `time_limit_ms`.

### Tier 5: Full Stack Docker Compose End-to-End Smoke Test
```bash
# 1. Start full Docker Compose stack
docker compose -f deploy/docker-compose.yml up -d --build

# 2. Execute automated E2E smoke test script
pwsh scripts/smoke_test_e2e.ps1
```
- Verifies:
  1. Postgres, MSSQL, and MySQL containers report `healthy`.
  2. Axum API server responds `OK` at `/health`.
  3. User registration and login return valid JWT claims.
  4. Query dry-run passes on all 4 database engines.
  5. Submission queue dispatches, evaluates, and streams terminal `Accepted` via SSE.
  6. Zero orphaned tables or schemas remain in any database sandbox after execution.

---

## 11. Final Handover Summary for Autonomous Execution

All necessary specifications are now codified:
- **Architecture, Types & Endpoints:** Exhaustively documented in **Section 4.1**.
- **Scorecard & Technical Gaps:** Documented in **Section 4.2 & 5**.
- **Execution Plan:** Time-boxed 3–4 hour sprint in **Section 6**.
- **Required Output Deliverables (`PLAN.md` & `SPEC.md`):** Specified in **Sections 7 & 8**.
- **Orchestrator Protocol:** Defined in **Section 9**.
- **Quality Gates:** 5-Tier verification protocol defined in **Section 10**.

Any agent receiving this document possesses 100% of the requisite domain knowledge to generate the formal `PLAN.md` and `SPEC.md` and execute the 3–4 hour bedrock sprint autonomously.

