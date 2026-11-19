# ORCHESTRATOR.md — Multi-Agent Engineering Collaboration Protocol

> **System:** SQL Judge & Fulgor Grading Engine  
> **Role:** Master Orchestrator Agent Directive & Swarm Handbook  
> **Target Scope:** 3–4 Hour Rapid 4-Dialect Bedrock Sprint

---

## 1. Orchestration Philosophy & Single Source of Truth

When managing complex refactorings, multi-agent workflows, or delegated subagent execution, **The Master Orchestrator Agent** serves as the central control plane.

```mermaid
flowchart TD
    ORCH["Master Orchestrator Agent<br/>(Controls PLAN.md, Worktrees, Git Commits & Quality Gates)"]
    
    ORCH -->|"Dispatches Hour 1"| W1["Worker Agent 1: PG & MySQL Wire Runners<br/>(crates/fulgor-judge/src/sandbox/postgres.rs & mysql.rs)"]
    ORCH -->|"Dispatches Hour 2"| W2["Worker Agent 2: MSSQL Wire Hardening & Buffers<br/>(crates/fulgor-judge/src/sandbox/mssql.rs & diff.rs)"]
    ORCH -->|"Dispatches Hour 3"| W3["Worker Agent 3: Dispatch & Reference Runner<br/>(sandbox/mod.rs & multi_dialect_matrix_tests.rs)"]
    ORCH -->|"Dispatches Hour 4"| W4["Worker Agent 4: Docker Compose & E2E Smoke<br/>(deploy/docker-compose.yml & smoke_test_e2e.ps1)"]
    
    W1 -->|"Reports Verification & Code"| ORCH
    W2 -->|"Reports Verification & Code"| ORCH
    W3 -->|"Reports Verification & Code"| ORCH
    W4 -->|"Reports Verification & Code"| ORCH
```

### Core Invariants:
1. **Single Source of Truth:** Only the Master Orchestrator modifies status checkboxes in [PLAN.md](file:///G:/GIAHUY/sqljudge/PLAN.md) (`[ ]` $\rightarrow$ `[-]` $\rightarrow$ `[x]`). Workers must report raw test logs and verification outputs; they do not edit `PLAN.md` directly.
2. **Strict Crate Boundaries:** Each worker is confined to its assigned crate and file paths:
   - Worker 1: `crates/fulgor-judge/src/sandbox/postgres.rs`, `mysql.rs`, and `deploy/docker-compose.yml`.
   - Worker 2: `crates/fulgor-judge/src/sandbox/mssql.rs` and `crates/fulgor-judge/src/diff.rs`.
   - Worker 3: `crates/fulgor-judge/src/sandbox/mod.rs` and `crates/fulgor-judge/tests/`.
   - Worker 4: `deploy/` and `scripts/`.
3. **Full Output Enforcement (`skill://full-output-enforcement`):** Never emit skeleton code, truncated files, or `// TODO` mocks. Every file written must be 100% complete, runnable, and syntactically valid Rust or YAML.

---

## 2. Multi-Agent Work Breakdown & Dispatch Workflow

### Hour 1 Dispatch: Native PostgreSQL & MySQL Wire Runners
- **Agent Role:** Systems Backend Engineer (`senior-backend`, `rust-best-practices`).
- **Prompt Directive:**
  > Implement `crates/fulgor-judge/src/sandbox/postgres.rs` using `tokio-postgres` and `crates/fulgor-judge/src/sandbox/mysql.rs` using `mysql_async`. Both must run inside transactions with unique schema namespaces (`sj_<uuid>`), handle query cancellation (`CancelToken` and `KILL QUERY`), stream rows into `FastRowBuffer`, and rollback cleanly. Add the `mysql:8.4` service to `deploy/docker-compose.yml`.
- **Quality Gate:** Run `cargo check -p fulgor-judge` and verify zero compilation errors.

### Hour 2 Dispatch: MSSQL Wire Hardening & Scratchpad Expansion
- **Agent Role:** Driver & Database Systems Engineer (`rust-async-patterns`).
- **Prompt Directive:**
  > In `crates/fulgor-judge/src/sandbox/mssql.rs`, add handlers for `ColumnData::Date`, `DateTime`, `SmallDateTime`, and `Time` using `fulgor_core::canonical`. Prepend `SET DATEFORMAT dmy;` to connection initialization. Split multi-statement DDL/seed batches on standalone `^\s*GO\s*$` lines. In `crates/fulgor-judge/src/diff.rs`, expand `FastRowBuffer` to 512 bytes with 64-byte alignment.
- **Quality Gate:** Run `cargo test -p fulgor-judge --lib`.

### Hour 3 Dispatch: Unified Sandbox Dispatch & Parity Matrix
- **Agent Role:** Compiler & Grader Architect (`senior-architect`, `rust-testing`).
- **Prompt Directive:**
  > In `crates/fulgor-judge/src/sandbox/mod.rs`, eliminate the SQLite fallback in `execute_sandbox` by routing `Dialect::Postgres` and `Dialect::Mysql` to their native wire runners. In `crates/fulgor-judge/src/diff.rs`, update `verify_hashes` to honor `problem.effective_column_name_mode()` (defaulting to position-based `ColumnNameMode::Ignore`). Add `execute_reference_solution` to dynamically generate `ReferenceOutput` from `solution.sql`. Expand `tests/multi_dialect_matrix_tests.rs`.
- **Quality Gate:** Run `cargo test -p fulgor-judge --test multi_dialect_matrix_tests`.

### Hour 4 Dispatch: Full Stack Docker Compose & Smoke Verification
- **Agent Role:** DevOps & QA Engineer (`senior-qa`, `senior-backend`).
- **Prompt Directive:**
  > Validate the full Docker Compose stack (`deploy/docker-compose.yml`). Author `scripts/smoke_test_e2e.ps1` to automatically test registration, login, sandbox connectivity, dry-run across all 4 dialects, and formal submission with SSE stream completion.
- **Quality Gate:** Execute `scripts/smoke_test_e2e.ps1` and verify exit code 0.

---

## 3. Atomic Git Commit Protocol

The Orchestrator executes Git commits strictly after each phase passes its quality gate:

| Phase | Standardized Commit Message | Target Files |
|---|---|---|
| **Phase 1** | `feat(judge): implement native postgres and mysql wire runners` | `crates/fulgor-judge/src/sandbox/postgres.rs`, `mysql.rs`, `deploy/docker-compose.yml` |
| **Phase 2** | `fix(judge): harden mssql temporal types, set dateformat dmy, and expand row buffer` | `crates/fulgor-judge/src/sandbox/mssql.rs`, `crates/fulgor-judge/src/diff.rs` |
| **Phase 3** | `feat(judge): unify 4-dialect sandbox dispatch and position-based column comparator` | `crates/fulgor-judge/src/sandbox/mod.rs`, `crates/fulgor-judge/tests/` |
| **Phase 4** | `ci(deploy): add full stack docker compose stack and e2e smoke verification script` | `deploy/`, `scripts/smoke_test_e2e.ps1` |

---

## 4. Deadlock & Stalling Resolution Playbook

If a worker agent stalls, hangs, or encounters recurring compilation failures:
1. **Timeout Trigger:** If any subagent task runs without progress for > 5 minutes, the Orchestrator cancels it (`manage_task action: kill`).
2. **Minimal Reproduction:** Isolate the failing code into a single unit test under `tests/`.
3. **Dependency Diagnostics:** Run `cargo check --verbose` to identify underlying missing feature flags or type mismatches.
4. **Targeted Re-Dispatch:** Re-launch the worker with the isolated minimal testcase and explicit fix instructions.
