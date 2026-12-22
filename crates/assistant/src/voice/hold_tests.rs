//! Our lines wait while he is heard (`hold.rs`), over the wake word rig: a
//! command after the wake word holds them while it is recorded and
//! transcribed, a line that begins anyway drops the recording it would be in
//! (a command or a follow-up), and "Still working on it." counts him as
//! speaking while his words are transcribed.

use super::*;

/// Speech to text that takes `delay` and hears `words`.
struct Slow {
    words: &'static str,
    delay: Duration,
}

#[async_trait]
impl SpeechToText for Slow {
    async fn transcribe(&self, _: &AudioClip) -> cc_core::Result<String> {
        tokio::time::sleep(self.delay).await;
        Ok(self.words.to_string())
    }
}

fn slow(words: &'static str, delay_ms: u64) -> Rig {
    let mut r = rig(Some(Ok("Juniper")), 0);
    Arc::get_mut(&mut r.voice).unwrap().stt = Arc::new(Slow {
        words,
        delay: Duration::from_millis(delay_ms),
    });
    r
}

#[tokio::test]
async fn a_line_waits_while_his_command_is_heard_and_transcribed() {
    let r = slow("Juniper, open my email", 400);
    let task = wake(&r, 0.95);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(r.voice.is_hearing_him(), "his command is being heard");
    // Narration of the running turn asks to start now.
    let generation = r.voice.speech.load(Ordering::SeqCst);
    let held = r.voice.hold_for_him(generation).await;
    assert!(held >= Duration::from_millis(250), "{held:?}");
    assert!(task.await.unwrap());
    assert_eq!(*r.submitted.lock().unwrap(), ["open my email"]);
    assert!(!r.voice.is_hearing_him());
}

#[tokio::test]
async fn a_line_beginning_while_he_is_heard_drops_his_command() {
    // "Typing your message." starts anyway: on speakers it would be in his
    // words ("use the other account Typing your message.").
    let r = slow("Juniper, use the other account. Typing your message.", 400);
    let task = wake(&r, 0.95);
    tokio::time::sleep(Duration::from_millis(100)).await;
    r.voice.lines.fetch_add(1, Ordering::SeqCst);
    assert!(!task.await.unwrap(), "not taken");
    assert!(r.submitted.lock().unwrap().is_empty());
    assert!(!r.voice.is_hearing_him());
}

#[tokio::test]
async fn a_line_beginning_in_a_follow_up_drops_it() {
    let r = slow("and the cheaper one? Still working on it.", 400);
    let model = MockModel::new([r#"{"to_assistant": true}"#]);
    let mut rx = speech();
    let follow_up = r
        .voice
        .follow_up(&mut rx, Vec::new(), &r.coordinator, &model);
    let line = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        r.voice.lines.fetch_add(1, Ordering::SeqCst);
    };
    tokio::join!(follow_up, line);
    assert!(r.submitted.lock().unwrap().is_empty());
}

#[tokio::test]
async fn still_working_counts_him_as_speaking_while_his_words_are_transcribed() {
    let r = slow("Juniper, open my email", 400);
    let task = wake(&r, 0.95);
    let thinking = async {
        loop {
            if *r.voice.shown.lock().unwrap() == VoiceState::Thinking {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(2), thinking)
        .await
        .expect("transcribing");
    assert!(
        r.voice.user_speaking(),
        "the pill shows Thinking, but he is heard"
    );
    task.await.unwrap();
    assert!(!r.voice.user_speaking());
}
