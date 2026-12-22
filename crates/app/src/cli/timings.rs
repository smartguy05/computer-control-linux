//! `cclinux timings [FILE]`: the median, worst and count of every timing part
//! in a log (`cc_core::timing::summary`). Only timing lines are read, so
//! nothing else in the log (what he said, replies, window titles) is printed.

use std::io::BufRead;
use std::path::Path;

/// What `timings` prints for the log on `input`.
pub fn report(input: impl BufRead) -> Vec<String> {
    // A line that is not text (a binary journal field) is skipped.
    let lines: Vec<String> = input
        .split(b'\n')
        .map_while(Result::ok)
        .filter_map(|l| String::from_utf8(l).ok())
        .collect();
    let summary = cc_core::timing::summary::summarize(lines.iter().map(String::as_str));
    let mut out = vec![format!("Read {} timing lines.", summary.lines)];
    out.extend(summary.report());
    out
}

/// Read `file` (standard input when `None`) and print [`report`].
pub fn run(file: Option<&Path>) -> anyhow::Result<()> {
    use anyhow::Context;
    let lines = match file {
        Some(path) => {
            let f = std::fs::File::open(path)
                .with_context(|| format!("cannot read {}", path.display()))?;
            report(std::io::BufReader::new(f))
        }
        None => report(std::io::stdin().lock()),
    };
    for line in lines {
        println!("{line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "\
2026-12-22T10:00:00.1Z  INFO cc_assistant::session: turn timing: id 1, first audio 900 ms, total 1200 ms
2026-12-22T10:00:01.1Z  INFO cc_assistant::voice: turn check: 0.90 finished for \"call Rosalind\"
2026-12-22T10:00:02.1Z  INFO cc_assistant::session: turn timing: id 2, first audio 2100 ms, total 5000 ms
not a log line at all
";

    #[test]
    fn sums_up_the_timing_lines_only() {
        let out = report(LOG.as_bytes());
        assert_eq!(
            out,
            [
                "Read 2 timing lines.",
                "first audio: median 1500 ms, worst 2100 ms (2)",
                "total: median 3100 ms, worst 5000 ms (2)",
            ]
        );
        assert!(!out.join("\n").contains("Rosalind"));
    }

    #[test]
    fn a_log_without_timings_says_so() {
        assert_eq!(
            report("hello\n".as_bytes()),
            ["Read 0 timing lines.", "No timing lines found."]
        );
    }

    #[test]
    fn a_line_that_is_not_text_is_skipped() {
        let mut log = LOG.as_bytes().to_vec();
        log.extend_from_slice(&[0xff, 0xfe, b'\n']);
        assert_eq!(report(log.as_slice()).len(), 3);
    }

    #[test]
    fn the_commands_parse() {
        use crate::cli::{Args, Command};
        use clap::Parser;
        let a = Args::try_parse_from(["cclinux", "timings", "/tmp/log.txt"]).unwrap();
        assert!(matches!(
            a.command,
            Some(Command::Timings { file: Some(_) })
        ));
        let a = Args::try_parse_from(["cclinux", "timings"]).unwrap();
        assert!(matches!(a.command, Some(Command::Timings { file: None })));
        let a = Args::try_parse_from(["cclinux", "doctor", "--timings"]).unwrap();
        assert!(matches!(
            a.command,
            Some(Command::Doctor { timings: true, .. })
        ));
    }
}
