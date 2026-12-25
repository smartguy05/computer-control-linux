//! Log lines written on this thread while a [`Capture`] lives (tests only):
//! for checking what reaches the log at INFO, the default level.

use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone, Default)]
struct Buffer(Arc<Mutex<Vec<u8>>>);

impl Write for Buffer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// INFO and above, on the current thread (use a current-thread runtime).
pub(crate) struct Capture {
    buffer: Buffer,
    _guard: tracing::subscriber::DefaultGuard,
}

impl Capture {
    pub(crate) fn start() -> Self {
        // With one subscriber alive, `tracing` keeps whether a line is wanted
        // by asking the thread that logs it first; with a second it asks both.
        static SECOND: OnceLock<tracing::Dispatch> = OnceLock::new();
        SECOND.get_or_init(|| tracing::Dispatch::new(tracing::subscriber::NoSubscriber::new()));
        let buffer = Buffer::default();
        let writer = buffer.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_max_level(tracing::Level::INFO)
            .with_writer(move || writer.clone())
            .finish();
        Self {
            buffer,
            _guard: tracing::subscriber::set_default(subscriber),
        }
    }

    pub(crate) fn lines(&self) -> Vec<String> {
        String::from_utf8_lossy(&self.buffer.0.lock().unwrap())
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Panics when any line captured contains `word`.
    pub(crate) fn assert_never(&self, word: &str) {
        for line in self.lines() {
            assert!(!line.contains(word), "{word:?} reached the log: {line}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `tracing` keeps for each line whether anyone listens, asked when it is
    /// first logged, of that thread alone while there is one subscriber: a
    /// parallel test that logs it first must not hide it from this one. (Run it
    /// alone to see it fail: another capture alive hides the fault.)
    #[test]
    fn a_line_first_logged_by_another_test_is_captured() {
        fn log() {
            tracing::warn!("first logged on another thread");
        }
        let logs = Capture::start();
        std::thread::spawn(log).join().unwrap();
        assert!(logs.lines().is_empty(), "the other test's own line");
        log();
        assert_eq!(logs.lines().len(), 1, "{:?}", logs.lines());
    }
}
