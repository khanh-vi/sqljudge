//! # Fulgor Judge
//!
//! Multi-dialect asynchronous execution engine, lock-free sandbox isolation,
//! wire protocol drivers, and two-tier SIMD result set comparator for Fulgor.

pub mod diff;
pub mod sandbox;

pub use diff::{
    par_accumulate_grandmaster, radix_sort_u64, splitmix64, verify_hashes, FastRowBuffer,
    FulgorGrandmaster, FulgorGrandmasterFingerprint, RowHasher,
};
pub use sandbox::network::WireCancellationHandler;
pub use sandbox::{
    execute_sandbox, run_mysql_sandbox, run_postgres_sandbox, CollectedResult, DatasetScripts,
    DefaultSandboxExecutor, Janitor, JanitorConfig, MySqlSandbox, Namespace, PgSandbox,
    SandboxExecutor, TrustedScript,
};
