//! How the last run ended, told apart as well as is cheap: a marker file
//! written at start (`running`), changed to `panicked` by the panic hook, and
//! removed on a clean exit.
//!
//! - No file: the last run exited cleanly (or this is the first).
//! - `panicked`: it crashed in a way the program saw. This is offered as a
//!   report.
//! - `running`: it ended without a clean exit or a panic: a power loss, the
//!   machine shut down under it, a kill, or a crash the panic hook could not
//!   see (an abort, an out-of-memory kill). These cannot be told apart cheaply,
//!   so this is only logged, never offered: a power cut is not a bug.

use std::path::{Path, PathBuf};

/// How the previous run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LastRun {
    /// It exited cleanly, or there was none.
    Clean,
    /// It panicked.
    Crashed,
    /// It ended without a clean exit or a panic (power loss, kill, abort).
    Unclean,
}

/// The marker for this run.
#[derive(Debug)]
pub struct RunMarker {
    #[allow(dead_code)]
    path: PathBuf,
}

impl RunMarker {
    /// Read how the last run ended from `path`, and mark this one as running.
    pub fn begin(path: &Path) -> (Self, LastRun) {
        let _ = path;
        todo!("problem reports: run marker")
    }

    /// This run is panicking (call from the panic hook; never fails).
    pub fn panicked(&self) {
        todo!("problem reports: panicked")
    }

    /// This run is ending cleanly.
    pub fn end(self) {
        todo!("problem reports: clean end")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clean_exit_a_crash_and_a_power_loss_are_told_apart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/running");
        let (run, last) = RunMarker::begin(&path);
        assert_eq!(last, LastRun::Clean, "the first run");
        run.end();
        assert!(!path.exists(), "a clean exit leaves nothing");

        let (run, last) = RunMarker::begin(&path);
        assert_eq!(last, LastRun::Clean);
        run.panicked();
        drop(run); // the process dies without `end`
        let (run, last) = RunMarker::begin(&path);
        assert_eq!(last, LastRun::Crashed);

        drop(run); // the power goes off: no panic, no `end`
        let (run, last) = RunMarker::begin(&path);
        assert_eq!(last, LastRun::Unclean);
        run.end();
        let (_run, last) = RunMarker::begin(&path);
        assert_eq!(last, LastRun::Clean, "each run is told only about the last");
    }

    #[test]
    fn a_marker_that_cannot_be_written_is_no_crash() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a-file");
        std::fs::write(&file, b"x").unwrap();
        // A folder that is a file: nothing can be written there.
        let (run, last) = RunMarker::begin(&file.join("running"));
        assert_eq!(last, LastRun::Clean);
        run.panicked();
        run.end();
    }
}
