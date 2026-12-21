//! Whisper's output for silence or noise, which is no answer at all.
//!
//! [`super::interpret`] cannot tell a real "Okay." from one Whisper made up
//! while the room was quiet. So the caller (the voice loop) must only pass
//! transcripts of audio in which voice activity was detected **after the
//! question finished**, and must treat [`is_silence_artefact`] transcripts as
//! no answer (the window runs on, or times out to Skip).

/// Whole transcripts Whisper is known to produce from silence, music or noise
/// (after lowercasing and dropping punctuation).
const ARTEFACTS: &[&str] = &[
    "you",
    "thank you",
    "thank you very much",
    "thanks",
    "thanks for watching",
    "thank you for watching",
    "thanks for listening",
    "thank you for listening",
    "please subscribe",
    "subscribe",
    "bye",
];

/// Whether `transcript` is a known Whisper artefact of silence or noise rather
/// than speech: empty, only punctuation or music signs, only bracketed tags
/// ("[BLANK_AUDIO]", "(music)", "*coughs*"), or one of the whole phrases Whisper
/// invents on quiet audio ("Thank you.", "Thanks for watching!", "you").
/// Pure and panic-free on any text.
pub fn is_silence_artefact(transcript: &str) -> bool {
    let speech = without_tags(transcript);
    let words: Vec<String> = speech
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    if words.is_empty() {
        return true;
    }
    let said = words.join(" ");
    ARTEFACTS.contains(&said.as_str())
}

/// `text` without anything inside `[...]`, `(...)` or `*...*` (unclosed tags
/// run to the end).
fn without_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut closing: Option<char> = None;
    for c in text.chars() {
        match closing {
            Some(end) if c == end => closing = None,
            Some(_) => {}
            None => match c {
                '[' => closing = Some(']'),
                '(' => closing = Some(')'),
                '*' => closing = Some('*'),
                c => out.push(c),
            },
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::is_silence_artefact;

    #[test]
    fn whisper_silence_artefacts_are_no_answer() {
        for t in [
            "",
            "   ",
            "...",
            "[BLANK_AUDIO]",
            "[ Silence ]",
            "(music)",
            "(Music) [BLANK_AUDIO]",
            "♪♪",
            "♪ ♪ ♪",
            "*coughs*",
            "Thank you.",
            "thank you",
            "Thanks for watching!",
            "Thank you for watching.",
            "you",
            " You ",
            "Bye.",
            "[BLANK_AUDIO] Thank you.",
            "(unclosed",
        ] {
            assert!(is_silence_artefact(t), "{t:?}");
        }
    }

    #[test]
    fn real_answers_are_not_artefacts() {
        for t in [
            "Yes.",
            "Okay.",
            "no",
            "yes thank you",
            "no thank you",
            "you can",
            "yes, buy it",
            "(music) yes",
            "what?",
        ] {
            assert!(!is_silence_artefact(t), "{t:?}");
        }
    }

    #[test]
    fn never_panics_on_odd_text() {
        for t in ["*", "[", ")", "](*", "\u{0}", "é(ü)ß", "🙂 *🙂", "''"] {
            let _ = is_silence_artefact(t);
        }
    }
}
