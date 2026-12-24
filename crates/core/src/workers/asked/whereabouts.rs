//! Where his words put a request: on his screen, in the background, on no
//! desktop at all, or nowhere in particular, which leaves it to the assistant
//! (`background.by_context`). Only his own words count, never a page's or the
//! model's. The rules are fixed by `where_tests.rs`.

use super::Asked;

/// Where a request is to be done, as far as his words say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Where {
    /// He asked for the background, or agreed to it.
    Background,
    /// On his screen: he said so ("on my screen", "open …", "show me …") or
    /// speaks of what is on it ("this page", "that button", "click …").
    Here,
    /// Not for now or not on a desktop: a named time, a timer, a reminder,
    /// something to remember.
    NoDesktop,
    /// They do not say. The assistant decides from what is in view.
    Open,
}

impl Asked {
    /// Where his words put this request; the newest that say it win, and in
    /// one breath a named background wins over "open" and "show me".
    pub fn place(&self) -> Where {
        todo!("background by context")
    }

    /// The request in his own words, for a task the assistant chose the
    /// background for: with our question and his answer when there was one, and
    /// nothing the model or a page added. `None` when his words are not known.
    pub fn task(&self) -> Option<String> {
        todo!("background by context")
    }
}
