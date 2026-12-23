//! The one short line said when a background task ends: the first sentence
//! of its summary, and where its file is.

use std::path::Path;

/// Most words of a task's summary said when it ends.
pub const END_WORDS: usize = 20;

/// What is said when a background task ends: the first sentence of its
/// summary ([`first_sentence`]), at most [`END_WORDS`] words, then where its
/// file is ("It is in your Downloads folder.") unless that sentence says so
/// already. One short line: the rest is on its card.
pub fn end_line(summary: &str, file: Option<&Path>, home: Option<&Path>) -> String {
    let first = first_sentence(summary).unwrap_or("Your background task is done.");
    let words: Vec<&str> = first.split_whitespace().collect();
    let mut line = words[..words.len().min(END_WORDS)].join(" ");
    if words.len() > END_WORDS {
        line = line.trim_end_matches([',', ';', ':']).to_string();
        line.push('…');
    } else if !line.ends_with(['.', '!', '?']) {
        line.push('.');
    }
    if let (Some(f), Some(h)) = (file, home) {
        let folder = cc_tools::handoff::result::folder_words(f, h);
        let bare = folder
            .trim_start_matches("your ")
            .trim_start_matches("the ")
            .to_lowercase();
        if !line.to_lowercase().contains(&bare) {
            line.push_str(&format!(" It is in {folder}."));
        }
    }
    line
}

/// The first sentence of `text`: up to a `.`, `!` or `?` followed by a space
/// or the end, or a line's end. A number's point ("$212.50", "41.1") or a
/// file name ("fedora.iso") never ends it. `None` when there is nothing.
pub fn first_sentence(text: &str) -> Option<&str> {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    let mut chars = line.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let ends =
            matches!(c, '.' | '!' | '?') && chars.peek().is_none_or(|(_, n)| n.is_whitespace());
        if ends {
            return Some(&line[..at + c.len_utf8()]);
        }
    }
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_is_one_short_sentence_and_says_where_the_file_is() {
        let home = tempfile::tempdir().unwrap();
        let downloads = home.path().join("Downloads");
        std::fs::create_dir(&downloads).unwrap();
        let file = downloads.canonicalize().unwrap().join("fedora.iso");
        let long = "I downloaded the Fedora Workstation 41 live image for x86_64 from the official mirror using the browser, which took about four minutes. It is 2.3 GB.";
        let line = end_line(long, Some(&file), Some(home.path()));
        assert!(line.ends_with("It is in your Downloads folder."), "{line}");
        assert!(!line.contains("2.3 GB"), "one sentence: {line}");
        let said = line.split_whitespace().count();
        assert!(said <= END_WORDS + 7, "{said} words: {line}");
        assert_eq!(
            end_line("Cheapest is $212", None, Some(home.path())),
            "Cheapest is $212."
        );
        assert_eq!(end_line("  ", None, None), "Your background task is done.");
        // A number's point, a version or a file name never ends the sentence.
        assert_eq!(
            end_line(
                "The cheapest flight is $212.50 on Delta. It leaves at 9.",
                None,
                None
            ),
            "The cheapest flight is $212.50 on Delta."
        );
        assert_eq!(
            end_line("Fedora 41.1 is ready. It is 2.3 GB.", None, None),
            "Fedora 41.1 is ready."
        );
        assert_eq!(end_line("It is 2.3 GB.", None, None), "It is 2.3 GB.");
        assert_eq!(
            end_line("I saved fedora.iso for you. Done.", None, None),
            "I saved fedora.iso for you."
        );
        // Where the file is is said once.
        assert_eq!(
            end_line(
                "I saved the Fedora ISO in your Downloads folder. It is big.",
                Some(&file),
                Some(home.path())
            ),
            "I saved the Fedora ISO in your Downloads folder."
        );
    }
}
