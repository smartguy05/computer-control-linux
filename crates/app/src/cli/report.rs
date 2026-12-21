//! `cclinux report [--dry-run] "<what happened>"`: for the helper, to check
//! the `[report]` setup without the voice. `--dry-run` prints the report as it
//! would be sent (redacted) and sends nothing; without it the report is filed,
//! or queued if GitHub cannot be reached. Never asks the user anything: the
//! helper typing the command is the consent.

use anyhow::{Context, bail};
use cc_assistant::report::{About, helper_report, setup_problem, show};
use cc_core::config::{self, Config};
use cc_core::report::{Delivered, Outbox, deliver};
use cc_core::traits::SendFailure;
use cc_core::{CoreError, app};

/// The binary's version and log, for reports (cclinux logs to stderr only).
pub fn about() -> About {
    About {
        version: env!("CARGO_PKG_VERSION").to_string(),
        log: None,
    }
}

pub(super) fn run(cfg: &Config, what: &str, dry_run: bool) -> anyhow::Result<()> {
    let what = if what.trim().is_empty() {
        "(no description given)"
    } else {
        what
    };
    let report = helper_report(cfg, &about(), what);
    if dry_run {
        println!("{}", show(&report));
        // The token is not looked up: a dry run touches no keyring.
        if !cfg.report.enabled {
            eprintln!("\nNote: problem reports are off ([report] enabled = false).");
        } else if let Some(problem) = setup_problem(cfg, true) {
            eprintln!("\nNote: {problem}");
        }
        return Ok(());
    }
    let path = config::config_path()?;
    if !cfg.report.enabled {
        bail!(
            "problem reports are off: set enabled = true in the [report] section of {} \
             (see docs/REPORTS.md)",
            path.display()
        );
    }
    let token = crate::secrets::named("github");
    if let Some(problem) = setup_problem(cfg, token.is_some()) {
        bail!("{problem} The [report] section is in {}.", path.display());
    }
    let tracker = cc_providers::github::GitHub::new(
        token.unwrap_or_default(),
        &cfg.report.repo,
        &cfg.report.files_repo,
        None,
    )?;
    let outbox = Outbox::open(&config::data_dir()?.join("reports"));
    super::runtime()?.block_on(async {
        let now = jiff::Timestamp::now();
        let id = format!("r{}", now.as_millisecond());
        match deliver(&tracker, &report, &id, None, now).await {
            Ok(done) => {
                outbox.record_sent(now)?;
                match done {
                    Delivered::Filed(n) => println!("Filed issue #{n} in {}.", cfg.report.repo),
                    Delivered::Added(n) => println!("Added to the open issue #{n}."),
                }
                Ok(())
            }
            Err(CoreError::Tracker(why, msg)) if why.retry() => {
                outbox
                    .push(&report, None, now)
                    .context("queueing the report")?;
                println!("GitHub could not be reached ({msg}); the report is queued.");
                Ok(())
            }
            Err(CoreError::Tracker(SendFailure::NotSetUp, msg)) => bail!(
                "GitHub refused the token or repository: {msg}. Check report.repo and \
                 `{}` (docs/REPORTS.md).",
                app::current().command("key set github")
            ),
            Err(e) => Err(e.into()),
        }
    })
}
