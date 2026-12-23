//! The closed word lists of [`super`]. A word added to a list that lets a
//! download through must be proven in the tests first.

pub(super) fn is(list: &[&str], word: &str) -> bool {
    list.contains(&word)
}

/// Told to someone else, or told by one: nothing after it in the clause is
/// his request.
pub(super) const OTHERS: &[&str] = &[
    "tell", "told", "ask", "asked", "asks", "says", "said", "say", "saying", "remind", "type",
    "how", "he", "she", "they",
];
/// Somebody else speaks, or wants something: the whole sentence is about that.
pub(super) const REPORTING: &[&str] = &[
    "says", "said", "saying", "told", "asks", "asked", "wants", "wanted", "claims", "claimed",
];
/// What he tells to do with words: the next clauses are those words.
pub(super) const DICTATING: &[&str] = &["tell", "ask", "say", "type", "write", "remind"];
/// The same after a download he was told about ("the program he told me about").
pub(super) const OTHERS_AFTER: &[&str] = &["he", "she", "told", "says", "said"];

/// Said around a request, not in it.
pub(super) const FILLERS: &[&str] = &[
    "and", "then", "also", "just", "please", "now", "so", "first", "instead", "hey", "hi", "okay",
    "ok", "yes", "yeah", "sure", "alright", "quickly", "simply", "kindly", "really",
];
/// A time before the request: "tonight at 7 download …".
pub(super) const TIMES: &[&str] = &[
    "background",
    "tonight",
    "tomorrow",
    "later",
    "today",
    "morning",
    "afternoon",
    "evening",
    "night",
    "noon",
    "midnight",
    "am",
    "pm",
    "o'clock",
    "minutes",
    "hours",
    "hour",
];
/// What a time or a place before the request opens with.
pub(super) const PLACE_OPENERS: &[&str] = &["from", "on", "at", "go"];
/// Ends of a site as he names it ("from freebsd.org download …").
pub(super) const SITES: &[&str] = &[
    "com", "org", "net", "io", "dev", "edu", "gov", "uk", "site", "website",
];
/// In a time or a place these make it a sentence about something.
pub(super) const SUBJECTS: &[&str] = &[
    "i", "you", "we", "he", "she", "they", "it", "who", "is", "was", "are", "were",
];
/// The words before the verb, without [`FILLERS`], that make it his request.
pub(super) const FORMS: &[&str] = &[
    "",
    "i want to",
    "i'd like to",
    "i would like to",
    "i'd love to",
    "i would love to",
    "i need to",
    "i have to",
    "we need to",
    "i want you to",
    "i'd like you to",
    "i would like you to",
    "i need you to",
    "don't forget to",
    "remember to",
    "be sure to",
    "make sure to",
    "make sure you",
    "see if you can",
    "go",
    "go ahead",
    "let's",
    "let us",
    "try to",
    "click",
    "press",
];
/// Ends of a request to us, whatever a word or two before ("computer, can you …").
pub(super) const ASKING_US: &[&str] = &["can you", "could you", "would you", "will you"];
/// What may stand between such a form and the verb.
pub(super) const STEPS_IN: &[&str] = &["help me", "help me to", "try to", "start", "begin", "go"];

/// Openings of what comes before "… and download it" that make all of it a
/// question or about somebody else.
pub(super) const NOT_HIS_OPENERS: &[&str] = &[
    "did",
    "should",
    "which",
    "when",
    "if",
    "am",
    "has",
    "was",
    "were",
    "whether",
    "may",
    "shall",
    "a",
    "an",
    "the",
    "my",
    "his",
    "her",
    "their",
    "this",
    "that",
    "these",
    "those",
    "it",
    "there",
    "someone",
    "somebody",
    "something",
    "windows",
    "microsoft",
];
/// Openings that are a question unless "you" (or a thing) follows.
pub(super) const ASKING_OPENERS: &[&str] = &["can", "could", "would", "will"];
/// "Do I …", "have you …": a question; "do a search", "have a look": not.
pub(super) const PRONOUNS: &[&str] = &["i", "you", "we", "they", "it"];
/// Two words that open a question about what he said before.
pub(super) const DOUBTS: &[&str] = &[
    "should i",
    "should we",
    "do i",
    "do we",
    "can i",
    "may i",
    "must i",
    "could i",
    "would i",
    "is it",
    "is that",
    "is this",
    "is he",
    "is she",
    "are they",
    "are these",
    "are those",
    "was it",
    "was that",
    "does it",
    "does that",
    "isn't it",
    "isn't that",
    "or not",
];

/// Words after "download" that make it a place or a fact.
pub(super) const NOUN: &[&str] = &[
    "page", "pages", "link", "links", "folder", "folders", "button", "speed", "speeds", "size",
    "manager", "managers", "progress", "history", "settings", "site", "is", "was", "has", "failed",
    "finished",
];
pub(super) const DETERMINERS: &[&str] = &[
    "the", "a", "an", "my", "your", "our", "his", "her", "their", "this", "that", "these", "those",
    "some", "any",
];
pub(super) const THESE: &[&str] = &["it", "this", "that", "them", "these", "those"];
/// What may follow "save it".
pub(super) const AFTER_IT: &[&str] = &[
    "to",
    "in",
    "into",
    "on",
    "as",
    "for",
    "from",
    "please",
    "now",
    "too",
    "there",
    "somewhere",
];
/// Words that take a download back when they stand before it.
pub(super) const ENDING: &[&str] = &[
    "stop",
    "cancel",
    "abort",
    "pause",
    "skip",
    "leave",
    "forget",
    "nevermind",
];

/// Whole clauses that end what he asked for.
pub(super) const ENDS_ALL: &[&str] = &[
    "never mind",
    "nevermind",
    "never mind that",
    "forget it",
    "forget that",
    "forget about it",
    "stop",
    "stop it",
    "stop that",
    "cancel",
    "cancel it",
    "cancel that",
    "don't",
    "don't do it",
    "don't do that",
];

/// Words that tell one download from no other: "don't download the 32-bit
/// one" is about "32" only.
pub(super) const TELLS_NOTHING: &[&str] = &[
    "bit", "one", "ones", "version", "versions", "download", "please", "now", "yet", "again", "at",
    "for", "of", "from", "to", "in", "on", "me", "us", "you", "all", "thing", "things", "stuff",
    "copy", "release", "latest", "again",
];
/// A refusal with one of these is about every download.
pub(super) const ANY: &[&str] = &[
    "anything",
    "everything",
    "any",
    "nothing",
    "it",
    "this",
    "that",
    "them",
    "these",
    "those",
];

/// How a question of ours offers to do something, the longest first.
pub(super) const OFFERS: &[&str] = &[
    "is it okay if i",
    "is it ok if i",
    "is it all right if i",
    "is it okay",
    "is it ok",
    "is it all right",
    "do you want",
    "would you like",
    "want me",
    "shall i",
    "should i",
    "may i",
    "can i",
];
/// Steps an offer may name before the download ("find the newest and …").
pub(super) const FIRST_STEPS: &[&str] = &[
    "find", "look", "search", "open", "go", "get", "fetch", "grab", "pick", "choose", "visit",
];
/// Words in such a step that make the yes about something else.
pub(super) const UNSURE: &[&str] = &[
    "how", "where", "whether", "if", "what", "which", "why", "when", "know", "show", "explain",
    "check", "safe", "need", "that", "tell", "ask", "see", "out",
];
