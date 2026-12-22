//! `cclinux timings [FILE]`: the median, worst and count of every timing part
//! in a log (`cc_core::timing::summary`). Only timing lines are read, so
//! nothing else in the log (what he said, replies, window titles) is printed.

use std::io::BufRead;
use std::path::Path;

/// What `timings` prints for the log on `input`, read line by line (a long
/// journal piped in is never held whole). A line that is not text (a binary
/// journal field) is skipped; a read error is an error, never a silent end.
pub fn report(input: impl BufRead) -> std::io::Result<Vec<String>> {
    let mut failed = None;
    let lines = input
        .split(b'\n')
        .map_while(|l| l.map_err(|e| failed = Some(e)).ok())
        .filter_map(|l| String::from_utf8(l).ok());
    let summary = cc_core::timing::summary::summarize(lines);
    if let Some(e) = failed {
        return Err(e);
    }
    let mut out = vec![format!("Read {} timing lines.", summary.lines)];
    out.extend(summary.report());
    Ok(out)
}

/// Read `file` (standard input when `None`) and print [`report`].
pub fn run(file: Option<&Path>) -> anyhow::Result<()> {
    use anyhow::Context;
    let lines = match file {
        Some(path) => {
            let f = std::fs::File::open(path)
                .with_context(|| format!("cannot read {}", path.display()))?;
            report(std::io::BufReader::new(f))
                .with_context(|| format!("cannot read {}", path.display()))?
        }
        None => report(std::io::stdin().lock()).context("cannot read standard input")?,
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
        let out = report(LOG.as_bytes()).unwrap();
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
            report("hello\n".as_bytes()).unwrap(),
            ["Read 0 timing lines.", "No timing lines found."]
        );
    }

    #[test]
    fn a_line_that_is_not_text_is_skipped() {
        let mut log = LOG.as_bytes().to_vec();
        log.extend_from_slice(&[0xff, 0xfe, b'\n']);
        assert_eq!(report(log.as_slice()).unwrap().len(), 3);
    }

    /// Timing lines, then a failed read (a journal pipe that broke).
    struct Breaks(usize);

    impl std::io::Read for Breaks {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.0 == 0 {
                return Err(std::io::Error::other("pipe broke"));
            }
            self.0 -= 1;
            let line = b"2026-12-22T10:00:00Z  INFO x: turn timing: id 1, total 1200 ms\n";
            buf[..line.len()].copy_from_slice(line);
            Ok(line.len())
        }
    }

    #[test]
    fn a_read_error_is_said_not_a_silent_end() {
        let input = std::io::BufReader::new(Breaks(3));
        let e = report(input).unwrap_err();
        assert!(e.to_string().contains("pipe broke"), "{e}");
    }

    /// An endless log, as a long journal is: lines made as they are read.
    struct Endless(u64);

    impl std::io::Read for Endless {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.0 == 0 {
                return Ok(0);
            }
            self.0 -= 1;
            let line = if self.0.is_multiple_of(2) {
                &b"2026-12-22T10:00:00Z  INFO x: turn timing: id 1, total 1200 ms\n"[..]
            } else {
                &b"2026-12-22T10:00:00Z  INFO x: something else he said\n"[..]
            };
            buf[..line.len()].copy_from_slice(line);
            Ok(line.len())
        }
    }

    #[test]
    fn a_long_log_is_read_as_it_comes() {
        let out = report(std::io::BufReader::new(Endless(200_000))).unwrap();
        assert_eq!(out[0], "Read 100000 timing lines.");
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
