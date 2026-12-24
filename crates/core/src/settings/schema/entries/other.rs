//! `[ui]`, `[privacy]`, `[memory]`, `[schedule]`, `[background]` and `[report]`.

use super::{decimal, entry, path, switch, text, whole};
use crate::settings::schema::{Entry, Kind, Unit};

pub(super) const UI: &[Entry] = &[
    entry(
        "ui.hotkey",
        "Key to talk",
        "The key or keys that start a request, such as <Super><Alt>space.",
        Kind::Chord,
    ),
    entry(
        "ui.stop_hotkey",
        "Key to stop",
        "The key or keys that stop everything at once; blank for the usual one.",
        Kind::Chord,
    ),
    entry(
        "ui.big_key",
        "One big key",
        "Press it to talk, press it when asked to mean no, hold it to stop; blank for none.",
        Kind::Chord,
    ),
    decimal(
        "ui.scale",
        "Size of the assistant's cards",
        "How big its cards and buttons are on Windows: 1 is normal, 2 is twice as big.",
        (0.5, 4.0, 0.25),
    ),
    switch(
        "ui.high_contrast",
        "High contrast cards",
        "Stronger colours for its cards on Windows, easier to see.",
    ),
    switch(
        "ui.tray",
        "Show the tray icon",
        "The icon at the top of the screen with Show, Settings, Stop and Quit.",
    )
    .advanced(),
    path(
        "ui.output_dir",
        "Where it saves files",
        "The folder for pictures, charts and reports it makes; blank for the usual one.",
    ),
];

pub(super) const PRIVACY: &[Entry] = &[
    entry(
        "privacy.sensitive_apps",
        "Hidden apps",
        "Apps the assistant may not see or touch, one per line (such as org.signal.Signal).",
        Kind::List,
    )
    .safety("Each app here is blurred for the assistant; taking one off lets it see that app."),
    whole(
        "privacy.allow_minutes",
        "How long \"Allow once\" lasts",
        "When a hidden app is shown once outside a request, it is hidden again after this.",
        (1, 120, 1),
        Unit::Minutes,
    )
    .advanced(),
];

pub(super) const MEMORY: &[Entry] = &[
    switch(
        "memory.enabled",
        "Use what it remembers",
        "Use what it has remembered about you and the things you open.",
    ),
    switch(
        "memory.learn",
        "Learn from what you say",
        "Remember lasting facts, likes and routines you mention.",
    )
    .safety("What you say is sent for one more short request when it sounds worth keeping."),
    switch(
        "memory.gnome_recents",
        "Know your recent files",
        "Use the list of files you opened lately to know what you work with.",
    )
    .safety("The names of your recent files may be sent to the AI service."),
    whole(
        "memory.core_chars",
        "Memory in every request",
        "The most remembered text sent with every request.",
        (0, 10000, 100),
        Unit::Characters,
    )
    .advanced(),
    whole(
        "memory.match_chars",
        "Memory that fits a request",
        "The most remembered text added when it fits what you ask.",
        (0, 10000, 100),
        Unit::Characters,
    )
    .advanced(),
    text(
        "memory.learn_model",
        "Model for learning",
        "A cheaper model of the same service for learning; blank for the main one.",
    )
    .advanced(),
];

pub(super) const SCHEDULE: &[Entry] = &[
    switch(
        "schedule.enabled",
        "Reminders",
        "Remind you of things at the time you asked, and run scheduled tasks.",
    ),
    whole(
        "schedule.snooze_minutes",
        "Snooze time",
        "How much later a reminder comes back when you press Snooze.",
        (1, 240, 1),
        Unit::Minutes,
    ),
    whole(
        "schedule.missed_after_minutes",
        "Missed after",
        "A reminder due longer ago than this counts as missed (the computer was off).",
        (1, 240, 1),
        Unit::Minutes,
    )
    .advanced(),
];

pub(super) const BACKGROUND: &[Entry] = &[
    switch(
        "background.enabled",
        "Background tasks",
        "Do \"in the background\" requests on a hidden screen of their own.",
    ),
    switch(
        "background.by_context",
        "Choose the background by itself",
        "Find, download and look things up on the hidden screen when nothing about it is open on yours.",
    ),
    switch(
        "background.announce",
        "Say when a background task is done",
        "Say the result aloud when a background task finishes.",
    ),
    switch(
        "background.tell_when_done",
        "Tell me when a download is done",
        "Say and show when a download or copy you asked for is really done, or stopped partway.",
    ),
    whole(
        "background.stall_minutes",
        "A download has stopped after",
        "Say a download or copy stopped when nothing more of it came for this many minutes.",
        (1, 240, 1),
        Unit::Minutes,
    )
    .advanced(),
    whole(
        "background.idle_minutes",
        "Close the hidden screen after",
        "Stop the hidden screen after this many minutes without a task.",
        (1, 240, 1),
        Unit::Minutes,
    )
    .advanced(),
    whole(
        "background.width",
        "Width of the hidden screen",
        "The size of the screen background tasks use.",
        (640, 7680, 16),
        Unit::Pixels,
    )
    .advanced(),
    whole(
        "background.height",
        "Height of the hidden screen",
        "The size of the screen background tasks use.",
        (480, 4320, 16),
        Unit::Pixels,
    )
    .advanced(),
];

pub(super) const REPORT: &[Entry] = &[
    switch(
        "report.enabled",
        "Problem reports",
        "Offer to tell your helper when something goes wrong.",
    )
    .safety(
        "A report, with a log and maybe a picture of the screen, goes to your helper's GitHub.",
    ),
    text(
        "report.helper_name",
        "Helper's name",
        "Who is told, as in \"Should I let Sam know?\"; blank for \"your helper\".",
    ),
    text(
        "report.reporter",
        "Your name",
        "Your name as your helper knows you, put on each report.",
    ),
    text(
        "report.repo",
        "Where reports go",
        "The helper's private GitHub place for reports, written as owner/name.",
    ),
    text(
        "report.reporter_email",
        "Your email",
        "Put in each report when it is set.",
    )
    .advanced(),
    text(
        "report.files_repo",
        "Where report pictures go",
        "A second private GitHub place for pictures, as owner/name; blank never offers one.",
    )
    .advanced(),
    whole(
        "report.max_per_day",
        "Most reports a day",
        "The most reports offered or sent in one day.",
        (1, 20, 1),
        Unit::Times,
    )
    .advanced(),
];
