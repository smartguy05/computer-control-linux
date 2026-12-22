//! Hidden ("sensitive") apps: the one policy the desktop and the assistants share,
//! and the pill menu that changes it. Nothing here is reachable by the model.

use crate::UiEvent;
use cc_core::config::Config;
use cc_core::privacy::Policy;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The policy from `[privacy]` and `privacy.toml` in the data folder.
pub fn open(cfg: &Config) -> Arc<Policy> {
    open_for(cfg, None, None)
}

/// [`open`], naming the app's own windows (`own_app`: the panel's and the
/// settings window's app id as the shell reports it), which the model's input
/// is then kept off and which are hidden while the settings window is open,
/// in this process or another (`elsewhere` says whether one is).
pub fn open_for(
    cfg: &Config,
    own_app: Option<&str>,
    elsewhere: Option<cc_core::privacy::OpenElsewhere>,
) -> Arc<Policy> {
    let file = cc_core::config::data_dir()
        .ok()
        .map(|d| d.join("privacy.toml"));
    let allow = Duration::from_secs(u64::from(cfg.privacy.allow_minutes.max(1)) * 60);
    let mut policy = Policy::new(&cfg.privacy.sensitive_apps, file).with_default_allow(allow);
    if let Some(app) = own_app {
        policy = policy.with_own_app(app);
    }
    if let Some(open) = elsewhere {
        policy = policy.with_open_elsewhere(open);
    }
    Arc::new(policy)
}

/// Apply a choice from the pill's menu. Returns what to tell the user, if anything.
pub fn apply(policy: &Policy, app: &str, action: &str, seconds: u32) -> Option<String> {
    let now = Instant::now();
    match action {
        "mark" => policy.mark(app).err().map(|e| e.to_string()),
        "unmark" => match policy.unmark(app) {
            Ok(true) => None,
            Ok(false) => Some(format!(
                "{app} is hidden in config.toml ([privacy] sensitive_apps); remove it there."
            )),
            Err(e) => Some(e.to_string()),
        },
        // Only an app that is hidden can be shown: this never widens what is seen
        // beyond undoing a mark the user made.
        "allow" if policy.is_sensitive(app) => {
            let time = (seconds > 0).then(|| Duration::from_secs(u64::from(seconds)));
            policy.allow_for(app, time, now);
            None
        }
        "hide" => {
            policy.hide(app);
            None
        }
        other => {
            tracing::warn!("unknown hidden-apps action `{other}`");
            None
        }
    }
}

/// The policy as the JSON list the overlay's `SetPrivacy` takes.
pub fn snapshot(policy: &Policy) -> String {
    serde_json::to_string(&policy.snapshot(Instant::now())).unwrap_or_else(|_| "[]".into())
}

/// Keep the pill's menu in step with the policy: countdowns, an allow that ran
/// out or ended with its request, and edits to the file. Sends only on change
/// (seconds aside, once a second while a timed allow runs).
pub fn watch(
    policy: Arc<Policy>,
    ui: async_channel::Sender<UiEvent>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut last = String::new();
        loop {
            let now = snapshot(&policy);
            if now != last {
                if ui.send(UiEvent::Privacy(now.clone())).await.is_err() {
                    break;
                }
                last = now;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_marks_allows_and_hides() {
        let policy = Policy::new(&["locked.app".into()], None);
        let now = Instant::now();
        assert_eq!(apply(&policy, "org.signal.Signal.desktop", "mark", 0), None);
        assert!(policy.is_hidden("org.signal.Signal", now));
        apply(&policy, "org.signal.Signal", "allow", 300);
        assert!(!policy.is_hidden("org.signal.Signal", now));
        let json = snapshot(&policy);
        assert!(json.contains(r#""app":"org.signal.signal""#), "{json}");
        assert!(json.contains(r#""allowed":true"#) && json.contains(r#""locked":true"#));
        apply(&policy, "org.signal.Signal", "hide", 0);
        assert!(policy.is_hidden("org.signal.Signal", now));
        apply(&policy, "org.signal.Signal", "allow", 0);
        assert!(!policy.is_hidden("org.signal.Signal", now + Duration::from_secs(99_999)));
        assert_eq!(apply(&policy, "org.signal.Signal", "unmark", 0), None);
        assert!(!policy.is_sensitive("org.signal.Signal"));
    }

    #[test]
    fn config_apps_stay_marked_and_strangers_are_not_allowed() {
        let policy = Policy::new(&["locked.app".into()], None);
        let note = apply(&policy, "locked.app", "unmark", 0).unwrap();
        assert!(note.contains("config.toml"));
        assert!(policy.is_sensitive("locked.app"));
        // "allow" for an app that is not hidden changes nothing.
        apply(&policy, "firefox", "allow", 0);
        assert_eq!(policy.snapshot(Instant::now()).len(), 1);
        assert_eq!(apply(&policy, "firefox", "bogus", 0), None);
    }
}
