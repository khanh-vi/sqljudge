//! SQL Dialect definitions supported across Fulgor.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

use crate::error::FulgorError;

/// Supported relational database dialects in Fulgor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dialect {
    /// Microsoft SQL Server (T-SQL, TDS 7.4 wire protocol).
    Mssql,
    /// PostgreSQL (PL/pgSQL, message-based PG wire protocol).
    Postgres,
    /// MySQL 8.0+ / MariaDB (binary client protocol).
    Mysql,
    /// SQLite 3 (in-process in-memory C engine via rusqlite).
    Sqlite,
}

impl Dialect {
    /// Returns the canonical lowercase string identifier of the dialect.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Mssql => "mssql",
            Self::Postgres => "postgres",
            Self::Mysql => "mysql",
            Self::Sqlite => "sqlite",
        }
    }

    /// Indicates whether NULL values appear first when sorted with `ORDER BY ... ASC`.
    #[must_use]
    pub const fn nulls_are_first_on_asc(self) -> bool {
        match self {
            Self::Mssql | Self::Mysql | Self::Sqlite => true,
            Self::Postgres => false,
        }
    }

    /// Indicates whether default string equality (`=`) is case-insensitive.
    #[must_use]
    pub const fn is_default_case_insensitive(self) -> bool {
        match self {
            Self::Mssql | Self::Mysql => true,
            Self::Postgres | Self::Sqlite => false,
        }
    }
}

impl fmt::Display for Dialect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for Dialect {
    type Err = FulgorError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "mssql" | "tsql" | "sqlserver" => Ok(Self::Mssql),
            "postgres" | "postgresql" | "pgsql" => Ok(Self::Postgres),
            "mysql" | "mariadb" => Ok(Self::Mysql),
            "sqlite" | "sqlite3" => Ok(Self::Sqlite),
            other => Err(FulgorError::ConfigurationError(format!(
                "Unsupported SQL dialect: '{other}'. Supported: mssql, postgres, mysql, sqlite"
            ))),
        }
    }
}
