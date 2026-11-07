//! # Fulgor Judge
//!
//! Multi-dialect asynchronous execution engine, lock-free sandbox isolation,
//! wire protocol drivers, and two-tier SIMD result set comparator for Fulgor.

pub mod diff;
pub mod sandbox;

pub use diff::{verify_hashes, RowHasher};
pub use sandbox::execute_sandbox;
pub use sandbox::network::WireCancellationHandler;
