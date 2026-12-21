//! `cclinux report --dry-run "<what happened>"`: prints the report the helper
//! would get, redacted, and sends nothing (no token, no network). The binary
//! runs with its config and data folders in a temporary directory, so the
//! user's real config, keyring and data are never read.

use std::process::Command;

const KEY: &str = "sk-ant-api03-Zx9Qw8Er7Ty6Ui5Op4As3Df2Gh1Jk0Lz";

fn cclinux(home: &std::path::Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_cclinux"));
    c.env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env_remove("CCLINUX_GITHUB_TOKEN");
    c
}

#[test]
fn a_dry_run_prints_a_redacted_report_and_sends_nothing() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("config/cclinux");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("config.toml"),
        "[report]\nenabled = true\nrepo = \"helper/reports\"\nreporter = \"Grandpa\"\n",
    )
    .unwrap();
    let out = cclinux(home.path())
        .args([
            "--demo",
            "report",
            "--dry-run",
            &format!("the email would not open, key {KEY}"),
        ])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains("[Grandpa]"), "{stdout}");
    assert!(stdout.contains("reporter: Grandpa"), "{stdout}");
    assert!(stdout.contains("auto-report"), "{stdout}");
    assert!(
        stdout.contains(&format!("v{}", env!("CARGO_PKG_VERSION"))),
        "{stdout}"
    );
    assert!(stdout.contains("the email would not open"), "{stdout}");
    assert!(
        !stdout.contains(KEY) && !stderr.contains(KEY),
        "{stdout}\n{stderr}"
    );
}

#[test]
fn a_report_without_reports_set_up_says_why() {
    let home = tempfile::tempdir().unwrap();
    let out = cclinux(home.path())
        .args(["--demo", "report", "it broke"])
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!out.status.success(), "nothing could be sent: {text}");
    assert!(text.contains("[report]"), "{text}");
}
