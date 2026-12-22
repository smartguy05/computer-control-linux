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
/// check would take as the name goes. With no such word, as [`strip_wake`].
pub fn after_wake(transcript: &str, phrase: &str) -> String {
    let name: Vec<String> = phrase.split_whitespace().map(bare).collect();
    let Some(last) = name.last().filter(|w| !w.is_empty()) else {
        return transcript.trim().to_string();
    };
    let words: Vec<&str> = transcript.split_whitespace().collect();
    let bares: Vec<String> = words.iter().map(|w| bare(w)).collect();
    let end = (0..bares.len()).find_map(|i| {
        if !bares[i].is_empty() && sounds_like(&bares[i], last) {
            return Some(i + 1);
        }
        let pair = bares.get(i + 1).map(|next| format!("{}{next}", bares[i]))?;
        sounds_like(&pair, last).then_some(i + 2)
    });
    match end {
        Some(end) => words[end..]
            .join(" ")
            .trim_start_matches(|c: char| !c.is_alphanumeric())
            .trim()
            .to_string(),
        None => strip_wake(transcript, phrase),
    }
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
mod tests {
    use super::*;

    #[test]
    fn verifies_the_wake_phrase_and_rejects_look_alikes() {
        for heard in [
            "Juniper.",
            "Tuniper",
            "juniper open my email",
            "Hey, Juniper!",
            "Jennifer go ahead and",
            "June per",
            "Junipur",
        ] {
            assert!(heard_phrase(heard, "juniper"), "{heard}");
        }
        for heard in [
            "Paper",
            "Tune.",
            "June",
            "Jenny",
            "Juno",
            "dinner",
            "",
            "[BLANK_AUDIO]",
            "the paper",
        ] {
            assert!(!heard_phrase(heard, "juniper"), "{heard}");
        }
        assert!(heard_phrase("hey computer", "hey computer"));
    }

    #[test]
    fn confident_detections_skip_the_whisper_check() {
        assert!(confident(0.7, 0.45));
        assert!(!confident(0.5, 0.45));
        assert!(!confident(0.62, 0.5));
        assert!(confident(0.71, 0.5));
    }

    #[test]
    fn strips_wake_phrase_and_clipped_tails() {
        assert_eq!(
            strip_wake("Juniper, open my email.", "juniper"),
            "open my email."
        );
        assert_eq!(strip_wake("per open my email", "juniper"), "open my email");
        assert_eq!(
            strip_wake("tuniper, open my email.", "juniper"),
            "open my email."
        );
        assert_eq!(strip_wake("Junipers open files", "juniper"), "open files");
        assert_eq!(strip_wake("niper... open files", "juniper"), "open files");
        assert_eq!(strip_wake("Juniper.", "juniper"), "");
        assert_eq!(
            strip_wake("Hey computer, what time is it?", "hey computer"),
            "what time is it?"
        );
        assert_eq!(strip_wake("open my email", "juniper"), "open my email");
        // A real word that merely ends the same way is kept if it is one letter.
        assert_eq!(strip_wake("r is a letter", "juniper"), "r is a letter");
        // Unrelated first words are never removed.
        assert_eq!(
            strip_wake("paper towels please", "juniper"),
            "paper towels please"
        );
    }

    #[test]
    fn a_barge_in_drops_our_own_words_before_the_wake_word() {
        // He said the name over our reply: the clip starts with our words.
        for (heard, command) in [
            (
                "sunny all day. Juniper, what time is it?",
                "what time is it?",
            ),
            ("the weather is Jennifer open my email", "open my email"),
            ("is June per stop", "stop"),
            ("Juniper, stop.", "stop."),
            // Only the first: a name in the command itself stays.
            (
                "it is. Juniper, open the Juniper folder",
                "open the Juniper folder",
            ),
            // No name heard at all: as `strip_wake`.
            ("per open my email", "open my email"),
            ("open my email", "open my email"),
        ] {
            assert_eq!(after_wake(heard, "juniper"), command, "{heard}");
        }
        assert_eq!(
            after_wake("so it said hey computer what time", "hey computer"),
            "what time"
        );
    }

    #[test]
    fn follow_ups_that_start_with_the_name_are_addressed() {
        assert_eq!(
            addressed_by_name("Juniper, and the cheaper one?", "juniper").as_deref(),
            Some("and the cheaper one?")
        );
        assert_eq!(
            addressed_by_name("hmm, I'll have to think about this", "juniper"),
            None
        );
        assert_eq!(addressed_by_name("paper towels", "juniper"), None);
    }

    #[test]
    fn the_wake_word_in_our_own_line_is_never_a_barge_in() {
        // A line naming it plays (or just ended): our own word, checked
        // only for a stop said over it.
        for window in [Window::Closed, Window::FollowUp, Window::CarryOn] {
            assert_eq!(decide(true, true, true, true, window), Decision::OwnWake);
            assert_eq!(decide(true, false, false, true, window), Decision::OwnWake);
        }
        // Without a detection the guard changes nothing.
        assert_eq!(
            decide(false, true, false, true, Window::FollowUp),
            Decision::FollowUp
        );
    }

    #[test]
    fn wake_word_always_wins() {
        assert_eq!(
            decide(true, false, true, false, Window::Closed),
            Decision::Wake
        );
        assert_eq!(
            decide(true, true, false, false, Window::FollowUp),
            Decision::Wake
        );
    }

    #[test]
    fn follow_up_only_in_window_and_not_while_speaking() {
        assert_eq!(
            decide(false, true, false, false, Window::FollowUp),
            Decision::FollowUp
        );
        assert_eq!(
            decide(false, true, false, false, Window::Closed),
            Decision::Nothing
        );
        assert_eq!(
            decide(false, true, true, false, Window::FollowUp),
            Decision::Nothing
        );
    }

    #[test]
    fn silence_does_nothing() {
        assert_eq!(
            decide(false, false, false, false, Window::FollowUp),
            Decision::Nothing
        );
        assert_eq!(
            decide(false, false, false, false, Window::Closed),
            Decision::Nothing
        );
    }

    #[test]
    fn speech_just_after_a_command_carries_on() {
        assert_eq!(
            decide(false, true, false, false, Window::CarryOn),
            Decision::CarryOn
        );
    }

    #[test]
    fn the_carry_on_never_hears_our_own_voice_or_silence() {
        // Our reply, the heard or working tone: never him going on.
        assert_eq!(
            decide(false, true, true, false, Window::CarryOn),
            Decision::Nothing
        );
        assert_eq!(
            decide(false, false, false, false, Window::CarryOn),
            Decision::Nothing
        );
    }

    #[test]
    fn the_wake_word_in_the_carry_on_window_is_a_new_command() {
        assert_eq!(
            decide(true, true, false, false, Window::CarryOn),
            Decision::Wake
        );
    }

    #[test]
    fn whisper_noise_markers() {
        for t in [
            "",
            "  ",
            "[BLANK_AUDIO]",
            "(music)",
            "*coughs*",
            "...",
            "[ Silence ]",
        ] {
            assert!(is_noise(t), "{t:?}");
        }
        assert!(!is_noise("open firefox"));
        assert!(!is_noise("What's the time?"));
    }
}
