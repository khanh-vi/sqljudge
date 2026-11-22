//! Azure SQL / SQL Server connection pool with mandatory session poisoning protection.
//!
//! Uses `bb8` with a custom `ManageConnection` over `tiberius` so that:
//! - Sessions are reused across sandbox runs (eliminating per-run TCP + TLS + login).
//! - Azure SQL `Routing` redirects are followed transparently.
//! - Any session that times out, hits a protocol error, or fails to roll back its
//!   sandbox transaction is explicitly marked broken (`mark_broken()`) and discarded
//!   by `bb8` instead of being returned to the pool.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use fulgor_core::FulgorError;
use serde::Serialize;
use tiberius::{Client, Config, EncryptionLevel};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};

const POOL_CHECKOUT_TIMEOUT: Duration = Duration::from_secs(45);
const POOL_IDLE_TIMEOUT: Duration = Duration::from_secs(600);
const POOL_MAX_LIFETIME: Duration = Duration::from_secs(1800);
const VALIDATION_TIMEOUT: Duration = Duration::from_secs(10);

/// Underlying Tiberius client type over Tokio TCP.
pub type MssqlClient = Client<Compat<TcpStream>>;

/// Pooled Azure SQL session carrying an explicit poisoning flag.
pub struct PooledMssqlClient {
    pub(crate) client: MssqlClient,
    broken: bool,
}

impl PooledMssqlClient {
    /// Marks this session as poisoned so `bb8` discards it instead of returning it to the pool.
    pub fn mark_broken(&mut self) {
        self.broken = true;
    }

    /// Returns `true` if this session has been marked broken.
    #[must_use]
    pub const fn is_broken(&self) -> bool {
        self.broken
    }
}

impl fmt::Debug for PooledMssqlClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PooledMssqlClient")
            .field("broken", &self.broken)
            .finish_non_exhaustive()
    }
}

/// Error returned by [`MssqlPoolManager`].
#[derive(Debug, thiserror::Error)]
pub enum MssqlPoolError {
    #[error("MSSQL I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("MSSQL driver error: {0}")]
    Tiberius(#[from] tiberius::error::Error),
    #[error("MSSQL session validation timed out")]
    ValidationTimeout,
    #[error("MSSQL session was previously poisoned")]
    Poisoned,
}

/// `bb8::ManageConnection` implementation for Azure SQL / SQL Server.
pub struct MssqlPoolManager {
    config: Config,
}

impl fmt::Debug for MssqlPoolManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MssqlPoolManager")
            .field("addr", &self.config.get_addr())
            .finish_non_exhaustive()
    }
}

impl MssqlPoolManager {
    /// Parses an ADO-style connection string and enforces TLS encryption.
    pub fn from_ado_string(connection_string: &str) -> Result<Self, FulgorError> {
        let mut config = Config::from_ado_string(connection_string).map_err(|_| {
            FulgorError::ConfigurationError("Invalid MSSQL connection string".into())
        })?;
        config.encryption(EncryptionLevel::Required);
        Ok(Self { config })
    }

    async fn connect_raw(&self) -> Result<MssqlClient, MssqlPoolError> {
        let tcp = TcpStream::connect(self.config.get_addr()).await?;
        tcp.set_nodelay(true)?;

        match Client::connect(self.config.clone(), tcp.compat_write()).await {
            Ok(client) => Ok(client),
            Err(tiberius::error::Error::Routing { host, port }) => {
                let mut redirected = self.config.clone();
                redirected.host(&host);
                redirected.port(port);
                let tcp = TcpStream::connect(redirected.get_addr()).await?;
                tcp.set_nodelay(true)?;
                let client = Client::connect(redirected, tcp.compat_write()).await?;
                Ok(client)
            }
            Err(err) => Err(MssqlPoolError::Tiberius(err)),
        }
    }
}

impl bb8::ManageConnection for MssqlPoolManager {
    type Connection = PooledMssqlClient;
    type Error = MssqlPoolError;

    fn connect<'life0, 'async_trait>(
        &'life0 self,
    ) -> Pin<Box<dyn Future<Output = Result<Self::Connection, Self::Error>> + Send + 'async_trait>>
    where
        'life0: 'async_trait,
        Self: 'async_trait,
    {
        Box::pin(async move {
            let client = self.connect_raw().await?;
            Ok(PooledMssqlClient {
                client,
                broken: false,
            })
        })
    }

    fn is_valid<'life0, 'life1, 'async_trait>(
        &'life0 self,
        conn: &'life1 mut Self::Connection,
    ) -> Pin<Box<dyn Future<Output = Result<(), Self::Error>> + Send + 'async_trait>>
    where
        'life0: 'async_trait,
        'life1: 'async_trait,
        Self: 'async_trait,
    {
        Box::pin(async move {
            if conn.broken {
                return Err(MssqlPoolError::Poisoned);
            }
            let check = async {
                conn.client
                    .simple_query("SELECT 1")
                    .await?
                    .into_first_result()
                    .await?;
                Ok::<(), MssqlPoolError>(())
            };
            match timeout(VALIDATION_TIMEOUT, check).await {
                Ok(Ok(())) => Ok(()),
                Ok(Err(err)) => {
                    conn.mark_broken();
                    Err(err)
                }
                Err(_) => {
                    conn.mark_broken();
                    Err(MssqlPoolError::ValidationTimeout)
                }
            }
        })
    }

    fn has_broken(&self, conn: &mut Self::Connection) -> bool {
        conn.is_broken()
    }
}

/// Point-in-time snapshot of the Azure SQL connection pool for observability.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MssqlPoolState {
    pub size: u32,
    pub idle: u32,
    pub in_use: u32,
}

/// Shared, cheaply cloneable Azure SQL connection pool.
#[derive(Debug, Clone)]
pub struct MssqlPool {
    pool: bb8::Pool<MssqlPoolManager>,
}

impl MssqlPool {
    /// Constructs a pool lazily (non-blocking) from an ADO connection string.
    ///
    /// Connections are established asynchronously on first use or by `bb8`'s
    /// background min-idle maintenance, so server startup is never blocked.
    pub fn from_connection_string(
        connection_string: &str,
        max_size: u32,
        min_idle: u32,
    ) -> Result<Self, FulgorError> {
        let manager = MssqlPoolManager::from_ado_string(connection_string)?;
        let clamped_max = max_size.clamp(1, 32);
        let clamped_min = min_idle.min(clamped_max);

        let pool = bb8::Pool::builder()
            .max_size(clamped_max)
            .min_idle(Some(clamped_min))
            .connection_timeout(POOL_CHECKOUT_TIMEOUT)
            .idle_timeout(Some(POOL_IDLE_TIMEOUT))
            .max_lifetime(Some(POOL_MAX_LIFETIME))
            .test_on_check_out(true)
            .build_unchecked(manager);

        Ok(Self { pool })
    }

    /// Checks out a validated session from the pool within the configured timeout.
    pub async fn get(&self) -> Result<bb8::PooledConnection<'_, MssqlPoolManager>, FulgorError> {
        match timeout(POOL_CHECKOUT_TIMEOUT, self.pool.get()).await {
            Ok(Ok(conn)) => Ok(conn),
            Ok(Err(bb8::RunError::TimedOut)) | Err(_) => Err(FulgorError::Timeout(
                POOL_CHECKOUT_TIMEOUT.as_millis() as u64,
            )),
            Ok(Err(bb8::RunError::User(err))) => Err(FulgorError::ConnectionError(format!(
                "MSSQL pool connection failed: {err}"
            ))),
        }
    }

    /// Returns a point-in-time snapshot of pool size, idle, and active sessions.
    #[must_use]
    pub fn state(&self) -> MssqlPoolState {
        let st = self.pool.state();
        let in_use = st.connections.saturating_sub(st.idle_connections);
        MssqlPoolState {
            size: st.connections,
            idle: st.idle_connections,
            in_use,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;

    #[derive(Debug)]
    struct FakeConn {
        id: usize,
        broken: bool,
    }

    #[derive(Debug)]
    struct FakeManager {
        connects: Arc<AtomicUsize>,
        fail_validation: Arc<AtomicBool>,
    }

    impl bb8::ManageConnection for FakeManager {
        type Connection = FakeConn;
        type Error = &'static str;

        fn connect<'life0, 'async_trait>(
            &'life0 self,
        ) -> Pin<
            Box<dyn Future<Output = Result<Self::Connection, Self::Error>> + Send + 'async_trait>,
        >
        where
            'life0: 'async_trait,
            Self: 'async_trait,
        {
            Box::pin(async move {
                let id = self.connects.fetch_add(1, Ordering::SeqCst) + 1;
                Ok(FakeConn { id, broken: false })
            })
        }

        fn is_valid<'life0, 'life1, 'async_trait>(
            &'life0 self,
            conn: &'life1 mut Self::Connection,
        ) -> Pin<Box<dyn Future<Output = Result<(), Self::Error>> + Send + 'async_trait>>
        where
            'life0: 'async_trait,
            'life1: 'async_trait,
            Self: 'async_trait,
        {
            Box::pin(async move {
                if conn.broken || self.fail_validation.swap(false, Ordering::SeqCst) {
                    conn.broken = true;
                    return Err("validation failed");
                }
                Ok(())
            })
        }

        fn has_broken(&self, conn: &mut Self::Connection) -> bool {
            conn.broken
        }
    }

    #[tokio::test]
    async fn healthy_session_is_reused() {
        let connects = Arc::new(AtomicUsize::new(0));
        let mgr = FakeManager {
            connects: Arc::clone(&connects),
            fail_validation: Arc::new(AtomicBool::new(false)),
        };
        let pool = bb8::Pool::builder()
            .max_size(2)
            .test_on_check_out(true)
            .build(mgr)
            .await
            .unwrap();

        let id1 = {
            let conn = pool.get().await.unwrap();
            conn.id
        };
        let id2 = {
            let conn = pool.get().await.unwrap();
            conn.id
        };
        assert_eq!(id1, id2);
        assert_eq!(connects.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn poisoned_session_is_discarded_and_replaced() {
        let connects = Arc::new(AtomicUsize::new(0));
        let mgr = FakeManager {
            connects: Arc::clone(&connects),
            fail_validation: Arc::new(AtomicBool::new(false)),
        };
        let pool = bb8::Pool::builder()
            .max_size(1)
            .test_on_check_out(true)
            .build(mgr)
            .await
            .unwrap();

        let id1 = {
            let mut conn = pool.get().await.unwrap();
            conn.broken = true;
            conn.id
        };
        let id2 = {
            let conn = pool.get().await.unwrap();
            conn.id
        };
        assert_ne!(id1, id2);
        assert_eq!(connects.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn failed_validation_replaces_stale_session() {
        let connects = Arc::new(AtomicUsize::new(0));
        let fail_validation = Arc::new(AtomicBool::new(false));
        let mgr = FakeManager {
            connects: Arc::clone(&connects),
            fail_validation: Arc::clone(&fail_validation),
        };
        let pool = bb8::Pool::builder()
            .max_size(1)
            .test_on_check_out(true)
            .build(mgr)
            .await
            .unwrap();

        let id1 = {
            let conn = pool.get().await.unwrap();
            conn.id
        };
        fail_validation.store(true, Ordering::SeqCst);
        let id2 = {
            let conn = pool.get().await.unwrap();
            conn.id
        };
        assert_ne!(id1, id2);
        assert_eq!(connects.load(Ordering::SeqCst), 2);
    }
}
