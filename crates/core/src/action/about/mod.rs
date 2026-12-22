//! What an approval is for, in plain words (SPEC §4.1): the step, the content
//! at stake (the text Enter will submit, the text about to be typed, the
//! button a click presses by its label) and, for a background task, where it
//! happens. One [`About`] feeds the card, the panel's bar and the spoken
//! question, so they always agree.
//!
//! Everything in an [`About`] has been through [`crate::memory::guard::redact`]
//! (keys, card numbers, the memory guard's secrets) and text typed into a
//! password field is never kept at all ([`Stake::Password`]). It never holds
//! coordinates. Typing into or clicking on a hidden app is refused before any
//! question (the desktop's guard), so no hidden app's content reaches it.
//!
//! Bounds: a card shows up to [`CARD_CHARS`] of the content (long text is
//! shortened in the middle with its length said; multi-line prose is its first
//! line and its line count; a command is shown in full up to the bound). A
//! spoken question says the [`About::gist`] (up to [`SPOKEN_CHARS`]; a command
//! is read in full up to [`CARD_CHARS`], since approving an unseen command is
//! exactly the risk) and offers "say: what is it" when [`About::has_more`].

use crate::action::Action;

#[cfg(test)]
mod tests;

/// The most of the content a card or panel shows.
pub const CARD_CHARS: usize = 240;
/// The most of prose content a spoken question says.
pub const SPOKEN_CHARS: usize = 80;

/// Where a background step happens, as far as the task knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// The page's site: its host only ("example.com"), never a path, query,
    /// user name or password.
    Site(String),
    /// An app by its name ("Terminal").
    App(String),
}

impl Place {
    /// The site of `url` ("https://user:pw@www.example.com/a?b" →
    /// `Site("example.com")`); `None` for anything without a web host
    /// (`about:blank`, `file://`, `chrome://`).
    pub fn site_of(url: &str) -> Option<Place> {
        let _ = url;
        None
    }

    /// "on example.com", "in Terminal".
    pub fn words(&self) -> String {
        String::new()
    }
}

/// The content a step puts at stake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stake {
    /// Text the step types, or that its Enter submits (redacted).
    Text(String),
    /// A command its Enter will run (redacted): the type step's wording names a
    /// command or a terminal, or the place is a terminal app.
    Command(String),
    /// Typed into a password field (the type step's wording names a password,
    /// passcode or PIN): never read back, said as "a password".
    Password,
    /// The button or link a click presses, by its label ("Download" of "Click
    /// the Download button").
    Label(String),
}

/// What an approval is for. Build it with [`about`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    /// What will happen, in plain words, sentence case, no final full stop:
    /// "Press Enter to send what was typed", "Press Enter to run this command",
    /// "Click the Download button". Never coordinates.
    pub what: String,
    /// The content at stake, if any.
    pub stake: Option<Stake>,
    /// Where it happens (background tasks), if known.
    pub place: Option<Place>,
}

/// What approving `action` (after `previous`) does, at `place`.
pub fn about(action: &Action, previous: Option<&Action>, place: Option<Place>) -> About {
    let _ = previous;
    About {
        what: action.label(),
        stake: None,
        place,
    }
}

impl About {
    /// The card's title: [`what`](Self::what) and the place ("Press Enter to
    /// run this command in Terminal").
    pub fn title(&self) -> String {
        self.what.clone()
    }

    /// The content as a card shows it, bounded by [`CARD_CHARS`] ("a password"
    /// for [`Stake::Password`]); `None` without content.
    pub fn shown(&self) -> Option<String> {
        None
    }

    /// The content as a spoken question says it: prose up to [`SPOKEN_CHARS`],
    /// a command up to [`CARD_CHARS`].
    pub fn gist(&self) -> Option<String> {
        None
    }

    /// The content in full up to [`CARD_CHARS`], for "what is it" (lines
    /// joined for speech); `None` without content.
    pub fn full(&self) -> Option<String> {
        None
    }

    /// Whether [`full`](Self::full) says more than [`gist`](Self::gist): the
    /// spoken question then offers "say: what is it".
    pub fn has_more(&self) -> bool {
        false
    }
}

/// `text` within `max` characters: when longer, its start and its end with
/// "…" between them and its length said ("(1000 characters)").
pub fn shorten(text: &str, max: usize) -> String {
    let _ = max;
    text.to_string()
}

/// Multi-line `text` as its first line and its line count ("Dear Sam, … (3
/// lines)"), within `max` characters; one line is [`shorten`]ed.
pub fn summarise(text: &str, max: usize) -> String {
    shorten(text, max)
}
