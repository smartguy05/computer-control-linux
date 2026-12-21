//! Normalising a transcript into folded words for [`super::interpret`].

use super::words::FILLER;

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

/// The folded words of `text`, without filler. See [`tokens`].
pub(super) fn words(text: &str) -> Vec<String> {
    let mut out = tokens(text);
    out.retain(|w| !FILLER.contains(&w.as_str()));
    out
}

/// Whether the answer ends on a filler or hesitation sound ("yes, um…",
/// "okay, well"): the speaker was still deciding, and what came next ("…no,
/// wait") was cut off.
pub(super) fn trails_off(text: &str) -> bool {
    tokens(text)
        .last()
        .is_some_and(|w| FILLER.contains(&w.as_str()))
}

/// The folded words of `text`, filler kept. A folded word may hold a space
/// ("never mind"), so it is split again. Sounds said as two words ("uh huh",
/// "mm hmm", "uh uh") and contractions split by speech-to-text ("don t") are
/// joined first, so "uh" in "uh huh" is not dropped as filler. They are joined
/// only when nothing but one space or one hyphen is between them: "Uh... huh"
/// and "Hm, hmm." are two sounds (pondering, then a confused "huh"), not a yes.
fn tokens(text: &str) -> Vec<String> {
    // Each folded word, and whether it may join the word before it.
    let mut folded: Vec<(String, bool)> = Vec::new();
    let mut end = None;
    for (s, e) in word_spans(text) {
        let close = end.is_some_and(|prev: usize| matches!(&text[prev..s], " " | "-"));
        for (k, w) in fold(&text[s..e]).split(' ').enumerate() {
            if !w.is_empty() {
                folded.push((w.to_string(), k == 0 && close));
            }
        }
        end = Some(e);
    }
    let mut out: Vec<String> = Vec::with_capacity(folded.len());
    let mut i = 0;
    while i < folded.len() {
        let next = folded
            .get(i + 1)
            .filter(|(_, close)| *close)
            .map(|(w, _)| w.as_str());
        match joined(&folded[i].0, next) {
            Some(w) => {
                out.push(w);
                i += 2;
            }
            None => {
                out.push(folded[i].0.clone());
                i += 1;
            }
        }
    }
    out
}

/// Two words heard apart that are one: "uh huh" → "uh-huh", "don t" → "don't".
/// "hm hmm" is not joined: "hm" is hesitation, as "hmm" is.
fn joined(word: &str, next: Option<&str>) -> Option<String> {
    let next = next?;
    let w = match (word, next) {
        ("uh" | "uhh", "huh") => "uh-huh".to_string(),
        ("uh" | "uhh", "uh" | "uhh") => "uh-uh".to_string(),
        ("nuh", "uh") => "nuh-uh".to_string(),
        ("m" | "mm" | "mmm", "hm" | "hmm" | "hmmm") => "mm-hmm".to_string(),
        ("okay", "dokey" | "dokie") => "okey-dokey".to_string(),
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
