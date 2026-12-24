//! What he hears and sees at the end of a download or copy.
//!
//! A file's name can come from a web page. It is never spoken, and in the
//! notification it is plain text on one line, cut when long, after words of
//! ours.

use cc_core::transfer::Ended;
use std::path::Path;

/// The key of the notification's one button. It shows the file in its folder
/// (`AppLauncher::show_in_folder`), never opening the file.
pub const OPEN_FOLDER: &str = "folder=Open folder";

/// Longest file name shown, in characters.
pub const MAX_NAME: usize = 80;

/// The desktop notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub body: String,
    /// [`OPEN_FOLDER`], when there is a finished file.
    pub buttons: Vec<String>,
}

/// What he called the thing in `request`, to name its download by: "free BSD
/// ISO" of "download the free BSD ISO". `None` when he named nothing, or
/// nothing short that can be said. Only ever his own words: never call it with
/// a request the model wrote (`cc_core::workers::is_model_worded`).
pub fn thing(_request: &str) -> Option<String> {
    todo!("his words for the thing")
}

/// The one spoken line, at most `cc_core::spoken::MAX_WORDS` words. `thing`:
/// [`thing`]. Never a file's name.
pub fn spoken(_ended: &Ended, _thing: Option<&str>) -> String {
    todo!("the spoken end")
}

/// The notification; `home` for the folder's words.
pub fn notice(_ended: &Ended, _home: Option<&Path>) -> Notice {
    todo!("the shown end")
}
