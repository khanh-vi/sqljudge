//! Security, trusted-proxy IP parsing, anti-bot defense, and multi-tier rate limiting.

pub mod rate_limit;

pub use rate_limit::{extract_trusted_client_ip, RateLimitVerdict, RateLimiter};
