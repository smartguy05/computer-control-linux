//! The closed word lists of [`super`]. A place added here lets more clicks run
//! unasked: prove it in `fetching_object_tests.rs` first.

/// What an installer's page, list or link is: opening one runs nothing.
pub(super) const PLACES_ABOUT: &[&str] = &[
    "architectures",
    "area",
    "article",
    "catalog",
    "changelog",
    "checksum",
    "checksums",
    "choices",
    "column",
    "details",
    "directory",
    "docs",
    "documentation",
    "downloads",
    "editions",
    "builds",
    "faq",
    "folder",
    "guide",
    "hash",
    "hashes",
    "heading",
    "help",
    "history",
    "images",
    "index",
    "info",
    "information",
    "instructions",
    "isos",
    "link",
    "links",
    "list",
    "listing",
    "manual",
    "menu",
    "mirror",
    "mirrors",
    "notes",
    "options",
    "overview",
    "page",
    "pages",
    "progress",
    "releases",
    "requirements",
    "results",
    "section",
    "sections",
    "signature",
    "signatures",
    "site",
    "size",
    "sizes",
    "status",
    "tab",
    "table",
    "variants",
    "versions",
    "website",
];

/// Those that are several files: named by themselves beside an installer's folder
/// or list ("the images in the installer folder") they are what is opened.
pub(super) const SEVERAL_FILES: &[&str] = &[
    "builds", "editions", "images", "isos", "releases", "variants", "versions",
];

/// What else may stand between the file's name and a place ("the installer
/// selection page"), beside [`super::super::DESCRIPTION`]. None is a place.
pub(super) const BEFORE_A_PLACE: &[&str] = &[
    "file",
    "files",
    "hybrid",
    "latest",
    "media",
    "network",
    "offline",
    "online",
    "selection",
    "available",
];

/// What may be picked on a page about an installer: which one it is.
pub(super) const PICKS: &[&str] = &[
    "architecture",
    "edition",
    "language",
    "release",
    "variant",
    "version",
];

/// A web page, not the browser's list of downloads or a folder.
pub(super) const WEB: &[&str] = &["page", "site", "website"];
/// A list of files, where a click on a name runs it.
pub(super) const FILE_LISTS: &[&str] = &["directory", "folder", "list", "listing"];

/// The browser's own places for downloads ("the download bubble"), beside
/// "downloads" and "downloaded".
pub(super) const BROWSER_PLACES: &[&str] = &[
    "bar", "bubble", "folder", "history", "list", "manager", "menu", "page", "panel", "popup",
    "shelf", "tab", "tray",
];

/// Said after a verb, naming nothing ("go back to").
pub(super) const ADVERBS: &[&str] = &["again", "back", "down", "over", "up"];

/// Labels of a setup program that [`super::super::ACTING`] cannot hold: the file
/// is called so too ("the setup file").
pub(super) const SETUP: &[&str] = &["setup"];

/// Words between the file's name and such a place ("installer release notes").
/// The last one named may be the file itself, so only looking at it is let go.
pub(super) const BETWEEN: &[&str] = &[
    "build", "disc", "download", "dvd", "edition", "image", "img", "iso", "release", "variant",
    "version",
];

/// What after a place makes it a file again ("the installer downloads file").
pub(super) const FILE_AGAIN: &[&str] = &[
    "app", "file", "files", "icon", "item", "items", "one", "package", "program", "row", "shortcut",
];

/// Verbs that only look, whatever they look at.
pub(super) const LOOKERS: &[&str] = &[
    "browse", "check", "compare", "find", "locate", "look", "read", "scroll", "search", "see",
    "show", "view", "visit",
];
/// Those that open nothing, whatever stands after them. "View the file" may.
pub(super) const ONLY_LOOK: &[&str] = &[
    "browse", "check", "compare", "find", "locate", "look", "scroll", "search", "see",
];

/// Acting words that do nothing to the file as a clause's first verb, when what
/// follows is a place. "Start" is only for a download ([`STARTING`]).
pub(super) const LEADING: &[&str] = &["open", "read", "switch", "use", "view"];
pub(super) const STARTING: &[&str] = &["begin", "restart", "start"];

/// Acting words that are harmless later in a clause about a place ("to read
/// the installer notes", "the installer page to choose the version").
pub(super) const LATER: &[&str] = &[
    "choose", "option", "options", "read", "select", "updates", "use", "view",
];

/// Verbs as `say` tells them, beside [`LEADING_ING`]. Any other is an act.
pub(super) const SAID: &[(&str, &str)] = &[
    ("beginning", "begin"),
    ("choosing", "choose"),
    ("clicking", "click"),
    ("closing", "close"),
    ("comparing", "compare"),
    ("expanding", "expand"),
    ("going", "go"),
    ("opening", "open"),
    ("reading", "read"),
    ("returning", "return"),
    ("scrolling", "scroll"),
    ("selecting", "select"),
    ("showing", "show"),
    ("starting", "start"),
    ("switching", "switch"),
    ("viewing", "view"),
    ("visiting", "visit"),
    ("waiting", "wait"),
];

/// "-ing" words that describe a page, beside [`HARMLESS_ING`].
pub(super) const DESCRIBING: &[&str] = &["containing", "including", "listing", "showing"];
