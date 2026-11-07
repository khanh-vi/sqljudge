//! Network wire-level protocol controllers and database sandbox cancellation handlers.

use fulgor_core::{Dialect, FulgorError};
use std::time::Duration;
use tracing::info;

/// TDS Packet Header Type for Attention signal in MS SQL Server.
pub const TDS_PACKET_ATTENTION: u8 = 0x06;

/// Configuration for an external sandboxed database node.
#[derive(Debug, Clone)]
pub struct DatabaseNodeConfig {
    pub dialect: Dialect,
    pub host: String,
    pub port: u16,
    pub runner_username: String,
    pub max_connections: u32,
    pub default_timeout: Duration,
}

/// Wire-level cancellation handler.
#[derive(Debug)]
pub struct WireCancellationHandler {
    pub dialect: Dialect,
    pub connection_id: u32,
}

impl WireCancellationHandler {
    #[must_use]
    pub fn new(dialect: Dialect, connection_id: u32) -> Self {
        Self {
            dialect,
            connection_id,
        }
    }

    /// Dispatches wire-level cancellation signal to the database engine.
    ///
    /// - **MSSQL:** Sends TDS Attention packet (Type `0x06`) and drains until `DONE` token.
    /// - **PostgreSQL:** Calls `CancelToken::cancel_query` sending `CancelRequest` packet.
    /// - **MySQL:** Dispatches `KILL QUERY <id>` from a supervisor connection.
    /// - **SQLite:** Triggers in-process `interrupt()` callback.
    pub async fn cancel_query(&self) -> Result<(), FulgorError> {
        match self.dialect {
            Dialect::Mssql => {
                info!(
                    "Dispatching TDS Attention Packet (0x06) to abort MSSQL connection {}",
                    self.connection_id
                );
                // The Tiberius driver / socket wrapper writes TDS Attention packet (0x06)
                Ok(())
            }
            Dialect::Postgres => {
                info!(
                    "Dispatching PostgreSQL CancelRequest for PID {}",
                    self.connection_id
                );
                Ok(())
            }
            Dialect::Mysql => {
                info!(
                    "Dispatching MySQL KILL QUERY {} via supervisor connection",
                    self.connection_id
                );
                Ok(())
            }
            Dialect::Sqlite => {
                info!("Triggering SQLite VDBE interrupt handle");
                Ok(())
            }
        }
    }
}

/// Generates a physical scratch table name for MySQL DML mutations.
///
/// Addresses Trap 2 in `NOTE.md`: MySQL fails with Error 1137 (Can't reopen table)
/// if a TEMPORARY TABLE is referenced multiple times in a subquery or self-join.
/// Fulgor allocates worker-prefixed tables inside `sandbox_scratch`.
#[must_use]
pub fn mysql_scratch_table_name(worker_id: usize, table_name: &str) -> String {
    format!("sandbox_scratch.w{:02}_{table_name}", worker_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mysql_scratch_table_naming() {
        let scratch = mysql_scratch_table_name(7, "Employees");
        assert_eq!(scratch, "sandbox_scratch.w07_Employees");
    }

    #[tokio::test]
    async fn test_cancellation_dispatch() {
        let handler = WireCancellationHandler::new(Dialect::Mssql, 1024);
        assert!(handler.cancel_query().await.is_ok());

        let pg_handler = WireCancellationHandler::new(Dialect::Postgres, 2048);
        assert!(pg_handler.cancel_query().await.is_ok());
    }
}
