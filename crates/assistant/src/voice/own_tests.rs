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

/// The first sample of a chunk the fake detector fires on.
const MARK: i16 = 12_345;

/// A wake word detector that fires (confidently) on chunks starting with
/// [`MARK`].
struct Marked;

impl crate::voice::ears::Wake for Marked {
    fn push(&mut self, chunk: &[i16]) -> Option<f32> {
        (chunk.first() == Some(&MARK)).then_some(0.95)
    }
    fn reset(&mut self) {}
    fn phrase(&self) -> &str {
        "juniper"
    }
}

fn marked() -> Vec<i16> {
    let mut chunk = vec![0; 320];
    chunk[0] = MARK;
    chunk
}

fn quiet(n: usize) -> Vec<Vec<i16>> {
    vec![vec![0; 320]; n]
}

fn loud(n: usize) -> Vec<Vec<i16>> {
    let loud: Vec<i16> = (0..320)
        .map(|i| if i % 2 == 0 { 9000 } else { -9000 })
        .collect();
    vec![loud; n]
}

/// `r`'s hands-free loop on a microphone fed through the sender returned.
fn hands_free(r: &Rig) -> tokio::sync::mpsc::UnboundedSender<Vec<i16>> {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let (voice, coordinator) = (r.voice.clone(), r.coordinator.clone());
    tokio::spawn(async move {
        let model = MockModel::new(Vec::<String>::new());
        voice
            .hands_free_on(&mut Marked, &mut rx, &coordinator, &model)
            .await;
    });
    tx
}

fn send(tx: &tokio::sync::mpsc::UnboundedSender<Vec<i16>>, chunks: Vec<Vec<i16>>) {
    for c in chunks {
        tx.send(c).unwrap();
    }
}

/// Waits (up to `within`) until `done`.
async fn until(within: Duration, done: impl Fn() -> bool) -> bool {
    let started = Instant::now();
    while !done() {
        if started.elapsed() > within {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    true
}

/// The detector fires on our own word, and the stop check has run.
async fn own_word_checked(r: &Rig) -> tokio::sync::mpsc::UnboundedSender<Vec<i16>> {
    let tx = hands_free(r);
    send(&tx, vec![marked()]);
    send(&tx, quiet(100));
    let checked = until(Duration::from_secs(3), || {
        r.check.calls.load(Ordering::SeqCst) == 1
    })
    .await;
    assert!(checked, "the stop check ran");
    tx
}

#[tokio::test]
async fn our_own_wake_word_is_not_a_barge_in() {
    let logs = Capture::start();
    // The local check hears the rest of the greeting.
    let r = rig(Some(Ok("Just say Juniper when you need me.")), 0);
    playing(&r, GREETING);
    let generation = r.voice.speech.load(Ordering::SeqCst);
    let _tx = own_word_checked(&r).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(
        r.voice.speech.load(Ordering::SeqCst),
        generation,
        "the greeting is not cut off"
    );
    assert!(r.submitted.lock().unwrap().is_empty(), "nothing submitted");
    assert_eq!(r.ears.calls.load(Ordering::SeqCst), 0, "nothing recorded");
    assert!(r.sounds.tones().is_empty(), "{:?}", r.sounds.tones());
    logs.assert_never("need me");
}

#[tokio::test]
async fn a_stop_said_over_our_own_line_stops_it() {
    let r = rig(Some(Ok("Juniper, stop. when you need me")), 0);
    playing(&r, GREETING);
    *r.voice.follow_up_until.lock().unwrap() = Some(Instant::now() + Duration::from_secs(60));
    let generation = r.voice.speech.load(Ordering::SeqCst);
    let _tx = own_word_checked(&r).await;
    let stopped = until(Duration::from_secs(2), || {
        r.voice.speech.load(Ordering::SeqCst) != generation
    })
    .await;
    assert!(stopped, "the line is stopped");
    assert!(r.voice.follow_up_until.lock().unwrap().is_none());
    assert!(r.submitted.lock().unwrap().is_empty(), "never a request");
}

#[tokio::test]
async fn a_stop_in_our_own_line_is_never_taken_for_his() {
    let r = rig(Some(Ok("say Juniper, stop.")), 0);
    playing(&r, "To stop me, say Juniper, stop.");
    let generation = r.voice.speech.load(Ordering::SeqCst);
    let _tx = own_word_checked(&r).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(r.voice.speech.load(Ordering::SeqCst), generation);
}

/// Said over our own line, it stops everything the Stop key's way.
#[tokio::test]
async fn a_stop_said_over_our_line_is_the_sessions() {
    let r = rig(Some(Ok("when you need me. Stop!")), 0);
    playing(&r, GREETING);
    let told = Arc::new(AtomicUsize::new(0));
    let count = told.clone();
    r.voice.on_spoken_stop(Arc::new(move || {
        count.fetch_add(1, Ordering::SeqCst);
    }));
    r.voice.stop_check(heard(), &r.coordinator).await;
    assert_eq!(told.load(Ordering::SeqCst), 1);
}

#[test]
fn the_stop_check_listens_only_briefly() {
    let mut check = crate::voice::own::StopCheck::new(heard());
    let chunks = 16_000 * crate::voice::own::STOP_LISTEN.as_millis() as usize / 1000 / 320;
    for _ in 1..chunks {
        assert!(check.push(&[0; 320]).is_none());
    }
    let clip = check.push(&[0; 320]).expect("complete");
    assert_eq!(clip.samples.len(), heard().samples.len() + chunks * 320);
}

#[tokio::test]
async fn his_wake_word_while_the_stop_check_transcribes_is_still_heard() {
    // The idle reminder: the detector fires on our own "Juniper". Its stop
    // check is slow (whisper on an older PC); meanwhile the line ends and he
    // does what it asked: "Juniper, open my email".
    let r = rig(Some(Ok("Say Juniper when you need me.")), 3000);
    playing(&r, "Say Juniper when you need me.");
    let tx = own_word_checked(&r).await;
    r.voice.talking.store(false, Ordering::SeqCst);
    r.voice
        .own
        .lock()
        .unwrap()
        .ended(Instant::now() - Duration::from_secs(1));
    send(&tx, vec![marked()]);
    send(&tx, loud(50));
    send(&tx, quiet(150));
    let taken = until(Duration::from_secs(2), || {
        !r.submitted.lock().unwrap().is_empty()
    })
    .await;
    assert!(taken, "his command was lost");
    assert_eq!(*r.submitted.lock().unwrap(), ["open my email"]);
}

#[tokio::test]
async fn a_barge_in_whose_check_outlasts_our_line_still_drops_our_words() {
    // A doubtful barge-in over a reply: the reply ends while whisper checks
    // the name, so whether we were heard is noted at the detection.
    let mut r = rig(Some(Ok("Juniper")), 300);
    Arc::get_mut(&mut r.voice).unwrap().stt = Arc::new(says(
        "from Alice about rent. Juniper, open the one from Bob",
    ));
    playing(
        &r,
        "The first is from Bob. The second is from Alice about rent.",
    );
    let task = wake(&r, 0.5);
    tokio::time::sleep(Duration::from_millis(100)).await;
    r.voice.talking.store(false, Ordering::SeqCst);
    r.voice
        .own
        .lock()
        .unwrap()
        .ended(Instant::now() - Duration::from_secs(1));
    assert!(task.await.unwrap());
    assert_eq!(*r.submitted.lock().unwrap(), ["open the one from Bob"]);
}

#[tokio::test]
async fn a_confident_fire_on_our_own_words_is_no_command() {
    // The detector fires confidently on a word of our reply that is not the
    // name: what is heard holds no sign of him, so nothing is submitted.
    let mut r = rig(Some(Ok("Juniper")), 0);
    Arc::get_mut(&mut r.voice).unwrap().stt = Arc::new(says("about the rent, see you tomorrow"));
    playing(&r, "It is about the rent, see you tomorrow.");
    assert!(!wake(&r, 0.95).await.unwrap());
    assert!(r.submitted.lock().unwrap().is_empty());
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
