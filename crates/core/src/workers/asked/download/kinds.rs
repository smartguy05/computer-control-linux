//! What he may download or save, by the word he uses for it, and
//! whether that is a program.

use super::lists::{DETERMINERS, is};
use super::{is_it, object};

/// Files that hold no program, as he may call them.
pub(super) const FILES: &[&str] = &[
    "file",
    "files",
    "iso",
    "isos",
    "img",
    "pdf",
    "pdfs",
    "zip",
    "document",
    "documents",
    "picture",
    "pictures",
    "photo",
    "photos",
    "image",
    "images",
    "attachment",
    "attachments",
    "ebook",
    "epub",
    "manual",
    "docx",
    "xlsx",
    "csv",
    "mp3",
    "mp4",
    "jpg",
    "png",
];
/// Programs, as he may call them, and their files' endings.
pub(super) const PROGRAMS: &[&str] = &[
    "installer",
    "installers",
    "app",
    "apps",
    "program",
    "programs",
    "software",
    "application",
    "exe",
    "msi",
    "deb",
    "rpm",
    "dmg",
    "appimage",
];
/// More things that are no program: "download <name>" with none of these (nor
/// a word like "the" before it) may be one.
pub(super) const NO_PROGRAM: &[&str] = &[
    "everything",
    "anything",
    "something",
    "nothing",
    "all",
    "one",
    "ones",
    "both",
    "stuff",
    "more",
    "every",
    "each",
    "form",
    "forms",
    "letter",
    "letters",
    "report",
    "reports",
    "statement",
    "statements",
    "invoice",
    "invoices",
    "receipt",
    "receipts",
    "bill",
    "bills",
    "ticket",
    "tickets",
    "book",
    "books",
    "ebooks",
    "guide",
    "guides",
    "handbook",
    "manuals",
    "instructions",
    "recipe",
    "recipes",
    "article",
    "articles",
    "newspaper",
    "magazine",
    "map",
    "maps",
    "music",
    "song",
    "songs",
    "album",
    "podcast",
    "podcasts",
    "video",
    "videos",
    "movie",
    "movies",
    "film",
    "films",
    "wallpaper",
    "wallpapers",
    "font",
    "fonts",
    "data",
    "spreadsheet",
    "spreadsheets",
    "presentation",
    "slides",
    "notes",
    "email",
    "emails",
    "page",
    "pages",
    "checksum",
    "checksums",
    "template",
    "templates",
    "drawing",
    "drawings",
    "pattern",
    "patterns",
    "brochure",
    "catalog",
    "catalogue",
    "calendar",
    "list",
    "work",
];
/// What "save my …" is about when it is no file.
pub(super) const NO_FILE: &[&str] = &[
    "settings",
    "setting",
    "preferences",
    "options",
    "password",
    "passwords",
    "login",
    "contact",
    "contacts",
    "number",
    "event",
    "appointment",
    "reminder",
    "alarm",
    "profile",
    "address",
    "money",
    "time",
    "seat",
    "seats",
    "place",
    "spot",
    "date",
    "day",
    "trip",
    "battery",
    "energy",
    "space",
    "room",
    "trouble",
    "link",
    "bookmark",
    "cart",
    "basket",
    "list",
    "calendar",
    "later",
];

/// Whether what the verb at `i` fetches is a program, or may be one. "It" is
/// what the words `around` it name.
pub(super) fn is_program(w: &[String], i: usize, around: &[String]) -> bool {
    if w[i] == "install" {
        return true;
    }
    let ordinary = |words: &[String]| words.iter().any(|w| is(FILES, w) || is(NO_PROGRAM, w));
    let program = |words: &[String]| words.iter().any(|w| is(PROGRAMS, w));
    let what = object(&w[i + 1..]);
    if what.is_empty() || is_it(what) {
        return program(around) && !ordinary(around);
    }
    // "The manual for the app" is a manual.
    let end = what
        .iter()
        .position(|w| is(&["for", "of", "from", "to", "in", "on", "with"], w));
    let head = &what[..end.unwrap_or(what.len())];
    if program(head) {
        return !(ordinary(head) && !is_a_program_s_file(head));
    }
    if ordinary(what) {
        return false;
    }
    let version = head.last().is_some_and(|w| is(&["version", "release"], w));
    // "Download VLC": a name.
    w[i] == "download" && (version || !is(DETERMINERS, &what[0]))
}

/// "My photo.exe": the ending decides.
fn is_a_program_s_file(head: &[String]) -> bool {
    head.last()
        .is_some_and(|w| is(&["exe", "msi", "deb", "rpm", "dmg", "appimage"], w))
}
