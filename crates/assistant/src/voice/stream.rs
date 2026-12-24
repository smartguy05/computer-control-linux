//! Speaking a reply while the model is still writing it.
//!
//! The daemon hands each `ReplyDelta` to `Voice::reply_delta`. The first one starts
//! a spoken line fed by a channel; the `Reply` closes it ([`Voice::end_stream`]) and
//! `ReplyAbandoned` cuts it off. [`synthesize`] decides what goes to the voice when:
//! the first sentence as soon as it is complete, then everything that came in
//! while that one was being made, in one go. Each call to the voice has a fixed
//! cost (a process for piper, a round trip for the OpenAI voice), so fewer, longer
//! pieces play sooner and sound more natural than one call per sentence.

use super::{Voice, order};
use cc_audio::tts::{Sentences, speakable};
use cc_core::traits::{AudioClip, TextToSpeech};
use std::sync::Arc;
use tokio::sync::mpsc::{self, UnboundedReceiver, UnboundedSender, error::TryRecvError};

impl Voice {
    /// More of the reply being written. Starts speaking it if replies are
    /// spoken: that line has its place in the queue when this returns
    /// (`order.rs`). `generation` is the value of `speech` when it was decided
    /// on, so a Stop since then counts.
    pub(super) fn reply_delta(self: &Arc<Self>, text: &str, generation: u64) {
        if !self.speaks() || self.live_active() {
            return;
        }
        let begins = {
            let mut open = self.streaming.lock().unwrap();
            let mut begins = None;
            let tx = open.get_or_insert_with(|| {
                let (tx, rx) = mpsc::unbounded_channel();
                begins = Some(rx);
                tx
            });
            let _ = tx.send(text.to_string());
            begins
        };
        if let Some(rx) = begins {
            let voice = self.clone();
            order::begin(async move { voice.speak_from(rx, true, generation, None, true).await });
        }
    }

    /// The reply is complete. Returns whether it was being spoken as it streamed
    /// (then it finishes by itself and opens the follow-up window).
    pub fn end_stream(&self) -> bool {
        self.streaming.lock().unwrap().take().is_some()
    }

    /// The reply that was spoken as it streamed, whole (for the session's
    /// sounds and "say that again").
    pub fn reply_streamed(&self, text: &str) {
        self.line_said(text);
        self.remember_reply(text);
    }

    /// What was streamed is not the answer after all: stop saying it.
    pub fn reply_abandoned(&self) {
        if self.streaming.lock().unwrap().take().is_some() {
            self.interrupt_speech();
        }
    }
}

/// What [`synthesize`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Synthesized {
    /// All the text received.
    pub text: String,
    /// Every piece was synthesized (false when the voice failed on any of it:
    /// what played, if anything, was not the whole line).
    pub whole: bool,
}

/// Synthesize the text arriving on `text` into `audio`, see the module docs.
/// `seen` is shown each piece as it arrives, before any of it is synthesized.
pub(super) async fn synthesize(
    tts: &dyn TextToSpeech,
    mut text: UnboundedReceiver<String>,
    audio: UnboundedSender<AudioClip>,
    mut seen: impl FnMut(&str),
) -> Synthesized {
    let mut sentences = Sentences::new();
    let mut ready: Vec<String> = Vec::new();
    let mut heard = String::new();
    let mut whole = true;
    let mut open = true;
    loop {
        // Wait for a whole sentence (or the end), then take whatever else is there.
        while open && ready.is_empty() {
            match text.recv().await {
                Some(piece) => {
                    seen(&piece);
                    heard.push_str(&piece);
                    ready.extend(sentences.push(&piece));
                }
                None => open = false,
            }
        }
        while open {
            match text.try_recv() {
                Ok(piece) => {
                    seen(&piece);
                    heard.push_str(&piece);
                    ready.extend(sentences.push(&piece));
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => open = false,
            }
        }
        if !open {
            ready.extend(sentences.rest());
        }
        if ready.is_empty() {
            break;
        }
        let batch = speakable(&std::mem::take(&mut ready).join(" "));
        if let Err(e) = tts.stream(&batch, audio.clone()).await {
            tracing::warn!("text to speech failed: {e}");
            whole = false;
        }
        if !open {
            break;
        }
    }
    Synthesized { text: heard, whole }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::sync::Mutex;
    use tokio::sync::Notify;

    /// Records what it is asked to say; each call takes a moment.
    #[derive(Default)]
    struct Recorder {
        said: Mutex<Vec<String>>,
        called: Notify,
    }

    #[async_trait]
    impl TextToSpeech for Recorder {
        async fn synthesize(&self, text: &str) -> cc_core::Result<AudioClip> {
            self.said.lock().unwrap().push(text.to_string());
            self.called.notify_one();
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
            Ok(AudioClip {
                samples: vec![1; 8],
                sample_rate: 16_000,
            })
        }
    }

    #[tokio::test]
    async fn a_whole_text_is_said_in_one_go() {
        let tts = Recorder::default();
        let (tx, rx) = mpsc::unbounded_channel();
        let (audio, mut clips) = mpsc::unbounded_channel();
        tx.send("One. Two! **Three**".to_string()).unwrap();
        drop(tx);
        let heard = synthesize(&tts, rx, audio, |_| {}).await;
        assert_eq!(heard.text, "One. Two! **Three**");
        assert!(heard.whole);
        assert_eq!(*tts.said.lock().unwrap(), ["One. Two! Three"]);
        assert!(clips.recv().await.is_some());
    }

    #[tokio::test]
    async fn the_first_sentence_goes_alone_and_the_rest_is_batched() {
        let tts = Arc::new(Recorder::default());
        let (tx, rx) = mpsc::unbounded_channel();
        let (audio, _clips) = mpsc::unbounded_channel();
        let speaking = {
            let tts = tts.clone();
            tokio::spawn(async move { synthesize(tts.as_ref(), rx, audio, |_| {}).await })
        };
        for piece in ["It is ", "sunny", ". Highs ", "of 21."] {
            tx.send(piece.to_string()).unwrap();
        }
        // The first sentence is being said; the rest arrives meanwhile.
        tts.called.notified().await;
        for piece in [" Lows of 9.", " Bring a hat"] {
            tx.send(piece.to_string()).unwrap();
        }
        drop(tx);
        let heard = speaking.await.unwrap().text;
        assert_eq!(heard, "It is sunny. Highs of 21. Lows of 9. Bring a hat");
        assert_eq!(
            *tts.said.lock().unwrap(),
            ["It is sunny.", "Highs of 21. Lows of 9. Bring a hat"]
        );
    }

    #[tokio::test]
    async fn every_piece_is_seen_before_it_is_said() {
        // The echo guard must know a line names the wake word before its
        // audio plays.
        let tts = Recorder::default();
        let (tx, rx) = mpsc::unbounded_channel();
        let (audio, _clips) = mpsc::unbounded_channel();
        for piece in ["It is sunny. ", "Say Juni", "per again."] {
            tx.send(piece.to_string()).unwrap();
        }
        drop(tx);
        let seen = std::sync::Mutex::new(Vec::new());
        synthesize(&tts, rx, audio, |p| {
            assert!(
                tts.said.lock().unwrap().is_empty(),
                "seen before any of it is said"
            );
            seen.lock().unwrap().push(p.to_string());
        })
        .await;
        assert_eq!(
            seen.into_inner().unwrap(),
            ["It is sunny. ", "Say Juni", "per again."]
        );
    }

    #[tokio::test]
    async fn nothing_is_said_for_no_text() {
        let tts = Recorder::default();
        let (tx, rx) = mpsc::unbounded_channel::<String>();
        let (audio, _clips) = mpsc::unbounded_channel();
        drop(tx);
        let heard = synthesize(&tts, rx, audio, |_| {}).await;
        assert_eq!(heard.text, "");
        assert!(tts.said.lock().unwrap().is_empty());
    }

    /// Says the first piece, then fails (a connection that drops mid-line).
    #[derive(Default)]
    struct Drops(Mutex<usize>);

    #[async_trait]
    impl TextToSpeech for Drops {
        async fn synthesize(&self, _text: &str) -> cc_core::Result<AudioClip> {
            let mut calls = self.0.lock().unwrap();
            *calls += 1;
            if *calls > 1 {
                return Err(cc_core::CoreError::Audio("the connection dropped".into()));
            }
            Ok(AudioClip {
                samples: vec![1; 8],
                sample_rate: 16_000,
            })
        }
    }

    #[tokio::test]
    async fn a_voice_failing_part_of_the_way_is_not_the_whole_line() {
        let tts = Arc::new(Drops::default());
        let (tx, rx) = mpsc::unbounded_channel();
        let (audio, mut clips) = mpsc::unbounded_channel();
        let speaking = {
            let tts = tts.clone();
            tokio::spawn(async move { synthesize(tts.as_ref(), rx, audio, |_| {}).await })
        };
        tx.send("I'm about to pay £20. ".to_string()).unwrap();
        assert!(clips.recv().await.is_some(), "the first part played");
        tx.send("Should I pay it?".to_string()).unwrap();
        drop(tx);
        let heard = speaking.await.unwrap();
        assert!(!heard.whole, "the question was cut off: {heard:?}");
    }
}
