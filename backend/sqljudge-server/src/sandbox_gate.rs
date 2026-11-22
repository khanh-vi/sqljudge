//! Bounded FIFO admission gate for Azure SQL sandbox executions.
//!
//! Protects the shared Azure SQL sandbox from overload while allowing bursts
//! of concurrent students to queue rather than failing immediately.
//!
//! - Total concurrent executions are capped at `capacity` (`C`, default 5).
//! - Dry-run executions are sub-limited to `C - 1` (minimum 1 when `C == 1`),
//!   reserving at least one slot for formal submission judging.
//! - Waiters beyond `max_waiters` (`W`, default 40) are rejected with
//!   `GateRejection::QueueFull` and a `retry_after_secs` hint.
//! - Waiters that exceed their per-kind timeout are rejected with
//!   `GateRejection::WaitTimeout`.

use std::fmt;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::{timeout, Instant};
use tracing::{info, warn};

const DEFAULT_CAPACITY: usize = 5;
const MIN_CAPACITY: usize = 1;
const MAX_CAPACITY: usize = 32;

const DEFAULT_MAX_WAITERS: usize = 40;
const MAX_WAITERS_CAP: usize = 200;

const DEFAULT_DRYRUN_MAX_WAIT_MS: u64 = 30_000;
const MIN_DRYRUN_MAX_WAIT_MS: u64 = 1_000;
const MAX_DRYRUN_MAX_WAIT_MS: u64 = 120_000;

const DEFAULT_JUDGE_MAX_WAIT_MS: u64 = 300_000;
const MIN_JUDGE_MAX_WAIT_MS: u64 = 5_000;
const MAX_JUDGE_MAX_WAIT_MS: u64 = 900_000;

const INITIAL_AVG_RUN_MS: u64 = 1_000;
const MIN_AVG_RUN_MS: u64 = 250;
const MIN_RETRY_AFTER_SECS: u64 = 1;
const MAX_RETRY_AFTER_SECS: u64 = 30;

/// Distinguishes interactive dry-runs from background submission judging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxKind {
    DryRun,
    Judge,
}

impl SandboxKind {
    /// Human-readable label for structured logs.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DryRun => "dry_run",
            Self::Judge => "judge",
        }
    }
}

/// Configuration for [`SandboxGate`], resolved from environment variables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateConfig {
    /// Maximum concurrent sandbox executions (`C`).
    pub capacity: usize,
    /// Maximum number of requests allowed to wait in the queue (`W`).
    pub max_waiters: usize,
    /// Maximum time a dry-run request may wait for a permit.
    pub dry_run_max_wait: Duration,
    /// Maximum time a judge job may wait for a permit.
    pub judge_max_wait: Duration,
}

impl Default for GateConfig {
    fn default() -> Self {
        Self {
            capacity: DEFAULT_CAPACITY,
            max_waiters: DEFAULT_MAX_WAITERS,
            dry_run_max_wait: Duration::from_millis(DEFAULT_DRYRUN_MAX_WAIT_MS),
            judge_max_wait: Duration::from_millis(DEFAULT_JUDGE_MAX_WAIT_MS),
        }
    }
}

impl GateConfig {
    /// Parses gate settings from environment variables with clamping and safe fallbacks.
    #[must_use]
    pub fn from_env() -> Self {
        Self::from_parts(
            std::env::var("MSSQL_MAX_CONCURRENCY").ok().as_deref(),
            std::env::var("SANDBOX_QUEUE_MAX_WAITERS").ok().as_deref(),
            std::env::var("SANDBOX_DRYRUN_MAX_WAIT_MS").ok().as_deref(),
            std::env::var("SANDBOX_JUDGE_MAX_WAIT_MS").ok().as_deref(),
        )
    }

    /// Pure constructor used by `from_env` and unit tests.
    #[must_use]
    pub fn from_parts(
        capacity_raw: Option<&str>,
        max_waiters_raw: Option<&str>,
        dry_run_wait_raw: Option<&str>,
        judge_wait_raw: Option<&str>,
    ) -> Self {
        let capacity = parse_usize_clamped(
            "MSSQL_MAX_CONCURRENCY",
            capacity_raw,
            DEFAULT_CAPACITY,
            MIN_CAPACITY,
            MAX_CAPACITY,
        );
        let max_waiters = parse_usize_clamped(
            "SANDBOX_QUEUE_MAX_WAITERS",
            max_waiters_raw,
            DEFAULT_MAX_WAITERS,
            0,
            MAX_WAITERS_CAP,
        );
        let dry_run_ms = parse_u64_clamped(
            "SANDBOX_DRYRUN_MAX_WAIT_MS",
            dry_run_wait_raw,
            DEFAULT_DRYRUN_MAX_WAIT_MS,
            MIN_DRYRUN_MAX_WAIT_MS,
            MAX_DRYRUN_MAX_WAIT_MS,
        );
        let judge_ms = parse_u64_clamped(
            "SANDBOX_JUDGE_MAX_WAIT_MS",
            judge_wait_raw,
            DEFAULT_JUDGE_MAX_WAIT_MS,
            MIN_JUDGE_MAX_WAIT_MS,
            MAX_JUDGE_MAX_WAIT_MS,
        );

        Self {
            capacity,
            max_waiters,
            dry_run_max_wait: Duration::from_millis(dry_run_ms),
            judge_max_wait: Duration::from_millis(judge_ms),
        }
    }

    /// Returns the default maximum wait duration for the given request kind.
    #[must_use]
    pub const fn max_wait_for(&self, kind: SandboxKind) -> Duration {
        match kind {
            SandboxKind::DryRun => self.dry_run_max_wait,
            SandboxKind::Judge => self.judge_max_wait,
        }
    }
}

fn parse_usize_clamped(
    name: &str,
    raw: Option<&str>,
    default: usize,
    min: usize,
    max: usize,
) -> usize {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => default,
        Some(value) => match value.parse::<usize>() {
            Ok(parsed) => parsed.clamp(min, max),
            Err(_) => {
                warn!("Invalid {name}='{value}'; falling back to default {default}.");
                default
            }
        },
    }
}

fn parse_u64_clamped(name: &str, raw: Option<&str>, default: u64, min: u64, max: u64) -> u64 {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => default,
        Some(value) => match value.parse::<u64>() {
            Ok(parsed) => parsed.clamp(min, max),
            Err(_) => {
                warn!("Invalid {name}='{value}'; falling back to default {default}.");
                default
            }
        },
    }
}

/// Reason a request was rejected by [`SandboxGate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateRejection {
    /// The queue already holds `max_waiters` requests.
    QueueFull {
        queue_depth: usize,
        retry_after_secs: u64,
    },
    /// The request waited longer than its configured maximum wait time.
    WaitTimeout {
        waited_ms: u64,
        retry_after_secs: u64,
    },
    /// Internal semaphore was closed during shutdown.
    Closed,
}

impl fmt::Display for GateRejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::QueueFull {
                queue_depth,
                retry_after_secs,
            } => write!(
                f,
                "Sandbox queue is full ({queue_depth} waiting). Retry in {retry_after_secs}s."
            ),
            Self::WaitTimeout {
                waited_ms,
                retry_after_secs,
            } => write!(
                f,
                "Timed out waiting for a sandbox slot after {waited_ms}ms. Retry in {retry_after_secs}s."
            ),
            Self::Closed => write!(f, "Sandbox gate is closed."),
        }
    }
}

/// Point-in-time snapshot of gate capacity and queue depth for observability.
#[derive(Debug, Clone, Serialize)]
pub struct GateSnapshot {
    pub capacity: usize,
    pub active: usize,
    pub waiting: usize,
    pub max_waiters: usize,
}

/// RAII permit granting exclusive use of one sandbox execution slot.
///
/// Dropping the permit releases the underlying semaphores and updates the
/// moving-average execution duration used to estimate `Retry-After`.
#[derive(Debug)]
pub struct GatePermit {
    _global: OwnedSemaphorePermit,
    _dry_run: Option<OwnedSemaphorePermit>,
    avg_run_ms: Arc<AtomicU64>,
    acquired_at: Instant,
    waited_ms: u64,
}

impl GatePermit {
    /// Milliseconds this request spent waiting in the gate queue.
    #[must_use]
    pub const fn waited_ms(&self) -> u64 {
        self.waited_ms
    }
}

impl Drop for GatePermit {
    fn drop(&mut self) {
        let elapsed_ms = u64::try_from(self.acquired_at.elapsed().as_millis()).unwrap_or(u64::MAX);
        // Exponential moving average with alpha = 0.25: new = (3 * old + sample) / 4
        let prev = self.avg_run_ms.load(Ordering::Relaxed);
        let updated = prev
            .saturating_mul(3)
            .saturating_add(elapsed_ms.max(MIN_AVG_RUN_MS))
            / 4;
        self.avg_run_ms
            .store(updated.max(MIN_AVG_RUN_MS), Ordering::Relaxed);
    }
}

struct WaiterGuard<'a> {
    counter: &'a AtomicUsize,
}

impl Drop for WaiterGuard<'_> {
    fn drop(&mut self) {
        self.counter.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Bounded FIFO admission gate controlling concurrent Azure SQL sandbox access.
#[derive(Debug)]
pub struct SandboxGate {
    global: Arc<Semaphore>,
    dry_run: Arc<Semaphore>,
    waiting: AtomicUsize,
    avg_run_ms: Arc<AtomicU64>,
    config: GateConfig,
}

impl SandboxGate {
    /// Constructs a gate from environment variables.
    #[must_use]
    pub fn from_env() -> Self {
        Self::new(GateConfig::from_env())
    }

    /// Constructs a gate with the given configuration.
    #[must_use]
    pub fn new(config: GateConfig) -> Self {
        let capacity = config.capacity.clamp(MIN_CAPACITY, MAX_CAPACITY);
        let dry_run_cap = if capacity >= 2 { capacity - 1 } else { 1 };
        Self {
            global: Arc::new(Semaphore::new(capacity)),
            dry_run: Arc::new(Semaphore::new(dry_run_cap)),
            waiting: AtomicUsize::new(0),
            avg_run_ms: Arc::new(AtomicU64::new(INITIAL_AVG_RUN_MS)),
            config: GateConfig { capacity, ..config },
        }
    }

    /// Returns the active gate configuration.
    #[must_use]
    pub const fn config(&self) -> &GateConfig {
        &self.config
    }

    /// Returns a point-in-time snapshot of capacity, active executions, and queue depth.
    #[must_use]
    pub fn snapshot(&self) -> GateSnapshot {
        let available = self.global.available_permits();
        let active = self.config.capacity.saturating_sub(available);
        GateSnapshot {
            capacity: self.config.capacity,
            active,
            waiting: self.waiting.load(Ordering::Acquire),
            max_waiters: self.config.max_waiters,
        }
    }

    /// Acquires a sandbox execution permit, waiting in FIFO order up to `max_wait`.
    ///
    /// When `max_wait` is `None`, the configured default for `kind` is used.
    pub async fn acquire(
        &self,
        kind: SandboxKind,
        max_wait: Option<Duration>,
    ) -> Result<GatePermit, GateRejection> {
        let wait_limit = max_wait.unwrap_or_else(|| self.config.max_wait_for(kind));

        // Fast path: if a permit is immediately available, skip queueing overhead.
        if let Some(permit) = self.try_acquire_immediate(kind) {
            return Ok(permit);
        }

        // Slow path: reserve a queue slot atomically.
        let mut current = self.waiting.load(Ordering::Acquire);
        loop {
            if current >= self.config.max_waiters {
                let retry_after_secs = self.estimate_retry_after_secs(current.saturating_add(1));
                info!(
                    target: "sqljudge::sandbox_gate",
                    kind = kind.as_str(),
                    gate_depth = current,
                    retry_after_secs = retry_after_secs,
                    "sandbox gate rejected request: queue full"
                );
                return Err(GateRejection::QueueFull {
                    queue_depth: current,
                    retry_after_secs,
                });
            }
            match self.waiting.compare_exchange_weak(
                current,
                current + 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => break,
                Err(actual) => current = actual,
            }
        }

        let _waiter_guard = WaiterGuard {
            counter: &self.waiting,
        };
        let queued_at = Instant::now();

        let acquire_fut = async {
            // Acquisition order is always `dry_run` then `global` to prevent deadlocks.
            let dry_run_permit = if kind == SandboxKind::DryRun {
                let p = Arc::clone(&self.dry_run)
                    .acquire_owned()
                    .await
                    .map_err(|_| GateRejection::Closed)?;
                Some(p)
            } else {
                None
            };

            let global_permit = Arc::clone(&self.global)
                .acquire_owned()
                .await
                .map_err(|_| GateRejection::Closed)?;

            Ok::<_, GateRejection>((global_permit, dry_run_permit))
        };

        match timeout(wait_limit, acquire_fut).await {
            Ok(Ok((global_permit, dry_run_permit))) => {
                let waited_ms = u64::try_from(queued_at.elapsed().as_millis()).unwrap_or(u64::MAX);
                let depth = self.waiting.load(Ordering::Acquire).saturating_sub(1);
                info!(
                    target: "sqljudge::sandbox_gate",
                    kind = kind.as_str(),
                    gate_wait_ms = waited_ms,
                    gate_depth = depth,
                    "sandbox gate acquired permit"
                );
                Ok(GatePermit {
                    _global: global_permit,
                    _dry_run: dry_run_permit,
                    avg_run_ms: Arc::clone(&self.avg_run_ms),
                    acquired_at: Instant::now(),
                    waited_ms,
                })
            }
            Ok(Err(err)) => Err(err),
            Err(_) => {
                let waited_ms = u64::try_from(queued_at.elapsed().as_millis()).unwrap_or(u64::MAX);
                let depth = self.waiting.load(Ordering::Acquire);
                let retry_after_secs = self.estimate_retry_after_secs(depth);
                info!(
                    target: "sqljudge::sandbox_gate",
                    kind = kind.as_str(),
                    gate_wait_ms = waited_ms,
                    gate_depth = depth,
                    retry_after_secs = retry_after_secs,
                    "sandbox gate timed out waiting for permit"
                );
                Err(GateRejection::WaitTimeout {
                    waited_ms,
                    retry_after_secs,
                })
            }
        }
    }

    fn try_acquire_immediate(&self, kind: SandboxKind) -> Option<GatePermit> {
        match kind {
            SandboxKind::DryRun => {
                let dry_run_permit = Arc::clone(&self.dry_run).try_acquire_owned().ok()?;
                let global_permit = Arc::clone(&self.global).try_acquire_owned().ok()?;
                Some(GatePermit {
                    _global: global_permit,
                    _dry_run: Some(dry_run_permit),
                    avg_run_ms: Arc::clone(&self.avg_run_ms),
                    acquired_at: Instant::now(),
                    waited_ms: 0,
                })
            }
            SandboxKind::Judge => {
                let global_permit = Arc::clone(&self.global).try_acquire_owned().ok()?;
                Some(GatePermit {
                    _global: global_permit,
                    _dry_run: None,
                    avg_run_ms: Arc::clone(&self.avg_run_ms),
                    acquired_at: Instant::now(),
                    waited_ms: 0,
                })
            }
        }
    }

    fn estimate_retry_after_secs(&self, depth: usize) -> u64 {
        let cap = self.config.capacity.max(1);
        let batches = u64::try_from(depth.div_ceil(cap)).unwrap_or(u64::MAX);
        let avg_ms = self.avg_run_ms.load(Ordering::Relaxed).max(MIN_AVG_RUN_MS);
        let estimated = batches.saturating_mul(avg_ms).div_ceil(1_000);
        estimated.clamp(MIN_RETRY_AFTER_SECS, MAX_RETRY_AFTER_SECS)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use tokio::sync::Mutex;

    #[test]
    fn config_defaults_and_clamping() {
        let defaults = GateConfig::from_parts(None, None, None, None);
        assert_eq!(defaults.capacity, 5);
        assert_eq!(defaults.max_waiters, 40);
        assert_eq!(defaults.dry_run_max_wait, Duration::from_secs(30));
        assert_eq!(defaults.judge_max_wait, Duration::from_secs(300));

        let clamped = GateConfig::from_parts(Some("999"), Some("500"), Some("10"), Some("9999999"));
        assert_eq!(clamped.capacity, 32);
        assert_eq!(clamped.max_waiters, 200);
        assert_eq!(clamped.dry_run_max_wait, Duration::from_millis(1_000));
        assert_eq!(clamped.judge_max_wait, Duration::from_millis(900_000));

        let invalid = GateConfig::from_parts(Some("abc"), Some("-1"), Some("nan"), Some(""));
        assert_eq!(invalid, defaults);
    }

    #[tokio::test]
    async fn dry_run_sub_limit_reserves_one_slot_for_judge() {
        let gate = Arc::new(SandboxGate::new(GateConfig {
            capacity: 3,
            max_waiters: 5,
            dry_run_max_wait: Duration::from_millis(50),
            judge_max_wait: Duration::from_millis(50),
        }));

        // C = 3 -> dry-run sub-limit is 2.
        let p1 = gate.acquire(SandboxKind::DryRun, None).await.unwrap();
        let p2 = gate.acquire(SandboxKind::DryRun, None).await.unwrap();

        // Third dry-run must time out because dry-run sub-limit is 2.
        let dry_res = gate
            .acquire(SandboxKind::DryRun, Some(Duration::from_millis(20)))
            .await;
        assert!(matches!(dry_res, Err(GateRejection::WaitTimeout { .. })));

        // Judge can still acquire the 3rd slot immediately!
        let j1 = gate
            .acquire(SandboxKind::Judge, Some(Duration::from_millis(20)))
            .await
            .unwrap();
        assert_eq!(gate.snapshot().active, 3);

        drop(j1);
        drop(p1);
        drop(p2);
        assert_eq!(gate.snapshot().active, 0);
    }

    #[tokio::test]
    async fn queue_full_rejects_beyond_max_waiters() {
        let gate = Arc::new(SandboxGate::new(GateConfig {
            capacity: 1,
            max_waiters: 2,
            dry_run_max_wait: Duration::from_secs(5),
            judge_max_wait: Duration::from_secs(5),
        }));

        let holder = gate.acquire(SandboxKind::Judge, None).await.unwrap();

        let g1 = Arc::clone(&gate);
        let t1 = tokio::spawn(async move { g1.acquire(SandboxKind::Judge, None).await });
        let g2 = Arc::clone(&gate);
        let t2 = tokio::spawn(async move { g2.acquire(SandboxKind::Judge, None).await });

        // Wait until both tasks are queued.
        while gate.snapshot().waiting < 2 {
            tokio::task::yield_now().await;
        }

        // 3rd waiter (W + 1) must be rejected immediately with QueueFull.
        let rejected = gate.acquire(SandboxKind::Judge, None).await;
        assert!(matches!(
            rejected,
            Err(GateRejection::QueueFull {
                queue_depth: 2,
                retry_after_secs
            }) if (1..=30).contains(&retry_after_secs)
        ));

        drop(holder);
        let p1 = t1.await.unwrap().unwrap();
        drop(p1);
        let p2 = t2.await.unwrap().unwrap();
        drop(p2);
        assert_eq!(gate.snapshot().waiting, 0);
        assert_eq!(gate.snapshot().active, 0);
    }

    #[tokio::test]
    async fn wait_timeout_fires_and_restores_waiter_count() {
        let gate = Arc::new(SandboxGate::new(GateConfig {
            capacity: 1,
            max_waiters: 5,
            dry_run_max_wait: Duration::from_millis(40),
            judge_max_wait: Duration::from_secs(300),
        }));

        let _holder = gate.acquire(SandboxKind::Judge, None).await.unwrap();
        let res = gate
            .acquire(SandboxKind::DryRun, Some(Duration::from_millis(40)))
            .await;

        assert!(matches!(
            res,
            Err(GateRejection::WaitTimeout {
                waited_ms,
                retry_after_secs
            }) if waited_ms >= 35 && (1..=30).contains(&retry_after_secs)
        ));
        assert_eq!(gate.snapshot().waiting, 0);
    }

    #[tokio::test]
    async fn fifo_order_is_preserved_for_waiters() {
        let gate = Arc::new(SandboxGate::new(GateConfig {
            capacity: 1,
            max_waiters: 10,
            dry_run_max_wait: Duration::from_secs(5),
            judge_max_wait: Duration::from_secs(5),
        }));

        let holder = gate.acquire(SandboxKind::Judge, None).await.unwrap();
        let order = Arc::new(Mutex::new(Vec::new()));

        let mut handles = Vec::new();
        for idx in 1..=3usize {
            let g = Arc::clone(&gate);
            let ord = Arc::clone(&order);
            handles.push(tokio::spawn(async move {
                let permit = g.acquire(SandboxKind::Judge, None).await.unwrap();
                ord.lock().await.push(idx);
                drop(permit);
            }));
            while gate.snapshot().waiting < idx {
                tokio::task::yield_now().await;
            }
        }

        drop(holder);
        for h in handles {
            h.await.unwrap();
        }

        assert_eq!(*order.lock().await, vec![1, 2, 3]);
    }

    #[tokio::test]
    async fn cancelled_waiter_restores_waiting_counter() {
        let gate = Arc::new(SandboxGate::new(GateConfig {
            capacity: 1,
            max_waiters: 5,
            dry_run_max_wait: Duration::from_secs(30),
            judge_max_wait: Duration::from_secs(30),
        }));

        let _holder = gate.acquire(SandboxKind::Judge, None).await.unwrap();
        let g = Arc::clone(&gate);
        let waiter = tokio::spawn(async move { g.acquire(SandboxKind::Judge, None).await });

        while gate.snapshot().waiting < 1 {
            tokio::task::yield_now().await;
        }

        waiter.abort();
        let _ = waiter.await;
        assert_eq!(gate.snapshot().waiting, 0);
    }
}
