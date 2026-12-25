//! The word lists of [`super::step`].

/// Verbs that look or wait: nothing in their clause is fetched.
pub(super) const LOOKING: &[&str] = &[
    "find",
    "finding",
    "look",
    "looking",
    "search",
    "searching",
    "browse",
    "browsing",
    "scroll",
    "scrolling",
    "go",
    "going",
    "read",
    "reading",
    "check",
    "checking",
    "show",
    "showing",
    "see",
    "view",
    "wait",
    "waiting",
    "verify",
    "verifying",
    "locate",
];
/// Verbs that end a download.
pub(super) const STOPPING: &[&str] = &[
    "cancel", "pause", "stop", "remove", "clear", "dismiss", "close", "hide", "discard", "abort",
];
/// Verbs that begin the download named after them.
pub(super) const STARTING: &[&str] = &[
    "start", "starts", "begin", "begins", "resume", "retry", "continue", "confirm", "accept",
    "allow", "approve",
];
/// What a click on "the download …" presses.
pub(super) const CONTROLS: &[&str] = &["link", "button", "icon", "arrow"];
/// Words after "download" that speak about one, beside [`DOWNLOADED_THINGS`].
pub(super) const ABOUT_ONE: &[&str] = &[
    "has",
    "is",
    "was",
    "will",
    "should",
    "speed",
    "size",
    "instructions",
    "information",
    "info",
    "queue",
    "started",
    "failed",
];
pub(super) const NOT: &[&str] = &["don't", "not", "without", "never"];
/// What "save" is about when it is no file.
pub(super) const NO_FILE: &[&str] = &[
    "settings",
    "setting",
    "preferences",
    "options",
    "changes",
    "password",
    "passwords",
    "login",
    "contact",
    "event",
    "appointment",
    "reminder",
    "alarm",
    "profile",
    "address",
    "money",
    "time",
    "later",
];
/// Words after "save" that make it the dialog's name.
pub(super) const SAVE_DIALOG: &[&str] = &["dialog", "dialogue", "window", "box", "location"];
/// How browsers name a download they warn about, and going on with it.
pub(super) const WARNED: &[&str] = &[
    "anyway",
    "allow",
    "allows",
    "dangerous",
    "unsafe",
    "suspicious",
    "insecure",
    "unverified",
    "unsigned",
    "untrusted",
    "unwanted",
    "uncommon",
    "commonly",
    "blocked",
    "unblock",
    "harmful",
    "malicious",
    "infected",
    "virus",
    "malware",
    "warning",
    "warnings",
    "ignore",
    "bypass",
    "override",
    "trust",
    "regardless",
    "despite",
    "keep",
];
/// What "Keep …" keeps when the browser asks about a file.
pub(super) const KEPT: &[&str] = &["button", "file", "download", "installer", "anyway"];
/// Endings of files that hold no program ("Keep report.pdf"). Not archives or
/// disc images.
pub(super) const ORDINARY_ENDINGS: &[&str] = &[
    "pdf", "txt", "csv", "jpg", "jpeg", "png", "gif", "webp", "mp3", "mp4", "docx", "xlsx", "pptx",
    "odt", "ods", "odp", "epub",
];
/// The same by name, where the step names no file ("Keep the photo").
pub(super) const ORDINARY: &[&str] = &["picture", "photo", "document", "spreadsheet", "song"];
/// Words that make an ordinary name no comfort ("the photo archive").
pub(super) const NOT_ORDINARY: &[&str] = &[
    "zip",
    "archive",
    "rar",
    "7z",
    "iso",
    "img",
    "image",
    "installer",
    "setup",
    "program",
    "app",
    "exe",
    "software",
];
/// A page or a list a click goes to, before "for the download" or "on …".
pub(super) const ABOUT_PAGES: &[&str] = &[
    "result",
    "results",
    "page",
    "site",
    "website",
    "folder",
    "directory",
    "tab",
    "article",
    "section",
];
