//! Downloads and copies whose files a test makes up, for the session tests.

use super::{Running, Setup, start};
use cc_assistant::voice::RecordingSounds;
use cc_assistant::{TransferHost, UiEvent};
use cc_core::AgentEvent;
use cc_core::config::{Config, ConfirmPolicy, VoiceMode};
use cc_core::testing::{MockFolders, by_another_name};
use cc_core::traits::FileEvent;
use cc_core::transfer::Rules;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// His own run of 2026-12-24.
pub const ASK: &str = "download the free BSD ISO";
pub const ISO: &str = r#"{"action":"click","x":0.5,"y":0.5,"message":"Download the standard FreeBSD 15.2 AMD64 installer ISO in Chrome."}"#;
pub const DOWNLOADING: &str = r#"{"action":"done","message":"The FreeBSD 15.2 ISO is downloading in Chrome, with about a minute remaining."}"#;
pub const NAME: &str = "FreeBSD-15.2-RELEASE-amd64-disc1.iso";
pub const READY: &str = "Your free BSD ISO download is ready.";
pub const STOPPED: &str = "The download stopped partway.";

/// How long the wrong thing is given to show.
pub const QUIET: u64 = 600;

/// The waits of `cc_core::transfer::Rules`, for a test.
pub fn rules() -> Rules {
    Rules {
        appear: Duration::from_millis(5000),
        soon: Duration::from_millis(1500),
        settle: Duration::from_millis(100),
        stall: Duration::from_millis(2500),
        cap: Duration::from_secs(60),
    }
}

/// Where his folders are in the test's own one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum His {
    /// It is his home folder.
    #[default]
    AtHome,
    /// The app knows them by another spelling than the system uses: through a
    /// link, on Windows in other letters.
    Respelled,
    /// Downloads were moved out of his home folder, to one of another name: a
    /// folder's Location tab on Windows, `user-dirs.dirs` on Linux.
    Moved,
}

impl His {
    /// His home folder and the one downloads land in, by the system's names.
    fn folders(self, dir: &Path) -> (PathBuf, PathBuf) {
        match self {
            Self::AtHome => (dir.to_path_buf(), dir.join("Downloads")),
            Self::Respelled => (dir.join("ann"), dir.join("ann").join("Downloads")),
            Self::Moved => (dir.join("ann"), dir.join("disk").join("Fetched")),
        }
    }
}

pub fn host(watcher: Arc<MockFolders>, dir: &Path, his: His) -> TransferHost {
    let (mut home, mut downloads) = his.folders(dir);
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&downloads).unwrap();
    if his == His::Respelled {
        home = by_another_name(&home);
        downloads = home.join("Downloads");
    }
    TransferHost {
        watcher,
        folders: vec![downloads],
        home: Some(home),
        rules: Some(rules()),
    }
}

/// A session with made-up files, its voice recorded.
pub struct Bed {
    pub s: Running,
    pub folders: Arc<MockFolders>,
    pub sounds: Arc<RecordingSounds>,
    his: His,
}

pub fn bed(setup: Setup) -> Bed {
    let folders = Arc::new(MockFolders::default());
    let sounds = Arc::new(RecordingSounds::default());
    let his = setup.his;
    let s = start(Setup {
        control: true,
        confirm: setup.confirm.or(Some(ConfirmPolicy::Never)),
        voice: setup.voice.or(Some(VoiceMode::Pipeline)),
        sounds: Some(sounds.clone()),
        folders: Some(folders.clone()),
        ..setup
    });
    Bed {
        s,
        folders,
        sounds,
        his,
    }
}

impl Bed {
    pub fn ask(&self, request: &str) {
        let request = request.to_string();
        self.s.send(cc_assistant::UiCommand::Submit(request));
    }

    pub fn at(&self, name: &str) -> PathBuf {
        self.his.folders(self.s.dir.path()).1.join(name)
    }

    fn partial(&self, name: &str) -> PathBuf {
        self.at(&format!("{name}.crdownload"))
    }

    /// Once the step is watched, its browser begins `name`.
    pub async fn begins(&self, name: &str) {
        let folders = self.folders.clone();
        super::approve::eventually("the watch", || folders.watching() >= 1).await;
        let path = self.partial(name);
        std::fs::write(&path, b"half").unwrap();
        self.folders.happen(FileEvent::Created { path, size: 4 });
    }

    /// The browser has all of `name`.
    pub fn finishes(&self, name: &str) {
        let (from, to) = (self.partial(name), self.at(name));
        std::fs::rename(&from, &to).unwrap();
        self.folders
            .happen(FileEvent::Renamed { from, to, size: 9 });
    }

    /// More of `name` is there.
    pub fn grows(&self, name: &str) {
        let (path, size) = (self.partial(name), 6);
        self.folders.happen(FileEvent::Grew { path, size });
    }

    /// The browser gave `name` up.
    pub fn gives_up(&self, name: &str) {
        let path = self.partial(name);
        std::fs::remove_file(&path).unwrap();
        self.folders.happen(FileEvent::Removed { path });
    }

    /// `worker`'s turn is over (its panel text is there).
    pub async fn turn_ends(&self, worker: impl Fn(usize) -> bool) {
        let end = |e: &AgentEvent| matches!(e, AgentEvent::Finished { worker: w } if worker(*w));
        self.s.agent("the turn's end", end).await;
    }

    /// Nothing at all is told for a while: no line, no notification, no card,
    /// no notice, and the model is not asked. Says which `case` failed.
    pub async fn stays_quiet(&self, case: &str) {
        let (lines, notes) = (self.sounds.lines(), self.s.notes.titles());
        let calls = self.s.model.calls();
        let told = |e: &UiEvent| matches!(e, UiEvent::Notice(_) | UiEvent::HandOff { .. });
        assert!(
            self.s.none_within(QUIET, told).await,
            "{case}: something shown"
        );
        assert_eq!(self.sounds.lines(), lines, "{case}: something said");
        assert_eq!(self.s.notes.titles(), notes, "{case}: a notification");
        assert_eq!(self.s.model.calls(), calls, "{case}: the model asked");
    }

    pub async fn says(&self, lines: &[&str]) {
        let sounds = self.sounds.clone();
        let n = lines.len();
        super::approve::eventually(&format!("{lines:?}"), || sounds.lines().len() >= n).await;
        assert_eq!(self.sounds.lines(), lines);
    }

    pub async fn notifies(&self, titles: &[&str]) {
        let notes = self.s.notes.clone();
        let n = titles.len();
        super::approve::eventually(&format!("{titles:?}"), || notes.titles().len() >= n).await;
        assert_eq!(self.s.notes.titles(), titles);
    }

    /// Nothing watches any more.
    pub async fn rests(&self) {
        let folders = self.folders.clone();
        super::approve::eventually("the watch's end", || folders.watching() == 0).await;
    }
}

/// `background.<key> = <value>`, as his file would say it.
pub fn set(cfg: &mut Config, key: &str, value: serde_json::Value) {
    let mut all = serde_json::to_value(&*cfg).unwrap();
    all["background"][key] = value;
    *cfg = serde_json::from_value(all).unwrap();
}
