//! `wait_for` with folders that have more than one name: a home folder behind
//! a link, and Windows' paths, where upper and lower case are the same and the
//! system's own spelling begins with `\\?\`.

use cc_core::testing::{MockFolders, by_another_name};
use cc_core::traits::{FileEvent, Tool};
use cc_core::transfer::{Kind, Rules};
use cc_tools::wait::{Started, WaitFor, Waits};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

struct Bed {
    dir: tempfile::TempDir,
    folders: Arc<MockFolders>,
    tool: Arc<WaitFor>,
}

/// The app is told his folders by another name than the system's.
fn bed() -> Bed {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("ann/Downloads")).unwrap();
    let home = by_another_name(&dir.path().join("ann"));
    let folders = Arc::new(MockFolders::default());
    let tool = Arc::new(WaitFor {
        watcher: folders.clone(),
        downloads: vec![home.join("Downloads")],
        home: Some(home),
        waits: Waits::default(),
        rules: Rules::default(),
    });
    Bed { dir, folders, tool }
}

impl Bed {
    /// What the tool says to `{"file": raw}` while a browser fetches `x.iso`.
    async fn fetch(&self, raw: &str) -> Result<String, String> {
        let (tool, args) = (self.tool.clone(), json!({"file": raw}));
        let run = tokio::spawn(async move { tool.run(args).await });
        while self.folders.watching() == 0 && !run.is_finished() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let at = |name: &str| -> PathBuf { self.dir.path().join("ann/Downloads").join(name) };
        let (from, to) = (at("x.iso.crdownload"), at("x.iso"));
        let path = from.clone();
        self.folders.happen(FileEvent::Created { path, size: 1 });
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.folders
            .happen(FileEvent::Renamed { from, to, size: 9 });
        let out = run.await.unwrap();
        out.map(|o| o.message).map_err(|e| e.to_string())
    }
}

#[tokio::test(start_paused = true)]
async fn his_downloads_are_waited_for_by_any_name() {
    let bed = bed();
    let real = bed.dir.path().canonicalize().unwrap();
    let real = real.join("ann").join("Downloads").join("x.iso");
    let plain = bed.dir.path().join("ann").join("Downloads").join("x.iso");
    let mut names = vec![
        "~/Downloads/x.iso".to_string(),
        plain.to_str().unwrap().into(),
        real.to_str().unwrap().into(),
    ];
    if cfg!(windows) {
        names.push(r"~\Downloads\x.iso".into());
        names.push(plain.to_str().unwrap().replace('\\', "/"));
    }
    for raw in names {
        let said = bed.fetch(&raw).await.unwrap();
        assert_eq!(said, format!("finished: {raw} is completely there."));
    }
}

/// Downloads moved to another disk: the model still says `~/Downloads`.
#[tokio::test(start_paused = true)]
async fn moved_downloads_are_waited_for_by_their_usual_name() {
    let dir = tempfile::tempdir().unwrap();
    let (home, fetched) = (dir.path().join("ann"), dir.path().join("Fetched"));
    std::fs::create_dir(&home).unwrap();
    std::fs::create_dir(&fetched).unwrap();
    let folders = Arc::new(MockFolders::default());
    let tool = WaitFor {
        watcher: folders.clone(),
        downloads: vec![fetched.clone(), home.join("Downloads")],
        home: Some(home),
        waits: Waits::default(),
        rules: Rules::default(),
    };
    std::fs::write(fetched.join("x.iso"), b"x").unwrap();
    let file = "~/Downloads/x.iso";
    let said = tool.run(json!({"file": file})).await.unwrap().message;
    assert_eq!(said, format!("finished: {file} is completely there."));
    assert_eq!(folders.watched(), [[fetched.canonicalize().unwrap()]]);
}

/// ... but what a command of its own writes there is where the command said,
/// also before it has made the folder.
#[tokio::test(start_paused = true)]
async fn what_a_command_writes_is_waited_for_where_it_said() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let (home, fetched) = (root.join("ann"), root.join("Fetched"));
    std::fs::create_dir(&home).unwrap();
    std::fs::create_dir(&fetched).unwrap();
    let waits = Waits::default();
    let step = started(&home, Some(home.join("Downloads")));
    waits.connect(move |_| vec![step.clone()]);
    let folders = Arc::new(MockFolders::default());
    let tool = WaitFor {
        watcher: folders.clone(),
        downloads: vec![fetched],
        home: Some(home.clone()),
        waits,
        rules: Rules::default(),
    };
    let _ = tool.run(json!({"file": "~/Downloads/x.iso"})).await;
    assert_eq!(folders.watched(), [[home]]);
}

/// A typed command that writes into `folder`.
fn started(folder: &Path, only: Option<PathBuf>) -> Started {
    Started {
        kind: Kind::Download,
        command: true,
        folders: vec![folder.to_path_buf()],
        only,
        since: SystemTime::now(),
        writing: false,
    }
}

/// Where Windows' programs keep their files (`AppData`), and what it hides, is
/// refused like a dot folder, even if a step said it writes there.
#[cfg(windows)]
#[tokio::test(start_paused = true)]
async fn a_programs_own_folder_is_refused() {
    let bed = bed();
    let refused = bed.fetch("~/Documents/a.pdf").await.unwrap_err();
    let home = bed.dir.path().canonicalize().unwrap().join("ann");
    let signal = home.join("AppData").join("Roaming").join("Signal");
    let kept = home.join("Downloads").join("kept");
    std::fs::create_dir_all(&signal).unwrap();
    std::fs::create_dir(&kept).unwrap();
    let hide = std::process::Command::new("attrib")
        .arg("+h")
        .arg(kept.to_str().unwrap().trim_start_matches(r"\\?\"))
        .status();
    assert!(hide.unwrap().success());
    let steps = [started(&signal, None), started(&kept, None)];
    bed.tool.waits.connect(move |_| steps.to_vec());
    for raw in [
        "~/AppData/Roaming/Signal",
        r"~\APPDATA\Roaming\Signal",
        "~/Downloads/kept",
    ] {
        let said = bed.tool.run(json!({"folder": raw})).await;
        assert_eq!(said.unwrap_err().to_string(), refused, "{raw}");
    }
    assert!(bed.folders.watched().is_empty());
}

/// The model need not write a name in the letters the browser chose.
#[cfg(windows)]
#[tokio::test(start_paused = true)]
async fn upper_and_lower_case_are_one_name_on_windows() {
    for raw in ["~/downloads/X.ISO", r"~\DOWNLOADS\x.Iso"] {
        let said = bed().fetch(raw).await.unwrap();
        assert_eq!(said, format!("finished: {raw} is completely there."));
    }
}

/// Another computer's folder or a device is refused like anything else.
#[cfg(windows)]
#[tokio::test(start_paused = true)]
async fn a_path_to_another_computer_is_refused() {
    let bed = bed();
    let refused = bed.fetch("~/Documents/a.pdf").await.unwrap_err();
    for raw in [r"\\.\pipe\x", r"\\localhost\none\x.iso", r"C:\Windows\x"] {
        assert_eq!(bed.fetch(raw).await.unwrap_err(), refused, "{raw}");
    }
    assert!(bed.folders.watched().is_empty());
}
