//! Natural-sounding replies: an OpenAI Realtime socket used only to read text aloud.
//!
//! One socket is kept open between replies (idle sockets cost nothing) and reopened
//! if it drops. Each reply is an out-of-band response, so history never grows.

use super::{DEFAULT_VOICE, RATE, TTS_MODEL, URL, events};
use crate::realtime::WsSession;
use async_trait::async_trait;
use cc_core::traits::{AudioClip, RealtimeEvent, SpeechRate, TextToSpeech};
use cc_core::{CoreError, Result};
use std::time::Duration;
use tokio::sync::{Mutex, mpsc};

const BASE_INSTRUCTIONS: &str = "You are a text-to-speech voice, not an assistant. \
Read the user's message aloud exactly as written, word for word. Never answer it, \
add to it, or comment on it.";

/// Give up on a reply that produces no audio for this long.
const STALL: Duration = Duration::from_secs(15);

/// Longest the socket's connect (TCP, TLS, WebSocket handshake) may take.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// Longest a reply may take to its first audio: a socket that went dead while
/// idle (half-open) fails over to the next voice this soon, not after [`STALL`],
/// which still holds between chunks.
pub const FIRST_AUDIO_TIMEOUT: Duration = Duration::from_secs(2);

type Conn = (WsSession, mpsc::Receiver<RealtimeEvent>);

pub struct RealtimeTts {
    key: String,
    model: String,
    voice: String,
    style: String,
    /// `voice.speech_rate`: there is no rate parameter, so it becomes words in
    /// the instructions ([`super::pace`]).
    rate: SpeechRate,
    /// The instructions the open socket was set up with.
    sent: std::sync::Mutex<String>,
    url: String,
    conn: Mutex<Option<Conn>>,
}

impl RealtimeTts {
    /// `style` is extra delivery guidance, e.g. "warm and upbeat, a little brisk".
    pub fn new(key: String, model: Option<String>, voice: Option<String>, style: &str) -> Self {
        let model = model.unwrap_or_else(|| TTS_MODEL.into());
        Self {
            url: format!("{URL}?model={model}"),
            key,
            model,
            voice: voice.unwrap_or_else(|| DEFAULT_VOICE.into()),
            style: style.trim().to_string(),
            rate: SpeechRate::default(),
            sent: std::sync::Mutex::new(String::new()),
            conn: Mutex::new(None),
        }
    }

    /// Follow the shared speaking rate ("talk slower" changes the next reply).
    pub fn with_rate(mut self, rate: SpeechRate) -> Self {
        self.rate = rate;
        self
    }

    /// The voice's instructions at the rate now.
    pub fn instructions(&self) -> String {
        let mut instructions = BASE_INSTRUCTIONS.to_string();
        instructions.push_str(" Speak naturally, like a friendly person talking.");
        let delivery = super::pace::paced_style(&self.style, self.rate.get());
        if !delivery.is_empty() {
            instructions.push_str(&format!(" Delivery: {delivery}"));
        }
        instructions
    }

    /// Point at another server (tests).
    pub fn with_url(mut self, url: &str) -> Self {
        self.url = url.to_string();
        self
    }

    /// Open the socket and set up the session now, if none is open (nothing to
    /// read is sent): how long that took, or `None` when one was already open.
    /// Logged as `voice timing: voice connect N ms`.
    /// A reply in progress holds the socket: that is warm enough.
    pub async fn warm_timed(&self) -> Result<Option<Duration>> {
        let Ok(mut guard) = self.conn.try_lock() else {
            return Ok(None);
        };
        if guard.is_some() && !self.stale() {
            return Ok(None);
        }
        let started = std::time::Instant::now();
        *guard = Some(self.connect().await?);
        let took = started.elapsed();
        tracing::info!("voice timing: voice connect {} ms", took.as_millis());
        Ok(Some(took))
    }

    /// The rate changed since the open socket was set up.
    fn stale(&self) -> bool {
        *self.sent.lock().unwrap_or_else(|e| e.into_inner()) != self.instructions()
    }

    async fn connect(&self) -> Result<Conn> {
        let headers = [("authorization", format!("Bearer {}", self.key))];
        let connecting = WsSession::connect(&self.url, &headers, events::map_event);
        let mut ws = tokio::time::timeout(CONNECT_TIMEOUT, connecting)
            .await
            .map_err(|_| CoreError::Audio("voice connection timed out".into()))??;
        let instructions = self.instructions();
        ws.send(&events::tts_session_update(
            &self.model,
            &self.voice,
            &instructions,
        ))
        .await?;
        *self.sent.lock().unwrap_or_else(|e| e.into_inner()) = instructions;
        let rx = ws.take_events();
        Ok((ws, rx))
    }

    /// One reply on an open connection. `Ok(false)` means the socket was closed
    /// before any audio arrived (stale connection: retry on a fresh one).
    async fn speak_on(
        conn: &mut Conn,
        text: &str,
        out: &mpsc::UnboundedSender<AudioClip>,
    ) -> Result<bool> {
        let (ws, rx) = conn;
        if ws.send(&events::tts_request(text)).await.is_err() {
            return Ok(false);
        }
        let mut got_audio = false;
        // Until the first audio a dead socket must cost little; then the stall wait.
        let first_by = tokio::time::Instant::now() + FIRST_AUDIO_TIMEOUT;
        loop {
            let wait = if got_audio {
                tokio::time::sleep(STALL)
            } else {
                tokio::time::sleep_until(first_by)
            };
            let event = tokio::select! {
                event = rx.recv() => event,
                () = wait => return Err(CoreError::Audio("voice reply timed out".into())),
            };
            match event {
                Some(RealtimeEvent::Audio(pcm)) if !pcm.is_empty() => {
                    got_audio = true;
                    let _ = out.send(AudioClip {
                        samples: pcm,
                        sample_rate: RATE,
                    });
                }
                Some(RealtimeEvent::TurnComplete) => return Ok(true),
                Some(RealtimeEvent::Error(e)) => {
                    return Err(CoreError::Audio(format!("voice: {e}")));
                }
                Some(RealtimeEvent::Closed) | None => {
                    return if got_audio { Ok(true) } else { Ok(false) };
                }
                Some(_) => {}
            }
        }
    }
}

#[async_trait]
impl TextToSpeech for RealtimeTts {
    async fn warm(&self) -> Result<()> {
        self.warm_timed().await.map(|_| ())
    }

    async fn synthesize(&self, text: &str) -> Result<AudioClip> {
        let (tx, mut rx) = mpsc::unbounded_channel();
        self.stream(text, tx).await?;
        let mut clip = AudioClip {
            samples: Vec::new(),
            sample_rate: RATE,
        };
        while let Ok(part) = rx.try_recv() {
            clip.samples.extend(part.samples);
        }
        Ok(clip)
    }

    async fn stream(&self, text: &str, out: mpsc::UnboundedSender<AudioClip>) -> Result<()> {
        // If this future is dropped mid-reply (the user stopped it), the socket still
        // holds the rest of that reply: drop the socket so the next reply starts clean.
        struct ResetUnlessDone<'a> {
            conn: tokio::sync::MutexGuard<'a, Option<Conn>>,
            done: bool,
        }
        impl Drop for ResetUnlessDone<'_> {
            fn drop(&mut self) {
                if !self.done {
                    *self.conn = None;
                }
            }
        }
        let mut reset = ResetUnlessDone {
            conn: self.conn.lock().await,
            done: false,
        };
        let result = Self::stream_on(self, &mut reset.conn, text, &out).await;
        reset.done = result.is_ok();
        result
    }
}

impl RealtimeTts {
    async fn stream_on(
        &self,
        guard: &mut Option<Conn>,
        text: &str,
        out: &mpsc::UnboundedSender<AudioClip>,
    ) -> Result<()> {
        // The rate changed since the socket was set up: start a fresh one.
        if guard.is_some() && self.stale() {
            *guard = None;
        }
        for attempt in 0..2 {
            if guard.is_none() {
                *guard = Some(self.connect().await?);
            }
            let conn = guard.as_mut().expect("just connected");
            match Self::speak_on(conn, text, out).await {
                Ok(true) => return Ok(()),
                Ok(false) if attempt == 0 => *guard = None,
                Ok(false) => break,
                Err(e) => {
                    *guard = None;
                    return Err(e);
                }
            }
        }
        Err(CoreError::Audio("voice connection closed".into()))
    }
}

#[cfg(test)]
#[path = "tts_warm_tests.rs"]
mod warm_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::realtime::pcm_to_b64;
    use futures_util::{SinkExt, StreamExt};
    use serde_json::{Value, json};
    use tokio::net::TcpListener;
    use tokio_tungstenite::tungstenite::Message;

    /// A fake Realtime server: answers every `response.create` with two audio
    /// deltas and `response.done`. Returns its URL and the messages it received.
    async fn fake_server() -> (String, mpsc::UnboundedReceiver<Value>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (seen_tx, seen_rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                let seen = seen_tx.clone();
                tokio::spawn(async move {
                    let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
                    while let Some(Ok(Message::Text(t))) = ws.next().await {
                        let v: Value = serde_json::from_str(&t).unwrap();
                        let is_request = v["type"] == "response.create";
                        let _ = seen.send(v);
                        if is_request {
                            for pcm in [[1i16, 2], [3, 4]] {
                                let delta = json!({"type":"response.output_audio.delta","delta":pcm_to_b64(&pcm)});
                                ws.send(Message::Text(delta.to_string().into()))
                                    .await
                                    .unwrap();
                            }
                            let done = json!({"type":"response.done"}).to_string();
                            ws.send(Message::Text(done.into())).await.unwrap();
                        }
                    }
                });
            }
        });
        (url, seen_rx)
    }

    #[tokio::test]
    async fn streams_audio_and_reuses_the_socket() {
        let (url, mut seen) = fake_server().await;
        let tts = RealtimeTts::new("k".into(), None, None, "warm").with_url(&url);

        let clip = tts.synthesize("Hello").await.unwrap();
        assert_eq!(clip.samples, vec![1, 2, 3, 4]);
        assert_eq!(clip.sample_rate, 24_000);

        let (tx, mut rx) = mpsc::unbounded_channel();
        tts.stream("Again", tx).await.unwrap();
        assert_eq!(rx.recv().await.unwrap().samples, vec![1, 2]);

        let first = seen.recv().await.unwrap();
        assert_eq!(first["type"], "session.update");
        assert!(
            first["session"]["instructions"]
                .as_str()
                .unwrap()
                .contains("warm")
        );
        assert_eq!(
            seen.recv().await.unwrap()["response"]["input"][0]["content"][0]["text"],
            "Hello"
        );
        // Same socket: the next message is the second request, not a new session.
        assert_eq!(seen.recv().await.unwrap()["type"], "response.create");
    }

    #[tokio::test]
    async fn a_new_rate_reaches_the_next_reply() {
        let (url, mut seen) = fake_server().await;
        let rate = SpeechRate::new(1.0);
        let tts = RealtimeTts::new("k".into(), None, None, "calm")
            .with_rate(rate.clone())
            .with_url(&url);
        let normal = tts.instructions();
        assert!(!normal.contains("slowly"), "{normal}");
        tts.synthesize("Hello").await.unwrap();
        rate.set(0.7);
        tts.synthesize("Again").await.unwrap();
        let mut instructions = Vec::new();
        while let Ok(Some(v)) = tokio::time::timeout(Duration::from_millis(200), seen.recv()).await
        {
            if v["type"] == "session.update" {
                instructions.push(v["session"]["instructions"].as_str().unwrap().to_string());
            }
        }
        assert_eq!(instructions.len(), 2, "a fresh session for the new rate");
        assert_eq!(instructions[0], normal);
        assert!(
            instructions[1].contains("calm. Speak more slowly"),
            "{}",
            instructions[1]
        );
    }

    /// A server whose first reply stalls after one audio delta.
    async fn stalling_server() -> (String, mpsc::UnboundedReceiver<Value>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (seen_tx, seen_rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let mut first = true;
            while let Ok((tcp, _)) = listener.accept().await {
                let (seen, stall) = (seen_tx.clone(), std::mem::replace(&mut first, false));
                tokio::spawn(async move {
                    let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
                    while let Some(Ok(Message::Text(t))) = ws.next().await {
                        let v: Value = serde_json::from_str(&t).unwrap();
                        let is_request = v["type"] == "response.create";
                        let _ = seen.send(v);
                        if is_request {
                            let delta = json!({"type":"response.output_audio.delta","delta":pcm_to_b64(&[9])});
                            let _ = ws.send(Message::Text(delta.to_string().into())).await;
                            if !stall {
                                let done = json!({"type":"response.done"}).to_string();
                                let _ = ws.send(Message::Text(done.into())).await;
                            }
                        }
                    }
                });
            }
        });
        (url, seen_rx)
    }

    #[tokio::test]
    async fn an_abandoned_reply_does_not_leak_into_the_next() {
        let (url, mut seen) = stalling_server().await;
        let tts = RealtimeTts::new("k".into(), None, None, "").with_url(&url);
        let (tx, mut rx) = mpsc::unbounded_channel();
        // Stop listening after the first chunk, as a Stop press does.
        tokio::select! {
            _ = tts.stream("long reply", tx) => panic!("the stalled reply cannot finish"),
            first = rx.recv() => assert_eq!(first.unwrap().samples, vec![9]),
        }
        let clip = tts.synthesize("next").await.unwrap();
        assert_eq!(clip.samples, vec![9]);
        // A fresh socket was opened: a second session.update was sent.
        let types: Vec<String> = std::iter::from_fn(|| seen.try_recv().ok())
            .map(|v| v["type"].as_str().unwrap_or_default().to_string())
            .collect();
        assert_eq!(
            types.iter().filter(|t| *t == "session.update").count(),
            2,
            "{types:?}"
        );
    }

    #[tokio::test]
    async fn connection_failure_is_an_error() {
        let tts = RealtimeTts::new("k".into(), None, None, "").with_url("ws://127.0.0.1:1");
        assert!(tts.synthesize("Hi").await.is_err());
    }
}
