//! Full-text lookups through GNOME's file index (`localsearch search`), for words inside files.

use std::path::PathBuf;
use std::time::Duration;

const TIMEOUT: Duration = Duration::from_secs(8);

/// Paths from `localsearch search` output: one `file://` URI per line, other lines ignored.
pub fn parse(output: &str) -> Vec<PathBuf> {
    output
        .lines()
        .filter_map(|l| l.trim().strip_prefix("file://"))
        .map(|p| PathBuf::from(percent_decode(p)))
        .collect()
}

/// Decode `%20`-style escapes. Malformed escapes are kept as they are.
pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(hex) = s.get(i + 1..i + 3)
            && let Ok(b) = u8::from_str_radix(hex, 16)
        {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Ask the index. Returns nothing (not an error) when it is missing, slow or fails.
pub async fn search(words: &[String], limit: usize) -> Vec<PathBuf> {
    if words.is_empty() {
        return Vec::new();
    }
    let mut cmd = tokio::process::Command::new("localsearch");
    cmd.arg("search")
        .arg("--files")
        .arg("--limit")
        .arg(limit.to_string())
        .args(words)
        .env("NO_COLOR", "1")
        .kill_on_drop(true);
    match tokio::time::timeout(TIMEOUT, cmd.output()).await {
        Ok(Ok(out)) if out.status.success() => parse(&String::from_utf8_lossy(&out.stdout)),
        Ok(Ok(out)) => {
            tracing::debug!("localsearch failed: {}", out.status);
            Vec::new()
        }
        Ok(Err(e)) => {
            tracing::debug!("localsearch unavailable: {e}");
            Vec::new()
        }
        Err(_) => {
            tracing::debug!("localsearch timed out");
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_uris_and_ignores_headers() {
        let out = "Files:\n  file:///home/u/My%20Docs/budget.xlsx\n\n  file:///home/u/a%2Bb.txt\nResults: 2\n";
        assert_eq!(
            parse(out),
            [
                PathBuf::from("/home/u/My Docs/budget.xlsx"),
                PathBuf::from("/home/u/a+b.txt")
            ]
        );
    }

    #[test]
    fn decodes_utf8_and_keeps_bad_escapes() {
        assert_eq!(percent_decode("caf%C3%A9"), "café");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
    }
}
