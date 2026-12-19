//! Reading and writing the config file under XDG directories.

use super::Config;
use crate::error::{CoreError, Result};
use std::path::{Path, PathBuf};

fn dirs() -> Result<directories::ProjectDirs> {
    directories::ProjectDirs::from("", "", "cclinux")
        .ok_or_else(|| CoreError::Config("cannot find the home directory".into()))
}

/// `~/.config/cclinux`
pub fn config_dir() -> Result<PathBuf> {
    Ok(dirs()?.config_dir().to_path_buf())
}

/// `~/.local/share/cclinux`
pub fn data_dir() -> Result<PathBuf> {
    Ok(dirs()?.data_dir().to_path_buf())
}

/// `~/.config/cclinux/config.toml`
pub fn config_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("config.toml"))
}

/// Load the config, or defaults when the file does not exist.
pub fn load() -> Result<Config> {
    load_from(&config_path()?)
}

/// Load from a specific path; a missing file yields defaults.
pub fn load_from(path: &Path) -> Result<Config> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            toml::from_str(&text).map_err(|e| CoreError::Config(format!("{}: {e}", path.display())))
        }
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
    use crate::config::{ProviderKind, VoiceMode};

    #[test]
    fn missing_file_gives_defaults() {
        let c = load_from(Path::new("/nonexistent/cclinux.toml")).unwrap();
        assert_eq!(c, Config::default());
        assert!(!c.control.allow_actions, "actions must be off by default");
        assert!(c.control.confirm_each_step);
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
        assert!(
            !c.voice.turn_check,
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
    }
}
