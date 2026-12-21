//! `<app> report --dry-run "<what happened>"`: the report as it would be sent,
//! for the helper to check the setup (no voice, nothing sent).

use super::About;
use super::facts::{facts, hidden_names};
use cc_core::config::Config;
use cc_core::report::{Reason, Report, build};

/// The report the helper's `<app> report "<what happened>"` sends.
pub fn helper_report(cfg: &Config, about: &About, what: &str) -> Report {
    let hidden = hidden_names(&cfg.privacy.sensitive_apps);
    build(&facts(cfg, about, Reason::Asked, what, Vec::new(), hidden))
}

/// The report for `what` as text: title, labels and body, redacted as sent.
pub fn preview(cfg: &Config, about: &About, what: &str) -> String {
    show(&helper_report(cfg, about, what))
}

/// `report` as the dry run prints it.
pub fn show(report: &Report) -> String {
    format!(
        "Title:  {}\nLabels: {}\n\n{}",
        report.title,
        report.labels.join(", "),
        report.body
    )
}
