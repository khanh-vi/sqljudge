//! Background warm-up and optional keep-alive for Neon PostgreSQL and Azure SQL.
//!
//! Wakes paused serverless databases right after the server boots so the first
//! student request does not pay a cold-start penalty. Warm-up tasks run in the
//! background and never delay HTTP binding or crash server startup.

use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use fulgor_judge::sandbox::network::check_mssql_connection;
use serde::Serialize;
use tokio::task::JoinHandle;
use tracing::{info, warn};

use crate::db::Database;

const DEFAULT_MAX_ATTEMPTS: u32 = 8;
const DEFAULT_RETRY_BASE_SECS: u64 = 5;
const MAX_RETRY_DELAY_SECS: u64 = 30;
const DEFAULT_NEON_PREWARM: usize = 2;

/// Lifecycle state of a single warm-up target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TargetStatus {
    Disabled,
    Cold,
    Warming,
    Warm,
    Failed,
}

/// Public snapshot of a warm-up target exposed on `GET /ready`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TargetSnapshot {
    pub state: TargetStatus,
    pub last_ok_secs_ago: Option<u64>,
}

/// Thread-safe state tracker for one warm-up target.
#[derive(Debug)]
pub struct TargetTracker {
    inner: RwLock<(TargetStatus, Option<Instant>)>,
}

impl TargetTracker {
    /// Creates a new tracker initialized to `initial`.
    #[must_use]
    pub fn new(initial: TargetStatus) -> Self {
        Self {
            inner: RwLock::new((initial, None)),
        }
    }

    /// Updates the current status without modifying the last-ok timestamp.
    pub fn set_status(&self, status: TargetStatus) {
        let mut guard = self.inner.write().unwrap_or_else(|p| p.into_inner());
        guard.0 = status;
    }

    /// Marks the target as `Warm` and records the current timestamp.
    pub fn mark_warm(&self) {
        let mut guard = self.inner.write().unwrap_or_else(|p| p.into_inner());
        guard.0 = TargetStatus::Warm;
        guard.1 = Some(Instant::now());
    }

    /// Returns a serializable snapshot of the target's state.
    #[must_use]
    pub fn snapshot(&self) -> TargetSnapshot {
        let guard = self.inner.read().unwrap_or_else(|p| p.into_inner());
        TargetSnapshot {
            state: guard.0,
            last_ok_secs_ago: guard.1.map(|ts| ts.elapsed().as_secs()),
        }
    }

    /// Returns `true` when this target does not block readiness (`Warm` or `Disabled`).
    #[must_use]
    pub fn is_ready(&self) -> bool {
        let guard = self.inner.read().unwrap_or_else(|p| p.into_inner());
        matches!(guard.0, TargetStatus::Warm | TargetStatus::Disabled)
    }
}

/// Shared warm-up state for both Neon PostgreSQL and Azure SQL.
#[derive(Debug, Clone)]
pub struct WarmupState {
    pub neon: Arc<TargetTracker>,
    pub azure: Arc<TargetTracker>,
}

impl WarmupState {
    /// Initializes trackers according to which backends are configured.
    #[must_use]
    pub fn new(neon_enabled: bool, azure_enabled: bool) -> Self {
        let neon_init = if neon_enabled {
            TargetStatus::Cold
        } else {
            TargetStatus::Disabled
        };
        let azure_init = if azure_enabled {
            TargetStatus::Cold
        } else {
            TargetStatus::Disabled
        };
        Self {
            neon: Arc::new(TargetTracker::new(neon_init)),
            azure: Arc::new(TargetTracker::new(azure_init)),
        }
    }

    /// Returns `true` when all enabled databases are warm.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.neon.is_ready() && self.azure.is_ready()
    }
}

/// Azure SQL warm-up configuration, resolved from environment variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarmupConfig {
    /// Connection string of the Azure SQL sandbox.
    pub connection_string: String,
    /// Maximum number of wake-up attempts before giving up.
    pub max_attempts: u32,
    /// Base delay between attempts; grows linearly up to `MAX_RETRY_DELAY_SECS`.
    pub retry_base: Duration,
    /// Interval of the keep-alive ping; `None` disables the keep-alive loop.
    pub keepalive: Option<Duration>,
}

impl WarmupConfig {
    /// Builds a configuration from the environment.
    ///
    /// Returns `None` when MSSQL judging is disabled or no connection string is set.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        if !crate::mssql_judge_enabled() {
            return None;
        }
        let connection_string = std::env::var("MSSQL_CONNECTION_STRING").ok()?;
        if connection_string.trim().is_empty() {
            return None;
        }
        Some(Self::from_parts(
            connection_string,
            std::env::var("MSSQL_WARMUP_MAX_ATTEMPTS").ok().as_deref(),
            std::env::var("MSSQL_WARMUP_RETRY_SECS").ok().as_deref(),
            std::env::var("MSSQL_KEEPALIVE_SECS").ok().as_deref(),
        ))
    }

    /// Pure constructor used by `from_env` and unit tests.
    #[must_use]
    pub fn from_parts(
        connection_string: String,
        max_attempts: Option<&str>,
        retry_secs: Option<&str>,
        keepalive_secs: Option<&str>,
    ) -> Self {
        let max_attempts = max_attempts
            .and_then(|v| v.trim().parse::<u32>().ok())
            .unwrap_or(DEFAULT_MAX_ATTEMPTS)
            .clamp(1, 30);
        let retry_secs = retry_secs
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(DEFAULT_RETRY_BASE_SECS)
            .clamp(1, MAX_RETRY_DELAY_SECS);
        let keepalive = parse_keepalive(keepalive_secs);
        Self {
            connection_string,
            max_attempts,
            retry_base: Duration::from_secs(retry_secs),
            keepalive,
        }
    }

    /// Delay to wait after the given failed attempt (1-based).
    #[must_use]
    pub fn retry_delay(&self, attempt: u32) -> Duration {
        let delay = self.retry_base.saturating_mul(attempt.max(1));
        delay.min(Duration::from_secs(MAX_RETRY_DELAY_SECS))
    }
}

/// Neon PostgreSQL warm-up configuration, resolved from environment variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeonWarmupConfig {
    /// Number of pool connections to pre-open during warm-up.
    pub prewarm_conns: usize,
    /// Maximum number of wake-up attempts before giving up.
    pub max_attempts: u32,
    /// Base delay between attempts; grows linearly up to `MAX_RETRY_DELAY_SECS`.
    pub retry_base: Duration,
    /// Interval of the keep-alive ping; `None` disables the keep-alive loop.
    pub keepalive: Option<Duration>,
}

impl NeonWarmupConfig {
    /// Builds a configuration from the environment.
    #[must_use]
    pub fn from_env() -> Self {
        Self::from_parts(
            std::env::var("NEON_POOL_PREWARM").ok().as_deref(),
            std::env::var("MSSQL_WARMUP_MAX_ATTEMPTS").ok().as_deref(),
            std::env::var("MSSQL_WARMUP_RETRY_SECS").ok().as_deref(),
            std::env::var("NEON_KEEPALIVE_SECS").ok().as_deref(),
        )
    }

    /// Pure constructor used by `from_env` and unit tests.
    #[must_use]
    pub fn from_parts(
        prewarm_raw: Option<&str>,
        max_attempts: Option<&str>,
        retry_secs: Option<&str>,
        keepalive_secs: Option<&str>,
    ) -> Self {
        let prewarm_conns = prewarm_raw
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(DEFAULT_NEON_PREWARM)
            .clamp(0, 64);
        let max_attempts = max_attempts
            .and_then(|v| v.trim().parse::<u32>().ok())
            .unwrap_or(DEFAULT_MAX_ATTEMPTS)
            .clamp(1, 30);
        let retry_secs = retry_secs
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(DEFAULT_RETRY_BASE_SECS)
            .clamp(1, MAX_RETRY_DELAY_SECS);
        let keepalive = parse_keepalive(keepalive_secs);
        Self {
            prewarm_conns,
            max_attempts,
            retry_base: Duration::from_secs(retry_secs),
            keepalive,
        }
    }

    /// Delay to wait after the given failed attempt (1-based).
    #[must_use]
    pub fn retry_delay(&self, attempt: u32) -> Duration {
        let delay = self.retry_base.saturating_mul(attempt.max(1));
        delay.min(Duration::from_secs(MAX_RETRY_DELAY_SECS))
    }
}

fn parse_keepalive(raw: Option<&str>) -> Option<Duration> {
    raw.and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|secs| *secs > 0)
        .map(|secs| Duration::from_secs(secs.clamp(30, 3_600)))
}

/// Wakes Azure SQL, retrying with a growing delay. Returns `true` once a probe succeeds.
pub async fn wake_database(config: &WarmupConfig) -> bool {
    for attempt in 1..=config.max_attempts {
        let started = Instant::now();
        match check_mssql_connection(&config.connection_string).await {
            Ok(()) => {
                info!(
                    "Azure SQL warm-up succeeded on attempt {attempt} in {} ms.",
                    started.elapsed().as_millis()
                );
                return true;
            }
            Err(error) => {
                warn!(
                    "Azure SQL warm-up attempt {attempt}/{} failed after {} ms: {error}",
                    config.max_attempts,
                    started.elapsed().as_millis()
                );
                if attempt < config.max_attempts {
                    tokio::time::sleep(config.retry_delay(attempt)).await;
                }
            }
        }
    }
    warn!("Azure SQL warm-up gave up; the first MSSQL request may be slow.");
    false
}

/// Wakes Neon PostgreSQL and pre-fills its connection pool. Returns `true` on success.
pub async fn wake_neon(db: &Database, config: &NeonWarmupConfig) -> bool {
    for attempt in 1..=config.max_attempts {
        let started = Instant::now();
        match db.ping().await {
            Ok(()) => {
                let prewarmed = match db.prewarm(config.prewarm_conns).await {
                    Ok(n) => n,
                    Err(err) => {
                        warn!("Neon pool prewarm partially failed after ping: {err}");
                        0
                    }
                };
                info!(
                    "Neon PostgreSQL warm-up succeeded on attempt {attempt} in {} ms (prewarmed {} connections).",
                    started.elapsed().as_millis(),
                    prewarmed
                );
                return true;
            }
            Err(error) => {
                warn!(
                    "Neon PostgreSQL warm-up attempt {attempt}/{} failed after {} ms: {error}",
                    config.max_attempts,
                    started.elapsed().as_millis()
                );
                if attempt < config.max_attempts {
                    tokio::time::sleep(config.retry_delay(attempt)).await;
                }
            }
        }
    }
    warn!("Neon PostgreSQL warm-up gave up; the first database request may be slow.");
    false
}

/// Spawns background warm-up and optional keep-alive tasks for both Neon and Azure SQL.
pub fn spawn_all(db: Option<Database>, state: &WarmupState) -> Vec<JoinHandle<()>> {
    let mut handles = Vec::new();

    if let Some(database) = db {
        let neon_cfg = NeonWarmupConfig::from_env();
        let tracker = Arc::clone(&state.neon);
        info!("Neon PostgreSQL warm-up started in background.");
        handles.push(tokio::spawn(async move {
            tracker.set_status(TargetStatus::Warming);
            if wake_neon(&database, &neon_cfg).await {
                tracker.mark_warm();
            } else {
                tracker.set_status(TargetStatus::Failed);
            }
            let Some(interval) = neon_cfg.keepalive else {
                return;
            };
            info!(
                "Neon PostgreSQL keep-alive enabled every {} s.",
                interval.as_secs()
            );
            loop {
                tokio::time::sleep(interval).await;
                match database.ping().await {
                    Ok(()) => tracker.mark_warm(),
                    Err(error) => {
                        warn!("Neon PostgreSQL keep-alive ping failed: {error}");
                        tracker.set_status(TargetStatus::Warming);
                        if wake_neon(&database, &neon_cfg).await {
                            tracker.mark_warm();
                        } else {
                            tracker.set_status(TargetStatus::Failed);
                        }
                    }
                }
            }
        }));
    }

    if let Some(azure_cfg) = WarmupConfig::from_env() {
        let tracker = Arc::clone(&state.azure);
        info!("Azure SQL warm-up started in background.");
        handles.push(tokio::spawn(async move {
            tracker.set_status(TargetStatus::Warming);
            if wake_database(&azure_cfg).await {
                tracker.mark_warm();
            } else {
                tracker.set_status(TargetStatus::Failed);
            }
            let Some(interval) = azure_cfg.keepalive else {
                return;
            };
            info!(
                "Azure SQL keep-alive enabled every {} s.",
                interval.as_secs()
            );
            loop {
                tokio::time::sleep(interval).await;
                match check_mssql_connection(&azure_cfg.connection_string).await {
                    Ok(()) => tracker.mark_warm(),
                    Err(error) => {
                        warn!("Azure SQL keep-alive ping failed: {error}");
                        tracker.set_status(TargetStatus::Warming);
                        if wake_database(&azure_cfg).await {
                            tracker.mark_warm();
                        } else {
                            tracker.set_status(TargetStatus::Failed);
                        }
                    }
                }
            }
        }));
    }

    handles
}

/// Backward-compatible helper that spawns only Azure SQL warm-up with an ephemeral state.
pub fn spawn_from_env() -> Option<JoinHandle<()>> {
    let state = WarmupState::new(false, true);
    spawn_all(None, &state).into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_apply_when_env_values_are_missing() {
        let cfg = WarmupConfig::from_parts("server=x".into(), None, None, None);
        assert_eq!(cfg.max_attempts, DEFAULT_MAX_ATTEMPTS);
        assert_eq!(cfg.retry_base, Duration::from_secs(DEFAULT_RETRY_BASE_SECS));
        assert_eq!(cfg.keepalive, None);
    }

    #[test]
    fn values_are_parsed_and_clamped() {
        let cfg = WarmupConfig::from_parts("server=x".into(), Some("100"), Some("0"), Some("5"));
        assert_eq!(cfg.max_attempts, 30);
        assert_eq!(cfg.retry_base, Duration::from_secs(1));
        assert_eq!(cfg.keepalive, Some(Duration::from_secs(30)));
    }

    #[test]
    fn neon_config_defaults_and_clamping() {
        let defaults = NeonWarmupConfig::from_parts(None, None, None, None);
        assert_eq!(defaults.prewarm_conns, 2);
        assert_eq!(defaults.max_attempts, DEFAULT_MAX_ATTEMPTS);
        assert_eq!(defaults.keepalive, None);

        let custom = NeonWarmupConfig::from_parts(Some("200"), Some("5"), Some("4"), Some("240"));
        assert_eq!(custom.prewarm_conns, 64);
        assert_eq!(custom.max_attempts, 5);
        assert_eq!(custom.retry_base, Duration::from_secs(4));
        assert_eq!(custom.keepalive, Some(Duration::from_secs(240)));
    }

    #[test]
    fn zero_or_invalid_keepalive_disables_the_loop() {
        let zero = WarmupConfig::from_parts("server=x".into(), None, None, Some("0"));
        let junk = WarmupConfig::from_parts("server=x".into(), None, None, Some("abc"));
        assert_eq!(zero.keepalive, None);
        assert_eq!(junk.keepalive, None);
    }

    #[test]
    fn retry_delay_grows_linearly_and_is_capped() {
        let cfg = WarmupConfig::from_parts("server=x".into(), None, Some("5"), None);
        assert_eq!(cfg.retry_delay(1), Duration::from_secs(5));
        assert_eq!(cfg.retry_delay(3), Duration::from_secs(15));
        assert_eq!(
            cfg.retry_delay(20),
            Duration::from_secs(MAX_RETRY_DELAY_SECS)
        );
    }

    #[test]
    fn warmup_state_transitions_and_readiness() {
        let state = WarmupState::new(true, true);
        assert!(!state.is_ready());
        assert_eq!(state.neon.snapshot().state, TargetStatus::Cold);
        assert_eq!(state.azure.snapshot().state, TargetStatus::Cold);

        state.neon.set_status(TargetStatus::Warming);
        assert!(!state.is_ready());

        state.neon.mark_warm();
        assert!(!state.is_ready());
        assert!(state.neon.snapshot().last_ok_secs_ago.is_some());

        state.azure.mark_warm();
        assert!(state.is_ready());

        state.azure.set_status(TargetStatus::Failed);
        assert!(!state.is_ready());
    }

    #[test]
    fn disabled_targets_do_not_block_readiness() {
        let state = WarmupState::new(false, false);
        assert!(state.is_ready());
        assert_eq!(state.neon.snapshot().state, TargetStatus::Disabled);
        assert_eq!(state.azure.snapshot().state, TargetStatus::Disabled);
    }

    #[tokio::test]
    async fn wake_database_gives_up_on_invalid_connection_string() {
        let mut cfg = WarmupConfig::from_parts(
            "server=tcp:localhost,invalid".into(),
            Some("1"),
            Some("1"),
            None,
        );
        cfg.retry_base = Duration::from_millis(1);
        assert!(!wake_database(&cfg).await);
    }
}
