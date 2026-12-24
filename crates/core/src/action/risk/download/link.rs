//! Links to a file: opening one in the browser may download it.

/// Files a browser saves instead of showing. A closed list: "Node.js",
/// "Booking.com", "index.shtml" and "README.md" end pages.
const SAVED: &[&str] = &[
    // Images of disks and archives.
    "iso",
    "img",
    "qcow2",
    "vdi",
    "vmdk",
    "vhd",
    "vhdx",
    "ova",
    "zip",
    "zipx",
    "gz",
    "tgz",
    "bz2",
    "tbz",
    "xz",
    "txz",
    "zst",
    "lz4",
    "7z",
    "rar",
    "tar",
    "cab",
    "bin",
    "torrent",
    // Programs.
    "exe",
    "msi",
    "msix",
    "msixbundle",
    "appx",
    "appxbundle",
    "appinstaller",
    "bat",
    "cmd",
    "ps1",
    "vbs",
    "scr",
    "hta",
    "reg",
    "lnk",
    "dmg",
    "pkg",
    "deb",
    "rpm",
    "appimage",
    "run",
    "sh",
    "jar",
    "snap",
    "flatpak",
    "flatpakref",
    "apk",
    "ipa",
    "crx",
    "xpi",
    // Documents, checksums, media and fonts it does not show.
    "doc",
    "docx",
    "xls",
    "xlsx",
    "xlsm",
    "ppt",
    "pptx",
    "odt",
    "ods",
    "odp",
    "rtf",
    "csv",
    "epub",
    "mobi",
    "azw3",
    "psd",
    "sha256",
    "sha512",
    "md5",
    "sig",
    "mkv",
    "avi",
    "mov",
    "wmv",
    "flac",
    "m4a",
    "ttf",
    "otf",
];

/// Pages, not files, at a link's end.
const PAGES: &[&str] = &["html", "htm", "php", "asp", "aspx", "jsp", "cgi", "xhtml"];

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

/// Whether `name` is that of a file a browser saves ("disc1.iso"), in lower case.
pub(super) fn is_saved_name(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(stem, ext)| !stem.is_empty() && SAVED.contains(&ext))
}

/// Whether a browser sent to `url` saves a file, as far as the address tells:
/// a PDF or a picture is only shown.
pub(crate) fn saves_when_opened(url: &str) -> bool {
    file_ending(url).is_some_and(|ext| SAVED.contains(&ext.as_str()))
}

/// Whether `text`, typed in the address bar, is one link and nothing else, to a
/// file the browser then saves.
pub(crate) fn is_typed_file_link(text: &str) -> bool {
    text.split_whitespace().count() == 1 && saves_when_opened(text)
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
            ("https://en.wikipedia.org/wiki/Node.js", true, false),
            ("https://en.wikipedia.org/wiki/Booking.com", true, false),
            ("https://a.org/index.shtml", true, false),
            ("https://a.org/view.do?id=1", true, false),
            ("https://a.org/x.jspx", true, false),
            ("https://github.com/a/b/blob/main/README.md", true, false),
            ("https://a.org/Tool.AppImage", true, true),
            ("https://a.org/letter.docx", true, true),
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
