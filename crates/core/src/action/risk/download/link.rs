//! Links to a file: opening one in the browser may download it.

/// Pages, not files, at a link's end.
const PAGES: &[&str] = &["html", "htm", "php", "asp", "aspx", "jsp", "cgi", "xhtml"];

/// Files a browser shows in its window instead of saving them.
const SHOWN: &[&str] = &[
    "pdf", "txt", "xml", "json", "svg", "png", "jpg", "jpeg", "gif", "webp", "avif", "ico", "mp3",
    "ogg", "wav", "mp4", "webm",
];

/// The lowercase ending of the file `url`'s path ends in; `None` for a page,
/// a site or something that is no web address.
fn file_ending(url: &str) -> Option<String> {
    let (_, rest) = url.trim().split_once("://")?;
    let path = rest.split(['?', '#']).next().unwrap_or("");
    let (_, last) = path.rsplit_once('/')?;
    let (stem, ext) = last.rsplit_once('.')?;
    let ext = ext.to_lowercase();
    (!stem.is_empty() && !PAGES.contains(&ext.as_str())).then_some(ext)
}

/// A web link whose path ends in a file (`…/Fedora-41.iso`), not a page.
pub fn is_file_link(url: &str) -> bool {
    file_ending(url).is_some()
}

/// Whether a browser sent to `url` saves a file, as far as the address tells:
/// a PDF or a picture is only shown, and "15.2" ends no file's name.
pub(crate) fn saves_when_opened(url: &str) -> bool {
    file_ending(url).is_some_and(|ext| {
        !SHOWN.contains(&ext.as_str())
            && ext.starts_with(|c: char| c.is_ascii_alphanumeric())
            && ext.chars().any(|c| c.is_ascii_alphabetic())
            && ext.chars().all(|c| c.is_ascii_alphanumeric())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_s_link_is_told_from_a_page() {
        for (url, file, saves) in [
            ("https://a.org/x/FreeBSD-15.2-disc1.iso", true, true),
            ("https://a.org/photos.zip?dl=1#x", true, true),
            ("https://a.org/x.tar.gz", true, true),
            ("https://a.org/song.7z", true, true),
            ("https://a.org/setup.exe", true, true),
            ("https://a.org/manual.pdf", true, false),
            ("https://a.org/index.html", false, false),
            ("https://a.org/releases/15.2", true, false),
            ("https://a.org/releases/", false, false),
            ("https://a.org", false, false),
            ("a.org/x.iso", false, false),
            ("~/Downloads/x.iso", false, false),
        ] {
            assert_eq!(is_file_link(url), file, "{url}");
            assert_eq!(saves_when_opened(url), saves, "{url}");
        }
    }
}
