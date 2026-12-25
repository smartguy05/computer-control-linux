//! The word lists of [`super::interpret`].

/// Sounds and words that carry no answer. "okay" is an answer, never filler, and
/// "hmm" is hesitation (in [`NO`]), not filler.
pub(super) const FILLER: &[&str] = &[
    "um", "umm", "uhm", "uh", "uhh", "er", "erm", "ah", "oh", "well",
];

/// Phrases that stop the whole request, whatever else is said.
pub(super) const STOP: &[&[&str]] = &[
    &["stop"],
    &["cancel"],
    &["cancelled"],
    &["quit"],
    &["abort"],
    &["never", "mind"],
    &["forget", "it"],
    &["forget", "about", "it"],
    &["forget", "that"],
    &["halt"],
    &["that's", "enough"],
    &["that", "is", "enough"],
];

/// Whole answers that stop the request, but not inside other speech ("good
/// enough").
pub(super) const STOP_ALONE: &[&[&str]] = &[&["enough"]];

/// Negation, hesitation, correction and putting off: any one of them anywhere
/// makes the answer a no. Uncertain words are a no, never a yes.
pub(super) const NO: &[&str] = &[
    // Negation.
    "no",
    "nope",
    "nah",
    "naw",
    "not",
    "don't",
    "never",
    "skip",
    "won't",
    "can't",
    "shouldn't",
    "wouldn't",
    "isn't",
    "wasn't",
    "doesn't",
    "didn't",
    "aren't",
    "hasn't",
    "haven't",
    "nay",
    "nuh",
    "nuh-uh",
    "uh-uh",
    "decline",
    "pause",
    "leave",
    "pass",
    "wrong",
    "incorrect",
    "negative",
    // Hesitation and correction.
    "wait",
    "hold",
    "hang",
    "maybe",
    "perhaps",
    "probably",
    "possibly",
    "guess",
    "think",
    "unsure",
    "hm",
    "hmm",
    "hmmm",
    "but",
    "actually",
    "instead",
    // Putting it off.
    "later",
    "yet",
    "tomorrow",
    "tonight",
    "soon",
    "afterwards",
];

/// Asking for a moment ("one moment", "just a second"): a no for now.
pub(super) const WAIT: &[&[&str]] = &[
    &["one", "moment"],
    &["a", "moment"],
    &["one", "second"],
    &["a", "second"],
    &["one", "sec"],
    &["a", "sec"],
    &["one", "minute"],
    &["a", "minute"],
];

/// Whole answers that ask for the question again.
pub(super) const REPEAT: &[&[&str]] = &[
    &["what"],
    &["huh"],
    &["pardon"],
    &["pardon", "me"],
    &["sorry"],
    &["excuse", "me"],
    &["repeat"],
    &["repeat", "that"],
    &["repeat", "it"],
    &["again"],
    &["come", "again"],
    &["say", "that", "again"],
    &["say", "it", "again"],
    &["what", "was", "that"],
    &["what", "did", "you", "say"],
    &["one", "more", "time"],
    &["say", "again"],
    &["say", "that", "again", "please"],
    // Checked before the no-words, so the "didn't" here is not a no.
    &["i", "didn't", "catch", "that"],
    &["i", "didn't", "catch", "it"],
    &["i", "didn't", "hear", "you"],
    &["i", "didn't", "hear", "that"],
    &["i", "didn't", "hear", "it"],
    &["i", "didn't", "get", "that"],
    &["i", "can't", "hear", "you"],
];

/// Whole answers that ask what the step means.
pub(super) const EXPLAIN: &[&[&str]] = &[
    &["why"],
    &["explain"],
    &["what", "for"],
    &["which", "one"],
    &["what", "does", "that", "mean"],
    &["what", "does", "it", "mean"],
    &["what", "do", "you", "mean"],
    &["what's", "on", "the", "screen"],
    &["what", "is", "on", "the", "screen"],
    &["what", "will", "happen"],
    &["what", "happens"],
    &["what", "happens", "then"],
    &["what", "does", "that", "do"],
    &["what", "will", "that", "do"],
    &["tell", "me", "more"],
    // "To hear all of it, say: what is it" (question::OFFER_MORE): the whole
    // content (`About::full`) is read out.
    &["what", "is", "it"],
    &["what's", "it"],
    &["what", "is", "that"],
    &["what's", "that"],
    &["read", "it"],
    &["read", "it", "out"],
    &["read", "it", "to", "me"],
    &["what", "does", "it", "say"],
    &["what", "did", "you", "type"],
];

/// Words before a Repeat or Explain phrase that change nothing ("can you say
/// that again", "sorry, what was that").
pub(super) const ASKING: &[&str] = &["can", "could", "would", "you", "please", "sorry"];

/// An explicit yes.
pub(super) const YES: &[&[&str]] = &[
    &["yes"],
    &["yeah"],
    &["yep"],
    &["yup"],
    &["yea"],
    &["sure"],
    &["okay"],
    &["all", "right"],
    &["of", "course"],
    &["certainly"],
    &["absolutely"],
    &["definitely"],
    &["correct"],
    &["sure", "thing"],
    &["aye"],
    &["alrighty"],
    &["okey-dokey"],
    &["yes", "indeed"],
];

/// Agreement that is not a yes-word: enough at Normal risk, not at High.
pub(super) const AGREE: &[&[&str]] = &[
    &["go", "ahead"],
    &["go", "on"],
    &["go", "for", "it"],
    &["do", "it"],
    &["please", "do"],
    &["carry", "on"],
    &["proceed"],
    &["that's", "right"],
    &["that", "is", "right"],
    &["that's", "correct"],
    &["that", "is", "correct"],
    &["sounds", "good"],
    &["fine"],
    &["that's", "fine"],
    &["that", "is", "fine"],
    &["that's", "okay"],
    &["that", "is", "okay"],
    &["i", "do"],
    &["i'm", "sure"],
    &["i", "am", "sure"],
    &["you", "bet"],
    &["by", "all", "means"],
    &["sounds", "good", "to", "me"],
    &["fine", "by", "me"],
    &["that", "works"],
    &["that", "works", "for", "me"],
    // "uh huh" and "mm hmm" (joined by `words`): a yes, but not an explicit one.
    &["uh-huh"],
    &["mm-hmm"],
];

/// Action words. One counts only when it is the step's own (see
/// [`super::step_verbs`]) or in [`NEUTRAL`]: "delete it" never approves a
/// purchase. Every verb [`crate::session::question::step_verb`] can say is here.
pub(super) const VERBS: &[&str] = &[
    "buy", "pay", "send", "delete", "install", "allow", "continue", "purchase", "order",
    "transfer", "wire", "submit", "post", "remove", "erase", "run", "confirm", "accept", "approve",
    "show", "open", "type", "enter", "reply", "save", "share", "publish",
];

/// Action words that name no other action, so they fit any step.
pub(super) const NEUTRAL: &[&str] = &["continue", "confirm", "approve"];

/// Words an action word's object may be ("send it", "send them now").
pub(super) const OBJECTS: &[&str] = &["it", "them", "that", "this", "those", "these"];

/// The only objects allowed at High risk ("yes, buy it").
pub(super) const HIGH_OBJECTS: &[&str] = &["it", "them", "that"];

/// Words that start a short object ("send the email", "post my reply"). At
/// Normal risk only, and only with one of [`NOUNS`] after them.
pub(super) const DETERMINERS: &[&str] = &["the", "my", "this", "that", "those", "these"];

/// The nouns a determiner may take: what a step is usually about. Anything else
/// ("the cheaper one", "the door", "the other bill") changes the request, so the
/// answer is not a yes.
pub(super) const NOUNS: &[&str] = &[
    "email", "emails", "message", "messages", "mail", "letter", "reply", "text", "note", "form",
    "file", "files", "document", "photo", "photos", "picture", "pictures", "money", "payment",
    "order", "item", "items", "update",
];

/// Small words allowed between and after the phrases of a yes.
pub(super) const GLUE: &[&[&str]] = &[
    &["please"],
    &["now"],
    &["thanks"],
    &["thank", "you"],
    &["sir"],
    &["madam"],
    &["ma'am"],
    &["dear"],
];

/// Words that join a yes to more of it. An answer that ends with one ("yes
/// and…", "okay then") was cut off before the rest, which may be a change or a
/// condition, so it is not a yes.
pub(super) const JOIN: &[&[&str]] = &[
    &["and"],
    &["then"],
    &["also"],
    &["i", "want", "to"],
    &["i'd", "like", "to"],
    &["i", "would", "like", "to"],
];
