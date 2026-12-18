//! Try again while something else is still starting.
//!
//! At login the assistant starts in the same second as GNOME Shell, so the overlay
//! extension, the tray host and the portals may not be there yet.

use std::future::Future;
use std::time::Duration;

/// How many tries fit in `wait` when each is followed by `pause` (at least one).
pub fn tries_within(wait: Duration, pause: Duration) -> u32 {
    let pause = pause.as_millis().max(1);
    u32::try_from(wait.as_millis() / pause)
        .unwrap_or(u32::MAX)
        .saturating_add(1)
}

/// Call `attempt` until it succeeds, at most `tries` times (at least once), with
/// `pause` between tries. Returns the last error.
pub async fn until_ok<T, E, F, Fut>(tries: u32, pause: Duration, mut attempt: F) -> Result<T, E>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, E>>,
{
    let mut left = tries.max(1);
    loop {
        match attempt().await {
            Ok(v) => return Ok(v),
            Err(e) if left <= 1 => return Err(e),
            Err(_) => {
                left -= 1;
                tokio::time::sleep(pause).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    const NO_PAUSE: Duration = Duration::ZERO;

    async fn run(tries: u32, succeed_on: u32) -> (Result<u32, String>, u32) {
        let calls = AtomicU32::new(0);
        let result = until_ok(tries, NO_PAUSE, || async {
            let n = calls.fetch_add(1, Ordering::SeqCst) + 1;
            if n >= succeed_on {
                Ok(n)
            } else {
                Err(format!("try {n} failed"))
            }
        })
        .await;
        (result, calls.load(Ordering::SeqCst))
    }

    #[tokio::test]
    async fn stops_at_the_first_success() {
        assert_eq!(run(5, 1).await, (Ok(1), 1));
        assert_eq!(run(5, 3).await, (Ok(3), 3));
    }

    #[tokio::test]
    async fn gives_up_with_the_last_error() {
        assert_eq!(run(3, 9).await, (Err("try 3 failed".into()), 3));
    }

    #[tokio::test]
    async fn always_tries_once() {
        assert_eq!(run(0, 1).await, (Ok(1), 1));
    }

    #[test]
    fn counts_tries() {
        let ms = Duration::from_millis;
        assert_eq!(tries_within(ms(10_000), ms(500)), 21);
        assert_eq!(tries_within(ms(0), ms(500)), 1);
        assert_eq!(tries_within(ms(100), ms(0)), 101);
    }
}
