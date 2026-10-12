use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::http::HeaderMap;

use crate::store::Store;

/// Guests who have not played for this long are deleted, unless their character reached
/// `GUEST_KEEP_LEVEL`. Sessions last as long, so by then the guest could not sign in anyway.
pub const GUEST_IDLE: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// Guest characters from this level on are kept, so the leaderboard does not lose them.
pub const GUEST_KEEP_LEVEL: u32 = 5;
const PRUNE_EVERY: Duration = Duration::from_secs(60 * 60);

/// Counts what each address did in the last `window`, and says no past `limit`. In memory:
/// a restart forgets it.
pub struct RateLimiter {
    limit: u32,
    window: Duration,
    hits: Mutex<HashMap<IpAddr, VecDeque<Instant>>>,
}

impl RateLimiter {
    pub fn new(limit: u32, window: Duration) -> Self {
        Self { limit, window, hits: Mutex::default() }
    }

    /// Whether `address` may go ahead now; a yes counts against it.
    pub fn allow(&self, address: IpAddr) -> bool {
        self.allow_at(address, Instant::now())
    }

    pub fn allow_at(&self, address: IpAddr, now: Instant) -> bool {
        let mut hits = self.hits.lock().unwrap();
        // Forget what is out of the window, for every address, so the map cannot grow for good.
        hits.retain(|_, times| {
            while times.front().is_some_and(|&at| now.saturating_duration_since(at) >= self.window) {
                times.pop_front();
            }
            !times.is_empty()
        });
        let times = hits.entry(address).or_default();
        if times.len() >= self.limit as usize {
            return false;
        }
        times.push_back(now);
        true
    }
}

/// The player's address: from `header` when a reverse proxy sets one (the last entry of a list,
/// which is the one the proxy added), otherwise the connection's. IPv6 addresses are cut to
/// their /64, which one household or server usually holds whole.
pub fn client_ip(header: Option<&str>, headers: &HeaderMap, peer: Option<SocketAddr>) -> IpAddr {
    let forwarded = header
        .and_then(|name| headers.get_all(name).iter().next_back())
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.rsplit(',').next())
        .and_then(|last| last.trim().parse::<IpAddr>().ok());
    let address = forwarded.or(peer.map(|peer| peer.ip())).unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    match address {
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => {
                let segments = v6.segments();
                IpAddr::V6(Ipv6Addr::new(segments[0], segments[1], segments[2], segments[3], 0, 0, 0, 0))
            }
        },
        v4 => v4,
    }
}

/// Deletes idle guests once at startup and then every hour.
pub fn spawn_pruner(store: Store) {
    tokio::spawn(async move {
        let mut every = tokio::time::interval(PRUNE_EVERY);
        loop {
            every.tick().await;
            match store.prune_guests(GUEST_IDLE, GUEST_KEEP_LEVEL).await {
                Ok(0) => {}
                Ok(count) => tracing::info!("deleted {count} idle guest accounts"),
                Err(error) => tracing::error!("could not delete idle guests: {error:?}"),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: Duration = Duration::from_secs(3600);

    #[test]
    fn the_limiter_allows_the_limit_per_address_per_window() {
        let limiter = RateLimiter::new(2, HOUR);
        let (a, b): (IpAddr, IpAddr) = ("10.0.0.1".parse().unwrap(), "10.0.0.2".parse().unwrap());
        let start = Instant::now();
        assert!(limiter.allow_at(a, start));
        assert!(limiter.allow_at(a, start + Duration::from_secs(1)));
        assert!(!limiter.allow_at(a, start + Duration::from_secs(2)));
        // Another address has its own count.
        assert!(limiter.allow_at(b, start + Duration::from_secs(2)));
        // The first attempt leaves the window after an hour and frees one place.
        assert!(limiter.allow_at(a, start + HOUR));
        assert!(!limiter.allow_at(a, start + HOUR));
        // Addresses with nothing left in the window are forgotten.
        limiter.allow_at(b, start + 3 * HOUR);
        assert_eq!(limiter.hits.lock().unwrap().len(), 1);
    }

    #[test]
    fn the_address_comes_from_the_configured_header_or_the_connection() {
        let peer: SocketAddr = "192.0.2.7:4000".parse().unwrap();
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", "203.0.113.9, 198.51.100.3".parse().unwrap());
        // Without a configured header, what the client says is ignored.
        assert_eq!(client_ip(None, &headers, Some(peer)), peer.ip());
        assert_eq!(client_ip(Some("X-Forwarded-For"), &headers, Some(peer)), "198.51.100.3".parse::<IpAddr>().unwrap());
        // A missing or garbled header falls back to the connection.
        assert_eq!(client_ip(Some("Fly-Client-IP"), &headers, Some(peer)), peer.ip());
        headers.insert("fly-client-ip", "nonsense".parse().unwrap());
        assert_eq!(client_ip(Some("Fly-Client-IP"), &headers, Some(peer)), peer.ip());
        assert_eq!(client_ip(None, &headers, None), IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    }

    #[test]
    fn ipv6_addresses_share_their_64() {
        let one: SocketAddr = "[2001:db8:1:2:aaaa::1]:1".parse().unwrap();
        let two: SocketAddr = "[2001:db8:1:2:bbbb::2]:1".parse().unwrap();
        let other: SocketAddr = "[2001:db8:1:3::1]:1".parse().unwrap();
        let headers = HeaderMap::new();
        assert_eq!(client_ip(None, &headers, Some(one)), client_ip(None, &headers, Some(two)));
        assert_ne!(client_ip(None, &headers, Some(one)), client_ip(None, &headers, Some(other)));
        let mapped: SocketAddr = "[::ffff:192.0.2.7]:1".parse().unwrap();
        assert_eq!(client_ip(None, &headers, Some(mapped)), "192.0.2.7".parse::<IpAddr>().unwrap());
    }
}
