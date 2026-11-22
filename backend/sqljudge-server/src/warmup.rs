//! Azure SQL warm-up: wakes a paused serverless database right after the server boots
//! so the first student request does not pay the cold-start penalty.
//!
//! The warm-up runs in a background task and never delays or fails server startup.
//! An optional keep-alive loop (`MSSQL_KEEPALIVE_SECS`) prevents the database from
//! auto-pausing again while the server is up.

use std::time::Duration;

use fulgor_judge::sandbox::network::check_mssql_connection;
use tokio::task::JoinHandle;
use tracing::{info, warn};

const DEFAULT_MAX_ATTEMPTS: u32 = 8;
const DEFAULT_RETRY_BASE_SECS: u64 = 5;
const MAX_RETRY_DELAY_SECS: u64 = 30;

/// Warm-up behaviour, resolved from environment variables.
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
        let keepalive = keepalive_secs
            .and_then(|v| v.trim().parse::<u64>().ok())
            .filter(|secs| *secs > 0)
            .map(|secs| Duration::from_secs(secs.clamp(30, 3_600)));
        Self {
            connection_string,
            max_attempts,
            retry_base: Duration::from_secs(retry_secs),
            keepalive,
        }
    }

    /// Delay to wait after the given failed attempt (1-based).
    pub fn retry_delay(&self, attempt: u32) -> Duration {
        let delay = self.retry_base.saturating_mul(attempt.max(1));
        delay.min(Duration::from_secs(MAX_RETRY_DELAY_SECS))
    }
}

/// Wakes the database, retrying with a growing delay. Returns `true` once a probe succeeds.
pub async fn wake_database(config: &WarmupConfig) -> bool {
    for attempt in 1..=config.max_attempts {
        let started = std::time::Instant::now();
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

/// Spawns the warm-up (and optional keep-alive) task. Returns `None` when MSSQL is not enabled.
pub fn spawn_from_env() -> Option<JoinHandle<()>> {
    let config = WarmupConfig::from_env()?;
    info!("Azure SQL warm-up started in background.");
    Some(tokio::spawn(async move {
        wake_database(&config).await;
        let Some(interval) = config.keepalive else {
            return;
        };
        info!(
            "Azure SQL keep-alive enabled every {} s.",
            interval.as_secs()
        );
        loop {
            tokio::time::sleep(interval).await;
            if let Err(error) = check_mssql_connection(&config.connection_string).await {
                warn!("Azure SQL keep-alive ping failed: {error}");
                wake_database(&config).await;
            }
        }
    }))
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
