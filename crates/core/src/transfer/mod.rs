//! When a download or a copy is really over, told by what happens to its files
//! ([`crate::traits::FolderWatcher`]) and never by looking at the screen.
//!
//! [`starts`]: whether a step starts one, and where to. [`Tracker`]: one task's
//! downloads and copies from that step to their end. Pure: it is given the
//! events and the time, and touches no file.
//!
//! A file's name can come from a web page: it is untrusted, and nothing here
//! puts one into a prompt or a spoken line.

mod names;
mod step;
mod tracker;

pub use names::{PARTIAL, final_of, is_partial};
pub use step::{Start, is_link, starts};
pub use tracker::Tracker;

use std::path::PathBuf;
use std::time::Duration;

/// The tool with which the model waits for a file itself.
pub const WAIT_FOR_TOOL: &str = "wait_for";

/// Less room than this where the files go: the disk is full.
pub const FULL_BELOW: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Something a browser or a download command fetches.
    Download,
    /// Files copied, moved or unpacked into a folder.
    Copy,
}

/// How long the tracker waits for what.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    /// The first file that comes this long after the step is the step's: a
    /// page may count down first, a slow server or a save dialog may take its
    /// time. Without one by then nothing was started.
    pub appear: Duration,
    /// So soon after the step, or after its first file, every new file is the
    /// step's. An answer that does not say that something still goes on waits
    /// no longer than this for a first one.
    pub soon: Duration,
    /// A finished file must stay as it is this long. The files of one copy
    /// follow each other within it.
    pub settle: Duration,
    /// Nothing unfinished changed for this long: it stopped.
    pub stall: Duration,
    /// Nothing is waited for longer than this.
    pub cap: Duration,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            appear: Duration::from_secs(90),
            soon: Duration::from_secs(5),
            settle: Duration::from_secs(3),
            stall: Duration::from_secs(5 * 60),
            cap: Duration::from_secs(6 * 60 * 60),
        }
    }
}

/// How it ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// All of it is there.
    Finished,
    /// The step started nothing that was seen.
    Nothing,
    /// It was moved out of the watched folders while it was still written
    /// (saved to another one): nothing more is known of it.
    Elsewhere,
    /// An unfinished file is gone (cancelled, or the browser gave it up).
    Vanished,
    /// No change for [`Rules::stall`].
    Stalled,
    /// Stopped with no room left ([`FULL_BELOW`]). With none `lost` its files
    /// were let go of as whole, which a writer without room does too.
    DiskFull,
    /// Still going after [`Rules::cap`].
    TooLong,
}

impl How {
    /// Whether something was lost on the way.
    pub fn is_loss(self) -> bool {
        matches!(self, Self::Vanished | Self::Stalled | Self::DiskFull)
    }
}

/// The one end of a task's downloads or copies, however many files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    pub how: How,
    pub kind: Kind,
    /// The finished files, by their final names, in the order they finished.
    pub files: Vec<PathBuf>,
    /// How many did not finish.
    pub lost: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// Nothing of the step has shown up yet.
    Waiting,
    UnderWay,
    Over(Ended),
}
