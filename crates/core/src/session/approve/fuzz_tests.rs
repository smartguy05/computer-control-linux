//! Property-style checks of [`super::interpret`] over many generated strings:
//! it never panics, a standalone no- or stop-word never gives Run, and High risk
//! is never easier to approve than Normal.

use super::words::VERBS;
use super::{
    Answer, interpret, interpret_for, needs_explicit_yes, needs_explicit_yes_for, without_wake,
};
use crate::action::risk::Risk;

/// A small xorshift generator, so the cases are the same on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len())]
    }
}

const YES: &[&str] = &[
    "yes",
    "Yeah",
    "yep",
    "ok",
    "okay",
    "sure",
    "go",
    "ahead",
    "do",
    "it",
    "send",
    "buy",
    "pay",
    "please",
    "that's",
    "right",
    "um",
    "uh",
    "the",
    "email",
    "juniper",
    "weather",
    "nice",
    "what",
    "why",
    "again",
    "I",
    "know",
    "yesterday",
    "noble",
    "nobody",
    "knot",
    "stopwatch",
    "canceled",
    "show",
    "delete",
    "and",
    "then",
    "fine",
    "them",
    "all",
    "for",
    "mm",
    "huh",
];
/// Words that must keep any utterance from being Run.
const NO: &[&str] = &[
    "no", "No", "NO", "nope", "nah", "don't", "dont", "don’t", "not", "skip", "wait", "never",
    "cancel", "stop", "Stop", "quit", "maybe", "cant", "nay", "pause",
];
const SEPS: &[&str] = &[" ", ", ", "... ", "! ", " - ", "? ", "\n", "\t", " , "];

fn sentence(rng: &mut Rng, with_no: bool) -> String {
    let len = 1 + rng.below(8);
    let at = rng.below(len);
    let mut out = String::new();
    for i in 0..len {
        if i > 0 {
            out.push_str(rng.pick(SEPS));
        }
        out.push_str(if with_no && i == at {
            rng.pick(NO)
        } else {
            rng.pick(YES)
        });
    }
    if rng.below(3) == 0 {
        out.push_str(rng.pick(&[".", "!", "?", "…", ""]));
    }
    out
}

fn noise(rng: &mut Rng) -> String {
    let len = rng.below(40);
    (0..len)
        .map(|_| {
            // Mostly any scalar value, sometimes ASCII, combining marks or emoji.
            let c = match rng.below(4) {
                0 => rng.below(0x80) as u32,
                1 => 0x300 + rng.below(0x70) as u32,
                2 => 0x1F300 + rng.below(0x300) as u32,
                _ => rng.below(0x11_0000) as u32,
            };
            char::from_u32(c).unwrap_or('\u{FFFD}')
        })
        .collect()
}

#[test]
fn a_no_or_stop_word_never_runs() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..3000 {
        let s = sentence(&mut rng, true);
        for level in [Risk::Normal, Risk::High] {
            assert_ne!(interpret(&s, level), Answer::Run, "{s:?} at {level:?}");
            assert!(!needs_explicit_yes(&s, level), "{s:?} at {level:?}");
            // Not even when every action word is the step's own.
            assert_ne!(
                interpret_for(&s, level, VERBS),
                Answer::Run,
                "{s:?} at {level:?}"
            );
            assert!(
                !needs_explicit_yes_for(&s, level, VERBS),
                "{s:?} at {level:?}"
            );
        }
    }
}

#[test]
fn high_is_never_easier_than_normal() {
    let mut rng = Rng(0xD1B5_4A32_D192_ED03);
    for _ in 0..3000 {
        let s = sentence(&mut rng, false);
        if interpret(&s, Risk::High) == Answer::Run {
            assert_eq!(interpret(&s, Risk::Normal), Answer::Run, "{s:?}");
        }
        if interpret_for(&s, Risk::High, VERBS) == Answer::Run {
            assert_eq!(interpret_for(&s, Risk::Normal, VERBS), Answer::Run, "{s:?}");
        }
        if needs_explicit_yes(&s, Risk::High) {
            assert_eq!(interpret(&s, Risk::High), Answer::Unclear, "{s:?}");
            assert_eq!(interpret(&s, Risk::Normal), Answer::Run, "{s:?}");
        }
    }
}

#[test]
fn never_panics_on_any_text() {
    let mut rng = Rng(0x2545_F491_4F6C_DD1D);
    for _ in 0..3000 {
        let s = noise(&mut rng);
        for level in [Risk::Normal, Risk::High] {
            let first = interpret(&s, level);
            // Pure: the same text always means the same thing.
            assert_eq!(interpret(&s, level), first);
            let _ = needs_explicit_yes(&s, level);
        }
        let _ = without_wake(&s, "juniper");
        let _ = without_wake(&s, &s);
        let _ = without_wake("yes", &s);
    }
}

#[test]
fn removing_the_wake_word_never_turns_a_no_into_run() {
    let mut rng = Rng(0xBF58_476D_1CE4_E5B9);
    for _ in 0..1000 {
        let s = sentence(&mut rng, true);
        let heard = without_wake(&s, "juniper");
        assert_ne!(interpret(&heard, Risk::Normal), Answer::Run, "{s:?}");
    }
}
