//! Which program is running: `cclinux`, `ccwin`, ...
//!
//! The shared crates name things after the app: its folders (`ProjectDirs`), the
//! `Pictures/<name>` output folder, temp files, thread names, the HTTP user agent
//! and hints such as "run `cclinux key set openai`". The binary calls [`set`] once
//! at startup. Until then (and in every test that does not set it) the app is
//! [`AppId::CCLINUX`], so Linux behaviour does not depend on anyone calling it.

use crate::error::{CoreError, Result};
use std::path::PathBuf;
use std::sync::OnceLock;

/// The running program's name and the prefix of its environment variables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppId {
    /// Lower case, no spaces: used in folder, file and command names.
    pub name: &'static str,
    /// Upper case, e.g. `CCLINUX` for `CCLINUX_LOG`.
    pub env_prefix: &'static str,
}

impl AppId {
    /// The Linux app, and the default.
    pub const CCLINUX: AppId = AppId {
        name: "cclinux",
        env_prefix: "CCLINUX",
    };

    /// `CCLINUX_LOG` for `"LOG"`.
    pub fn env_var(&self, suffix: &str) -> String {
        format!("{}_{suffix}", self.env_prefix)
    }

    /// The environment variable holding the named secret `name` (a token that
    /// is not a model provider's key): `CCLINUX_GITHUB_TOKEN` for `"github"`.
    pub fn secret_var(&self, name: &str) -> String {
        format!("{}_{}_TOKEN", self.env_prefix, name.to_ascii_uppercase())
    }

    /// The command line a user should type: `cclinux key set openai` for `"key set openai"`.
    pub fn command(&self, args: &str) -> String {
        format!("{} {args}", self.name)
    }

    /// A temp file of its own for each call: `$TMPDIR/cclinux-stt-<pid>-<n>.wav`
    /// for `("stt", "wav")`, `n` counting up in this process, so two
    /// transcriptions at once (the wake word check and a command) never write
    /// or delete each other's file.
    pub fn temp_path(&self, stem: &str, ext: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "{}-{stem}-{}-{n}.{ext}",
            self.name,
            std::process::id()
        ))
    }

    /// A thread name: `cclinux-mic` for `"mic"`.
    pub fn thread_name(&self, role: &str) -> String {
        format!("{}-{role}", self.name)
    }

    /// The HTTP user agent: `cclinux/0.1.0` for `"0.1.0"`.
    pub fn user_agent(&self, version: &str) -> String {
        format!("{}/{version}", self.name)
    }
}

/// Holds the app once it is chosen. One process-wide instance backs [`set`] and
/// [`current`]; tests use their own so they never change it.
#[derive(Debug, Default)]
pub struct Slot(OnceLock<AppId>);

impl Slot {
    pub const fn new() -> Self {
        Slot(OnceLock::new())
    }

    /// Choose the app. Choosing the same one again is fine; a different one is an
    /// error and changes nothing (folders and names already handed out stay right).
    pub fn set(&self, id: AppId) -> Result<()> {
        let chosen = *self.0.get_or_init(|| id);
        if chosen == id {
            Ok(())
        } else {
            Err(CoreError::Config(format!(
                "the app is already {}; it cannot become {}",
                chosen.name, id.name
            )))
        }
    }

    /// The chosen app, or [`AppId::CCLINUX`] when none was.
    pub fn get(&self) -> AppId {
        self.0.get().copied().unwrap_or(AppId::CCLINUX)
    }
}

static APP: Slot = Slot::new();

/// Choose the running app, once, at startup. See [`Slot::set`].
pub fn set(id: AppId) -> Result<()> {
    APP.set(id)
}

/// The running app ([`AppId::CCLINUX`] unless the binary chose another).
pub fn current() -> AppId {
    APP.get()
}

/// Shorthand for `current().name`.
pub fn name() -> &'static str {
    current().name
}

#[cfg(test)]
mod tests {
    use super::*;

    const CCWIN: AppId = AppId {
        name: "ccwin",
        env_prefix: "CCWIN",
    };

    #[test]
    fn named_secrets_have_one_variable_per_app() {
        assert_eq!(AppId::CCLINUX.secret_var("github"), "CCLINUX_GITHUB_TOKEN");
        assert_eq!(CCWIN.secret_var("github"), "CCWIN_GITHUB_TOKEN");
        assert_eq!(CCWIN.secret_var("GitHub"), "CCWIN_GITHUB_TOKEN");
    }

    #[test]
    fn the_default_is_cclinux() {
        assert_eq!(Slot::new().get(), AppId::CCLINUX);
        assert_eq!(AppId::CCLINUX.name, "cclinux");
        assert_eq!(AppId::CCLINUX.env_prefix, "CCLINUX");
        assert_eq!(current(), AppId::CCLINUX, "no unit test sets the global");
        assert_eq!(name(), "cclinux");
    }

    #[test]
    fn set_once_then_same_again_is_fine() {
        let slot = Slot::new();
        slot.set(CCWIN).unwrap();
        assert_eq!(slot.get(), CCWIN);
        slot.set(CCWIN).unwrap();
        assert_eq!(slot.get(), CCWIN);
    }

    #[test]
    fn a_second_different_app_is_refused() {
        let slot = Slot::new();
        slot.set(CCWIN).unwrap();
        let err = slot.set(AppId::CCLINUX).unwrap_err();
        assert!(matches!(err, CoreError::Config(_)), "{err:?}");
        assert!(err.to_string().contains("ccwin"), "{err}");
        assert_eq!(slot.get(), CCWIN, "unchanged");
    }

    #[test]
    fn setting_cclinux_explicitly_matches_the_default() {
        let slot = Slot::new();
        slot.set(AppId::CCLINUX).unwrap();
        assert_eq!(slot.get(), AppId::CCLINUX);
    }

    #[test]
    fn names_for_cclinux_are_unchanged() {
        let id = AppId::CCLINUX;
        assert_eq!(id.env_var("LOG"), "CCLINUX_LOG");
        assert_eq!(id.command("key set openai"), "cclinux key set openai");
        assert_eq!(id.command("wakeword setup"), "cclinux wakeword setup");
        assert_eq!(id.thread_name("mic"), "cclinux-mic");
        assert_eq!(id.thread_name("speaker"), "cclinux-speaker");
        assert_eq!(id.user_agent("1.2.3"), "cclinux/1.2.3");
        let pid = std::process::id();
        let path = id.temp_path("stt", "wav");
        assert_eq!(path.parent(), Some(std::env::temp_dir().as_path()));
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        assert!(name.starts_with(&format!("cclinux-stt-{pid}-")), "{name}");
        assert!(name.ends_with(".wav"), "{name}");
    }

    #[test]
    fn each_temp_file_is_its_own() {
        // Two whisper runs at once (the wake word check, the command) must
        // never share a file.
        let id = AppId::CCLINUX;
        assert_ne!(id.temp_path("stt", "wav"), id.temp_path("stt", "wav"));
    }

    #[test]
    fn names_follow_the_app() {
        assert_eq!(CCWIN.env_var("LOG"), "CCWIN_LOG");
        assert_eq!(CCWIN.command("key set gemini"), "ccwin key set gemini");
        assert_eq!(CCWIN.thread_name("mic"), "ccwin-mic");
        assert_eq!(CCWIN.user_agent("0.1.0"), "ccwin/0.1.0");
        let pid = std::process::id();
        let name = CCWIN.temp_path("tts", "wav");
        let name = name.file_name().unwrap().to_string_lossy();
        assert!(name.starts_with(&format!("ccwin-tts-{pid}-")), "{name}");
    }
}
