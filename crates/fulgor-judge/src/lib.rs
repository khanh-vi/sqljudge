//! # Fulgor Judge
//!
//! Multi-dialect asynchronous execution engine, lock-free sandbox isolation,
//! wire protocol drivers, and two-tier SIMD result set comparator for Fulgor.

pub mod diff;
pub mod reference;
pub mod sandbox;

pub use diff::{
    par_accumulate_grandmaster, radix_sort_u64, splitmix64, verify_hashes, FastRowBuffer,
    FulgorGrandmaster, FulgorGrandmasterFingerprint, RowHasher,
};
pub use reference::{generate_reference, RefKey};
pub use sandbox::network::{CancelHandle, WireCancellationHandler};
pub use sandbox::{
    execute_sandbox, run_mssql_sandbox_pooled, run_mysql_sandbox, run_postgres_sandbox,
    CollectedResult, DatasetScripts, Janitor, JanitorConfig, MssqlEndpoint, MssqlPool,
    MssqlPoolState, MySqlSandbox, Namespace, PgSandbox, SandboxEndpoints, TrustedScript,
};
