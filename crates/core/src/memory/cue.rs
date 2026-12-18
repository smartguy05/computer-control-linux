//! Is there something to learn in what the user said? Decided locally, so most
//! requests cost no extra model call.

use super::select;
use crate::error::Result;
use crate::traits::Embedder;

/// Phrases that nearly always come with something to keep (or to forget).
const CUES: [&str; 23] = [
    "remember that",
    "remember this",
    "remember my",
    "remember i",
    "don't forget that",
    "keep in mind",
    "forget that",
    "forget what",
    "forget about",
    "forget my",
    "when i say",
    "whenever i say",
    "from now on",
    "i prefer",
    "i always",
    "i never",
    "i like",
    "i love",
    "i hate",
    "call me",
    "my name is",
    "for future reference",
    "in the future",
];

/// Words that only add weight, so "I really prefer" counts as "I prefer".
const FILLERS: [&str; 7] = [
    "really",
    "actually",
    "definitely",
    "absolutely",
    "generally",
    "much",
    "just",
];

/// Statements about the user, to compare against by meaning.
const EXAMPLES: [&str; 14] = [
    "I don't like loud notifications",
    "I hate this font",
    "I'm a vegetarian",
    "I'm allergic to cats",
    "My sister's name is Maria",
    "We have a dog called Rex",
    "I usually take the early train",
    "I work from home on Fridays",
    "I live in a small town",
    "I'd rather have shorter answers",
    "Please keep my emails formal",
    "Don't use that app, use the other one",
    "I drive an old Honda",
    "That folder is where I keep my taxes",
];

/// Plain requests, which must not trigger a call.
const REQUESTS: [&str; 16] = [
    "open the calendar",
    "what's the weather tomorrow",
    "write a message to the team",
    "play the next song",
    "close all the windows",
    "find the report from last week",
    "book a table for two",
    "what does this button do",
    "start the timer",
    "update my profile page",
    "translate this paragraph",
    "how do I install this",
    "which one should I buy",
    "can I do that tomorrow",
    "make this text bigger",
    "look up the opening hours",
];

/// How much closer to the statements than to the requests something must be.
/// At 0.03 the test phrases give 10 of 10 statements and 5 of 53 plain requests.
pub const MARGIN: f32 = 0.03;

/// Vectors of the statements and of the requests.
#[derive(Debug, Clone, Default)]
pub struct Examples {
    about: Vec<Vec<f32>>,
    requests: Vec<Vec<f32>>,
}

/// The user asked outright to remember or forget (so a failure must be said aloud).
pub fn is_explicit(said: &str) -> bool {
    let t = said.to_lowercase().replace('’', "'");
    // "Remember to call Sam" is a reminder, not a memory.
    ["remember", "forget"].iter().any(|v| {
        t.split_once(v)
            .is_some_and(|(_, rest)| !rest.trim_start().starts_with("to "))
    }) && has_cue(said)
}

/// `said` contains one of the fixed phrases.
pub fn has_cue(said: &str) -> bool {
    let t = said.to_lowercase().replace('’', "'");
    let t = t
        .split_whitespace()
        .filter(|w| !FILLERS.contains(w))
        .collect::<Vec<_>>()
        .join(" ");
    CUES.iter().any(|c| t.contains(c))
}

/// Embed the examples.
pub fn examples(e: &dyn Embedder) -> Result<Examples> {
    Ok(Examples {
        about: e.embed(&EXAMPLES.map(String::from))?,
        requests: e.embed(&REQUESTS.map(String::from))?,
    })
}

/// Above [`MARGIN`], `said` is probably a statement about the user.
pub fn margin(said: &[f32], examples: &Examples) -> f32 {
    let closest = |to: &[Vec<f32>]| {
        to.iter()
            .map(|e| select::similarity(said, e))
            .fold(0.0, f32::max)
    };
    closest(&examples.about) - closest(&examples.requests)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phrases() {
        assert!(has_cue("When I say start my workday, open Slack"));
        assert!(has_cue("Remember that Sam's birthday is in March"));
        assert!(has_cue("okay, forget that"));
        assert!(has_cue("I really prefer metric units"));
        assert!(has_cue("I actually really like dark mode"));
        assert!(!has_cue("I'd like a table for two"));
        assert!(!has_cue("what's the weather tomorrow"));
        assert!(!has_cue("remind me at three to call the dentist"));
    }

    #[test]
    fn explicit_requests_are_not_reminders() {
        assert!(is_explicit("Remember that I like tea"));
        assert!(is_explicit("forget what I said about the cat"));
        assert!(!is_explicit("remember to call Sam"));
        assert!(!is_explicit("I prefer tea"));
    }
}
