//! [`FolderWatcher`] on inotify: what the kernel says of the files in a
//! folder. Names, sizes and times only. A watch is one inotify instance, gone
//! with its [`FolderWatch`]; without one nothing here runs.
//!
//! [`kernel`]: the inotify instance. [`tell`]: its events as [`FileEvent`]s.

mod kernel;
mod tell;

use cc_core::traits::{FileEvent, FolderWatch, FolderWatcher};
use cc_core::{CoreError, Result};
use kernel::Kernel;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;
use std::io::PipeReader;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tell::Teller;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

/// A breath between two reads: a file being written makes an event for every
/// write, and the kernel joins the equal ones that wait.
const BREATH: Duration = Duration::from_millis(50);

/// Watches folders of this computer, each watch on a thread of its own.
#[derive(Debug, Clone, Copy, Default)]
pub struct Folders;

fn failed(why: impl std::fmt::Display) -> CoreError {
    CoreError::Desktop(format!("watching a folder: {why}"))
}

impl FolderWatcher for Folders {
    fn watch(&self, folders: &[PathBuf]) -> Result<FolderWatch> {
        let mut teller = Teller::new(Kernel::new().map_err(failed)?);
        let (tx, events) = unbounded_channel();
        let there = teller.begin(folders);
        if teller.watches_nothing() {
            return Err(failed("none of the folders can be watched"));
        }
        let (dropped, keep) = std::io::pipe()?;
        std::thread::Builder::new()
            .name(cc_core::app::current().thread_name("folders"))
            .spawn(move || {
                if let Err(e) = run(teller, &dropped, &tx) {
                    tracing::warn!("the folder watch ended: {e}");
                }
            })?;
        Ok(FolderWatch {
            there,
            events,
            keep: Box::new(keep),
        })
    }

    fn free_space(&self, folder: &Path) -> Option<u64> {
        let disk = rustix::fs::statvfs(folder).ok()?;
        Some(disk.f_bavail.saturating_mul(disk.f_frsize))
    }
}

/// Tell `tx` what happens until the other end of `dropped` is, or nothing is
/// left to watch. The thread sleeps in the kernel meanwhile.
fn run(mut teller: Teller, dropped: &PipeReader, tx: &UnboundedSender<FileEvent>) -> Result<()> {
    let mut more = false;
    while !teller.watches_nothing() {
        let due = if more {
            Some(Instant::now())
        } else {
            teller.next_due()
        };
        let wait = due.map(|at| at.saturating_duration_since(Instant::now()));
        let wait = wait.map(Timespec::try_from).transpose().map_err(failed)?;
        let mut on = [
            PollFd::new(&teller.kernel, PollFlags::IN),
            PollFd::new(dropped, PollFlags::IN),
        ];
        match poll(&mut on, wait.as_ref()) {
            Ok(_) | Err(Errno::INTR) => {}
            Err(e) => return Err(failed(e)),
        }
        if !on[1].revents().is_empty() {
            return Ok(());
        }
        let mut told = Vec::new();
        more = teller.take(Instant::now(), &mut told)?;
        for event in told {
            if tx.send(event).is_err() {
                return Ok(());
            }
        }
        std::thread::sleep(BREATH);
    }
    Ok(())
}
