//! The entries, section by section. Labels and help are plain words for a
//! helper setting the computer up for someone with poor sight or memory.

mod control;
mod model;
mod other;
mod voice;

use super::{Applies, Choice, Entry, Kind, Level, Literal, Unit};
use std::sync::LazyLock;

/// Every user-facing key, section by section in the window's order.
static ALL: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    [
        control::ENTRIES,
        voice::ENTRIES,
        other::UI,
        other::PRIVACY,
        other::MEMORY,
        model::ENTRIES,
        other::SCHEDULE,
        other::BACKGROUND,
        model::IMAGE,
        other::REPORT,
    ]
    .concat()
});

pub(super) fn all() -> &'static [Entry] {
    &ALL
}

/// A basic entry that needs a restart and has no safety note; the helpers
/// below change one thing at a time.
const fn entry(key: &'static str, label: &'static str, help: &'static str, kind: Kind) -> Entry {
    Entry {
        key,
        label,
        help,
        kind,
        level: Level::Basic,
        applies: Applies::Restart,
        safety: None,
    }
}

const fn switch(key: &'static str, label: &'static str, help: &'static str) -> Entry {
    entry(key, label, help, Kind::Switch)
}

const fn text(key: &'static str, label: &'static str, help: &'static str) -> Entry {
    entry(key, label, help, Kind::Text)
}

const fn path(key: &'static str, label: &'static str, help: &'static str) -> Entry {
    entry(key, label, help, Kind::Path).advanced()
}

const fn choice(
    key: &'static str,
    label: &'static str,
    help: &'static str,
    options: &'static [Choice],
) -> Entry {
    entry(key, label, help, Kind::Choice(options))
}

/// A whole number from `min` to `max`.
const fn whole(
    key: &'static str,
    label: &'static str,
    help: &'static str,
    (min, max, step): (i64, i64, i64),
    unit: Unit,
) -> Entry {
    entry(
        key,
        label,
        help,
        Kind::Whole {
            min,
            max,
            step,
            unit,
        },
    )
}

/// A decimal number from `min` to `max`.
const fn decimal(
    key: &'static str,
    label: &'static str,
    help: &'static str,
    (min, max, step): (f64, f64, f64),
) -> Entry {
    entry(
        key,
        label,
        help,
        Kind::Decimal {
            min,
            max,
            step,
            unit: Unit::None,
        },
    )
}

/// One option written as a word.
const fn word(value: &'static str, label: &'static str) -> Choice {
    Choice {
        value: Literal::Word(value),
        label,
    }
}

impl Entry {
    /// Shown only with "Advanced" on.
    const fn advanced(mut self) -> Entry {
        self.level = Level::Advanced;
        self
    }

    /// With a safety note beside it.
    const fn safety(mut self, note: &'static str) -> Entry {
        self.safety = Some(note);
        self
    }
}
