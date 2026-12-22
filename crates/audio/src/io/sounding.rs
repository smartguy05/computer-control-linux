//! When the speaker's last sound really leaves it, not when it was queued:
//! the device callback takes samples ahead of time, and the device (and any
//! sound server or Bluetooth link behind it) plays them `latency` later.
//! A listener that opens the microphone as soon as the queue is empty hears
//! the end of its own line; [`Speaker::sounding`](super::Speaker::sounding)
//! is true until [`ends`] says. Pure: instants are passed in, so the speaker
//! thread and the tests share it.

use std::time::{Duration, Instant};

/// A latency reported above this is not believed (a backend's odd
/// timestamp): the sound is taken to end this long after its buffer.
pub const MAX_LATENCY: Duration = Duration::from_secs(1);

/// When the last real sample written by a device callback at `now` leaves
/// the speaker: `latency` (the callback's playback instant minus its own,
/// capped at [`MAX_LATENCY`]) plus the `frames` of real sound written into
/// this buffer at `rate` frames a second.
pub fn ends(now: Instant, latency: Duration, frames: usize, rate: u32) -> Instant {
    let played = Duration::from_secs_f64(frames as f64 / f64::from(rate.max(1)));
    now + latency.min(MAX_LATENCY) + played
}

/// Whether sound written earlier, ending at `until`, still plays at `now`.
pub fn still(until: Option<Instant>, now: Instant) -> bool {
    until.is_some_and(|u| now < u)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn the_sound_ends_after_the_device_latency_and_the_buffer() {
        let now = Instant::now();
        // 480 frames at 48 kHz = 10 ms, played 40 ms after the callback.
        assert_eq!(ends(now, ms(40), 480, 48_000), now + ms(50));
        // A Bluetooth speaker: 250 ms behind.
        assert_eq!(ends(now, ms(250), 4_800, 48_000), now + ms(350));
    }

    #[test]
    fn an_odd_latency_is_capped() {
        let now = Instant::now();
        assert_eq!(
            ends(now, Duration::from_secs(90), 0, 48_000),
            now + MAX_LATENCY
        );
        assert_eq!(
            ends(now, Duration::ZERO, 0, 0),
            now,
            "a zero rate never panics"
        );
    }

    #[test]
    fn it_still_sounds_until_its_end() {
        let now = Instant::now();
        assert!(still(Some(now + ms(1)), now));
        assert!(!still(Some(now), now));
        assert!(!still(None, now));
    }
}
