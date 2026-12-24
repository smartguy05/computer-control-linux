//! `wait_for`: wait until a file is whole or a folder's download or copy is
//! over, for a step that needs it ("check its checksum when it is there").
//! For telling the user no step has to wait: the app does that by itself.
//!
//! It only watches names and sizes (`cc_core::traits::FolderWatcher`), and
//! only in the user's own folders and on his drives. What is not there yet is
//! waited for the whole time, not only for a moment. A file's name is
//! untrusted (it can come from a web page): the answer names only what the
//! model named itself.

use async_trait::async_trait;
use cc_core::traits::{FileEvent, FolderWatcher, Seen, Tool, ToolOutput};
use cc_core::transfer::{
    Ended, How, Kind, Rules, State, Tracker, WAIT_FOR_TOOL, final_of, is_partial,
};
use cc_core::{CoreError, Result};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::time::Instant;

/// Longest wait of one call, in minutes.
pub const MAX_MINUTES: u64 = 60;
/// Without `minutes`.
pub const DEFAULT_MINUTES: u64 = 10;
/// A file of a folder that changed this shortly before the call is part of
/// what is waited for: the step before may have started or finished it.
const RECENT: Duration = Duration::from_secs(120);
/// Where his drives are, each in a folder of its own.
const DRIVES: &[&str] = &["/media", "/run/media", "/mnt"];

pub struct WaitFor {
    pub watcher: Arc<dyn FolderWatcher>,
    pub home: Option<PathBuf>,
    pub rules: Rules,
}

/// `raw` (`~/Backup`, an absolute path) as a folder that may be watched: it
/// exists, lies in `home` or on a drive (`/media`, `/run/media`, `/mnt`), and
/// is not the app's settings. `None` otherwise.
pub fn checked_folder(raw: &str, home: &Path) -> Option<PathBuf> {
    let raw = raw.trim();
    let path = if raw == "~" {
        home.to_path_buf()
    } else {
        cc_core::home::expand_home_in(raw, Some(home))
    };
    if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
        return None;
    }
    let real = path.canonicalize().ok().filter(|p| p.is_dir())?;
    let on_a_drive = |d: &&str| real.starts_with(d) && real != Path::new(d);
    let his =
        home.canonicalize().is_ok_and(|h| real.starts_with(h)) || DRIVES.iter().any(on_a_drive);
    (his && !cc_core::settings::guard::is_private_path(&real)).then_some(real)
}

fn failed(why: impl std::fmt::Display) -> CoreError {
    CoreError::tool(WAIT_FOR_TOOL, why.to_string())
}

/// What a call waits for.
struct Goal {
    folder: PathBuf,
    /// Only this file of it.
    file: Option<PathBuf>,
}

impl Goal {
    fn of(args: &serde_json::Value, home: &Path) -> Result<Self> {
        let named = |key: &str| args[key].as_str().map(str::trim).filter(|s| !s.is_empty());
        let not_his = "only a folder that exists, in the user's home folder or on a drive";
        if let Some(raw) = named("folder") {
            let folder = checked_folder(raw, home).ok_or_else(|| failed(not_his))?;
            return Ok(Self { folder, file: None });
        }
        let raw = named("file").ok_or_else(|| failed("name a \"file\" or a \"folder\""))?;
        let path = Path::new(raw);
        let (Some(folder), Some(name)) = (path.parent().and_then(Path::to_str), path.file_name())
        else {
            return Err(failed("name the file with its folder"));
        };
        let folder = checked_folder(folder, home).ok_or_else(|| failed(not_his))?;
        let file = Some(folder.join(name));
        Ok(Self { folder, file })
    }

    /// Whether `path` is the file, or it while it is written.
    fn is_about(&self, path: &Path) -> bool {
        self.file
            .as_deref()
            .is_none_or(|f| path == f || final_of(path).as_deref() == Some(f))
    }

    /// What of the files there is waited for.
    fn under_way(&self, mut there: Vec<Seen>) -> Vec<Seen> {
        if let Some(file) = &self.file {
            there.retain(|s| self.is_about(&s.path));
            // Also one the watcher does not list.
            if let Ok(meta) = file.metadata()
                && meta.is_file()
                && !there.iter().any(|s| s.path == *file)
            {
                there.push(Seen {
                    path: file.clone(),
                    size: meta.len(),
                    made: SystemTime::now(),
                });
            }
            return there;
        }
        let recent = |at: SystemTime| at.elapsed().map_or(true, |t| t < RECENT);
        there.retain(|s| {
            let changed = s.path.metadata().and_then(|m| m.modified());
            recent(s.made) || changed.is_ok_and(recent)
        });
        there
    }

    /// `event` for the tracker, which knows the file by its working names only
    /// once they are like its own.
    fn told(&self, event: FileEvent, tracker: &Tracker) -> Vec<FileEvent> {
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

    fn kind(&self, there: &[Seen]) -> Kind {
        let downloads = self.file.is_some()
            || self.folder.ends_with("Downloads")
            || there.iter().any(|s| is_partial(&s.path));
        if downloads {
            Kind::Download
        } else {
            Kind::Copy
        }
    }

    fn answer(&self, args: &serde_json::Value, ended: &Ended, minutes: u64) -> String {
        let named = args["folder"].as_str().or(args["file"].as_str());
        let named = named.unwrap_or("it");
        match (ended.how, &self.file) {
            (How::Finished, Some(f)) if ended.files.contains(f) => {
                format!("finished: {named} is completely there.")
            }
            (How::Finished, Some(_)) => {
                "finished, but under another name in the same folder.".into()
            }
            (How::Finished, None) => match ended.files.len() {
                1 => format!("finished: 1 file came into {named}."),
                n => format!("finished: {n} files came into {named}."),
            },
            (How::Vanished | How::Stalled, _) => {
                "it stopped partway and is not complete.".to_string()
            }
            (How::DiskFull, _) => "it stopped: the disk is full.".into(),
            (How::Nothing | How::TooLong, _) => format!(
                "not finished after {minutes} minutes. It may still go on: end your turn, \
                 or do something else."
            ),
        }
    }
}

impl WaitFor {
    async fn ended(&self, goal: &Goal, limit: Duration) -> Result<Ended> {
        let now = || Instant::now().into_std();
        let began = now();
        let (watcher, folder) = (self.watcher.clone(), goal.folder.clone());
        let mut watch = tokio::task::spawn_blocking(move || watcher.watch(&[folder]))
            .await
            .map_err(failed)??;
        let there = goal.under_way(std::mem::take(&mut watch.there));
        let rules = Rules {
            appear: limit,
            cap: limit,
            ..self.rules
        };
        let kind = goal.kind(&there);
        let mut tracker = Tracker::new(kind, rules, &there, SystemTime::UNIX_EPOCH, began);
        loop {
            let free = self.watcher.free_space(&goal.folder);
            if let State::Over(ended) = tracker.check(now(), free) {
                return Ok(ended);
            }
            let next = tracker.next_check().unwrap_or(began + limit);
            tokio::select! {
                event = watch.events.recv() => {
                    let event = event
                        .ok_or_else(|| failed("the folder can no longer be watched"))?;
                    for event in goal.told(event, &tracker) {
                        tracker.on(&event, now());
                    }
                }
                () = tokio::time::sleep_until(Instant::from_std(next)) => {}
            }
        }
    }
}

#[async_trait]
impl Tool for WaitFor {
    fn name(&self) -> &'static str {
        WAIT_FOR_TOOL
    }
    fn usage(&self) -> &'static str {
        r#"wait until a file is completely there, or until the download or copy into a folder is over, when your next step needs it (the app itself tells the user when a download or copy is done: never wait only for that). args: {"file":"~/Downloads/x.iso"} or {"folder":"~/Backup"}, optional "minutes":10"#
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        let home = self
            .home
            .as_deref()
            .ok_or_else(|| failed("there is no home folder"))?;
        let goal = Goal::of(&args, home)?;
        let minutes = args["minutes"]
            .as_u64()
            .unwrap_or(DEFAULT_MINUTES)
            .clamp(1, MAX_MINUTES);
        let ended = self.ended(&goal, Duration::from_secs(minutes * 60)).await?;
        Ok(ToolOutput {
            message: goal.answer(&args, &ended, minutes),
            ..ToolOutput::default()
        })
    }
}
