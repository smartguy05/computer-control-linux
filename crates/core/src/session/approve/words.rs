//! Normalising a transcript into words, and the word lists of [`super::interpret`].

/// One word of a transcript: lowercase, curly apostrophes made straight, quotes
/// around it removed, and common spellings folded ("dont" → "don't").
pub(super) fn fold(raw: &str) -> String {
    let w: String = raw
        .chars()
        .map(|c| match c {
            '\u{2019}' | '\u{2018}' | '\u{02BC}' | '`' => '\'',
            c => c,
        })
        .collect::<String>()
        .to_lowercase();
    let w = w.trim_matches('\'');
    match w {
        "dont" => "don't",
        "thats" => "that's",
        "whats" => "what's",
        "im" => "i'm",
        "okey" | "okie" => "okay",
        "ok" => "okay",
        "nevermind" => "never mind",
        "alright" => "all right",
        other => other,
    }
    .to_string()
}

/// Whether `c` is part of a word (letters, digits and apostrophes).
pub(super) fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '\'' | '\u{2019}' | '\u{2018}' | '\u{02BC}' | '`')
}

/// The byte ranges of the words in `text`, in order.
pub(super) fn word_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices() {
        match (is_word_char(c), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                spans.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        spans.push((s, text.len()));
    }
    spans
}

/// The folded words of `text`, without filler. A folded word may hold a space
/// ("never mind"), so it is split again.
pub(super) fn words(text: &str) -> Vec<String> {
    word_spans(text)
        .into_iter()
        .map(|(s, e)| fold(&text[s..e]))
        .flat_map(|w| w.split(' ').map(str::to_string).collect::<Vec<_>>())
        .filter(|w| !w.is_empty() && !FILLER.contains(&w.as_str()))
        .collect()
}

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
];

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
];

/// Action words: with a yes they approve a High risk step ("yes, buy it").
/// Every verb [`crate::session::question::step_verb`] can say is here.
pub(super) const VERBS: &[&str] = &[
    "buy", "pay", "send", "delete", "install", "allow", "continue", "purchase", "order",
    "transfer", "submit", "post", "remove", "run", "confirm", "accept", "approve", "show", "open",
];

/// Words an action word's object may be ("send it", "send them now").
pub(super) const OBJECTS: &[&str] = &["it", "them", "that", "this", "those", "these"];

/// Words that start a short object ("send the email", "buy my tickets").
pub(super) const DETERMINERS: &[&str] = &["the", "my", "a", "an", "this", "that", "those", "these"];

/// Small words allowed between and after the phrases of a yes.
pub(super) const GLUE: &[&[&str]] = &[
    &["and"],
    &["then"],
    &["please"],
    &["now"],
    &["thanks"],
    &["thank", "you"],
];
