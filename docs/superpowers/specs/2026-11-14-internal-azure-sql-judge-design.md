# Internal Azure SQL Judging Design

## Status

Approved for implementation. Scope: internal trial only; no public T-SQL judging until sandbox isolation is reviewed.

## Context

SQL Judge runs its API on Render and its frontend on Vercel. Neon is available for application persistence, but the current API state and submission queue are in-process; this trial does not migrate application data to Neon. Azure SQL is solely the execution target for the internal MSSQL judging path. The existing Render `MSSQL_CONNECTION_STRING` probe validates TDS connectivity with `SELECT 1`; it does not execute submissions. `execute_sandbox` currently routes MSSQL to in-memory SQLite. The submission worker also hardcodes SQLite DDL, seed data, and expected output, and starts four in-process workers.

## Decision

Add an opt-in MSSQL executor in the existing Fulgor judge crate and use it only for explicitly enabled internal trials. Keep Vercel, Render, Neon, and Azure responsibilities separate: Vercel serves the UI; Render runs the API and in-process worker; Azure SQL executes T-SQL against a dedicated sandbox database; Neon remains out of this trial's execution path.

Use a dedicated empty Azure SQL database (for example, `SQL-JUDGE-SANDBOX`), never a production or application database. The Render secret `MSSQL_CONNECTION_STRING` points to that database. `MSSQL_JUDGE_ENABLED` defaults to false. With the flag enabled, MSSQL requests are restricted to admin accounts, and the Render deployment runs one instance with one judge worker. Non-MSSQL execution remains unchanged.

## Execution flow

1. An internal admin submits a T-SQL solution through the existing authenticated submission API.
2. API authentication, existing rate limits, and `verify_and_rewrite` validate the dialect and SQL. The worker verifies the query again before execution; only `VerifiedSql` reaches the executor.
3. The worker builds a dialect-correct T-SQL fixture rather than passing the current SQLite DDL/seed script to Azure SQL.
4. The MSSQL executor opens a TLS-required TDS connection using the dedicated database credential, applies a bounded connection/query timeout, initializes isolated fixture objects, executes the verified statement, reads rows through the existing result canonicalization/comparator, and returns the normal verification output.
5. Query-only mode uses a unique, generated schema namespace per job, then removes the schema in cleanup. DML mode uses the existing MSSQL `#temp_table` rewrite convention and closes its dedicated session after execution. Cleanup runs on success, SQL error, timeout, and cancellation. No user SQL runs against shared persistent fixture objects.
6. The worker publishes the final verdict through the existing SSE event channel and releases the per-user in-flight submission guard on every terminal path.

Dry-run MSSQL execution must also be internal-only. Expose it through an admin-guarded route rather than making the existing unauthenticated public dry-run endpoint execute against Azure. Other dialect dry-runs keep their existing behavior.

## Isolation and safety requirements

- Dedicated sandbox database with synthetic fixtures only; no production credentials, application tables, or real student data.
- Dedicated SQL principal scoped to the sandbox database. No server administrator credential in Render. Grant only the permissions required to create/drop per-job schemas and tables, read fixtures, and execute the test query.
- Generated schema identifiers must be server-generated, bounded, and validated; never derive SQL identifiers directly from user text.
- Preserve AST firewall and `VerifiedSql` execution invariant. Reject unsupported statement classes before Azure execution; do not allow multi-statement batches, cross-database references, schema changes outside the assigned namespace, or transaction-control commands.
- Enforce query timeout, maximum returned rows, and bounded worker concurrency with a shared single-permit semaphore covering both worker and admin dry-run requests. Use one non-pooled TDS connection per execution and drop the socket on timeout; never reuse the timed-out connection. Verify in the Azure smoke test that the server session terminates. Tiberius 0.12 exposes no public TDS Attention API, so this trial does not claim protocol-native Attention cancellation.
- Use a cleanup guard for schema/session cleanup. Log job ID, duration, and sanitized error category only; never log SQL credentials or query text.
- Keep the feature disabled if the connection string is absent or invalid; do not silently fall back to SQLite for an enabled MSSQL request. Return an explicit configuration/runtime error instead.

## Deployment flow

1. Create an empty dedicated Azure SQL sandbox database in the existing server or a separate server reserved for testing. Configure SQL authentication with a least-privileged database principal and TLS.
2. Add the Render outbound IP range to the Azure SQL firewall. Store `JWT_SECRET` (random, at least 32 bytes), `INITIAL_ADMIN_PASSWORD` (at least 16 bytes), and `MSSQL_CONNECTION_STRING` as Render secrets. Keep `MSSQL_JUDGE_ENABLED=false` during auth/bootstrap validation.
3. Deploy the API on Render with one instance and one judge worker. The production binary must refuse startup if either auth secret is missing or too short; the initial `admin` account uses `INITIAL_ADMIN_PASSWORD`, and production demo accounts have no fixed password.
4. Enable the flag and verify an admin-only MSSQL dry-run plus a full queued submission. Confirm no test objects remain after success, SQL error, and timeout.
5. Keep public T-SQL submissions disabled. Turn off the flag immediately if cleanup, cancellation, or isolation checks fail.

## Verification and acceptance

- Unit tests prove the dialect dispatch, generated schema naming constraints, and disabled/configuration error behavior.
- Integration tests against an opt-in Azure SQL test database prove fixture setup, a correct T-SQL result, a wrong result, runtime error mapping, timeout cancellation, and cleanup after each terminal outcome. These tests must not run in ordinary CI without explicit test credentials.
- Render smoke test proves a full admin-authenticated submission goes through AST verification, the MSSQL executor, comparator, and SSE terminal verdict; a non-admin MSSQL request is rejected; non-MSSQL behavior is unchanged.
- Proposed internal-trial target: p95 under 5 seconds for the small fixture, excluding cold start. This is a test target, not a production SLO. No production availability SLO is established. Trial data is synthetic and reproducible (RPO 0 for retained state); recovery target is 30 minutes by disabling the feature flag, restoring the sandbox database, and redeploying the last known-good Render version.

## Out of scope

- Neon-backed persistence migration or durable distributed submission queue.
- Public or contest T-SQL judging.
- Multi-tenant production sandboxing, horizontal judge scaling, or production SLO commitments.
- Vercel/frontend changes beyond using the existing API contract for admin testing.
