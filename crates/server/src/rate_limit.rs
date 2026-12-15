//! The per-client limit on uncached checks (SPEC §8.2, ADR-7).
//!
//! A check that would call an upstream source takes one slot from its client's budget: at most
//! [`RateLimiter::per_minute`] such checks in any 60 seconds (a sliding window). A check served
//! entirely from the cache takes none. The check handler decides which kind a check is
//! (`check::run`); this module only counts.
//!
//! Clients are keyed by IP address ([`client_key`]): the TCP peer. No header is trusted, as
//! any client could send one (ADR-40). IPv6 addresses count per `/64`, the block one
//! subscriber usually gets, so rotating through it doesn't buy a new budget.
//!
//! The counts live in memory, which is fine for the one machine (ADR-6): a restart forgets
//! them. Clients idle for a whole window are dropped, so the map can't grow without bound.

use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// Uncached checks per client per [`WINDOW`] when `RATE_LIMIT_PER_MINUTE` is unset.
pub const DEFAULT_PER_MINUTE: u32 = 20;

/// The sliding window the limit applies to.
pub const WINDOW: Duration = Duration::from_secs(60);

/// Counts each client's uncached checks over the last [`WINDOW`].
#[derive(Debug)]
pub struct RateLimiter {
    per_minute: u32,
    state: Mutex<Clients>,
}

#[derive(Debug, Default)]
struct Clients {
    /// The times of each client's uncached checks in the window, oldest first.
    recent: HashMap<IpAddr, VecDeque<SystemTime>>,
    /// When idle clients were last dropped.
    last_sweep: Option<SystemTime>,
}

impl RateLimiter {
    /// A limiter that allows `per_minute` uncached checks per client per [`WINDOW`] (at least 1).
    pub fn new(per_minute: u32) -> Self {
        Self {
            per_minute: per_minute.max(1),
            state: Mutex::default(),
        }
    }

    /// How many uncached checks a client may make per [`WINDOW`].
    pub fn per_minute(&self) -> u32 {
        self.per_minute
    }

    /// Takes one uncached check for `client` at `now`. If its budget is spent, takes nothing
    /// and returns how long until the oldest check in the window leaves it.
    pub fn acquire(&self, client: IpAddr, now: SystemTime) -> Result<(), Duration> {
        let mut clients = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        clients.sweep(now);
        let recent = clients.recent.entry(client).or_default();
        while recent.front().is_some_and(|&at| expired(at, now)) {
            recent.pop_front();
        }
        match recent.front() {
            Some(&oldest) if recent.len() >= self.per_minute as usize => {
                Err((oldest + WINDOW).duration_since(now).unwrap_or(WINDOW))
            }
            _ => {
                recent.push_back(now);
                Ok(())
            }
        }
    }

    /// How many clients are remembered.
    #[cfg(test)]
    fn clients(&self) -> usize {
        self.state.lock().unwrap().recent.len()
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new(DEFAULT_PER_MINUTE)
    }
}

impl Clients {
    /// Once per [`WINDOW`], forgets the clients with no check left in the window.
    fn sweep(&mut self, now: SystemTime) {
        if self
            .last_sweep
            .is_some_and(|last| now.duration_since(last).unwrap_or_default() < WINDOW)
        {
            return;
        }
        self.recent
            .retain(|_, recent| recent.back().is_some_and(|&at| !expired(at, now)));
        self.last_sweep = Some(now);
    }
}

/// Whether a check at `at` has left the window at `now`.
fn expired(at: SystemTime, now: SystemTime) -> bool {
    now.duration_since(at).is_ok_and(|age| age >= WINDOW)
}

/// The key a request's checks are counted under: the address of the TCP `peer`. IPv6
/// addresses are cut to their `/64`. Without a peer, every such request shares the
/// unspecified address's budget.
pub fn client_key(peer: Option<SocketAddr>) -> IpAddr {
    let ip = peer
        .map(|peer| peer.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    match ip.to_canonical() {
        IpAddr::V6(v6) => {
            let prefix = u128::from(v6) & !(u128::from(u64::MAX));
            IpAddr::V6(Ipv6Addr::from(prefix))
        }
        v4 => v4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    fn t(secs: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_767_225_600 + secs)
    }

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn the_limit_holds_over_a_sliding_minute() {
        let limiter = RateLimiter::new(3);
        let a = ip("192.0.2.1");
        assert_eq!(limiter.acquire(a, t(0)), Ok(()));
        assert_eq!(limiter.acquire(a, t(10)), Ok(()));
        assert_eq!(limiter.acquire(a, t(20)), Ok(()));
        // Full: the oldest (t=0) leaves the window at t=60.
        assert_eq!(limiter.acquire(a, t(30)), Err(Duration::from_secs(30)));
        assert_eq!(limiter.acquire(a, t(59)), Err(Duration::from_secs(1)));
        assert_eq!(limiter.acquire(a, t(60)), Ok(()));
        // Now t=10 is the oldest.
        assert_eq!(limiter.acquire(a, t(61)), Err(Duration::from_secs(9)));
        assert_eq!(limiter.acquire(a, t(70)), Ok(()));
    }

    #[test]
    fn refusals_take_nothing() {
        let limiter = RateLimiter::new(1);
        let a = ip("192.0.2.1");
        assert_eq!(limiter.acquire(a, t(0)), Ok(()));
        for secs in 1..60 {
            assert!(limiter.acquire(a, t(secs)).is_err());
        }
        assert_eq!(limiter.acquire(a, t(60)), Ok(()));
    }

    #[test]
    fn clients_are_independent() {
        let limiter = RateLimiter::new(1);
        assert_eq!(limiter.acquire(ip("192.0.2.1"), t(0)), Ok(()));
        assert!(limiter.acquire(ip("192.0.2.1"), t(0)).is_err());
        assert_eq!(limiter.acquire(ip("192.0.2.2"), t(0)), Ok(()));
    }

    #[test]
    fn idle_clients_are_forgotten() {
        let limiter = RateLimiter::new(5);
        for n in 0..100u8 {
            limiter
                .acquire(IpAddr::V4(Ipv4Addr::new(192, 0, 2, n)), t(0))
                .unwrap();
        }
        assert_eq!(limiter.clients(), 100);
        limiter.acquire(ip("198.51.100.1"), t(30)).unwrap();
        assert_eq!(limiter.clients(), 101);
        // A window after the first sweep, everyone but the t=30 client is idle.
        limiter.acquire(ip("198.51.100.2"), t(60)).unwrap();
        assert_eq!(limiter.clients(), 2);
    }

    #[test]
    fn a_zero_limit_means_one() {
        assert_eq!(RateLimiter::new(0).per_minute(), 1);
    }

    fn peer(text: &str) -> Option<SocketAddr> {
        Some(SocketAddr::new(ip(text), 4000))
    }

    #[test]
    fn the_client_is_the_peer_address() {
        assert_eq!(client_key(peer("10.0.0.1")), ip("10.0.0.1"));
        assert_eq!(client_key(None), ip("0.0.0.0"));
    }

    #[test]
    fn ipv6_clients_count_per_64() {
        assert_eq!(
            client_key(peer("2001:db8:1:2:aaaa:bbbb:cccc:dddd")),
            ip("2001:db8:1:2::")
        );
        // An IPv4-mapped address is the IPv4 address.
        assert_eq!(client_key(peer("::ffff:203.0.113.9")), ip("203.0.113.9"));
    }
}
