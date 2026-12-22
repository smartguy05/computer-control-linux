//! Which apps are hidden, and which of them the user has allowed for now.

use crate::error::Result;
use crate::event::WorkerId;
use crate::store_file::{Format, StoreFile};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Apps marked from the pill menu (`privacy.toml`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Marked {
    pub apps: Vec<String>,
}

/// How long an allowed app stays visible.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Until {
    /// Until this worker's request is over.
    Request(WorkerId),
    Time(Instant),
    /// Until the user hides it again (or the app restarts).
    Off,
}

/// One sensitive app, for the pill menu.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppState {
    pub app: String,
    /// Set in `config.toml`: the menu cannot unmark it.
    pub locked: bool,
    /// The model can see it now.
    pub allowed: bool,
    /// Seconds left of a timed allow; 0 when there is no timer.
    pub seconds: u64,
}

/// A desktop ID as it is compared: lower case, without `.desktop`.
pub fn normalize(app: &str) -> String {
    let id = app.trim().to_lowercase();
    id.strip_suffix(".desktop").unwrap_or(&id).to_string()
}

/// The sensitive apps and the current allowances. Share it in an `Arc`.
pub struct Policy {
    /// From `config.toml`, normalized.
    config: Vec<String>,
    file: Option<StoreFile<Marked>>,
    /// Without a file (tests, `cclinux ask`), marks live here.
    marked: Mutex<Vec<String>>,
    allow: Mutex<HashMap<String, Until>>,
    /// How long an allow lasts where there is no request to tie it to.
    default_allow: Duration,
    /// [`Strict`] guards alive: every sensitive app is hidden.
    strict: AtomicUsize,
    /// The app's own windows (`privacy::own`), normalized; empty when not named.
    pub(super) own: String,
    /// Private windows open (`Policy::private_window`): the own app is hidden.
    pub(super) private: AtomicUsize,
    /// Whether a private window of another process is open
    /// ([`Policy::with_open_elsewhere`]).
    pub(super) elsewhere: Option<super::own::OpenElsewhere>,
}

/// While it lives, [`Policy::is_hidden`] ignores every allowance
/// ([`Policy::strict`]).
pub struct Strict<'a>(&'a AtomicUsize);

impl Drop for Strict<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Policy {
    /// `config` is `[privacy] sensitive_apps`; `file` keeps what the pill menu marks.
    pub fn new(config: &[String], file: Option<PathBuf>) -> Self {
        let mut ids: Vec<String> = Vec::new();
        for id in config.iter().map(|a| normalize(a)) {
            if !id.is_empty() && !ids.contains(&id) {
                ids.push(id);
            }
        }
        Self {
            config: ids,
            file: file.map(|p| StoreFile::new(p, Format::Toml)),
            marked: Mutex::new(Vec::new()),
            allow: Mutex::new(HashMap::new()),
            default_allow: Duration::from_secs(300),
            strict: AtomicUsize::new(0),
            own: String::new(),
            private: AtomicUsize::new(0),
            elsewhere: None,
        }
    }

    /// Set how long [`Policy::allow_default`] lasts (`[privacy] allow_minutes`).
    pub fn with_default_allow(mut self, time: Duration) -> Self {
        self.default_allow = time;
        self
    }

    /// Show `app` for the usual time: for an "Allow once" outside a request.
    pub fn allow_default(&self, app: &str, now: Instant) {
        self.allow_for(app, Some(self.default_allow), now);
    }

    fn marked(&self) -> Vec<String> {
        let apps = match &self.file {
            Some(f) => f.get().apps,
            None => self.marked.lock().unwrap().clone(),
        };
        apps.iter().map(|a| normalize(a)).collect()
    }

    /// Every sensitive app (normalized IDs), allowed or not.
    pub fn sensitive(&self) -> Vec<String> {
        let mut ids = self.config.clone();
        for id in self.marked() {
            if !id.is_empty() && !ids.contains(&id) {
                ids.push(id);
            }
        }
        ids
    }

    /// Whether anything is marked at all. When not, screenshots need no window list.
    pub fn is_active(&self) -> bool {
        self.private_open() || !self.config.is_empty() || !self.marked().is_empty()
    }

    pub fn is_sensitive(&self, app: &str) -> bool {
        let id = normalize(app);
        !id.is_empty() && self.sensitive().contains(&id)
    }

    fn allowed(&self, id: &str, now: Instant) -> Option<Until> {
        let mut allow = self.allow.lock().unwrap();
        match allow.get(id).copied() {
            Some(Until::Time(t)) if t <= now => {
                allow.remove(id);
                None
            }
            other => other,
        }
    }

    /// Sensitive and not allowed at `now` (or allowed, while [`Policy::strict`]).
    pub fn is_hidden(&self, app: &str, now: Instant) -> bool {
        if self.private_open() && self.is_own(app) {
            return true;
        }
        self.is_sensitive(app)
            && (self.strict.load(Ordering::SeqCst) > 0
                || self.allowed(&normalize(app), now).is_none())
    }

    /// Hide every sensitive app, whatever is allowed, until the guard is
    /// dropped: for a picture that leaves the machine (a problem report's
    /// screenshot). The desktops decide what to blur through
    /// [`Policy::is_hidden`] when they capture, so a capture taken meanwhile
    /// blurs them all. The allowances stay and count again afterwards; the
    /// pill menu still shows them. Input to an allowed app is refused while
    /// the guard lives (keep it short).
    pub fn strict(&self) -> Strict<'_> {
        self.strict.fetch_add(1, Ordering::SeqCst);
        Strict(&self.strict)
    }

    /// Show `app` until `worker`'s request ends. A longer allow already in place stays.
    pub fn allow_request(&self, worker: WorkerId, app: &str) {
        self.allow
            .lock()
            .unwrap()
            .entry(normalize(app))
            .or_insert(Until::Request(worker));
    }

    /// `worker`'s request is over: what was allowed only for it is hidden again.
    pub fn end_request(&self, worker: WorkerId) {
        self.allow
            .lock()
            .unwrap()
            .retain(|_, u| *u != Until::Request(worker));
    }

    /// Show `app` for `time` from `now`, or until hidden again with `None`.
    pub fn allow_for(&self, app: &str, time: Option<Duration>, now: Instant) {
        let until = match time {
            Some(d) => Until::Time(now + d),
            None => Until::Off,
        };
        self.allow.lock().unwrap().insert(normalize(app), until);
    }

    /// End any allow for `app`.
    pub fn hide(&self, app: &str) {
        self.allow.lock().unwrap().remove(&normalize(app));
    }

    fn change(&self, change: impl FnOnce(&mut Vec<String>)) -> Result<()> {
        match &self.file {
            Some(f) => f.update(|m| change(&mut m.apps)),
            None => {
                change(&mut self.marked.lock().unwrap());
                Ok(())
            }
        }
    }

    /// Mark `app` as sensitive (kept in the data file).
    pub fn mark(&self, app: &str) -> Result<()> {
        if normalize(app).is_empty() || self.is_sensitive(app) {
            return Ok(());
        }
        // Kept as the shell spells it; compared without case.
        let id = app.trim();
        let id = id.strip_suffix(".desktop").unwrap_or(id).to_string();
        self.change(|apps| apps.push(id))
    }

    /// Unmark `app`. False when `config.toml` lists it: that is changed there.
    pub fn unmark(&self, app: &str) -> Result<bool> {
        let id = normalize(app);
        if self.config.contains(&id) {
            return Ok(false);
        }
        self.change(|apps| apps.retain(|a| normalize(a) != id))?;
        self.hide(&id);
        Ok(true)
    }

    /// The sensitive apps and their state at `now`, for the pill menu.
    pub fn snapshot(&self, now: Instant) -> Vec<AppState> {
        self.sensitive()
            .into_iter()
            .map(|app| {
                let until = self.allowed(&app, now);
                AppState {
                    locked: self.config.contains(&app),
                    allowed: until.is_some(),
                    seconds: match until {
                        Some(Until::Time(t)) => {
                            t.saturating_duration_since(now).as_secs_f64().ceil() as u64
                        }
                        _ => 0,
                    },
                    app,
                }
            })
            .collect()
    }
}
