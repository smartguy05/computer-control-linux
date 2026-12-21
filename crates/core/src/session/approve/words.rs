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
        "cant" => "can't",
        "wont" => "won't",
        "isnt" => "isn't",
        "arent" => "aren't",
        "wasnt" => "wasn't",
        "didnt" => "didn't",
        "doesnt" => "doesn't",
        "hasnt" => "hasn't",
        "havent" => "haven't",
        "shouldnt" => "shouldn't",
        "wouldnt" => "wouldn't",
        "mhm" | "mhmm" | "mmhmm" | "mmhm" => "mm-hmm",
        "uhhuh" => "uh-huh",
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
/// ("never mind"), so it is split again. Sounds said as two words ("uh huh",
/// "mm hmm", "uh uh") and contractions split by speech-to-text ("don t") are
/// joined first, so "uh" in "uh huh" is not dropped as filler.
pub(super) fn words(text: &str) -> Vec<String> {
    let folded: Vec<String> = word_spans(text)
        .into_iter()
        .map(|(s, e)| fold(&text[s..e]))
        .flat_map(|w| w.split(' ').map(str::to_string).collect::<Vec<_>>())
        .filter(|w| !w.is_empty())
        .collect();
    let mut out: Vec<String> = Vec::with_capacity(folded.len());
    let mut i = 0;
    while i < folded.len() {
        let next = folded.get(i + 1).map(String::as_str);
        match joined(&folded[i], next) {
            Some(w) => {
                out.push(w);
                i += 2;
            }
            None => {
                out.push(folded[i].clone());
                i += 1;
            }
        }
    }
    out.retain(|w| !FILLER.contains(&w.as_str()));
    out
}

/// Two words heard apart that are one: "uh huh" → "uh-huh", "don t" → "don't".
fn joined(word: &str, next: Option<&str>) -> Option<String> {
    let next = next?;
    let w = match (word, next) {
        ("uh" | "uhh", "huh") => "uh-huh".to_string(),
        ("uh" | "uhh", "uh" | "uhh") => "uh-uh".to_string(),
        ("nuh", "uh") => "nuh-uh".to_string(),
        ("m" | "mm" | "mmm" | "hm", "hm" | "hmm" | "hmmm") => "mm-hmm".to_string(),
        (w, "t") if SPLIT_NOT.contains(&w) => format!("{w}'t"),
        _ => return None,
    };
    Some(w)
}

/// Contractions speech-to-text writes as two words ("don t", "can t").
const SPLIT_NOT: &[&str] = &[
    "don", "can", "won", "isn", "aren", "wasn", "didn", "doesn", "hasn", "haven", "shouldn",
    "wouldn",
];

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
    &["sure", "thing"],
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
