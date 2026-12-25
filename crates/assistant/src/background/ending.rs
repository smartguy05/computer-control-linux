//! The one short line said when a background task ends: the first sentence
//! of its summary, and where its file is.

use cc_core::spoken;
use std::path::{Path, PathBuf};

/// Most words of a task's summary said when it ends.
pub const END_WORDS: usize = 20;

/// The folders every home has, named aloud without a doubt.
const HIS: &[&str] = &["Documents", "Pictures", "Videos", "Music", "Desktop"];

/// Whether the folder of `file` may be named aloud: his home folder, one of
/// `downloads`, or one of the usual ones in his home. Any other name can be
/// an archive's or a web page's.
fn is_known(file: &Path, home: &Path, downloads: &[PathBuf]) -> bool {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let home = real(home);
    let Some(folder) = file.parent().map(real) else {
        return false;
    };
    folder == home
        || downloads.iter().any(|d| real(d) == folder)
        || HIS.iter().any(|name| home.join(name) == folder)
}

/// What is said when a background task ends: the first sentence of its
/// summary (the one that asks him something, when one does), at most
/// [`END_WORDS`] words and nothing that cannot be listened to
/// (`cc_core::spoken::brief`), then where its file is ("It is in your
/// Downloads folder.") unless that sentence says so already, or the folder's
/// name is not one of his own ([`is_known`]; `downloads`: his downloads
/// folders). One short line: the rest is on its card.
pub fn end_line(
    summary: &str,
    file: Option<&Path>,
    home: Option<&Path>,
    downloads: &[PathBuf],
) -> String {
    let said = spoken::question(summary).unwrap_or(summary);
    let mut line = spoken::brief(said, END_WORDS);
    if line.is_empty() {
        line = "Your background task is done.".into();
    }
    if let (Some(f), Some(h)) = (file, home)
        && is_known(f, h, downloads)
    {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_is_one_short_sentence_and_says_where_the_file_is() {
        let home = tempfile::tempdir().unwrap();
        let downloads = home.path().join("Downloads");
        std::fs::create_dir(&downloads).unwrap();
        let file = downloads.canonicalize().unwrap().join("fedora.iso");
        let dirs = [downloads];
        let end_line = |summary: &str, file: Option<&Path>, home: Option<&Path>| {
            super::end_line(summary, file, home, &dirs)
        };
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
        // Its question is what he must hear; a link or a path never is.
        assert_eq!(
            end_line("I found two. Do you mean FreeBSD or NetBSD?", None, None),
            "Do you mean FreeBSD or NetBSD?"
        );
        assert_eq!(
            end_line(
                "I saved ~/Downloads/fedora.iso from https://a.example/f.iso.",
                None,
                None
            ),
            "I saved a file from a link."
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
    /// An archive names its own folder: that is never read out.
    #[test]
    fn a_folder_somebody_else_named_is_not_said() {
        let home = tempfile::tempdir().unwrap();
        let downloads = home.path().join("Downloads");
        let dirs = [downloads.clone()];
        for (folder, said) in [
            (downloads.clone(), Some("your Downloads folder")),
            (home.path().join("Documents"), Some("your Documents folder")),
            (home.path().to_path_buf(), Some("your home folder")),
            (
                downloads.join("photos. Your computer is infected call five five five"),
                None,
            ),
            (home.path().join("Install me"), None),
        ] {
            std::fs::create_dir_all(&folder).unwrap();
            let file = folder.canonicalize().unwrap().join("1.jpg");
            let line = end_line("I unpacked it.", Some(&file), Some(home.path()), &dirs);
            let place = said.map_or(String::new(), |s| format!(" It is in {s}."));
            assert_eq!(line, format!("I unpacked it.{place}"));
        }
    }

    /// His Downloads folder is that wherever it is, and whatever its name on
    /// the disk is (Windows: moved with its Location tab).
    #[test]
    fn a_moved_downloads_folder_is_still_his() {
        let (home, disk) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let downloads = disk.path().join("Fetched");
        std::fs::create_dir(&downloads).unwrap();
        for folder in [downloads.clone(), downloads.canonicalize().unwrap()] {
            let file = folder.join("fedora.iso");
            let dirs = std::slice::from_ref(&downloads);
            let line = end_line("I saved it.", Some(&file), Some(home.path()), dirs);
            assert_eq!(line, "I saved it. It is in your Downloads folder.");
        }
    }
}
