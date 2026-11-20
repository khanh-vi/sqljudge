//! Background Janitor sweeping stale sandbox schemas and databases (`sj_%`).

use chrono::{DateTime, Duration as ChronoDuration, Utc};
use fulgor_core::error::FulgorError;
use mysql_async::prelude::Queryable;
use std::time::Duration;
use uuid::Uuid;

/// Configuration for the sandbox janitor.
#[derive(Debug, Clone)]
pub struct JanitorConfig {
    /// Age after which an `sj_%` schema is considered orphaned and eligible for sweeping.
    pub ttl: Duration,
    /// Interval between automatic sweep sweeps.
    pub interval: Duration,
}

impl Default for JanitorConfig {
    fn default() -> Self {
        Self {
            ttl: Duration::from_secs(300),     // 5 minutes
            interval: Duration::from_secs(60), // 1 minute
        }
    }
}

/// Janitor service for purging stale schema and database namespaces.
#[derive(Debug, Clone)]
pub struct Janitor {
    config: JanitorConfig,
}

impl Default for Janitor {
    fn default() -> Self {
        Self::new(JanitorConfig::default())
    }
}

impl Janitor {
    /// Creates a new Janitor with the specified configuration.
    #[must_use]
    pub const fn new(config: JanitorConfig) -> Self {
        Self { config }
    }

    /// Evaluates if a given `sj_<uuid>` namespace is older than the configured TTL.
    #[must_use]
    pub fn is_stale(&self, name: &str) -> bool {
        let Some(uuid_str) = name.strip_prefix("sj_") else {
            return false;
        };

        // If UUIDv7 can be parsed, extract timestamp
        if let Ok(u) = Uuid::parse_str(uuid_str) {
            if let Some(ts) = u.get_timestamp() {
                let (secs, nanos) = ts.to_unix();
                if let Some(created_at) = DateTime::from_timestamp(secs as i64, nanos) {
                    let cutoff = Utc::now()
                        - ChronoDuration::from_std(self.config.ttl)
                            .unwrap_or(ChronoDuration::seconds(300));
                    return created_at < cutoff;
                }
            }
        }

        false
    }

    /// Sweeps stale MySQL databases starting with `sj_` older than TTL.
    ///
    /// # Errors
    /// Returns `FulgorError::RuntimeError` if MySQL queries fail.
    pub async fn sweep_mysql(&self, pool: &mysql_async::Pool) -> Result<usize, FulgorError> {
        let mut conn = pool.get_conn().await.map_err(|e| {
            FulgorError::ConnectionError(format!("Janitor MySQL connection failed: {e}"))
        })?;

        let schemas: Vec<String> = conn
            .query("SELECT schema_name FROM information_schema.schemata WHERE schema_name LIKE 'sj\\_%'")
            .await
            .map_err(|e| FulgorError::RuntimeError(format!("Failed to list MySQL schemas: {e}")))?;

        let mut dropped_count = 0;
        for schema in schemas {
            if self.is_stale(&schema) {
                let drop_stmt = format!("DROP DATABASE IF EXISTS `{schema}`");
                if let Err(e) = conn.query_drop(&drop_stmt).await {
                    tracing::warn!("Janitor failed to drop stale MySQL database {schema}: {e}");
                } else {
                    tracing::info!("Janitor purged stale MySQL sandbox database: {schema}");
                    dropped_count += 1;
                }
            }
        }

        Ok(dropped_count)
    }

    /// Sweeps stale PostgreSQL schemas starting with `sj_` older than TTL.
    ///
    /// # Errors
    /// Returns `FulgorError::RuntimeError` if PostgreSQL queries fail.
    pub async fn sweep_postgres(
        &self,
        pool: &deadpool_postgres::Pool,
    ) -> Result<usize, FulgorError> {
        let client = pool.get().await.map_err(|e| {
            FulgorError::ConnectionError(format!("Janitor Postgres connection failed: {e}"))
        })?;

        let rows = client
            .query(
                "SELECT nspname FROM pg_namespace WHERE nspname LIKE 'sj\\_%'",
                &[],
            )
            .await
            .map_err(|e| {
                FulgorError::RuntimeError(format!("Failed to list Postgres schemas: {e}"))
            })?;

        let mut dropped_count = 0;
        for row in rows {
            let nspname: String = row.get(0);
            if self.is_stale(&nspname) {
                let drop_stmt = format!("DROP SCHEMA IF EXISTS \"{nspname}\" CASCADE;");
                if let Err(e) = client.batch_execute(&drop_stmt).await {
                    tracing::warn!("Janitor failed to drop stale Postgres schema {nspname}: {e}");
                } else {
                    tracing::info!("Janitor purged stale Postgres sandbox schema: {nspname}");
                    dropped_count += 1;
                }
            }
        }

        Ok(dropped_count)
    }

    /// Spawns the background janitor sweep loop targeting configured sandbox pools.
    #[must_use]
    pub fn spawn(
        self,
        endpoints: std::sync::Arc<crate::sandbox::SandboxEndpoints>,
    ) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(self.config.interval);
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            // Skip immediate boot tick so pools can warm up cleanly.
            ticker.tick().await;

            loop {
                ticker.tick().await;
                if let Some(ref pg) = endpoints.pg {
                    if let Err(err) = self.sweep_postgres(pg.pool()).await {
                        tracing::warn!("Janitor Postgres sweep error: {err}");
                    }
                }
                if let Some(ref mysql) = endpoints.mysql {
                    if let Err(err) = self.sweep_mysql(mysql.pool()).await {
                        tracing::warn!("Janitor MySQL sweep error: {err}");
                    }
                }
            }
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::sandbox::namespace::Namespace;

    #[test]
    fn test_fresh_namespace_not_stale() {
        let janitor = Janitor::default();
        let ns = Namespace::new();
        assert!(!janitor.is_stale(ns.as_str()));
    }

    #[test]
    fn test_zero_ttl_makes_fresh_namespace_stale() {
        let janitor = Janitor::new(JanitorConfig {
            ttl: Duration::from_millis(0),
            interval: Duration::from_secs(60),
        });
        let ns = Namespace::new();
        // Give a tiny tick so Utc::now() >= created_at
        std::thread::sleep(Duration::from_millis(5));
        assert!(janitor.is_stale(ns.as_str()));
    }
}
