//! The closed word lists of [`super`]. Adding a word to any but [`super::ACTING`] lets
//! more steps run unasked: prove it in `fetching_tests.rs` first.

pub(in super::super) fn is(list: &[&str], word: &str) -> bool {
    list.contains(&word)
}

/// Openings of a `say` line ("I'll download the installer").
pub(super) const ANNOUNCING: &[&[&str]] = &[
    &["i'll"],
    &["i", "will"],
    &["let", "me"],
    &["i'm"],
    &["i", "am"],
];

/// Words that only say how the step is done ("Click Download installer").
pub(super) const POINTING: &[&str] = &["click", "press", "tap", "select", "choose", "on"];

/// Verbs that look for something, fetch it or check on it.
pub(super) const FETCHING: &[&str] = &[
    "find", "look", "search", "browse", "scroll", "download", "save", "check",
];

/// Those verbs as `say` tells them ("Checking the installer download.").
pub(super) const LEADING_ING: &[(&str, &str)] = &[
    ("finding", "find"),
    ("looking", "look"),
    ("searching", "search"),
    ("browsing", "browse"),
    ("downloading", "download"),
    ("saving", "save"),
    ("checking", "check"),
];

/// Words after "download" that make it the downloaded file, not the verb.
pub(in super::super) const DOWNLOADED_THINGS: &[&str] = &[
    "of",
    "notification",
    "entry",
    "item",
    "items",
    "bubble",
    "popup",
    "toast",
    "row",
    "card",
    "icon",
    "result",
    "file",
    "files",
    "complete",
    "completed",
    "finished",
    "done",
    "ready",
];

/// Words right after "check" that make it finding out, not ticking.
pub(super) const CHECKING_THAT: &[&str] = &["if", "whether", "that", "on", "for"];

/// What else "check" may be about: a download, not a box of the installer.
pub(super) const CHECKED: &[&str] = &[
    "download",
    "downloads",
    "downloaded",
    "downloading",
    "progress",
];

/// Where a setup wizard goes on to.
pub(super) const WIZARD_STEPS: &[&str] = &[
    "step",
    "steps",
    "stage",
    "screen",
    "first",
    "last",
    "final",
    "following",
    "previous",
    "finish",
    "done",
    "end",
    "summary",
];

/// Words that end the name of a place ("the download page | for the installer").
pub(super) const PREPOSITIONS: &[&str] = &["for", "of", "in", "on", "at", "from", "to", "with"];

pub(in super::super) const DETERMINERS: &[&str] = &[
    "the", "a", "an", "this", "that", "my", "your", "his", "her", "their",
];

/// Words that make "download" a place or a control, not the file.
pub(in super::super) const DOWNLOAD_PLACES: &[&str] = &[
    "page",
    "pages",
    "site",
    "website",
    "section",
    "tab",
    "link",
    "links",
    "button",
    "folder",
    "folders",
    "directory",
    "location",
    "list",
    "history",
    "manager",
    "panel",
    "progress",
    "menu",
    "area",
    "center",
    "centre",
    "settings",
    "options",
];

/// Folders "to" may name ("save it to Downloads"): nothing in them runs by itself.
pub(super) const PLACES: &[&str] = &["downloads", "documents", "desktop", "disk"];

/// "-ing" words that are not an act on the file; any other one is.
pub(super) const HARMLESS_ING: &[&str] = &[
    "downloading",
    "saving",
    "finishing",
    "looking",
    "searching",
    "finding",
    "checking",
    "browsing",
    "loading",
    "copying",
    "missing",
    "remaining",
    "matching",
    "existing",
];

/// Which computers a file is for, what kind of file it is, its size, checksum
/// and folder: all that may
/// follow a comma or "and" without a verb of its own ("Intel and AMD computers").
pub(super) const DESCRIPTION: &[&str] = &[
    "the",
    "a",
    "for",
    "in",
    "on",
    "from",
    "official",
    "page",
    "site",
    "website",
    "intel",
    "amd",
    "arm",
    "arm64",
    "aarch64",
    "amd64",
    "x64",
    "x86",
    "i386",
    "64",
    "32",
    "bit",
    "64bit",
    "32bit",
    "apple",
    "silicon",
    "mac",
    "macs",
    "macos",
    "windows",
    "linux",
    "freebsd",
    "ubuntu",
    "debian",
    "fedora",
    "android",
    "chromebook",
    "chromebooks",
    "computer",
    "computers",
    "pc",
    "pcs",
    "laptop",
    "laptops",
    "desktops",
    "machine",
    "machines",
    "server",
    "servers",
    "device",
    "devices",
    "processor",
    "processors",
    "cpu",
    "cpus",
    "system",
    "systems",
    "iso",
    "img",
    "image",
    "images",
    "version",
    "versions",
    "edition",
    "release",
    "stable",
    "lts",
    "about",
    "kb",
    "mb",
    "gb",
    "mib",
    "gib",
    "its",
    "checksum",
    "checksums",
    "is",
    "downloads",
];

/// Ends of site names, whose dots end no sentence.
pub(in super::super) const SITE_ENDS: &[&str] = &[
    "com", "org", "net", "io", "dev", "edu", "gov", "uk", "de", "eu",
];

/// The same for disc images. A program's ending is not here.
pub(super) const IMAGE_ENDS: &[&str] = &["iso", "img", "xz"];

/// Program endings [`super::super::words::PROGRAMS`] lacks. An address is read
/// as one word, so these are looked for in it too.
pub(super) const OTHER_PROGRAMS: &[&str] = &[
    ".rpm",
    ".run",
    ".sh",
    ".jar",
    ".snap",
    ".flatpak",
    ".flatpakref",
    ".apk",
    ".msixbundle",
    ".appxbundle",
    ".appinstaller",
    ".hta",
    ".js",
    ".lnk",
    ".reg",
];

/// Chords that only move about, find, save or show the downloads. Any other key
/// may open what is selected (Enter, Space, Ctrl+O) or press a dialog's button
/// (Alt+R, Y).
pub(super) const QUIET_CHORDS: &[&str] = &[
    "ctrl+j",
    "ctrl+shift+y",
    "ctrl+f",
    "ctrl+g",
    "ctrl+l",
    "ctrl+s",
    "ctrl+t",
    "ctrl+h",
    "ctrl+tab",
    "ctrl+home",
    "ctrl+end",
    "tab",
    "shift+tab",
    "escape",
    "esc",
    "up",
    "down",
    "left",
    "right",
    "home",
    "end",
    "pageup",
    "pagedown",
    "page_up",
    "page_down",
    "f3",
    "f5",
    "alt+left",
    "alt+right",
];
