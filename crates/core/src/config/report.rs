//! `[report]`: problem reports to the helper's private GitHub repository. Off by
//! default, like everything else that sends data off the machine. The token is
//! never here: it lives in the keyring (`<app> key set github`) or the
//! `<APP>_GITHUB_TOKEN` environment variable.

use serde::{Deserialize, Serialize};

/// Said for the helper when `helper_name` is empty.
pub const DEFAULT_HELPER: &str = "your helper";

/// Where problem reports go and who they are from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReportConfig {
    /// Offer and send problem reports at all.
    pub enabled: bool,
    /// The private repository issues are filed in: `"owner/name"`.
    pub repo: String,
    /// A second private repository screenshots are committed to (`"owner/name"`).
    /// Empty: a screenshot is never offered.
    pub files_repo: String,
    /// The user's name, as the helper knows them: title prefix and label.
    pub reporter: String,
    /// The user's email, put in the report body when set.
    pub reporter_email: String,
    /// Who is told ("Should I let Anthony know?"). Empty: "your helper".
    pub helper_name: String,
    /// Most reports offered or sent in a day (queued ones count too).
    pub max_per_day: u32,
}

impl Default for ReportConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            repo: String::new(),
            files_repo: String::new(),
            reporter: String::new(),
            reporter_email: String::new(),
            helper_name: String::new(),
            max_per_day: 3,
        }
    }
}

impl ReportConfig {
    /// The helper's name as spoken: `helper_name`, or [`DEFAULT_HELPER`].
    pub fn helper(&self) -> &str {
        match self.helper_name.trim() {
            "" => DEFAULT_HELPER,
            name => name,
        }
    }

    /// `repo` split into owner and name, when it is `"owner/name"`.
    pub fn repo_parts(&self) -> Option<(&str, &str)> {
        split_repo(&self.repo)
    }

    /// Whether a screenshot can ever be offered (`files_repo` is set).
    pub fn pictures(&self) -> bool {
        split_repo(&self.files_repo).is_some()
    }
}

/// `"owner/name"` → `("owner", "name")`; anything else (blank parts, more
/// slashes, spaces) is `None`.
pub fn split_repo(repo: &str) -> Option<(&str, &str)> {
    let (owner, name) = repo.trim().split_once('/')?;
    let ok = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    (ok(owner) && ok(name)).then_some((owner, name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn reports_are_off_by_default_and_old_files_parse() {
        let c = Config::default();
        assert!(!c.report.enabled, "reports send data: off unless chosen");
        assert_eq!(c.report.max_per_day, 3);
        assert!(c.report.repo.is_empty() && c.report.files_repo.is_empty());
        let old: Config = toml::from_str("[control]\nconfirm = \"risky\"\n").unwrap();
        assert_eq!(old.report, ReportConfig::default());
    }

    #[test]
    fn the_section_parses() {
        let c: Config = toml::from_str(
            "[report]\nenabled = true\nrepo = \"helper/reports\"\nfiles_repo = \"helper/report-files\"\n\
             reporter = \"Grandpa\"\nreporter_email = \"g@example.com\"\nhelper_name = \"Anthony\"\nmax_per_day = 2\n",
        )
        .unwrap();
        assert!(c.report.enabled);
        assert_eq!(c.report.repo_parts(), Some(("helper", "reports")));
        assert!(c.report.pictures());
        assert_eq!(c.report.helper(), "Anthony");
        assert_eq!(c.report.max_per_day, 2);
    }

    #[test]
    fn the_helper_and_repo_have_safe_fallbacks() {
        let mut r = ReportConfig::default();
        assert_eq!(r.helper(), DEFAULT_HELPER);
        r.helper_name = "  ".into();
        assert_eq!(r.helper(), DEFAULT_HELPER, "blank is no name");
        assert!(!r.pictures(), "no files repo: no screenshot is offered");
        for bad in [
            "",
            "reports",
            "/reports",
            "helper/",
            "a/b/c",
            "helper reports",
        ] {
            r.repo = bad.into();
            assert_eq!(r.repo_parts(), None, "{bad:?}");
        }
        r.repo = " helper/reports ".into();
        assert_eq!(r.repo_parts(), Some(("helper", "reports")));
    }
}
