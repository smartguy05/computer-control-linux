//! Pure decisions for the hands-free loop, kept apart so they can be tested.

/// What to do with the latest microphone chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Keep waiting.
    Nothing,
    /// The wake word was heard: chime and take a command.
    Wake,
    /// The detector fired while a line of ours that names the wake word
    /// plays, or just after (`echo.rs`): our own word, never a barge-in.
    /// Only a stop said over it is taken (`own_wake.rs`).
    OwnWake,
    /// The user started talking inside the follow-up window: take it as a command.
    FollowUp,
    /// The user started talking again just after a command was sent, before
    /// its turn did anything: he was cut off (`carry_on.rs`).
    CarryOn,
}

/// Which window takes speech without the wake word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Window {
    /// Only the wake word.
    Closed,
    /// A reply just finished (`follow_up.rs`).
    FollowUp,
    /// A command was just sent and its turn has done nothing yet.
    CarryOn,
}

/// `wake_hit`: the detector fired. `speech_started`: the VAD saw speech begin.
/// `speaking`: our own reply (or a cue) is playing, or its echo still rings.
/// `guarded`: a line of ours naming the wake word plays or just ended
/// (`echo::OwnVoice::guarded`). `window`: which window is open.
pub fn decide(
    wake_hit: bool,
    speech_started: bool,
    speaking: bool,
    guarded: bool,
    window: Window,
) -> Decision {
    if wake_hit {
        if guarded {
            return Decision::OwnWake;
        }
        // Barge-in: the wake word interrupts a reply.
        return Decision::Wake;
    }
    if speaking {
        // Never treat our own voice (echo from speakers) as a follow-up.
        return Decision::Nothing;
    }
    match window {
        Window::FollowUp if speech_started => Decision::FollowUp,
        Window::CarryOn if speech_started => Decision::CarryOn,
        _ => Decision::Nothing,
    }
}

/// Whisper emits these for silence or noise; they are not commands.
pub fn is_noise(transcript: &str) -> bool {
    let t = transcript.trim();
    if t.is_empty() {
        return true;
    }
    let stripped: String = t
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect();
    let bracketed = (t.starts_with('[') && t.ends_with(']'))
        || (t.starts_with('(') && t.ends_with(')'))
        || (t.starts_with('*') && t.ends_with('*'));
    bracketed || stripped.trim().is_empty()
}

/// Levenshtein edit distance (short words only).
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != *cb);
            cur.push((prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

fn bare(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

/// Remove the wake phrase (or the tail of it, e.g. "…per" from "Juniper") from the
/// start of a transcript, so "Juniper, open my email" becomes "open my email".
pub fn strip_wake(transcript: &str, phrase: &str) -> String {
    let phrase: Vec<String> = phrase.split_whitespace().map(bare).collect();
    let Some(last) = phrase.last().filter(|w| !w.is_empty()) else {
        return transcript.trim().to_string();
    };
    let words: Vec<&str> = transcript.split_whitespace().collect();
    let mut skip = 0;
    // The whole phrase, said again or caught in full.
    if words.len() >= phrase.len()
        && words[..phrase.len()]
            .iter()
            .zip(&phrase)
            .all(|(w, p)| bare(w) == *p)
    {
        skip = phrase.len();
    } else if let Some(first) = words.first() {
        // A clipped tail of the last word ("per", "niper"), or the name misheard by a
        // letter or two ("tuniper").
        let w = bare(first);
        if (w.len() >= 2 && last.ends_with(&w)) || (last.len() >= 5 && distance(&w, last) <= 2) {
            skip = 1;
        }
    }
    let rest = words[skip..].join(" ");
    rest.trim_start_matches(|c: char| !c.is_alphanumeric())
        .trim()
        .to_string()
}

/// The command in what was heard after a wake word said over our own line
/// (a barge-in): the clip's pre-roll holds our words before his name, so
/// everything up to the first word (or two words run together) the wake
/// check would take as the name goes. With no such word only a clipped tail
/// of the name at the start is a sign of him ([`strip_wake`]); with none at
/// all the clip may be only our own line (a confident fire on one of our
/// words): nothing is his command, so it is heard as nothing (fails closed).
pub fn after_wake(transcript: &str, phrase: &str) -> String {
    let Some(last) = last_word(phrase) else {
        return transcript.trim().to_string();
    };
    let words: Vec<&str> = transcript.split_whitespace().collect();
    match name_ends(&words, &last).first() {
        Some(&end) => tidy(&words[end..]),
        None => {
            let stripped = strip_wake(transcript, phrase);
            if stripped == transcript.trim() {
                String::new()
            } else {
                stripped
            }
        }
    }
}

/// The `n` words after each word (or two run together) the wake check
/// would take as the name in `transcript`, in order ("Juniper, stop now"
/// with `n` 2: "stop now").
pub fn after_names(transcript: &str, phrase: &str, n: usize) -> Vec<String> {
    let Some(last) = last_word(phrase) else {
        return Vec::new();
    };
    let words: Vec<&str> = transcript.split_whitespace().collect();
    name_ends(&words, &last)
        .into_iter()
        .map(|end| tidy(&words[end..(end + n).min(words.len())]))
        .collect()
}

/// Whether `text` says the wake phrase itself: its last word, or two words
/// run together, spelled as it is or (for a name of five letters or more)
/// one letter off ("Juniper's", "June per"). Strict, unlike
/// [`heard_phrase`]: ordinary words that start like the name ("junior",
/// "completed") are not it.
pub fn says_phrase(text: &str, phrase: &str) -> bool {
    let Some(last) = last_word(phrase) else {
        return false;
    };
    let words: Vec<String> = text
        .split_whitespace()
        .map(bare)
        .filter(|w| !w.is_empty())
        .collect();
    let pairs = words.windows(2).map(|p| format!("{}{}", p[0], p[1]));
    let close = |w: &str| w == last || (last.chars().count() >= 5 && distance(w, &last) <= 1);
    words.iter().cloned().chain(pairs).any(|w| close(&w))
}

/// The phrase's last word, bare (none for an empty phrase).
fn last_word(phrase: &str) -> Option<String> {
    phrase
        .split_whitespace()
        .next_back()
        .map(bare)
        .filter(|w| !w.is_empty())
}

/// Index after each word (or pair of words) of `words` that sounds like
/// `last` (as the wake check hears it).
fn name_ends(words: &[&str], last: &str) -> Vec<usize> {
    let bares: Vec<String> = words.iter().map(|w| bare(w)).collect();
    let mut ends = Vec::new();
    let mut i = 0;
    while i < bares.len() {
        if !bares[i].is_empty() && sounds_like(&bares[i], last) {
            ends.push(i + 1);
            i += 1;
            continue;
        }
        let pair = bares.get(i + 1).map(|next| format!("{}{next}", bares[i]));
        if pair.is_some_and(|p| !bares[i].is_empty() && sounds_like(&p, last)) {
            ends.push(i + 2);
            i += 2;
            continue;
        }
        i += 1;
    }
    ends
}

/// `words` joined, without leading punctuation.
fn tidy(words: &[&str]) -> String {
    words
        .join(" ")
        .trim_start_matches(|c: char| !c.is_alphanumeric())
        .trim()
        .to_string()
}

/// A follow-up that starts with the wake word ("Juniper, and the cheaper one?") is
/// plainly meant for the assistant: the command without the name, else `None`.
pub fn addressed_by_name(transcript: &str, phrase: &str) -> Option<String> {
    let rest = strip_wake(transcript, phrase);
    (rest != transcript.trim()).then_some(rest)
}

/// Whether a transcript of the moment the detector fired contains the wake phrase.
/// Whisper often mishears a name ("Jennifer", "June per", "Tuniper"), so a word, or
/// two neighbouring words run together, may be a few letters off as long as it
/// starts like the name and is about as long. Rejects look-alikes such as "paper"
/// or "June" that fool the acoustic detector.
pub fn heard_phrase(transcript: &str, phrase: &str) -> bool {
    let phrase: Vec<String> = phrase.split_whitespace().map(bare).collect();
    let Some(last) = phrase.last().filter(|w| !w.is_empty()) else {
        return false;
    };
    let words: Vec<String> = transcript
        .split_whitespace()
        .map(bare)
        .filter(|w| !w.is_empty())
        .collect();
    let pairs = words.windows(2).map(|p| format!("{}{}", p[0], p[1]));
    words
        .iter()
        .cloned()
        .chain(pairs)
        .any(|w| sounds_like(&w, last))
}

/// A heard word close enough to the wake word: one letter off for short names; for
/// longer ones up to a third of the letters, if the first letter and length match.
fn sounds_like(heard: &str, name: &str) -> bool {
    let d = distance(heard, name);
    if d <= 1 {
        return true;
    }
    let (h, n) = (heard.chars().count(), name.chars().count());
    n >= 6 && h.abs_diff(n) <= 1 && heard.chars().next() == name.chars().next() && d <= n / 3 + 1
}

/// A detection this confident is accepted without whisper's agreement: a clear
/// "Juniper" that whisper writes as something odd still wakes it.
pub fn confident(score: f32, threshold: f32) -> bool {
    score >= (threshold + 0.2).max(0.6)
}

#[cfg(test)]
#[path = "gate_tests.rs"]
mod tests;
