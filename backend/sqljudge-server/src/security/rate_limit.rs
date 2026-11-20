//! Security, trusted-proxy IP parsing, anti-bot defense, and multi-tier rate limiting.

use axum::http::HeaderMap;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn ip_matches_cidr(ip: IpAddr, cidr: &str) -> bool {
    let trimmed = cidr.trim();
    if trimmed.is_empty() {
        return false;
    }

    if let Some((net_str, prefix_str)) = trimmed.split_once('/') {
        let Ok(net_ip) = net_str.trim().parse::<IpAddr>() else {
            return false;
        };
        let Ok(prefix) = prefix_str.trim().parse::<u32>() else {
            return false;
        };
        match (ip, net_ip) {
            (IpAddr::V4(ip4), IpAddr::V4(net4)) if prefix <= 32 => {
                let mask = if prefix == 0 {
                    0
                } else {
                    u32::MAX << (32 - prefix)
                };
                (u32::from(ip4) & mask) == (u32::from(net4) & mask)
            }
            (IpAddr::V6(ip6), IpAddr::V6(net6)) if prefix <= 128 => {
                let mask = if prefix == 0 {
                    0
                } else {
                    u128::MAX << (128 - prefix)
                };
                (u128::from(ip6) & mask) == (u128::from(net6) & mask)
            }
            _ => false,
        }
    } else {
        trimmed.parse::<IpAddr>().is_ok_and(|single| single == ip)
    }
}

/// Extracts client IP using `TRUSTED_PROXY_CIDRS` verification to reject spoofed proxy headers.
pub fn extract_trusted_client_ip_with_cidrs(
    headers: &HeaderMap,
    peer_addr: Option<SocketAddr>,
    trusted_cidrs_csv: &str,
) -> Option<String> {
    let peer_ip = peer_addr?.ip();
    let from_trusted_proxy = trusted_cidrs_csv
        .split(',')
        .any(|cidr| ip_matches_cidr(peer_ip, cidr));

    if from_trusted_proxy {
        if let Some(cf_ip) = headers
            .get("cf-connecting-ip")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<IpAddr>().ok())
        {
            return Some(cf_ip.to_string());
        }
        if let Some(forwarded) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(first_ip) = forwarded
                .split(',')
                .next()
                .and_then(|s| s.trim().parse::<IpAddr>().ok())
            {
                return Some(first_ip.to_string());
            }
        }
    }

    Some(peer_ip.to_string())
}

/// Extracts verified client IP using `TRUSTED_PROXY_CIDRS` from the environment.
pub fn extract_trusted_client_ip(
    headers: &HeaderMap,
    peer_addr: Option<SocketAddr>,
) -> Option<String> {
    let cidrs = std::env::var("TRUSTED_PROXY_CIDRS").unwrap_or_default();
    extract_trusted_client_ip_with_cidrs(headers, peer_addr, &cidrs)
}

fn subnet_key_for(ip_str: &str) -> Option<String> {
    let ip = ip_str.parse::<IpAddr>().ok()?;
    Some(match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            format!("{}.{}.{}.0/24", octets[0], octets[1], octets[2])
        }
        IpAddr::V6(v6) => {
            let segments = v6.segments();
            format!("{:x}:{:x}:{:x}::/48", segments[0], segments[1], segments[2])
        }
    })
}

/// Multi-tier rate limiter state.
#[derive(Debug, Default, Clone)]
pub struct RateLimiter {
    state: Arc<Mutex<RateLimiterState>>,
}

#[derive(Debug, Default)]
struct RateLimiterState {
    user_buckets: HashMap<i64, (Instant, f64)>,
    dry_run_buckets: HashMap<String, (Instant, f64)>,
    auth_buckets: HashMap<String, (Instant, f64)>,
    subnet_buckets: HashMap<String, (Instant, f64)>,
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

    fn consume_subnet(
        state: &mut RateLimiterState,
        ip_str: Option<&str>,
        now: Instant,
    ) -> Result<(), u64> {
        let Some(subnet_key) = ip_str.and_then(subnet_key_for) else {
            return Ok(());
        };
        let (last_subnet_time, mut subnet_reqs) = state
            .subnet_buckets
            .get(&subnet_key)
            .copied()
            .unwrap_or((now, 0.0));
        let subnet_elapsed = now.duration_since(last_subnet_time).as_secs_f64();
        subnet_reqs = (subnet_reqs - subnet_elapsed).max(0.0);
        if subnet_reqs >= 60.0 {
            return Err(5);
        }
        state
            .subnet_buckets
            .insert(subnet_key, (now, subnet_reqs + 1.0));
        Ok(())
    }

    /// Checks whether an authenticated user is permitted to submit a solution.
    ///
    /// - Max 1 submission per 5 seconds, max burst capacity 2.
    /// - Subnet /24 (IPv4) or /48 (IPv6) capped at 60 req/min.
    /// - Max 1 concurrent judging task per user.
    pub fn check_submission(&self, user_id: i64, ip_str: Option<&str>) -> RateLimitVerdict {
        let mut state = match self.state.lock() {
            Ok(s) => s,
            Err(poisoned) => poisoned.into_inner(),
        };

        let now = Instant::now();

        if let Some(&start_time) = state.active_judging_users.get(&user_id) {
            if now.duration_since(start_time) < Duration::from_secs(30) {
                return RateLimitVerdict::ActiveJudgingInProgress;
            }
        }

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

        if let Err(retry_after_secs) = Self::consume_subnet(&mut state, ip_str, now) {
            return RateLimitVerdict::SubnetThrottled { retry_after_secs };
        }

        state.user_buckets.insert(user_id, (now, tokens - 1.0));
        state.active_judging_users.insert(user_id, now);

        RateLimitVerdict::Allowed
    }

    /// Checks dry-run query budget (max 3 dry-runs / 10 seconds, burst 3).
    pub fn check_dry_run(&self, actor_key: &str, ip_str: Option<&str>) -> RateLimitVerdict {
        let mut state = match self.state.lock() {
            Ok(s) => s,
            Err(poisoned) => poisoned.into_inner(),
        };

        let now = Instant::now();
        let (last_time, mut tokens) = state
            .dry_run_buckets
            .get(actor_key)
            .copied()
            .unwrap_or((now - Duration::from_secs(20), 3.0));

        let elapsed = now.duration_since(last_time).as_secs_f64();
        tokens = (tokens + elapsed * (3.0 / 10.0)).min(3.0);

        if tokens < 1.0 {
            let needed = 1.0 - tokens;
            let wait_secs = (needed * (10.0 / 3.0)).ceil() as u64;
            return RateLimitVerdict::UserThrottled {
                retry_after_secs: wait_secs.max(1),
            };
        }

        if let Err(retry_after_secs) = Self::consume_subnet(&mut state, ip_str, now) {
            return RateLimitVerdict::SubnetThrottled { retry_after_secs };
        }

        state
            .dry_run_buckets
            .insert(actor_key.to_string(), (now, tokens - 1.0));
        RateLimitVerdict::Allowed
    }

    /// Checks login/register budget per client IP / subnet (max 20 attempts / 60s).
    pub fn check_auth(&self, ip_str: &str) -> RateLimitVerdict {
        let mut state = match self.state.lock() {
            Ok(s) => s,
            Err(poisoned) => poisoned.into_inner(),
        };

        let now = Instant::now();
        let key = subnet_key_for(ip_str).unwrap_or_else(|| ip_str.to_string());
        let (last_time, mut tokens) = state
            .auth_buckets
            .get(&key)
            .copied()
            .unwrap_or((now - Duration::from_secs(120), 20.0));

        let elapsed = now.duration_since(last_time).as_secs_f64();
        tokens = (tokens + elapsed * (20.0 / 60.0)).min(20.0);

        if tokens < 1.0 {
            let needed = 1.0 - tokens;
            let wait_secs = (needed * 3.0).ceil() as u64;
            return RateLimitVerdict::SubnetThrottled {
                retry_after_secs: wait_secs.max(1),
            };
        }

        state.auth_buckets.insert(key, (now, tokens - 1.0));
        RateLimitVerdict::Allowed
    }

    /// Releases the active judging semaphore when evaluation completes.
    pub fn release_judging(&self, user_id: i64) {
        if let Ok(mut state) = self.state.lock() {
            state.active_judging_users.remove(&user_id);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;
    use std::net::Ipv4Addr;

    #[test]
    fn untrusted_peer_cannot_spoof_forwarded_ip_headers() {
        let mut headers = HeaderMap::new();
        headers.insert("cf-connecting-ip", HeaderValue::from_static("1.2.3.4"));
        headers.insert("x-forwarded-for", HeaderValue::from_static("5.6.7.8"));
        let untrusted_peer = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 42)), 54321);

        let extracted = extract_trusted_client_ip_with_cidrs(
            &headers,
            Some(untrusted_peer),
            "127.0.0.1/32,10.0.0.0/8",
        );
        assert_eq!(extracted.as_deref(), Some("198.51.100.42"));
    }

    #[test]
    fn trusted_proxy_honors_forwarded_client_ip() {
        let mut headers = HeaderMap::new();
        headers.insert("cf-connecting-ip", HeaderValue::from_static("203.0.113.9"));
        let trusted_proxy = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 1, 5)), 443);

        let extracted = extract_trusted_client_ip_with_cidrs(
            &headers,
            Some(trusted_proxy),
            "127.0.0.1/32,10.0.0.0/8",
        );
        assert_eq!(extracted.as_deref(), Some("203.0.113.9"));
    }

    #[test]
    fn dry_run_and_auth_buckets_throttle_bursts() {
        let rl = RateLimiter::new();
        assert_eq!(
            rl.check_dry_run("user:1", Some("203.0.113.10")),
            RateLimitVerdict::Allowed
        );
        assert_eq!(
            rl.check_dry_run("user:1", Some("203.0.113.10")),
            RateLimitVerdict::Allowed
        );
        assert_eq!(
            rl.check_dry_run("user:1", Some("203.0.113.10")),
            RateLimitVerdict::Allowed
        );
        assert!(matches!(
            rl.check_dry_run("user:1", Some("203.0.113.10")),
            RateLimitVerdict::UserThrottled { .. }
        ));

        for _ in 0..20 {
            assert_eq!(rl.check_auth("203.0.113.20"), RateLimitVerdict::Allowed);
        }
        assert!(matches!(
            rl.check_auth("203.0.113.20"),
            RateLimitVerdict::SubnetThrottled { .. }
        ));
    }
}
