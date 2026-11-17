# SQL Judge

![CI](https://github.com/khanh-vi/sqljudge/actions/workflows/ci.yml/badge.svg)
![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)
![Rust 1.75+](https://img.shields.io/badge/rust-1.75%2B-orange.svg)

**SQL Judge** is an open-source, high-concurrency online SQL examination, classroom assignment, and competitive programming platform.

Its core grading engine and compiler is **Fulgor (輝煌)** — an ultra-high-throughput, sub-millisecond SQL compiler and judging core featuring native, bare-metal execution on **Microsoft SQL Server (T-SQL)**, **PostgreSQL (PL/pgSQL)**, **MySQL**, and in-process **SQLite**, built 100% in pure asynchronous Rust with zero-allocation result streaming.

---

## 1. Monorepo Directory Architecture

The repository is organized into clean, production-standard tiers:

```text
sqljudge/
├── compiler/                    # FULGOR COMPILER & JUDGE CORE
│   ├── fulgor-core/             # Domain primitives, Dialects, Verdicts, Canonicalization
│   ├── fulgor-ast/              # AST parsing, T-SQL pre-lexer, Semantic firewall, Table rewriter
│   ├── fulgor-wasm/             # WebAssembly compiler target for in-browser client checking
│   └── fulgor-judge/            # Multi-dialect execution engine & Two-Tier SIMD xxHash3 comparator
├── backend/                     # PRODUCTION BACKEND & WEB API
│   ├── fulgor-server/           # Axum HTTP/3 REST API, MPMC Flume queue, SSE broadcaster
│   └── tests/                   # End-to-end integration tests for server endpoints
├── frontend/                    # WEB CLIENT APPLICATION
│   ├── package.json             # Next.js 15 + React 19 + TypeScript + Monaco Editor + WASM
│   └── README.md                # Web client architecture & Monaco worker integration guide
├── migrations/                  # DATABASE SCHEMA & MIGRATIONS
│   └── fulgor_genesis.sql       # PostgreSQL 16 Genesis Schema
├── deploy/                      # DEPLOYMENT & SANDBOX HARDENING
│   ├── docker-compose.yml       # Local stack: UI, API, SQL Server, Postgres
│   └── init-mssql.sql           # MSSQL attack-surface reduction script
└── legacy/                      # ARCHIVED PROTOTYPE (V1)
    └── django/                  # Historical Python/Django prototype preserved for reference
```

## 2. Compiler Benchmark Results: 1,000,000 Rows Evaluation

We conducted an exhaustive performance benchmark evaluating **1,000,000 rows** across 5 optimization tiers:

```text
================================================================================
   FULGOR GRANDMASTER BENCHMARK (DATASET: 1,000,000 ROWS)
================================================================================

[1] Running Approach A: Legacy Object Allocation (Heap Maps & Strings)...
    -> Time taken: 526.28ms (High GC / Allocation Pressure)

[2] Running Approach B: Fulgor Standard (Streaming RowHasher + Quicksort)...
    -> Time taken: 45.55ms (Zero GC, Hardware Accelerated)

[3] Running Approach C: Fulgor Ultra (One-shot SIMD + Linear Radix Sort)...
    -> Time taken: 30.12ms (O(N) Radix Sorting)

[4] Running Approach D: Fulgor Grandmaster (Ultimate Algorithm)...
    -> Time taken: 18.53ms (Ultimate Algorithm, Zero Sort, O(1) RAM)

[5] Running Approach E: Fulgor Grandmaster Parallel (Multi-Core Rayon)...
    -> Time taken: 997.80µs (Sub-Millisecond Parallel Evaluation)

--------------------------------------------------------------------------------
   BENCHMARK SUMMARY FOR 1,000,000 ROWS
--------------------------------------------------------------------------------
   [A] Legacy Heap Allocation   : 526.28ms
   [B] Fulgor Standard (SIMD)   : 45.55ms (11.55x faster than A)
   [C] Fulgor Ultra (Radix)     : 30.12ms (17.47x faster than A)
   [D] Fulgor Grandmaster (Single)   : 18.53ms (28.41x vs Legacy, O(1) RAM)
   [E] Fulgor Grandmaster (Multi-Core): 997.80µs (527.44x vs Legacy, Extreme Parallel)
================================================================================
```

---

## 3. Quickstart &amp; Verification Pipeline

### Run everything locally with Docker

```bash
cp deploy/.env.example deploy/.env   # then change every password
docker compose -f deploy/docker-compose.yml up --build
```

This starts the web UI (<http://localhost:3000>), the API (<http://localhost:8080>), SQL Server 2022 for T-SQL judging, and Postgres. Full guide (Vietnamese): [docs/chay-tren-may.md](docs/chay-tren-may.md).

### Run Full QA/QC Verification Suite

```bash
# 1. Check code formatting
cargo fmt --all -- --check

# 2. Strict static analysis (deny all warnings & unwrap in production code)
cargo clippy --workspace --all-targets -- -D warnings

# 3. Execute all 40 unit and integration tests across 15 suites
cargo test --workspace

# 4. Verify WebAssembly compilation target
cargo check -p fulgor-wasm --target wasm32-unknown-unknown

# 5. Run the 1,000,000 rows A/B performance benchmark
cargo test -p fulgor-judge --bench diff_bench --release -- --nocapture
```

### Start the Fulgor API Server

```powershell
$env:JWT_SECRET = "<random-secret-at-least-32-bytes>"
$env:INITIAL_ADMIN_PASSWORD = "<unique-password-at-least-16-bytes>"
cargo run -p sqljudge-server
# API listening on http://0.0.0.0:8080
```

## 4. Internal Azure SQL Judging Trial

The internal trial keeps services separate: Vercel hosts the UI, Render runs the API and a single in-process judge worker, Azure SQL executes T-SQL against a dedicated empty sandbox database, and Neon is not part of the execution path. Do not use an application or production database.

### Configure Azure and Render

1. Create a dedicated database such as `SQL-JUDGE-SANDBOX` on the Azure SQL server. Use synthetic test data only.
2. Create a dedicated SQL database principal for the sandbox. Grant only the database permissions needed to create the per-submission schema and its fixture tables. Do not put a server administrator credential in Render.
3. Add the Render service's outbound IP ranges to the Azure SQL server firewall.
4. In Render, set `JWT_SECRET` to a randomly generated value of at least 32 bytes and `INITIAL_ADMIN_PASSWORD` to a unique password of at least 16 bytes. The initial administrator username is `admin`; demo accounts do not use a fixed production password.
5. Set `MSSQL_CONNECTION_STRING` as a secret environment variable. Keep `MSSQL_JUDGE_ENABLED=false` until the deployment starts with the new auth secrets and the Azure connectivity check succeeds.
6. Run one Render instance. The server automatically limits judge workers to one while `MSSQL_JUDGE_ENABLED=true`.

`INITIAL_ADMIN_PASSWORD` is for the SQL Judge `admin` account. The Azure SQL user and password are separate and belong only in `MSSQL_CONNECTION_STRING`.

Example connection string format (enter the real password only in Render):

```text
server=tcp:<server>.database.windows.net,1433;database=SQL-JUDGE-SANDBOX;user id=<sandbox-login>;password=<secret>;encrypt=true;trust server certificate=false;
```

### Verify the internal route

Get an admin JWT by logging in with the configured initial admin password:

```powershell
$login = Invoke-RestMethod -Method Post `
  -Uri "https://sqljudge.onrender.com/api/v1/auth/login" `
  -ContentType "application/json" `
  -Body (@{ username = "admin"; password = "<INITIAL_ADMIN_PASSWORD>" } | ConvertTo-Json)

if ($login.user.role -ne "admin") { throw "This account is not an admin." }
$token = $login.token
```

Keep `$token` private. Check Azure connectivity:

```powershell
Invoke-RestMethod -Method Post `
  -Uri "https://sqljudge.onrender.com/api/v1/admin/sandboxes" `
  -Headers @{ Authorization = "Bearer $token" }
```

The connectivity check uses `SELECT 1`; it does not prove query grading. Then try a real T-SQL query:

```powershell
$body = @{ dialect = "mssql"; source_code = "SELECT id, name, Department FROM Employees WHERE Department = N'Engineering';" } | ConvertTo-Json -Compress
Invoke-RestMethod -Method Post `
  -Uri "https://sqljudge.onrender.com/api/v1/admin/sandboxes/engineering-staff-roster/run" `
  -Headers @{ Authorization = "Bearer $token" } `
  -ContentType "application/json" `
  -Body $body
```

The sample query should return `Accepted`. The public `/api/v1/problems/:slug/run` route rejects MSSQL, and formal T-SQL submissions require an admin token while the feature flag is enabled. A timeout drops the dedicated TDS connection; this Tiberius version does not expose a public TDS Attention API.

Only one Azure SQL execution is allowed per Render process. Admin dry-run requests receive `429 MSSQL_SANDBOX_BUSY` while the worker or another dry-run holds the slot. Keep the Render service at one instance during this internal trial.

An opt-in Azure integration smoke test is available with `MSSQL_TEST_CONNECTION_STRING`:

```bash
cargo test -p fulgor-judge --test mssql_azure -- --ignored
```

Do not enable public T-SQL submissions until timeout-session termination and sandbox isolation have been verified against Azure SQL.