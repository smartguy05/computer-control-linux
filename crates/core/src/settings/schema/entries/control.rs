//! `[control]`: what the assistant may see and do, and how it asks first.

use super::{choice, switch, whole, word};
use crate::settings::schema::{Choice, Entry, Unit};

const CONFIRM: &[Choice] = &[
    word("every", "Ask before every click and key"),
    word("risky", "Ask only before steps that are hard to undo"),
    word("never", "Never ask"),
];

const APPROVE_BY: &[Choice] = &[
    word("card", "On the screen"),
    word("voice", "Out loud"),
    word("both", "On the screen or out loud"),
];

const PACE: &[Choice] = &[
    word("responsive", "Quick"),
    word("standard", "Normal"),
    word("guided", "Slow, so you can follow the pointer"),
];

pub(super) const ENTRIES: &[Entry] = &[
    switch(
        "control.screen_context",
        "Let the assistant see the screen",
        "Sends a picture of the screen with each request, so it can answer about what is shown.",
    )
    .safety("Pictures of your screen are sent to the AI service with every request."),
    switch(
        "control.allow_actions",
        "Let the assistant click and type",
        "Lets it use the mouse and keyboard to do things for you.",
    )
    .safety("It can then act on your computer: keep it asking before steps (the next setting)."),
    choice(
        "control.confirm",
        "When to ask before a step",
        "Whether it asks you before it clicks or types. Steps that only look, open a folder or check \
         a file are not hard to undo. A download you asked for yourself is not asked about again.",
        CONFIRM,
    )
    .safety("\"Never ask\" lets it act without your say: it stops only when you press Stop."),
    choice(
        "control.approve_by",
        "How you answer its questions",
        "Answer \"yes\" or \"no\" on the screen, out loud, or either way.",
        APPROVE_BY,
    )
    .safety("A spoken answer can be misheard: only a clear \"yes\" counts, anything else is a no."),
    whole(
        "control.review_seconds",
        "Time to cancel a risky step",
        "How long a step that is hard to undo waits for you to cancel it.",
        (0, 30, 1),
        Unit::Seconds,
    )
    .advanced(),
    whole(
        "control.approve_window_ms",
        "Time to answer out loud",
        "How long it listens for your spoken answer to a question.",
        (3000, 60000, 1000),
        Unit::Milliseconds,
    )
    .advanced(),
    whole(
        "control.approve_retries",
        "Times an unclear answer is asked again",
        "After this many unclear answers it takes the answer as a no.",
        (0, 5, 1),
        Unit::Times,
    )
    .advanced(),
    choice(
        "control.pace",
        "Speed of its steps",
        "A slower pace pauses before each click so you can watch.",
        PACE,
    ),
    whole(
        "control.max_steps",
        "Most steps for one request",
        "It stops and tells you when a request takes more steps than this.",
        (1, 100, 1),
        Unit::Steps,
    )
    .advanced(),
    whole(
        "control.screenshot_max_side",
        "Size of the screen pictures",
        "The longest side of each picture of the screen; smaller is faster but harder to read.",
        (512, 4096, 64),
        Unit::Pixels,
    )
    .advanced(),
    whole(
        "control.jpeg_quality",
        "Quality of the screen pictures",
        "Higher is clearer and slower to send.",
        (30, 100, 5),
        Unit::Percent,
    )
    .advanced(),
];
