//! Our own voice in the microphone (`own.rs`, `echo.rs`), over the wake
//! word rig: a wake detection during a line that names the wake word is never
//! a barge-in (nothing recorded, played or submitted), a stop said over it
//! still stops, and a barge-in over any other line drops our own words from
//! the command.

use super::*;
use crate::voice::echo::OwnVoice;

/// `r`'s voice plays `text` now (the greeting, a reply).
fn playing(r: &Rig, text: &str) {
    let mut own = r.voice.own.lock().unwrap();
    *own = OwnVoice::new(Some("juniper"));
    own.began();
    own.text(text);
    r.voice.talking.store(true, Ordering::SeqCst);
}

const GREETING: &str = "Hello! I'm ready. Just say Juniper when you need me.";

#[tokio::test(flavor = "current_thread")]
async fn our_own_wake_word_is_not_a_barge_in() {
    let logs = Capture::start();
    // The local check hears the rest of the greeting.
    let r = rig(Some(Ok("Just say Juniper when you need me.")), 0);
    playing(&r, GREETING);
    let generation = r.voice.speech.load(Ordering::SeqCst);
    let mut rx = speech();
    r.voice.own_wake(&mut rx, heard(), &r.coordinator).await;
    assert_eq!(
        r.voice.speech.load(Ordering::SeqCst),
        generation,
        "the greeting is not cut off"
    );
    assert!(r.submitted.lock().unwrap().is_empty(), "nothing submitted");
    assert_eq!(r.ears.calls.load(Ordering::SeqCst), 0, "nothing recorded");
    assert!(r.sounds.tones().is_empty(), "{:?}", r.sounds.tones());
    assert!(
        rx.try_recv().is_err(),
        "what queued over our line is dropped"
    );
    logs.assert_never("need me");
}

#[tokio::test]
async fn a_stop_said_over_our_own_line_stops_it() {
    let r = rig(Some(Ok("Juniper, stop. when you need me")), 0);
    playing(&r, GREETING);
    *r.voice.follow_up_until.lock().unwrap() = Some(Instant::now() + Duration::from_secs(60));
    let generation = r.voice.speech.load(Ordering::SeqCst);
    let mut rx = speech();
    r.voice.own_wake(&mut rx, heard(), &r.coordinator).await;
    assert_ne!(
        r.voice.speech.load(Ordering::SeqCst),
        generation,
        "the line is stopped"
    );
    assert!(r.voice.follow_up_until.lock().unwrap().is_none());
    assert!(r.submitted.lock().unwrap().is_empty(), "never a request");
}

#[tokio::test]
async fn a_stop_in_our_own_line_is_never_taken_for_his() {
    let r = rig(Some(Ok("say Juniper, stop.")), 0);
    playing(&r, "To stop me, say Juniper, stop.");
    let generation = r.voice.speech.load(Ordering::SeqCst);
    let mut rx = speech();
    r.voice.own_wake(&mut rx, heard(), &r.coordinator).await;
    assert_eq!(r.voice.speech.load(Ordering::SeqCst), generation);
}

#[tokio::test(start_paused = true)]
async fn the_stop_check_listens_only_briefly() {
    let r = rig(Some(Ok("when you need me")), 0);
    playing(&r, GREETING);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Vec<i16>>();
    let started = tokio::time::Instant::now();
    r.voice.own_wake(&mut rx, heard(), &r.coordinator).await;
    assert_eq!(started.elapsed(), crate::voice::own::STOP_LISTEN);
    drop(tx);
}

#[tokio::test]
async fn a_barge_in_over_our_reply_drops_our_own_words() {
    // He says the name over a reply that does not name it: the clip's
    // pre-roll holds the end of our sentence.
    let mut r = rig(Some(Ok("Juniper")), 0);
    Arc::get_mut(&mut r.voice).unwrap().stt =
        Arc::new(says("sunny all day. Juniper, what time is it?"));
    playing(&r, "It will be sunny all day.");
    assert!(wake(&r, 0.95).await.unwrap());
    assert_eq!(*r.submitted.lock().unwrap(), ["what time is it?"]);
}

#[tokio::test]
async fn a_command_after_our_voice_is_left_as_said() {
    // Not over our voice: a name later in the command stays.
    let mut r = rig(Some(Ok("Juniper")), 0);
    Arc::get_mut(&mut r.voice).unwrap().stt = Arc::new(says("per, tell me about Juniper berries"));
    assert!(wake(&r, 0.95).await.unwrap());
    assert_eq!(
        *r.submitted.lock().unwrap(),
        ["tell me about Juniper berries"]
    );
}
