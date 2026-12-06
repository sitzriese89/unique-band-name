//! A process-wide request throttle for an upstream API.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Mutex;
use tokio::time::{Instant, sleep_until};

/// Spaces requests to one upstream API at least `interval` apart, across every task that
/// shares it (SPEC §8.2).
///
/// Cloning is cheap and the clones share the same queue, so one throttle held by a client
/// limits all its clones and all concurrent searches. Waiting callers are served in the order
/// they arrived (the lock is fair), so a burst of checks queues instead of failing.
///
/// The interval runs from one request's start to the next one's start. Time is
/// [`tokio::time`], so tests can use paused time.
#[derive(Debug, Clone)]
pub struct Throttle {
    interval: Duration,
    /// When the next request may start; `None` before the first one.
    next: Arc<Mutex<Option<Instant>>>,
}

impl Throttle {
    /// A throttle allowing one request per `interval`.
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            next: Arc::new(Mutex::new(None)),
        }
    }

    /// The minimum time between two requests.
    pub fn interval(&self) -> Duration {
        self.interval
    }

    /// Waits until the caller may send its request, and books the slot. Call it right before
    /// each request.
    pub async fn acquire(&self) {
        // Holding the lock while sleeping is the queue: the others wait for the lock in order.
        let mut next = self.next.lock().await;
        if let Some(at) = *next {
            sleep_until(at).await;
        }
        *next = Some(Instant::now() + self.interval);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn the_first_request_does_not_wait() {
        let throttle = Throttle::new(Duration::from_secs(1));
        let start = Instant::now();
        throttle.acquire().await;
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn concurrent_callers_are_spaced_by_the_interval() {
        let throttle = Throttle::new(Duration::from_secs(1));
        let tasks: Vec<_> = (0..3)
            .map(|_| {
                let throttle = throttle.clone();
                tokio::spawn(async move {
                    throttle.acquire().await;
                    Instant::now()
                })
            })
            .collect();
        let mut times = Vec::new();
        for task in tasks {
            times.push(task.await.unwrap());
        }
        times.sort();
        for pair in times.windows(2) {
            assert!(pair[1] - pair[0] >= Duration::from_secs(1), "{times:?}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_after_a_pause_does_not_wait() {
        let throttle = Throttle::new(Duration::from_secs(1));
        throttle.acquire().await;
        tokio::time::sleep(Duration::from_secs(5)).await;
        let start = Instant::now();
        throttle.acquire().await;
        assert_eq!(start.elapsed(), Duration::ZERO);
    }
}
