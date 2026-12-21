//! A binary that is not cclinux gets its own folders, names and hints.
//!
//! This test binary is its own process, so choosing `ccwin` here does not touch
//! the unit tests, which all run as the default `cclinux`.

use cc_core::app::{self, AppId};
use cc_core::config::{self, VoiceConfig};
use std::path::Path;

const CCWIN: AppId = AppId {
    name: "ccwin",
    env_prefix: "CCWIN",
};

fn as_ccwin() {
    app::set(CCWIN).expect("every test chooses the same app");
}

fn named_ccwin(dir: &Path) -> bool {
    dir.components().any(|c| c.as_os_str() == "ccwin")
        && !dir.components().any(|c| c.as_os_str() == "cclinux")
}

#[test]
fn the_chosen_app_sticks() {
    as_ccwin();
    assert_eq!(app::current(), CCWIN);
    assert_eq!(app::name(), "ccwin");
    assert!(app::set(AppId::CCLINUX).is_err(), "cannot switch later");
    assert_eq!(app::name(), "ccwin");
}

#[test]
fn folders_are_the_apps_own() {
    as_ccwin();
    let config_dir = config::config_dir().unwrap();
    let data_dir = config::data_dir().unwrap();
    assert!(named_ccwin(&config_dir), "{}", config_dir.display());
    assert!(named_ccwin(&data_dir), "{}", data_dir.display());
    assert_eq!(
        config::config_path().unwrap(),
        config_dir.join("config.toml")
    );
}

#[test]
fn default_model_files_are_in_the_apps_data_folder() {
    as_ccwin();
    let v = VoiceConfig::default();
    for file in [&v.whisper_model, &v.piper_voice] {
        let path = config::expand_home(file);
        assert!(named_ccwin(&path), "{file} -> {}", path.display());
        assert!(path.is_absolute(), "{}", path.display());
    }
    assert_eq!(
        v.whisper_model,
        config::default_data_file(CCWIN, "models/ggml-base.en.bin")
    );
    assert_eq!(
        v.piper_voice,
        config::default_data_file(CCWIN, "voices/en_US-lessac-medium.onnx")
    );
}

#[test]
fn a_config_file_without_voice_paths_uses_the_apps_defaults() {
    as_ccwin();
    let c: config::Config = toml::from_str("[voice]\nsilence_ms = 700\n").unwrap();
    assert_eq!(c.voice.whisper_model, VoiceConfig::default().whisper_model);
    assert!(c.voice.whisper_model.contains("ccwin"));
}
