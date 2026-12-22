use super::*;
use cc_core::config::{Config, VoiceMode};
use std::sync::Arc;
use std::time::Instant;

/// A wake detector that fires on every chunk, counting resets.
#[derive(Default)]
struct Always {
    resets: usize,
}

impl Wake for Always {
    fn push(&mut self, _chunk: &[i16]) -> Option<f32> {
        Some(0.9)
    }
    fn reset(&mut self) {
        self.resets += 1;
    }
    fn phrase(&self) -> &str {
        "juniper"
    }
}

/// Never fires.
struct Never;

impl Wake for Never {
    fn push(&mut self, _chunk: &[i16]) -> Option<f32> {
        None
    }
    fn reset(&mut self) {}
    fn phrase(&self) -> &str {
        "juniper"
    }
}

fn voice() -> Arc<Voice> {
    let mut cfg = Config::default();
    cfg.voice.mode = VoiceMode::Pipeline;
    cfg.voice.wake = true;
    cfg.voice.output_device = "no such speaker (test)".into();
    let v = Voice::new(
        &cfg,
        async_channel::unbounded().0,
        Arc::new(crate::NoSecrets),
    );
    // The same phrase whatever is enrolled on this machine.
    *v.own.lock().unwrap() = super::super::echo::OwnVoice::new(Some("juniper"));
    v
}

fn loud() -> Vec<i16> {
    (0..320)
        .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
        .collect()
}

fn follow_up_open(v: &Voice) {
    *v.follow_up_until.lock().unwrap() = Some(Instant::now() + Duration::from_secs(60));
}

#[test]
fn the_wake_word_is_heard_when_no_question_listens() {
    let v = voice();
    let mut ears = Ears::new(v.vad_config());
    let (d, score) = v.gate(&mut ears, &mut Always::default(), &loud());
    assert_eq!((d, score), (Decision::Wake, Some(0.9)));
}

#[test]
fn a_question_that_only_asks_leaves_the_wake_word_working() {
    let v = voice();
    let _asking = v.floor.asking();
    let mut ears = Ears::new(v.vad_config());
    let (d, _) = v.gate(&mut ears, &mut Always::default(), &loud());
    assert_eq!(d, Decision::Wake, "the wake word can cut the question off");
}

#[test]
fn while_a_question_listens_nothing_is_a_wake_word_or_a_follow_up() {
    let v = voice();
    follow_up_open(&v);
    let mut ears = Ears::new(v.vad_config());
    let mut wake = Always::default();
    let open = v.floor.open();
    for _ in 0..50 {
        let (d, score) = v.gate(&mut ears, &mut wake, &loud());
        assert_eq!((d, score), (Decision::Nothing, None));
    }
    assert_eq!(wake.resets, 50, "the detector is reset on every chunk");
    assert!(ears.pending.is_empty() && !ears.vad.is_speaking());
    assert!(!ears.was_following);
    drop(open);
    // Speech in the follow-up window after the question counts again.
    let started = (0..50).any(|_| v.gate(&mut ears, &mut Never, &loud()).0 == Decision::FollowUp);
    assert!(started, "a follow-up after the question is heard");
}

fn carry_on_open(v: &Voice) {
    let mut c = super::super::carry_on::CarryOn::new(Duration::from_secs(60));
    c.sent("open my email", Instant::now());
    *v.carry.lock().unwrap() = c;
}

#[test]
fn speech_just_after_a_command_carries_it_on() {
    let v = voice();
    carry_on_open(&v);
    let mut ears = Ears::new(v.vad_config());
    let carried = (0..50).any(|_| v.gate(&mut ears, &mut Never, &loud()).0 == Decision::CarryOn);
    assert!(carried);
    // Without the window: only the wake word.
    let v = voice();
    let mut ears = Ears::new(v.vad_config());
    assert!((0..50).all(|_| v.gate(&mut ears, &mut Never, &loud()).0 == Decision::Nothing));
}

#[test]
fn our_own_voice_and_its_echo_never_carry_a_command_on() {
    let v = voice();
    carry_on_open(&v);
    let mut ears = Ears::new(v.vad_config());
    v.talking.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!((0..50).all(|_| v.gate(&mut ears, &mut Never, &loud()).0 == Decision::Nothing));
    // Just after it stops, the room still echoes it.
    v.talking.store(false, std::sync::atomic::Ordering::SeqCst);
    assert!((0..15).all(|_| v.gate(&mut ears, &mut Never, &loud()).0 == Decision::Nothing));
    assert!(!v.carry_on_open(), "deaf for the echo");
}

#[test]
fn the_carry_on_is_deaf_for_one_echo_tail_after_our_sound_not_two() {
    // Our last sound left the speaker 390 ms ago: one chunk still in its
    // echo tail. The window opens again when that tail ends, not a whole
    // tail after the chunk.
    let v = voice();
    carry_on_open(&v);
    let t = Instant::now();
    v.own.lock().unwrap().cue(t - Duration::from_millis(390));
    let mut ears = Ears::new(v.vad_config());
    assert_eq!(v.gate(&mut ears, &mut Never, &loud()).0, Decision::Nothing);
    let carry = v.carry.lock().unwrap();
    assert!(!carry.is_open(t), "still the echo");
    assert!(
        carry.is_open(t + Duration::from_millis(30)),
        "the tail is paid once"
    );
}

/// A wake detector that fires on every chunk once `fire` is set.
#[derive(Default)]
struct Counting {
    fire: bool,
    resets: usize,
}

impl Wake for Counting {
    fn push(&mut self, _chunk: &[i16]) -> Option<f32> {
        self.fire.then_some(0.9)
    }
    fn reset(&mut self) {
        self.resets += 1;
    }
    fn phrase(&self) -> &str {
        "juniper"
    }
}

fn line(v: &Voice, text: &str) {
    v.own.lock().unwrap().began();
    v.own.lock().unwrap().text(text);
    v.talking.store(true, std::sync::atomic::Ordering::SeqCst);
}

fn line_ends(v: &Voice, at: Instant) {
    v.talking.store(false, std::sync::atomic::Ordering::SeqCst);
    v.own.lock().unwrap().ended(at);
}

#[test]
fn the_wake_word_in_our_own_line_never_wakes_us() {
    let v = voice();
    let mut ears = Ears::new(v.vad_config());
    line(&v, "Hello! Just say Juniper when you need me.");
    let (d, _) = v.gate(&mut ears, &mut Always::default(), &loud());
    assert_eq!(d, Decision::OwnWake, "while it plays");
    // Its real end was just now: the room still rings.
    line_ends(&v, Instant::now());
    let (d, _) = v.gate(&mut ears, &mut Always::default(), &loud());
    assert_eq!(d, Decision::OwnWake, "in the echo tail");
}

#[test]
fn a_line_without_the_wake_word_is_still_cut_off_by_it() {
    let v = voice();
    let mut ears = Ears::new(v.vad_config());
    line(&v, "It is sunny all day today.");
    let (d, _) = v.gate(&mut ears, &mut Always::default(), &loud());
    assert_eq!(d, Decision::Wake, "the barge-in stays");
}

#[test]
fn the_detector_forgets_our_own_word_when_the_guard_ends() {
    let v = voice();
    let mut ears = Ears::new(v.vad_config());
    let mut wake = Counting::default();
    line(&v, "Say Juniper when you need me.");
    v.gate(&mut ears, &mut wake, &loud());
    assert_eq!(wake.resets, 0);
    // The line's guard is over (it ended more than the tail ago).
    line_ends(&v, Instant::now() - super::super::echo::ECHO_TAIL);
    v.gate(&mut ears, &mut wake, &loud());
    assert_eq!(wake.resets, 1, "reset once, as the guard ends");
    v.gate(&mut ears, &mut wake, &loud());
    assert_eq!(wake.resets, 1, "only once");
    wake.fire = true;
    let (d, _) = v.gate(&mut ears, &mut wake, &loud());
    assert_eq!(d, Decision::Wake, "his own wake word after it counts");
}

#[test]
fn our_echo_just_after_a_reply_is_never_a_follow_up() {
    let v = voice();
    follow_up_open(&v);
    let mut ears = Ears::new(v.vad_config());
    line(&v, "It is 3 PM.");
    line_ends(&v, Instant::now());
    // 300 ms of loud echo right after the real end.
    assert!(
        (0..15).all(|_| v.gate(&mut ears, &mut Never, &loud()).0 == Decision::Nothing),
        "the echo tail is not him"
    );
}

#[test]
fn a_follow_up_prefix_never_holds_our_own_voice() {
    let v = voice();
    let mut ears = Ears::new(v.vad_config());
    line(&v, "It is 3 PM.");
    for _ in 0..40 {
        v.gate(&mut ears, &mut Never, &loud());
    }
    assert!(
        !ears.prefix().is_empty(),
        "the wake word's pre-roll keeps it"
    );
    assert!(ears.prefix_clean().is_empty(), "nothing of him yet");
    // The line and its tail are over.
    line_ends(&v, Instant::now() - super::super::echo::ECHO_TAIL);
    v.gate(&mut ears, &mut Never, &vec![7; 320]);
    assert_eq!(ears.prefix_clean(), vec![7; 320], "only what came after");
}

#[test]
fn a_spoken_approval_listening_is_never_a_carry_on() {
    let v = voice();
    carry_on_open(&v);
    let mut ears = Ears::new(v.vad_config());
    let _open = v.floor.open();
    assert!((0..50).all(|_| v.gate(&mut ears, &mut Never, &loud()).0 == Decision::Nothing));
}
