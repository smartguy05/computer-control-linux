//! Short answers to a reminder, understood without the model.

/// What the user said about the reminder they just heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Done,
    /// Minutes, if they said how long.
    Snooze(Option<u32>),
}

fn number(word: &str) -> Option<u32> {
    if let Ok(n) = word.parse() {
        return Some(n);
    }
    Some(match word {
        "a" | "an" | "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "ten" => 10,
        "fifteen" => 15,
        "twenty" => 20,
        "thirty" => 30,
        "forty" => 40,
        "forty-five" => 45,
        "sixty" => 60,
        _ => return None,
    })
}

fn minutes(words: &[&str]) -> Option<u32> {
    let text = words.join(" ");
    if text.contains("half an hour") || text.contains("half hour") {
        return Some(30);
    }
    words.windows(2).find_map(|w| {
        let n = number(w[0]).filter(|n| *n > 0)?;
        match w[1] {
            "minute" | "minutes" | "min" | "mins" => Some(n.min(7 * 24 * 60)),
            "hour" | "hours" => Some(n.min(7 * 24) * 60),
            _ => None,
        }
    })
}

/// `None` when `text` is something else: a new request.
pub fn answer(text: &str) -> Option<Answer> {
    let clean: String = text
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace() || *c == '-')
        .collect();
    let words: Vec<&str> = clean.split_whitespace().collect();
    if words.is_empty() || words.len() > 9 {
        return None;
    }
    let text = words.join(" ");
    if text.contains("snooze")
        || ["remind me again", "remind me later", "ask me again"]
            .iter()
            .any(|p| text.contains(p))
    {
        // "Snooze until four" needs the model to work out the time.
        let vague = words
            .iter()
            .any(|w| matches!(*w, "until" | "till" | "at" | "tomorrow"));
        return (!vague).then(|| Answer::Snooze(minutes(&words)));
    }
    matches!(
        text.as_str(),
        "done"
            | "its done"
            | "all done"
            | "did it"
            | "i did it"
            | "got it"
            | "ok got it"
            | "okay got it"
            | "ok done"
            | "okay done"
            | "dismiss"
            | "dismiss it"
            | "already done"
            | "already did it"
    )
    .then_some(Answer::Done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_short_answers() {
        for (said, want) in [
            ("Snooze.", Answer::Snooze(None)),
            ("snooze 20 minutes", Answer::Snooze(Some(20))),
            (
                "Snooze it for ten minutes, please",
                Answer::Snooze(Some(10)),
            ),
            ("remind me again in half an hour", Answer::Snooze(Some(30))),
            ("remind me again in an hour", Answer::Snooze(Some(60))),
            ("It's done", Answer::Done),
            ("okay, got it", Answer::Done),
        ] {
            assert_eq!(answer(said), Some(want), "{said}");
        }
        for other in [
            "",
            "what's the dentist's number",
            "snooze until four",
            "remind me at three to call Sam",
            "done with that, now open my email and find the invoice",
        ] {
            assert_eq!(answer(other), None, "{other}");
        }
    }
}
