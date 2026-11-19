# QUALITY_GATE.md — 5-Tier Code Quality & Verification Protocol

> **Platform:** SQL Judge & Fulgor Grading Engine  
> **Applicable Crates:** `crates/fulgor-*`, `compiler/fulgor-wasm`, `backend/sqljudge-server`  
> **Mandatory Standard:** Zero Warnings (`-D warnings`), Zero Panics / Unwraps (`-D clippy::unwrap_used -D clippy::expect_used`)

---

## 1. Overview of the 5-Tier Quality Pipeline

Every code modification must pass sequentially through all five tiers before being committed to `feat/backend-dev` or merged into `main`:

```mermaid
flowchart LR
    T1["Tier 1: Static Hygiene<br/>(cargo fmt check)"] --> T2["Tier 2: Linter Zero-Warnings<br/>(cargo clippy strict)"]
    T2 --> T3["Tier 3: Unit & Property Tests<br/>(cargo test & wasm check)"]
    T3 --> T4["Tier 4: Live Sandbox Matrix<br/>(4-Dialect wire integration)"]
    T4 --> T5["Tier 5: Full Stack E2E Smoke<br/>(Docker Compose userflow)"]
```

---

## 2. Tier-by-Tier Quality Gates

### Tier 1: Static Formatting & Clean Tree Check
- **Purpose:** Enforces universal Rust formatting and ensures no untracked artifacts or formatting diffs exist.
- **Command:**
  ```bash
  cargo fmt --all -- --check
  ```
- **Pass Criteria:** Exits with code `0`. Any formatting discrepancy fails the build immediately.

---

### Tier 2: Strict Clippy Linter Inspection
- **Purpose:** Enforces memory safety, zero-panics invariant, and clean ownership idioms.
- **Command:**
  ```bash
  cargo clippy --workspace --all-targets -- -D warnings -D clippy::unwrap_used -D clippy::expect_used
  ```
- **Pass Criteria:**
  - Zero warnings permitted (`-D warnings`).
  - Zero calls to `.unwrap()` or `.expect()` in non-test production code (`-D clippy::unwrap_used -D clippy::expect_used`).
  - All fallible operations must return explicit `Result<T, FulgorError>`.

---

### Tier 3: Unit, WASM & Frontend TypeScript Checks
- **Purpose:** Validates domain algorithms, mathematical canonicalization, AST firewall rules, and WebAssembly browser compilation.
- **Commands:**
  ```bash
  # 1. Run all workspace unit and integration tests
  cargo test --workspace --all-targets

  # 2. Verify WebAssembly compilation target for Monaco Editor Web Worker
  cargo check -p fulgor-wasm --target wasm32-unknown-unknown

  # 3. Verify Next.js 15 TypeScript strict compliance
  cd frontend && npm run typecheck
  ```
- **Pass Criteria:**
  - 100% of tests pass (0 failures, 0 panics).
  - WebAssembly compiles cleanly to `wasm32-unknown-unknown` without OS I/O dependencies.
  - TypeScript compiler exits 0 with zero type errors.

---

### Tier 4: Multi-Dialect Wire Sandbox Integration Matrix
- **Purpose:** Validates that identical problem logic executed across all 4 database engines produces identical `Accepted` verdicts and canonical hashes.
- **Command:**
  ```bash
  cargo test -p fulgor-judge --test multi_dialect_matrix_tests
  ```
- **Test Scenarios Included:**
  1. **MSSQL (T-SQL):** Pre-lexer strips `GO`, TLS connection handshakes, isolated schema `sj_<uuid>`, `SET DATEFORMAT dmy;` parses `'23/07/2006'`, wide rows fit in 512B buffer, transaction rolls back cleanly.
  2. **PostgreSQL:** Native `tokio-postgres` connection, isolated schema, `CancelToken` terminates runaway queries, case-sensitive strings match.
  3. **MySQL 8.4:** Worker scratch table prevents Error 1137 in self-joins, supervisor `KILL QUERY` aborts infinite loops, transaction rolls back cleanly.
  4. **SQLite 3:** In-process VDBE `progress_handler` cancels infinite recursive CTEs within `time_limit_ms`, custom authorizer denies `ATTACH DATABASE` and `PRAGMA`.

---

### Tier 5: Full Stack Docker Compose End-to-End Smoke Test
- **Purpose:** Verifies real-world deployability and userflows using the exact containerized topology.
- **Execution:**
  ```bash
  # 1. Spin up entire container stack
  docker compose -f deploy/docker-compose.yml up -d --build

  # 2. Execute automated PowerShell / Bash E2E smoke test
  pwsh scripts/smoke_test_e2e.ps1
  ```
- **Automated Validation Checklist:**
  - [x] Containers `postgres`, `mssql`, `mysql` report `healthy`.
  - [x] API server responds `OK` at `http://localhost:8080/health`.
  - [x] Admin login (`POST /api/v1/auth/login`) returns valid JWT token.
  - [x] Sandbox health check (`POST /api/v1/admin/sandboxes`) reports all connected engines.
  - [x] Query dry-run (`POST /api/v1/problems/:slug/run`) executes on SQLite, Postgres, MySQL, and MSSQL.
  - [x] Submission queue dispatches job, evaluates against sandbox, and streams terminal `Accepted` via SSE (`/api/v1/submissions/:id/stream`).
  - [x] Rate limiter throttles excessive submissions (`429 TOO_MANY_REQUESTS`).
  - [x] Database inspection confirms zero leaking schemas (`sj_*`) or orphaned tables.

---

## 3. Pre-Commit & Pre-Merge Gatekeeper Checklist

Before opening a PR or merging to `main`, copy and verify this checklist:

```markdown
### Pre-Commit Quality Gate Checklist
- [ ] Tier 1: `cargo fmt --all -- --check` passed cleanly.
- [ ] Tier 2: `cargo clippy --workspace --all-targets -- -D warnings -D clippy::unwrap_used -D clippy::expect_used` passed with 0 warnings.
- [ ] Tier 3: `cargo test --workspace --all-targets` passed with 0 failures.
- [ ] Tier 3b: `cargo check -p fulgor-wasm --target wasm32-unknown-unknown` compiled cleanly.
- [ ] Tier 3c: `cd frontend && npm run typecheck` passed with 0 errors.
- [ ] Tier 4: `cargo test -p fulgor-judge --test multi_dialect_matrix_tests` passed.
- [ ] Tier 5: Local Docker Compose smoke test passed with 0 schema leaks.
```
