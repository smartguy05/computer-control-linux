//! `[model]` and `[image]`: the AI service and picture making.

use super::{choice, switch, text, whole, word};
use crate::settings::schema::{Choice, Entry, Unit};

const PROVIDERS: &[Choice] = &[
    word("demo", "Try it out (canned answers, no key needed)"),
    word("anthropic", "Anthropic (Claude)"),
    word("openai", "OpenAI, or a server that works like it"),
    word("gemini", "Google Gemini"),
];

const EFFORT: &[Choice] = &[
    word("", "The service's usual amount"),
    word("none", "None"),
    word("minimal", "Very little"),
    word("low", "Little (faster)"),
    word("medium", "Some"),
    word("high", "A lot (slower)"),
    word("xhigh", "Very much"),
    word("max", "As much as it can"),
];

const PICTURES: &[Choice] = &[
    word("auto", "Whichever service has a key"),
    word("openai", "OpenAI"),
    word("gemini", "Google Gemini"),
    word("off", "Do not make pictures"),
];

pub(super) const ENTRIES: &[Entry] = &[
    choice(
        "model.provider",
        "AI service",
        "The company whose AI answers your requests; it needs its key (below).",
        PROVIDERS,
    )
    .safety("What you ask, and pictures of the screen when it may see it, go to this company."),
    text(
        "model.model",
        "Model name",
        "Which of the service's models answers; leave it blank for the usual one.",
    )
    .advanced(),
    text(
        "model.endpoint",
        "Server address",
        "Another address for the service, such as a server on this computer; blank for the usual.",
    )
    .advanced(),
    whole(
        "model.max_tokens",
        "Longest answer",
        "The most text one answer may have.",
        (64, 65536, 64),
        Unit::Tokens,
    )
    .advanced(),
    choice(
        "model.effort",
        "How hard it thinks",
        "Less thinking is faster and cheaper, and may misread hard screens more often.",
        EFFORT,
    )
    .advanced(),
    switch(
        "model.priority",
        "Pay for faster answers",
        "Uses the service's faster, more expensive processing where it has one.",
    )
    .advanced(),
    text(
        "model.escalate_model",
        "Stronger model for a second try",
        "Offered when a request runs out of steps; blank for the usual one, \"off\" for none.",
    )
    .advanced(),
];

pub(super) const IMAGE: &[Entry] = &[
    choice(
        "image.provider",
        "Who makes pictures",
        "The service that draws a picture when you ask for one; each picture costs a little.",
        PICTURES,
    ),
    text(
        "image.model",
        "Picture model name",
        "Which model draws pictures; leave it blank for the usual one.",
    )
    .advanced(),
];
