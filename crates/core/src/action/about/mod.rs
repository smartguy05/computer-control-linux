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
//! spoken question says the [`About::gist`] (up to [`SPOKEN_CHARS`]) and
//! offers "say: what is it" when [`About::has_more`].
//!
//! A command is never read out (B2, the owner on 2026-12-22: the listener does
//! not know the command line): what it does is said in plain words
//! ([`crate::action::command::describe`], a fixed table, never the model's
//! wording), with the warnings its whole command earns ([`About::warnings`]);
//! the card shows the plain words first and the exact command under them;
//! only "read the command" reads it ([`About::command`]).

use crate::action::command::{Plain, describe};
use crate::action::{Action, ActionKind, Button};
use crate::memory::guard::redact;
use crate::session::question::{chord_words, is_submit_after_typing};

mod bounds;
pub(crate) mod fetched;
#[cfg(test)]
mod tests;
mod words;

use bounds::{joined, multi_line};
pub use bounds::{shorten, summarise};

/// The most of the content a card or panel shows.
pub const CARD_CHARS: usize = 240;
/// The most of prose content a spoken question says.
pub const SPOKEN_CHARS: usize = 80;

/// Said and shown for text typed into a password field.
const A_PASSWORD: &str = "a password";

/// Said for a site whose name has letters outside plain ASCII, or is in
/// punycode (`xn--`): read aloud it could sound just like the site he knows.
pub const UNUSUAL_SITE: &str = "a site with an unusual name";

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
    /// (`about:blank`, `file://`, `chrome://`). A host with letters outside
    /// plain ASCII or a punycode label is [`UNUSUAL_SITE`], never its name.
    pub fn site_of(url: &str) -> Option<Place> {
        let (scheme, rest) = url.trim().split_once("://")?;
        if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
            return None;
        }
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        let host = authority.rsplit('@').next().unwrap_or("");
        // A port, but not inside an IPv6 literal's brackets.
        let host = match host.rfind(':') {
            Some(i) if !host[i..].contains(']') => &host[..i],
            _ => host,
        };
        let host = host.to_lowercase();
        let host = host.strip_prefix("www.").unwrap_or(&host);
        let ok = !host.is_empty()
            && host
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '.' | '-' | '[' | ']' | ':'));
        if !ok {
            return None;
        }
        let plain = host.is_ascii() && !host.split('.').any(|l| l.starts_with("xn--"));
        Some(Place::Site(if plain {
            host.to_string()
        } else {
            UNUSUAL_SITE.to_string()
        }))
    }

    /// "on example.com", "in Terminal".
    pub fn words(&self) -> String {
        match self {
            Place::Site(host) => format!("on {host}"),
            Place::App(name) => format!("in {name}"),
        }
    }
}

/// The content a step puts at stake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stake {
    /// Text the step types, or that its Enter submits (redacted).
    Text(String),
    /// A command its Enter will run (redacted): the text itself is a command
    /// line ([`crate::action::command::is_command_line`]), whatever the
    /// wording or the place, or the type step's wording names a command or a
    /// terminal, or the place is a terminal app.
    Command(String),
    /// Typed into a password field (the type step's wording names a password,
    /// passcode, PIN or a sign-in) or text that looks like a credential: never
    /// read back, said as "a password".
    Password,
    /// The button or link a click presses, by its label ("Download" of "Click
    /// the Download button").
    Label(String),
}

/// What an approval is for. Build it with [`about`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    /// What will happen, in plain words, sentence case, no final full stop:
    /// "Press Enter to send what was typed", "Download a file from
    /// example.com" (a command in plain words),
    /// "Click the Download button". Never coordinates.
    pub what: String,
    /// The content at stake, if any.
    pub stake: Option<Stake>,
    /// Where it happens (background tasks), if known.
    pub place: Option<Place>,
}

/// What approving `action` (after `previous`) does, at `place`.
pub fn about(action: &Action, previous: Option<&Action>, place: Option<Place>) -> About {
    let terminal = words::is_terminal(place.as_ref());
    let (what, stake) = match action.action {
        ActionKind::Key if is_submit_after_typing(action, previous) => {
            let stake = previous.map(|p| typed_stake(p, terminal));
            let keys = chord_words(action.text.as_deref().unwrap_or("Return"));
            let what = match &stake {
                // What it does, never the chord or the command.
                Some(Stake::Command(c)) => upper_first(&describe(c).sentence),
                Some(Stake::Password) => format!("Press {keys} to send a password"),
                _ => format!("Press {keys} to send what was typed"),
            };
            (what, stake)
        }
        ActionKind::Key => (
            format!(
                "Press {}",
                chord_words(action.text.as_deref().unwrap_or(""))
            ),
            None,
        ),
        ActionKind::Type => {
            let stake = typed_stake(action, terminal);
            let what = match &stake {
                Stake::Command(_) => "Type this command",
                Stake::Password => "Type a password",
                _ => "Type this text",
            };
            (what.to_string(), Some(stake))
        }
        ActionKind::Click => match own_words(action) {
            Some(m) => {
                // The label from the whole wording: never cut by the bound.
                let stake = words::label_of(&m).map(Stake::Label);
                (bounded(m), stake)
            }
            None => (click_words(action), None),
        },
        ActionKind::Scroll => {
            let way = if action.pixels.unwrap_or(0) > 0 {
                "up"
            } else {
                "down"
            };
            (format!("Scroll {way}"), None)
        }
        // The place is where the last page was, not where the file is.
        ActionKind::Tool if let Some(w) = fetched::words(action, previous, "a file") => {
            return About {
                what: upper_first(&w),
                stake: None,
                place: None,
            };
        }
        ActionKind::Tool => (
            format!("Use the {} tool", action.name.as_deref().unwrap_or("next")),
            None,
        ),
        _ => (
            own_words(action).map_or_else(|| "Do the next step".into(), bounded),
            None,
        ),
    };
    About { what, stake, place }
}

/// "download a file" → "Download a file".
fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The step's own message, redacted, without its final full stop.
fn own_words(action: &Action) -> Option<String> {
    let m = action.message.as_deref()?.trim();
    let m = redact(m.trim_end_matches(['.', '!']).trim_end());
    (!m.is_empty()).then_some(m)
}

/// Wording as [`About::what`] says it: bounded by [`SPOKEN_CHARS`] (it is the
/// card's title and the spoken question's start).
fn bounded(words: String) -> String {
    shorten(&words, SPOKEN_CHARS)
}

/// A click without wording: "Click on the screen", "Double-click on the screen".
fn click_words(action: &Action) -> String {
    let how = match (
        action.double == Some(true),
        action.button.unwrap_or_default(),
    ) {
        (true, _) => "Double-click",
        (false, Button::Right) => "Right-click",
        (false, Button::Middle) => "Middle-click",
        (false, Button::Left) => "Click",
    };
    format!("{how} on the screen")
}

/// What the `type` step `typed` puts at stake: a password (never kept: its
/// wording names a password or a sign-in, or the text looks like a credential,
/// [`words::looks_like_secret`]), a command (chosen from the text itself, so
/// no wording turns one into text read aloud), or text; redacted.
fn typed_stake(typed: &Action, terminal: bool) -> Stake {
    let raw = typed.text.as_deref().unwrap_or("");
    if words::names_password(typed) || words::looks_like_secret(raw) {
        return Stake::Password;
    }
    let text = redact(raw);
    if terminal || words::names_command(typed) || crate::action::command::is_command_line(raw) {
        Stake::Command(text)
    } else {
        Stake::Text(text)
    }
}

impl About {
    /// The card's title: [`what`](Self::what) and the place ("List the files
    /// here in Terminal").
    pub fn title(&self) -> String {
        match &self.place {
            Some(p) if !self.what.is_empty() => format!("{} {}", self.what, p.words()),
            _ => self.what.clone(),
        }
    }

    /// The content as a card shows it, bounded by [`CARD_CHARS`] ("a password"
    /// for [`Stake::Password`]); `None` without content.
    pub fn shown(&self) -> Option<String> {
        Some(match self.stake.as_ref()? {
            Stake::Text(t) if multi_line(t) => summarise(t, CARD_CHARS),
            Stake::Text(t) => shorten(t.trim(), CARD_CHARS),
            // Every line kept: the whole command is what is approved.
            Stake::Command(c) => shorten(c.trim(), CARD_CHARS),
            Stake::Password => A_PASSWORD.into(),
            Stake::Label(l) => l.clone(),
        })
    }

    /// The content as a spoken question says it: prose up to [`SPOKEN_CHARS`],
    /// a command in plain words ([`Plain::sentence`]).
    pub fn gist(&self) -> Option<String> {
        Some(match self.stake.as_ref()? {
            Stake::Text(t) if multi_line(t) => summarise(t, SPOKEN_CHARS),
            Stake::Text(t) => shorten(t.trim(), SPOKEN_CHARS),
            Stake::Command(c) => describe(c).sentence,
            Stake::Password => A_PASSWORD.into(),
            Stake::Label(l) => l.clone(),
        })
    }

    /// The content in full up to [`CARD_CHARS`], for "what is it" (lines
    /// joined for speech; a command's plain [`Plain::detail`], never the
    /// command); `None` without content.
    pub fn full(&self) -> Option<String> {
        Some(match self.stake.as_ref()? {
            Stake::Text(t) => shorten(&joined(t, " "), CARD_CHARS),
            Stake::Command(c) => describe(c).detail,
            Stake::Password => A_PASSWORD.into(),
            Stake::Label(l) => l.clone(),
        })
    }

    /// Whether [`full`](Self::full) says more than [`gist`](Self::gist): the
    /// spoken question then offers "say: what is it". Never for a command:
    /// its question stays short ("what is it" still answers).
    pub fn has_more(&self) -> bool {
        !matches!(self.stake, Some(Stake::Command(_))) && self.full() != self.gist()
    }

    /// A command in plain words, with its warnings; `None` for other content.
    pub fn plain(&self) -> Option<Plain> {
        match self.stake.as_ref()? {
            Stake::Command(c) => Some(describe(c)),
            _ => None,
        }
    }

    /// The warnings the whole command earns, each a fixed sentence ("It
    /// deletes files."), always said and shown; none for other content.
    pub fn warnings(&self) -> Vec<&'static str> {
        self.plain()
            .map(|p| p.warnings.iter().map(|w| w.sentence()).collect())
            .unwrap_or_default()
    }

    /// The command itself, lines joined, up to [`CARD_CHARS`]: read out only
    /// when he asks ("read the command"); `None` for other content.
    pub fn command(&self) -> Option<String> {
        match self.stake.as_ref()? {
            Stake::Command(c) => Some(shorten(&joined(c, "; "), CARD_CHARS)),
            _ => None,
        }
    }

    /// Whether the content is typed text or a command (not a password or a
    /// label): what a question reads back.
    pub fn is_typed(&self) -> bool {
        matches!(self.stake, Some(Stake::Text(_) | Stake::Command(_)))
    }
}
