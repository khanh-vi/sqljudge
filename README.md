# SQL Judge — Powered by Fulgor (輝煌) Compiler Engine

[![CI](https://github.com/khanh-vi/sqljudge/actions/workflows/ci.yml/badge.svg)](https://github.com/khanh-vi/sqljudge/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE)
[![Rust 1.75+](https://img.shields.io/badge/rust-1.75%2B-orange.svg)](https://www.rust-lang.org)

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
│   ├── package.json             # Vue 3 + TypeScript + Monaco Editor + WASM
│   └── README.md                # Web client architecture & Monaco worker integration guide
├── migrations/                  # DATABASE SCHEMA & MIGRATIONS
│   └── fulgor_genesis.sql       # PostgreSQL 16 Genesis Schema
├── deploy/                      # DEPLOYMENT & SANDBOX HARDENING
│   ├── docker-compose.yml       # Production network isolation & resource quotas
│   └── init-mssql.sql           # MSSQL attack-surface reduction script
└── legacy/                      # ARCHIVED PROTOTYPE (V1)
    └── django/                  # Historical Python/Django prototype preserved for reference
```

### Detailed Subsystem Breakdown

#### 1. `compiler/` — The Pure Rust Judging Engine
- **`compiler/fulgor-core`**:
  - Defines the core domain primitives (`ProblemSpec`, `DatasetSpec`, `VerificationOutput`).
  - Houses the canonical enums: `Dialect` (`Mssql`, `Postgres`, `Mysql`, `Sqlite`), `Verdict` (`Accepted`, `WrongAnswer`, `TimeLimitExceeded`, `MemoryLimitExceeded`, etc.), and `ProblemMode` (`QueryOnly`, `DmlMutation`).
  - Implements bit-level canonicalization utilities (`canonicalize_i128`, `canonicalize_f64`, `canonicalize_str`) for Unified Numeric Hashing.
- **`compiler/fulgor-ast`**:
  - Implements sub-25 microsecond SQL parsing and validation using `sqlparser-rs` within `bumpalo` arena memory.
  - Strips T-SQL `GO` batch separator commands via a specialized pre-lexer.
  - Enforces the semantic firewall (single-statement invariant, anti-hardcoding checks, banned procedures such as `xp_cmdshell` and `WAITFOR`).
  - Rewrites table identifiers to dataset schemas (`[ds_namespace].[Table]`) or session-isolated temporary tables (`#TempTable` for MSSQL DML).
  - Sole constructor of the type-safe `VerifiedSql` newtype.
- **`compiler/fulgor-wasm`**:
  - Compiles the AST validation engine to `wasm32-unknown-unknown` using `wasm-bindgen`.
  - Runs directly inside the web browser / Monaco Editor Web Worker to catch syntax errors and block forbidden commands in under 0.5ms before hitting the network.
- **`compiler/fulgor-judge`**:
  - Implements the Two-Tier SIMD `xxHash3` streaming row comparator.
  - Executes in-process in-memory SQLite sandboxes on dedicated blocking threads (`tokio::task::spawn_blocking`) with security authorizer callbacks and VDBE interrupt handlers.
  - Manages network wire protocol drivers and query cancellation handlers (TDS Attention packet `0x06` for MSSQL, `CancelToken` for PostgreSQL, `KILL QUERY` for MySQL).
  - Allocates worker-prefixed scratch tables (`sandbox_scratch.wXX_Table`) for MySQL DML mutations to prevent Error 1137.

#### 2. `backend/` — API & Dispatch Tier
- **`backend/fulgor-server`**:
  - Built with `Axum` and high-performance `mimalloc` global allocator.
  - Provides REST endpoints (`POST /api/v1/submissions`) and Server-Sent Events (`GET /api/v1/submissions/:id/stream`) for real-time progress and visual diff tables.
  - Buffers incoming submissions into an in-memory `flume::bounded` MPMC queue dispatched across worker tasks.

#### 3. `frontend/` — Client Tier
- Modern Single Page Application built on Vue 3, TypeScript, and Vite.
- Integrates the Monaco Editor with client-side WebAssembly verification compiled from `compiler/fulgor-wasm`.

#### 4. `deploy/` — Hardened Sandbox Infrastructure
- `docker-compose.yml`: Encapsulates database engines in an internal Docker bridge (`network_mode: internal`) with zero outbound Internet route to prevent data exfiltration.
- `init-mssql.sql`: Automatically disables `xp_cmdshell`, OLE automation, ad-hoc distributed queries, and external language runtimes on SQL Server startup.

---

## 2. Benchmark Results: 1,000,000 Rows Evaluation

We conducted an exhaustive A/B performance benchmark evaluating **1,000,000 rows** comparing traditional heap object allocation (typical of Java, Python, and legacy OJ engines) against Fulgor's Zero-Allocation SIMD `xxHash3` Streaming engine:

```text
================================================================================
   FULGOR A/B PERFORMANCE BENCHMARK (DATASET: 1,000,000 ROWS)
================================================================================

[1] Running Approach A: Legacy Object Allocation (Heap Maps & Strings)...
    -> Time taken: 562.10ms (High GC/Allocation Pressure)

[2] Running Approach B: Fulgor Zero-Alloc SIMD xxHash3 Streaming...
    -> Time taken: 49.90ms (Zero GC, Hardware Accelerated)

--------------------------------------------------------------------------------
   A/B BENCHMARK SUMMARY FOR 1,000,000 ROWS
--------------------------------------------------------------------------------
   Legacy Heap Allocation : 562.10ms
   Fulgor SIMD Streaming  : 49.90ms
   Calculated Speedup     : 11.26x FASTER
   Target SLO Status      : PASSED (< 50ms)
================================================================================
```

### Performance Comparison Matrix

| Evaluation Method | 50,000 Rows | 1,000,000 Rows | Heap Allocations per Row | Memory / GC Overhead |
| :--- | :--- | :--- | :--- | :--- |
| **Legacy Object Allocation** | 29.29 ms | 562.10 ms | Multiple (`HashMap`, `String` heap allocations) | High GC pauses, heavy memory bloat |
| **Fulgor SIMD xxHash3 Streaming** | **2.22 ms** | **49.90 ms** | **0 (Zero heap allocations)** | **Zero GC pressure, constant memory** |
| **Speedup Ratio** | **13.18x Faster** | **11.26x Faster** | **$O(1)$ memory vs $O(N)$ heap objects** | **PASSED (< 50ms SLO)** |

---

## 3. Quickstart & Verification Pipeline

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
```bash
cargo run -p fulgor-server
# API listening on http://0.0.0.0:8080
```
