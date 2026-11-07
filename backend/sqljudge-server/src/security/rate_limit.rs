//! Multi-tier anti-bot defense, subnet throttling, and in-flight judging semaphores.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Multi-tier rate limiter state.
#[derive(Debug, Default, Clone)]
pub struct RateLimiter {
    state: Arc<Mutex<RateLimiterState>>,
}

#[derive(Debug, Default)]
struct RateLimiterState {
    // User token-buckets: user_id -> (last_action, tokens)
    user_buckets: HashMap<i64, (Instant, f64)>,
    // Subnet leaky-buckets: normalized_subnet_str -> (last_action, request_count)
    subnet_buckets: HashMap<String, (Instant, f64)>,
    // Active judging user semaphores: user_id -> true
    active_judging_users: HashMap<i64, Instant>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RateLimitVerdict {
    Allowed,
    UserThrottled { retry_after_secs: u64 },
    SubnetThrottled { retry_after_secs: u64 },
    ActiveJudgingInProgress,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(RateLimiterState::default())),
        }
    }

    /// Checks whether an authenticated user is permitted to submit a solution.
    ///
    /// Rules:
    /// - Max 1 submission per 5 seconds, max burst capacity 2.
    /// - Subnet /24 (IPv4) or /48 (IPv6) capped at 60 req/min.
    /// - Max 1 concurrent judging task per user.
    pub fn check_submission(&self, user_id: i64, ip_str: Option<&str>) -> RateLimitVerdict {
        let mut state = match self.state.lock() {
            Ok(s) => s,
            Err(poisoned) => poisoned.into_inner(),
        };

        let now = Instant::now();

        // 1. Concurrency Semaphore: is the user already waiting on an active judging worker?
        if let Some(&start_time) = state.active_judging_users.get(&user_id) {
            // Expire stale lock if older than 30s
            if now.duration_since(start_time) < Duration::from_secs(30) {
                return RateLimitVerdict::ActiveJudgingInProgress;
            }
        }

        // 2. User Token-Bucket (Rate: 1 token / 5s, capacity 2)
        let (last_time, mut tokens) = state
            .user_buckets
            .get(&user_id)
            .copied()
            .unwrap_or((now - Duration::from_secs(10), 2.0));

        let elapsed = now.duration_since(last_time).as_secs_f64();
        tokens = (tokens + elapsed * (1.0 / 5.0)).min(2.0);

        if tokens < 1.0 {
            let needed = 1.0 - tokens;
            let wait_secs = (needed * 5.0).ceil() as u64;
            return RateLimitVerdict::UserThrottled {
                retry_after_secs: wait_secs.max(1),
            };
        }

        // 3. Subnet Leaky-Bucket (/24 IPv4, /48 IPv6)
        if let Some(ip) = ip_str.and_then(|s| s.parse::<IpAddr>().ok()) {
            let subnet_key = match ip {
                IpAddr::V4(v4) => {
                    let octets = v4.octets();
                    format!("{}.{}.{}.0/24", octets[0], octets[1], octets[2])
                }
                IpAddr::V6(v6) => {
                    let segments = v6.segments();
                    format!("{:x}:{:x}:{:x}::/48", segments[0], segments[1], segments[2])
                }
            };

            let (last_subnet_time, mut subnet_reqs) = state
                .subnet_buckets
                .get(&subnet_key)
                .copied()
                .unwrap_or((now, 0.0));

            let subnet_elapsed = now.duration_since(last_subnet_time).as_secs_f64();
            // Decay by 1 request per second
            subnet_reqs = (subnet_reqs - subnet_elapsed).max(0.0);

            if subnet_reqs >= 60.0 {
                return RateLimitVerdict::SubnetThrottled {
                    retry_after_secs: 5,
                };
            }

            state
                .subnet_buckets
                .insert(subnet_key, (now, subnet_reqs + 1.0));
        }

        // Deduct token and record active judging
        state.user_buckets.insert(user_id, (now, tokens - 1.0));
        state.active_judging_users.insert(user_id, now);

        RateLimitVerdict::Allowed
    }

    /// Releases the active judging semaphore when evaluation completes.
    pub fn release_judging(&self, user_id: i64) {
        if let Ok(mut state) = self.state.lock() {
            state.active_judging_users.remove(&user_id);
        }
    }
}
