//! The closed phrase lists of [`super`]. A phrase added here makes the app act on
//! more sentences by itself: prove it in `redirect_tests.rs` first.

/// Said before or after what he wants, changing nothing.
pub(in super::super) const LEAD_INS: &[&str] = &[
    "no",
    "nope",
    "please",
    "okay",
    "ok",
    "actually",
    "wait",
    "hold on",
    "hang on",
    "instead",
    "just",
    "sorry",
    "thanks",
    "thank you",
    "now",
    "right",
    "right now",
    "then",
    "so",
    "well",
    "oh",
    "um",
    "uh",
    "hey",
    "can you",
    "could you",
    "would you",
    "will you",
    "you can",
    "go ahead and",
    "i want you to",
    "i need you to",
    "i'd like you to",
    "i would like you to",
];

/// Said before "do it here" only: before a stop it may answer something else.
pub(in super::super) const YES: &[&str] = &["yes", "yeah", "yep"];

/// What he calls the task.
pub(in super::super) const TASK: &[&str] = &["it", "that", "this", "the", "one", "task", "thing"];

/// Before "here": what is to be done with it, and what he takes back.
pub(super) const MOVES: &[&str] = &[
    "do",
    "doing",
    "let's",
    "put",
    "run",
    "bring",
    "bring it up",
    "bring that up",
    "pull it up",
    "pull that up",
    "move",
    "i want",
    "i'd like",
    "i would like",
    "i'd rather",
    "i'd rather have",
    "i'd rather you did",
    "i'd prefer",
    "over",
    "back",
    "never mind",
    "nevermind",
    "never mind that",
    "forget that",
];

/// Where he wants it. "The" before "background" is dropped before matching
/// ([`super::said_words`]), here and below.
pub(in super::super) const HERE: &[&str] = &[
    "here",
    "over here",
    "on my screen",
    "on the screen",
    "on this screen",
    "to my screen",
    "to the screen",
    "onto my screen",
    "in the foreground",
    "to the foreground",
    "in front of me",
    "where i can see",
    "where i can see it",
    "let me watch",
    "let me see it",
    "let me see that",
    "show me that",
    "show me this",
    "i want to watch",
];

/// Where he does not want it.
pub(in super::super) const NOT_THERE: &[&str] = &[
    "not in background",
    "not background",
    "instead of background",
    "instead of in background",
    "instead of doing it in background",
    "instead of doing that in background",
    "rather than background",
    "rather than in background",
    "don't do it in background",
    "don't do that in background",
    "don't do this in background",
    "i don't want it in background",
    "i don't want that in background",
    "i don't want this in background",
];

/// Which browser it is to be done in.
pub(super) const IN_BROWSER: &[&str] = &[
    "in chrome",
    "in google chrome",
    "in firefox",
    "in edge",
    "in brave",
    "in the browser",
    "in my browser",
    "in a new tab",
    "in a new window",
    "with chrome",
    "with firefox",
    "using chrome",
    "using firefox",
];

/// How "do it here" begins right after a stop ("stop, do it here"): nothing
/// that could still be what is stopped ("stop doing it here").
pub(super) const STARTS: &[&str] = &[
    "do",
    "let's",
    "bring",
    "put",
    "show me that",
    "show me this",
    "let me watch",
    "let me see it",
    "let me see that",
    "i want",
    "i'd like",
    "i'd rather",
];

/// What wants none of it, by itself.
pub(super) const REFUSALS: &[&str] = &[
    "no",
    "nope",
    "nah",
    "don't",
    "don't bother",
    "don't bother with",
    "don't do",
    "do not do",
    "don't worry about",
    "not now",
];

/// What ends it.
pub(in super::super) const STOPS: &[&str] = &[
    "stop",
    "stop doing",
    "stop working on",
    "cancel",
    "cancel doing",
    "abort",
    "never mind",
    "nevermind",
    "forget",
    "forget about",
];

/// How a stop may name what runs in the background.
pub(super) const BACKGROUND: &[&str] = &[
    "background",
    "in background",
    "background task",
    "background tasks",
    "background job",
    "background jobs",
    "background process",
    "background processes",
    "background download",
    "background downloads",
    "background work",
];

/// Said around what a stop ends.
pub(super) const RUNNING: &[&str] = &[
    "all", "all of", "anymore", "any more", "that's", "that is", "running",
];

/// How a reason begins. What follows it says nothing about what he wants.
pub(super) const REASONS: &[&str] = &[
    "so i can",
    "so that i can",
    "because",
    "cause",
    "since i",
    "as i",
    "i want to see",
    "i'd like to see",
    "i don't need it",
    "i don't need that",
    "i don't need this",
    "i don't want it",
    "i don't want that",
    "i changed my mind",
    "i've changed my mind",
    "i already",
    "i've already",
    "i found it",
    "it's not needed",
    "i'll do it myself",
    "it's taking too long",
    "it takes too long",
];
/// A reason with one of these goes on with something else to do.
pub(super) const GOES_ON: &[&str] = &["and", "then", "but", "so"];
/// Longest reason, in words.
pub(super) const MAX_REASON: usize = 12;

/// Words of a task that name nothing in it.
pub(in super::super) const COMMON: &[&str] = &[
    "a",
    "an",
    "the",
    "and",
    "or",
    "then",
    "of",
    "in",
    "on",
    "at",
    "to",
    "for",
    "from",
    "with",
    "by",
    "me",
    "my",
    "i",
    "you",
    "your",
    "it",
    "its",
    "that",
    "this",
    "these",
    "those",
    "is",
    "are",
    "not",
    "no",
    "don't",
    "do",
    "does",
    "did",
    "what",
    "when",
    "how",
    "which",
    "if",
    "all",
    "any",
    "some",
    "please",
    "here",
    "there",
    "now",
    "background",
    "tell",
    "never",
    "without",
];
