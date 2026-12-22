//! Reading and writing the config file in the app's folders (XDG on Linux).

use super::Config;
use crate::app::{self, AppId};
use crate::error::{CoreError, Result};
use std::path::{Path, PathBuf};

fn dirs() -> Result<directories::ProjectDirs> {
    directories::ProjectDirs::from("", "", app::name())
        .ok_or_else(|| CoreError::Config("cannot find the home directory".into()))
}

/// `~/.config/<app>` (Windows: `%APPDATA%\<app>\config`)
pub fn config_dir() -> Result<PathBuf> {
    Ok(dirs()?.config_dir().to_path_buf())
}

/// `~/.local/share/<app>` (Windows: `%LOCALAPPDATA%\<app>\data`, which is not
/// copied between computers: models and caches are large).
pub fn data_dir() -> Result<PathBuf> {
    Ok(dirs()?.data_local_dir().to_path_buf())
}

/// How the config file names a file the app keeps in its data folder by default,
/// e.g. the whisper model (`rel` = `models/ggml-base.en.bin`).
///
/// On Linux this is exactly `~/.local/share/<app>/<rel>`, written with `~` and not
/// resolved, as config files have always said (it does not follow `$XDG_DATA_HOME`).
/// Elsewhere it is the full path inside the app's local data folder (on Windows
/// `%LOCALAPPDATA%\<app>\data\<rel>`). Either way [`super::expand_home`] turns it
/// into the file to open.
pub fn default_data_file(app: AppId, rel: &str) -> String {
    #[cfg(windows)]
    if let Some(dirs) = directories::ProjectDirs::from("", "", app.name) {
        let path = rel
            .split('/')
            .fold(dirs.data_local_dir().to_path_buf(), |p, part| p.join(part));
        return path.display().to_string();
    }
    format!("~/.local/share/{}/{rel}", app.name)
}

/// `~/.config/<app>/config.toml`, or the file named by `<PREFIX>_CONFIG`
/// (`CCLINUX_CONFIG`, `CCWIN_CONFIG`: `app::current().env_var("CONFIG")`).
pub fn config_path() -> Result<PathBuf> {
    config_path_from(std::env::var_os(app::current().env_var("CONFIG")))
}

/// The config file given the value of `<PREFIX>_CONFIG`: that path when it is
/// set and not blank (`~/` expanded), else the default
/// `~/.config/<app>/config.toml`.
pub fn config_path_from(env: Option<std::ffi::OsString>) -> Result<PathBuf> {
    if let Some(value) = env.as_deref().and_then(|v| v.to_str()) {
        let value = value.trim();
        if !value.is_empty() {
            return Ok(crate::home::expand_home(value));
        }
    } else if let Some(value) = env.filter(|v| !v.is_empty()) {
        // Not valid UTF-8: use it as it is.
        return Ok(PathBuf::from(value));
    }
    Ok(config_dir()?.join("config.toml"))
}

/// Load the config, or defaults when the file does not exist.
pub fn load() -> Result<Config> {
    load_from(&config_path()?)
}

/// Load from a specific path; a missing file yields defaults.
pub fn load_from(path: &Path) -> Result<Config> {
    match std::fs::read_to_string(path) {
        Ok(text) => super::parse(&text).map_err(|e| match e {
            CoreError::Config(why) => CoreError::Config(format!("{}: {why}", path.display())),
            other => other,
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(e.into()),
    }
}

/// Write the config, creating parent directories.
pub fn save_to(path: &Path, config: &Config) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = toml::to_string_pretty(config).map_err(|e| CoreError::Config(e.to_string()))?;
    std::fs::write(path, text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ApproveBy, ConfirmPolicy, ProviderKind, VoiceMode};

    const CCWIN: AppId = AppId {
        name: "ccwin",
        env_prefix: "CCWIN",
    };

    #[cfg(unix)]
    #[test]
    fn default_data_files_keep_their_linux_spelling() {
        assert_eq!(
            default_data_file(AppId::CCLINUX, "models/ggml-base.en.bin"),
            "~/.local/share/cclinux/models/ggml-base.en.bin"
        );
        assert_eq!(
            default_data_file(CCWIN, "voices/v.onnx"),
            "~/.local/share/ccwin/voices/v.onnx"
        );
    }

    #[test]
    fn default_data_files_live_in_the_apps_folder() {
        for app in [AppId::CCLINUX, CCWIN] {
            let path = crate::config::expand_home(&default_data_file(app, "models/a.bin"));
            assert!(path.is_absolute(), "{}", path.display());
            assert!(
                path.ends_with(Path::new("models").join("a.bin")),
                "{}",
                path.display()
            );
            assert!(
                path.components().any(|c| c.as_os_str() == app.name),
                "{} is not in the {} folder",
                path.display(),
                app.name
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn default_data_files_are_local_app_data_on_windows() {
        let local = directories::ProjectDirs::from("", "", "ccwin").unwrap();
        let path = crate::config::expand_home(&default_data_file(CCWIN, "models/a.bin"));
        assert!(
            path.starts_with(local.data_local_dir()),
            "{}",
            path.display()
        );
    }

    #[cfg(windows)]
    #[test]
    fn data_is_kept_in_local_app_data_on_windows() {
        // Models and caches are large: they must not roam between computers.
        let local = directories::ProjectDirs::from("", "", "cclinux").unwrap();
        assert_eq!(data_dir().unwrap(), local.data_local_dir());
    }

    #[cfg(unix)]
    #[test]
    fn linux_voice_defaults_are_unchanged() {
        let v = crate::config::VoiceConfig::default();
        assert_eq!(
            v.whisper_model,
            "~/.local/share/cclinux/models/ggml-base.en.bin"
        );
        assert_eq!(
            v.piper_voice,
            "~/.local/share/cclinux/voices/en_US-lessac-medium.onnx"
        );
    }

    #[test]
    fn default_config_round_trips() {
        let c = Config::default();
        let text = toml::to_string_pretty(&c).unwrap();
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), c);
    }

    #[test]
    fn folders_are_named_after_the_default_app() {
        for dir in [config_dir().unwrap(), data_dir().unwrap()] {
            assert!(
                dir.components().any(|c| c.as_os_str() == "cclinux"),
                "{}",
                dir.display()
            );
        }
    }

    #[test]
    fn missing_file_gives_defaults() {
        let c = load_from(Path::new("/nonexistent/cclinux.toml")).unwrap();
        assert_eq!(c, Config::default());
        assert!(!c.control.allow_actions, "actions must be off by default");
        assert!(c.control.confirm_each_step);
    }

    #[test]
    fn new_install_safety_defaults_are_unchanged() {
        let c = Config::default();
        assert!(!c.control.screen_context);
        assert!(!c.control.allow_actions);
        assert_eq!(c.control.confirm_policy(), ConfirmPolicy::Every);
        assert_eq!(
            c.control.approve_by,
            ApproveBy::Card,
            "voice approval is opt-in"
        );
        assert!(!c.voice.wake);
        assert!(!c.memory.learn);
        assert!(!c.memory.gnome_recents);
        assert!(c.privacy.sensitive_apps.is_empty());
        assert!(
            !c.report.enabled,
            "problem reports send data: off unless chosen"
        );
    }

    #[test]
    fn spoken_approval_settings_have_safe_defaults() {
        let c = Config::default();
        assert_eq!(c.control.approve_window_ms, 15_000);
        assert_eq!(c.control.approve_retries, 2);
        // An old config file without the new keys parses to the same defaults.
        let old: Config =
            toml::from_str("[control]\nconfirm = \"risky\"\nreview_seconds = 5\n").unwrap();
        assert_eq!(old.control.approve_by, ApproveBy::Card);
        assert_eq!(old.control.approve_window_ms, 15_000);
        assert_eq!(old.control.approve_retries, 2);
        assert_eq!(old.control.review_seconds, 5);
    }

    #[test]
    fn spoken_approval_settings_parse() {
        let c: Config = toml::from_str(
            "[control]\napprove_by = \"voice\"\napprove_window_ms = 20000\napprove_retries = 1\n",
        )
        .unwrap();
        assert_eq!(c.control.approve_by, ApproveBy::Voice);
        assert_eq!(c.control.approve_window_ms, 20_000);
        assert_eq!(c.control.approve_retries, 1);
        let both: Config = toml::from_str("[control]\napprove_by = \"both\"\n").unwrap();
        assert_eq!(both.control.approve_by, ApproveBy::Both);
        assert!(toml::from_str::<Config>("[control]\napprove_by = \"maybe\"\n").is_err());
    }

    #[test]
    fn background_section_has_defaults() {
        let c: Config = toml::from_str("[background]\nidle_minutes = 3\n").unwrap();
        assert!(c.background.enabled);
        assert_eq!(c.background.idle_minutes, 3);
        assert_eq!((c.background.width, c.background.height), (1920, 1080));
    }

    #[test]
    fn longest_spoken_command_is_configurable() {
        let c: Config = toml::from_str("[voice]\nsilence_ms = 900\n").unwrap();
        assert_eq!(c.voice.max_command_secs, 120);
        assert_eq!(
            c.voice.turn_check,
            crate::config::TurnCheck::Off,
            "sends words to OpenAI: off unless chosen"
        );
        assert_eq!(c.voice.thinking_pause_ms, 4000);
        let c: Config = toml::from_str("[voice]\nmax_command_secs = 300\n").unwrap();
        assert_eq!(c.voice.max_command_secs, 300);
    }

    #[test]
    fn partial_file_and_roundtrip() {
        let dir = std::env::temp_dir().join(format!("cclinux-test-{}", std::process::id()));
        let path = dir.join("config.toml");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &path,
            "[model]\nprovider = \"anthropic\"\n[voice]\nmode = \"live\"\n",
        )
        .unwrap();
        let mut c = load_from(&path).unwrap();
        assert_eq!(c.model.provider, ProviderKind::Anthropic);
        assert_eq!(c.model.model_id(), "claude-sonnet-5-5");
        assert_eq!(c.voice.mode, VoiceMode::Live);
        c.control.max_steps = 7;
        save_to(&path, &c).unwrap();
        assert_eq!(load_from(&path).unwrap().control.max_steps, 7);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod example_tests {
    #[test]
    fn example_config_parses() {
        let text = include_str!("../../../../packaging/config.example.toml");
        let c: crate::config::Config =
            toml::from_str(text).expect("packaging/config.example.toml must parse");
        assert!(!c.control.allow_actions);
        assert!(c.control.screen_context);
        assert_eq!(c.control.approve_by, crate::config::ApproveBy::Card);
        // The new keys are documented there, commented out with their defaults.
        assert!(!c.report.enabled, "the example keeps reports off");
        assert_eq!(
            c.profile, None,
            "the example keeps the profile commented out"
        );
        for key in [
            "approve_by",
            "approve_window_ms",
            "approve_retries",
            "[report]",
            "files_repo",
            "reporter_email",
            "helper_name",
            "max_per_day",
            // The eyes-free profile and its keys, commented out.
            "profile = \"eyes_free\"",
            "speech_rate",
            "narrate_steps",
            "describe_for_listening",
            "cues",
            "state_cues",
            "spoken_adjustments",
            "idle_reminder_minutes",
            "big_key",
            "stop_hotkey",
            "high_contrast",
            "\"if_key\"",
            // The pause keys (graded wait, carry-on, learnt pace).
            "turn_send_at",
            "turn_wait_below",
            "carry_on_ms",
            "adapt_pauses",
        ] {
            assert!(
                text.contains(key),
                "config.example.toml should mention {key}"
            );
        }
    }
}
