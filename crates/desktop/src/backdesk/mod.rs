//! The back desk: a hidden GNOME desktop where background tasks run.
//!
//! A headless gnome-shell with one virtual monitor, started on demand
//! ([`process`]) and driven through Mutter's own APIs on its private bus
//! ([`mutter`]), so there is no consent dialog and the user's own pointer,
//! keyboard and windows are never touched. Apps started for a task get the back
//! desk's Wayland display and bus; Chrome gets a fresh profile per task
//! ([`browser`]). It stops itself after a quiet period.

pub mod accounts;
pub mod browser;
mod desktop;
mod installed;
mod mutter;
mod process;
mod tools;

pub use desktop::BackDesktop;
pub use installed::{installed, shell_installed};
pub use mutter::MutterSession;

use cc_core::{CoreError, Result};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};
use tokio::process::{Child, Command};
use tokio::sync::{MappedMutexGuard, Mutex, MutexGuard};

/// Size and timing of the back desk.
#[derive(Debug, Clone, Copy)]
pub struct BackDeskOptions {
    pub width: u32,
    pub height: u32,
    /// Stop after this long with no task.
    pub idle: Duration,
}

impl Default for BackDeskOptions {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            idle: Duration::from_secs(600),
        }
    }
}

struct Running {
    shell: process::Shell,
    /// The apps launched since the shell started (desktop ids). They outlive
    /// the task that launched them.
    launched: HashSet<String>,
    session: MutterSession,
}

/// Files and processes that belong to the current task.
#[derive(Default)]
struct Task {
    profile: Option<PathBuf>,
    children: Vec<Child>,
}

/// Whether an idle back desk should stop now.
pub fn idle_expired(last_used: Instant, now: Instant, idle: Duration, busy: bool) -> bool {
    !busy && now.saturating_duration_since(last_used) >= idle
}

/// Environment for an app on the back desk: its display and bus, never X11 (that
/// would open on the user's screen), and settings kept in memory so the app never
/// writes the user's preferences.
pub fn app_env(bus: &str, display: &str) -> Vec<(&'static str, String)> {
    vec![
        ("WAYLAND_DISPLAY", display.to_string()),
        ("DBUS_SESSION_BUS_ADDRESS", bus.to_string()),
        ("GDK_BACKEND", "wayland".into()),
        ("QT_QPA_PLATFORM", "wayland".into()),
        ("MOZ_ENABLE_WAYLAND", "1".into()),
        ("GSETTINGS_BACKEND", "memory".into()),
    ]
}

/// Variables removed from a back desk app's environment.
pub const APP_ENV_REMOVE: [&str; 3] = ["DISPLAY", "XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"];

/// Starts on first use; shared by the background agent, its tools and the peek window.
pub struct BackDesk {
    opts: BackDeskOptions,
    dir: PathBuf,
    running: Mutex<Option<Running>>,
    last_used: StdMutex<Instant>,
    busy: AtomicBool,
    /// The last start failed.
    failed: AtomicBool,
    task: StdMutex<Task>,
    next_profile: AtomicU64,
}

fn err(what: &str, e: impl std::fmt::Display) -> CoreError {
    CoreError::Desktop(format!("back desk {what}: {e}"))
}

impl BackDesk {
    /// `dir` holds the shell's settings, its log and the per-task profiles.
    pub fn new(opts: BackDeskOptions, dir: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            opts,
            dir,
            running: Mutex::new(None),
            last_used: StdMutex::new(Instant::now()),
            busy: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            task: StdMutex::default(),
            next_profile: AtomicU64::new(1),
        })
    }

    pub fn options(&self) -> BackDeskOptions {
        self.opts
    }

    fn touch(&self) {
        *self.last_used.lock().unwrap() = Instant::now();
    }

    /// Start the shell and the Mutter session if needed.
    async fn ensure(&self) -> Result<MutexGuard<'_, Option<Running>>> {
        self.touch();
        let mut guard = self.running.lock().await;
        if guard.is_none() {
            let started = self.start().await;
            self.failed.store(started.is_err(), Ordering::SeqCst);
            *guard = Some(started?);
        }
        Ok(guard)
    }

    async fn start(&self) -> Result<Running> {
        tracing::info!("starting the back desk");
        std::fs::create_dir_all(&self.dir).map_err(|e| err("folder", e))?;
        let shell = process::Shell::start(&self.dir, self.opts.width, self.opts.height).await?;
        match MutterSession::open(&shell.bus).await {
            Ok(session) => Ok(Running {
                shell,
                launched: HashSet::new(),
                session,
            }),
            Err(e) => {
                shell.stop().await;
                Err(e)
            }
        }
    }

    /// The Mutter session (input + frames), starting the back desk if needed.
    pub async fn session(&self) -> Result<MappedMutexGuard<'_, MutterSession>> {
        let guard = self.ensure().await?;
        Ok(MutexGuard::map(guard, |g| {
            &mut g.as_mut().expect("started above").session
        }))
    }

    /// Whether it could not be started the last time something needed it.
    pub fn could_not_start(&self) -> bool {
        self.failed.load(Ordering::SeqCst)
    }

    /// Whether the shell is running now (never starts it).
    pub fn is_running(&self) -> bool {
        self.running.try_lock().map_or(true, |g| g.is_some())
    }

    /// A command that runs `program` on the back desk (started if needed). The
    /// child is tracked and ended with the task.
    pub async fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Result<Command> {
        let guard = self.ensure().await?;
        let r = guard.as_ref().expect("started above");
        let mut cmd = Command::new(program);
        // In the shell's process group: stopping the back desk (or reaping one a
        // crashed run left) ends the apps too.
        if let Some(pgid) = r.shell.pgid() {
            cmd.process_group(pgid as i32);
        }
        for (k, v) in app_env(&r.shell.bus, &r.shell.display) {
            cmd.env(k, v);
        }
        for k in APP_ENV_REMOVE {
            cmd.env_remove(k);
        }
        // Apps' output goes to `apps.log` next to the shell's log.
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("apps.log"));
        let (out, errs) = match log.and_then(|f| Ok((f.try_clone()?, f))) {
            Ok((a, b)) => (std::process::Stdio::from(a), std::process::Stdio::from(b)),
            Err(_) => (std::process::Stdio::null(), std::process::Stdio::null()),
        };
        cmd.stdin(std::process::Stdio::null())
            .stdout(out)
            .stderr(errs);
        Ok(cmd)
    }

    /// Spawn `cmd` and end it with the task.
    pub fn spawn(&self, mut cmd: Command) -> Result<()> {
        let child = cmd.spawn().map_err(|e| err("launch", e))?;
        self.task.lock().unwrap().children.push(child);
        Ok(())
    }

    /// The current task's empty browser profile (created on first use).
    pub fn profile(&self) -> Result<PathBuf> {
        let mut task = self.task.lock().unwrap();
        if let Some(p) = &task.profile {
            return Ok(p.clone());
        }
        let n = self.next_profile.fetch_add(1, Ordering::SeqCst);
        let p = self
            .dir
            .join("profiles")
            .join(format!("{}-{n}", std::process::id()));
        std::fs::create_dir_all(&p).map_err(|e| err("profile", e))?;
        task.profile = Some(p.clone());
        Ok(p)
    }

    /// Open `url` (or a blank window) in the task's Chrome.
    pub async fn open_browser(&self, url: Option<&str>) -> Result<()> {
        let bin = browser::binary().ok_or_else(|| err("browser", "Chrome is not installed"))?;
        let profile = self.profile()?;
        let mut cmd = self.command(bin).await?;
        cmd.args(browser::args(&profile, url));
        self.spawn(cmd)
    }

    /// Whether the task has no Chrome of its own yet.
    pub fn browser_is_new(&self) -> bool {
        self.task.lock().unwrap().profile.is_none()
    }

    /// Whether the app `id` surely has no window here: never launched since the
    /// shell started, and not on its bus (it may have been started from the
    /// shell, or in the peek window).
    pub async fn is_new(&self, id: &str) -> bool {
        let bus = match self.ensure().await {
            Ok(g) => {
                let r = g.as_ref().expect("started above");
                if r.launched.contains(id) {
                    return false;
                }
                r.shell.bus.clone()
            }
            Err(_) => return false,
        };
        match process::app_bus_name(id) {
            Some(name) => !process::may_be_running(&bus, name).await,
            None => true,
        }
    }

    /// Remember that the app `id` is being launched.
    async fn note_launch(&self, id: &str) -> Result<()> {
        let mut guard = self.ensure().await?;
        let r = guard.as_mut().expect("started above");
        r.launched.insert(id.to_string());
        Ok(())
    }

    /// The page the task's Chrome is showing.
    pub async fn current_url(&self) -> Option<String> {
        let profile = self.task.lock().unwrap().profile.clone()?;
        browser::current_url(&profile).await
    }

    /// A background task started: what the previous one left open is closed.
    pub async fn begin_task(&self) {
        self.release_task().await;
        self.busy.store(true, Ordering::SeqCst);
        self.touch();
    }

    /// The task finished. Its windows stay open (to peek at the result) until
    /// [`release_task`](Self::release_task), the next task or the idle stop.
    pub fn finish_task(&self) {
        self.busy.store(false, Ordering::SeqCst);
        self.touch();
    }

    /// Close what the last task opened and delete its browser profile.
    pub async fn release_task(&self) {
        let task = std::mem::take(&mut *self.task.lock().unwrap());
        for mut c in task.children {
            let _ = c.kill().await;
        }
        if let Some(p) = task.profile {
            // Chrome may still be writing for a moment after it is killed.
            tokio::time::sleep(Duration::from_millis(300)).await;
            let _ = tokio::fs::remove_dir_all(&p).await;
        }
        self.busy.store(false, Ordering::SeqCst);
        self.touch();
    }

    /// Stop the shell (and everything started in it).
    pub async fn stop(&self) {
        self.release_task().await;
        if let Some(r) = self.running.lock().await.take() {
            tracing::info!("stopping the back desk");
            r.session.close().await;
            r.shell.stop().await;
        }
    }

    /// Stop a back desk (and its apps) that a crashed run left running, then
    /// delete the browser profiles it left. Call before first use.
    pub async fn reap_leftovers(&self) {
        process::reap(&process::pid_file(&self.dir)).await;
        let _ = tokio::fs::remove_dir_all(self.dir.join("profiles")).await;
    }

    /// Stop the back desk after `idle` with no task.
    pub fn watch_idle(self: &Arc<Self>) {
        let me = Arc::downgrade(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(30)).await;
                let Some(desk) = me.upgrade() else { return };
                let last = *desk.last_used.lock().unwrap();
                let busy = desk.busy.load(Ordering::SeqCst);
                if desk.is_running() && idle_expired(last, Instant::now(), desk.opts.idle, busy) {
                    desk.stop().await;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idles_out_only_when_not_busy() {
        let t0 = Instant::now();
        let idle = Duration::from_secs(600);
        assert!(!idle_expired(t0, t0 + Duration::from_secs(10), idle, false));
        assert!(idle_expired(t0, t0 + idle, idle, false));
        assert!(!idle_expired(t0, t0 + idle * 3, idle, true));
    }

    #[test]
    fn apps_get_the_back_display_and_never_x11() {
        let env = app_env(
            "unix:path=/tmp/b",
            "/run/user/1/cclinux-backdesk/cclinux-back-9",
        );
        let get = |k| env.iter().find(|(n, _)| *n == k).map(|(_, v)| v.as_str());
        assert_eq!(
            get("WAYLAND_DISPLAY"),
            Some("/run/user/1/cclinux-backdesk/cclinux-back-9")
        );
        assert_eq!(get("DBUS_SESSION_BUS_ADDRESS"), Some("unix:path=/tmp/b"));
        assert_eq!(get("GSETTINGS_BACKEND"), Some("memory"));
        assert!(APP_ENV_REMOVE.contains(&"DISPLAY"));
    }

    /// Its folder cannot be made, so no shell is ever started here.
    #[tokio::test]
    async fn a_failed_start_is_remembered() {
        let desk = BackDesk::new(BackDeskOptions::default(), "/dev/null/backdesk".into());
        assert!(!desk.could_not_start(), "never needed yet");
        assert!(desk.session().await.is_err());
        assert!(desk.could_not_start() && !desk.is_running());
    }

    #[tokio::test]
    async fn profiles_are_per_task_and_removed() {
        let dir =
            std::env::temp_dir().join(format!("cclinux-backdesk-test-{}", std::process::id()));
        let desk = BackDesk::new(BackDeskOptions::default(), dir.clone());
        desk.begin_task().await;
        let p1 = desk.profile().unwrap();
        assert_eq!(desk.profile().unwrap(), p1);
        assert!(p1.is_dir());
        desk.finish_task();
        assert!(p1.exists(), "kept for peeking after the task");
        desk.begin_task().await;
        assert!(!p1.exists(), "the next task starts clean");
        let p2 = desk.profile().unwrap();
        assert_ne!(p1, p2);
        desk.release_task().await;
        assert!(!p2.exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
