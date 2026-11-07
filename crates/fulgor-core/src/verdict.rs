//! Submission and testcase verdicts.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Standard Online Judge evaluation verdicts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Verdict {
    /// Queued, waiting for execution.
    Pending,
    /// Currently executing on a worker node.
    Judging,
    /// Correct result matching all testcases.
    Accepted,
    /// Partial points awarded (IOI scoring mode).
    PartialAccepted,
    /// Mismatched rows, columns, or order.
    WrongAnswer,
    /// Exceeded maximum execution wall time limit.
    TimeLimitExceeded,
    /// Exceeded maximum allowed output row limit or memory limit.
    MemoryLimitExceeded,
    /// Database runtime execution error (e.g., division by zero, type conversion failure).
    RuntimeError,
    /// SQL syntax error detected at the AST stage.
    SyntaxError,
    /// Security policy violation (e.g., banned keyword, unauthorized table access).
    SecurityViolation,
    /// Internal judge worker or sandbox connection error.
    SystemError,
}

impl Verdict {
    /// Returns the short code identifier (e.g. "AC", "WA", "TLE").
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Judging => "JUDGING",
            Self::Accepted => "AC",
            Self::PartialAccepted => "PAC",
            Self::WrongAnswer => "WA",
            Self::TimeLimitExceeded => "TLE",
            Self::MemoryLimitExceeded => "MLE",
            Self::RuntimeError => "RE",
            Self::SyntaxError => "CE",
            Self::SecurityViolation => "SV",
            Self::SystemError => "SE",
        }
    }

    /// Returns true if this verdict is final (not pending or judging).
    #[must_use]
    pub const fn is_final(self) -> bool {
        !matches!(self, Self::Pending | Self::Judging)
    }

    /// Returns true if the evaluation was completely successful.
    #[must_use]
    pub const fn is_accepted(self) -> bool {
        matches!(self, Self::Accepted)
    }
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}
