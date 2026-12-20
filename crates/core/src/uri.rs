//! Small pure helpers for `file://` URIs, shared by the file index (in the
//! desktop crate) and the recent-files list (in `cc-tools`).

use std::path::PathBuf;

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

/// Paths from lines holding one `file://` URI each (leading spaces allowed);
/// other lines are ignored.
pub fn file_uri_lines(output: &str) -> Vec<PathBuf> {
    output
        .lines()
        .filter_map(|l| l.trim().strip_prefix("file://"))
        .map(|p| PathBuf::from(percent_decode(p)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_uris_and_ignores_headers() {
        let out = "Files:\n  file:///home/u/My%20Docs/budget.xlsx\n\n  file:///home/u/a%2Bb.txt\nResults: 2\n";
        assert_eq!(
            file_uri_lines(out),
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
