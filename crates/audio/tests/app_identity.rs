//! Audio hints name the running app.
//!
//! Its own process, so choosing `ccwin` here leaves the unit tests as `cclinux`.

use cc_audio::wake::WakeDetector;
use cc_core::app::{self, AppId};
use std::path::Path;

#[test]
fn a_missing_wake_word_names_the_apps_setup_command() {
    app::set(AppId {
        name: "ccwin",
        env_prefix: "CCWIN",
    })
    .unwrap();
    let err = WakeDetector::load(Path::new("/nonexistent/wake.rpw"), 0.5)
        .err()
        .expect("no such file");
    let text = err.to_string();
    assert!(text.contains("`ccwin wakeword setup`"), "{text}");
    assert!(!text.contains("cclinux"), "{text}");
}
