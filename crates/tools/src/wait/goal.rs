//! What one call of `wait_for` waits for, and which calls are refused. A page
//! can talk the model into asking for any file, so a call must not tell
//! whether some file or folder of his exists: outside his downloads folders
//! only what the task's own steps started is waited for, files from before
//! those never count, and every refusal is the same.

use super::started::Started;
use super::{NOT_YOURS, failed};
use cc_core::Result;
use cc_core::traits::{FileEvent, Seen};
use cc_core::transfer::{Ended, How, Kind, Rules, Tracker, final_of, is_partial};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// A file of a downloads folder that changed this shortly before the call is
/// part of what is waited for: the step before may have started or finished it.
const RECENT: Duration = Duration::from_secs(120);

/// What a call waits for.
pub(super) struct Goal {
    pub folders: Vec<PathBuf>,
    /// The file or folder it named.
    target: PathBuf,
    is_file: bool,
    /// The step that writes it; `None`: in a downloads folder.
    step: Option<Started>,
}

/// `raw` as the place it is, whether or not something is there: its folders
/// that exist without links. `None` for one that is not named fully.
fn resolved(raw: &str, home: &Path) -> Option<PathBuf> {
    let raw = raw.trim();
    let path = match raw {
        "~" => home.to_path_buf(),
        _ => cc_core::home::expand_home_in(raw, Some(home)),
    };
    if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
        return None;
    }
    let there = path
        .ancestors()
        .find_map(|a| Some((a, a.canonicalize().ok()?)));
    let (there, real) = there?;
    let rest = path.strip_prefix(there).ok()?;
    Some(match rest.as_os_str().is_empty() {
        true => real,
        false => real.join(rest),
    })
}

/// Whether `path` is hidden, in a hidden folder, or the app's own.
fn is_private(path: &Path, home: &Path) -> bool {
    let home = home.canonicalize();
    let below = home.ok().and_then(|h| path.strip_prefix(h).ok());
    let hidden = |c: Component| c.as_os_str().as_encoded_bytes().starts_with(b".");
    below.unwrap_or(path).components().any(hidden)
        || cc_core::settings::guard::is_private_path(path)
}

impl Goal {
    /// `downloads`: his downloads folders. `started`: what the task's steps
    /// started.
    pub fn of(
        args: &serde_json::Value,
        home: &Path,
        downloads: &[PathBuf],
        started: Vec<Started>,
    ) -> Result<Self> {
        let named = |key: &str| args[key].as_str().map(str::trim).filter(|s| !s.is_empty());
        let (raw, is_file) = match (named("folder"), named("file")) {
            (Some(folder), _) => (folder, false),
            (None, Some(file)) => (file, true),
            (None, None) => return Err(failed("name a \"file\" or a \"folder\"")),
        };
        let target = resolved(raw, home)
            .filter(|t| !is_private(t, home))
            .ok_or_else(|| failed(NOT_YOURS))?;
        let folder = if is_file {
            target.parent().unwrap_or(&target)
        } else {
            &target
        };
        let writes = |s: &Started| {
            let only = s.only.as_deref();
            only.map_or(s.folders.iter().any(|f| f == folder), |only| {
                target.starts_with(only)
            })
        };
        if let Some(step) = started.into_iter().find(writes) {
            return Ok(Self {
                folders: step.folders.clone(),
                target,
                is_file,
                step: Some(step),
            });
        }
        let mut his = downloads.iter().filter_map(|d| d.canonicalize().ok());
        if folder.is_dir() && his.any(|d| folder.starts_with(d)) {
            return Ok(Self {
                folders: vec![folder.to_path_buf()],
                target,
                is_file,
                step: None,
            });
        }
        Err(failed(NOT_YOURS))
    }

    /// Whether `path` is the file, or it while it is written.
    fn is_about(&self, path: &Path) -> bool {
        let working = || final_of(path).as_deref() == Some(&self.target);
        path.starts_with(&self.target) || self.is_file && working()
    }

    /// The tracker of what is waited for, with the files `there` now.
    pub fn track(&self, mut there: Vec<Seen>, rules: Rules, now: Instant) -> Tracker {
        there.retain(|s| self.is_about(&s.path));
        if let Some(step) = &self.step {
            let tracker = Tracker::new(step.kind, rules, &there, step.since, now);
            return match step.command || step.kind == Kind::Copy {
                true => tracker.by_command(true),
                false => tracker,
            };
        }
        let listed = there.iter().any(|s| s.path == self.target);
        if !self.is_file {
            let recent = |at: SystemTime| at.elapsed().map_or(true, |t| t < RECENT);
            there.retain(|s| recent(s.made) || recent(s.changed));
        } else if let Ok(meta) = self.target.metadata()
            && meta.is_file()
            && !listed
        {
            // Also one the watcher does not list.
            there.push(Seen {
                path: self.target.clone(),
                size: meta.len(),
                made: SystemTime::now(),
                changed: SystemTime::now(),
            });
        }
        // A folder in his downloads folder is one that was unpacked there.
        Tracker::new(
            self.kind(&there),
            rules,
            &there,
            SystemTime::UNIX_EPOCH,
            now,
        )
    }

    fn kind(&self, there: &[Seen]) -> Kind {
        let downloads = self.is_file
            || self.target.ends_with("Downloads")
            || there.iter().any(|s| is_partial(&s.path));
        if downloads {
            Kind::Download
        } else {
            Kind::Copy
        }
    }

    /// `event` for the tracker, which knows the file by its working names only
    /// once they are like its own.
    pub fn told(&self, event: FileEvent, tracker: &Tracker) -> Vec<FileEvent> {
        match event {
            FileEvent::Renamed { from, to, size } if !tracker.owns(&from) => {
                if !self.is_about(&to) {
                    return vec![];
                }
                let whole = !is_partial(&to);
                let mut told = vec![FileEvent::Created {
                    path: to.clone(),
                    size,
                }];
                told.extend(whole.then_some(FileEvent::Closed { path: to, size }));
                told
            }
            FileEvent::Created { ref path, .. } if !self.is_about(path) => vec![],
            event => vec![event],
        }
    }

    pub fn answer(&self, args: &serde_json::Value, ended: &Ended, minutes: u64) -> String {
        let named = args["folder"].as_str().or(args["file"].as_str());
        let named = named.unwrap_or("it");
        match ended.how {
            How::Finished if !self.is_file => match ended.files.len() {
                1 => format!("finished: 1 file came into {named}."),
                n => format!("finished: {n} files came into {named}."),
            },
            How::Finished if ended.files.contains(&self.target) => {
                format!("finished: {named} is completely there.")
            }
            How::Finished => "finished, but under another name in the same folder.".into(),
            How::Vanished | How::Stalled => "it stopped partway and is not complete.".into(),
            How::DiskFull => "the disk is full: it is not complete.".into(),
            How::Elsewhere => "it was moved to another folder before it was complete.".into(),
            How::Nothing => "nothing has come there since the step. It may have another name \
                or folder: end your turn, or do something else."
                .into(),
            How::TooLong => format!(
                "not finished after {minutes} minutes. It may still go on: end your turn, \
                 or do something else."
            ),
        }
    }
}
