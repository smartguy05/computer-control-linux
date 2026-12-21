//! `<app> report --dry-run "<what happened>"`: the report as it would be sent,
//! for the helper to check the setup (no voice, nothing sent).

use super::About;
use cc_core::config::Config;

/// The report for `what` as text: title, labels and body, redacted as sent.
pub fn preview(cfg: &Config, about: &About, what: &str) -> String {
    let _ = (cfg, about, what);
    todo!("problem reports: preview")
}
