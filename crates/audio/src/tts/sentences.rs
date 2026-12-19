//! Cut text that is still arriving into sentences, so each one can be spoken
//! as soon as it is complete.
//!
//! A sentence ends at `.`, `!`, `?` or `…` (with any closing quotes or brackets)
//! followed by a space, or at a line break. A full stop after a short abbreviation
//! ("Dr.", "e.g."), an initial ("J.") or a list number ("1.") is not an end.
//! The end is only certain once the next character arrives, so the last sentence
//! comes from [`Sentences::rest`].

/// Words whose full stop does not end a sentence (lowercase, without the stop).
const ABBREVIATIONS: &[&str] = &[
    "mr", "mrs", "ms", "dr", "st", "sr", "jr", "vs", "etc", "e.g", "i.e", "approx", "no", "fig",
    "inc", "ltd", "co", "mt", "ft", "min", "max", "u.s",
];

/// Splits streamed text into sentences.
#[derive(Debug, Default)]
pub struct Sentences {
    buf: String,
}

impl Sentences {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add text; returns the sentences it completed, trimmed and non-empty.
    pub fn push(&mut self, text: &str) -> Vec<String> {
        self.buf.push_str(text);
        let mut out = Vec::new();
        while let Some((end, next)) = boundary(&self.buf) {
            let sentence = self.buf[..end].trim().to_string();
            self.buf.drain(..next);
            if !sentence.is_empty() {
                out.push(sentence);
            }
        }
        out
    }

    /// What is left once the text is complete.
    pub fn rest(&mut self) -> Option<String> {
        let rest = std::mem::take(&mut self.buf);
        let rest = rest.trim();
        (!rest.is_empty()).then(|| rest.to_string())
    }
}

/// The end of the first complete sentence in `text`, and where the next starts.
fn boundary(text: &str) -> Option<(usize, usize)> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    for (i, &(at, c)) in chars.iter().enumerate() {
        if c == '\n' {
            return Some((at, at + 1));
        }
        if !matches!(c, '.' | '!' | '?' | '…') {
            continue;
        }
        // Closing quotes and brackets belong to the sentence.
        let mut j = i + 1;
        while j < chars.len() && matches!(chars[j].1, '"' | '\'' | '”' | '’' | ')' | ']') {
            j += 1;
        }
        let &(space_at, space) = chars.get(j)?;
        if !space.is_whitespace() {
            continue;
        }
        if c == '.' && !ends_sentence(&text[..at]) {
            continue;
        }
        return Some((space_at, space_at + space.len_utf8()));
    }
    None
}

/// Whether a full stop after `before` ends the sentence.
fn ends_sentence(before: &str) -> bool {
    let word = before
        .rsplit(|c: char| c.is_whitespace() || c == '(')
        .next()
        .unwrap_or("");
    if word.is_empty() {
        return true;
    }
    let lower = word.to_lowercase();
    let single_letter = word.chars().count() == 1 && word.chars().all(char::is_alphabetic);
    let list_number = word.chars().all(|c| c.is_ascii_digit()) && word.len() <= 2;
    !(single_letter || list_number || ABBREVIATIONS.contains(&lower.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feed `text` in pieces of `size` characters; all sentences, the rest last.
    fn split(text: &str, size: usize) -> Vec<String> {
        let mut s = Sentences::new();
        let chars: Vec<char> = text.chars().collect();
        let mut out: Vec<String> = chars
            .chunks(size)
            .flat_map(|c| s.push(&c.iter().collect::<String>()))
            .collect();
        out.extend(s.rest());
        out
    }

    #[test]
    fn splits_at_sentence_ends_however_the_text_arrives() {
        let text = "It's sunny. Highs of 21.5 degrees!  Want more? \"Sure,\" he said.";
        for size in 1..10 {
            assert_eq!(
                split(text, size),
                [
                    "It's sunny.",
                    "Highs of 21.5 degrees!",
                    "Want more?",
                    "\"Sure,\" he said."
                ],
                "pieces of {size}"
            );
        }
    }

    #[test]
    fn keeps_abbreviations_initials_and_list_numbers_together() {
        assert_eq!(
            split(
                "Ask Dr. Smith, e.g. on Monday. J. R. wrote it. 1. Open it.",
                4
            ),
            [
                "Ask Dr. Smith, e.g. on Monday.",
                "J. R. wrote it.",
                "1. Open it."
            ]
        );
    }

    #[test]
    fn a_line_break_ends_a_sentence() {
        assert_eq!(
            split("First line\nSecond line", 3),
            ["First line", "Second line"]
        );
    }

    #[test]
    fn a_sentence_waits_for_the_next_character() {
        let mut s = Sentences::new();
        assert!(s.push("Done.").is_empty());
        assert_eq!(s.push(" Next"), ["Done."]);
        assert_eq!(s.rest().as_deref(), Some("Next"));
        assert_eq!(s.rest(), None);
    }
}
