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

/// Longest a reply on a socket left open (warmed or idle) may take to its
/// first audio: one gone dead while idle (half-open) is given up this soon and
/// the reply asked again on a fresh socket, not after [`STALL`], which still
/// holds between chunks.
pub const FIRST_AUDIO_TIMEOUT: Duration = Duration::from_secs(2);

/// Longest a reply on a socket just opened may take to its first audio: a
/// live but slow API (a slowdown) is still this voice, not a local one; past
/// it the next voice takes over.
pub const FRESH_FIRST_AUDIO_TIMEOUT: Duration = Duration::from_secs(5);

/// How one reply on one socket went.
enum Said {
    /// Its audio came, to the end.
    Done,
    /// No audio: the socket closed, or one left open said nothing in
    /// [`FIRST_AUDIO_TIMEOUT`]. Worth one try on a fresh socket.
    Retry,
}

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

    /// One reply on an open connection, waiting `first_wait` for its first
    /// audio. A socket `reused` from before this reply that says nothing in
    /// that time, or one closed before any audio, is [`Said::Retry`]; a fresh
    /// one that says nothing is an error (the next voice takes over).
    async fn speak_on(
        conn: &mut Conn,
        text: &str,
        out: &mpsc::UnboundedSender<AudioClip>,
        reused: bool,
    ) -> Result<Said> {
        let (ws, rx) = conn;
        if ws.send(&events::tts_request(text)).await.is_err() {
            return Ok(Said::Retry);
        }
        let mut got_audio = false;
        // Until the first audio a dead socket must cost little; then the stall wait.
        let first_wait = if reused {
            FIRST_AUDIO_TIMEOUT
        } else {
            FRESH_FIRST_AUDIO_TIMEOUT
        };
        let first_by = tokio::time::Instant::now() + first_wait;
        loop {
            let wait = if got_audio {
                tokio::time::sleep(STALL)
            } else {
                tokio::time::sleep_until(first_by)
            };
            let event = tokio::select! {
                event = rx.recv() => event,
                () = wait => {
                    return if !got_audio && reused {
                        tracing::info!("voice: an open socket gave no audio; trying a fresh one");
                        Ok(Said::Retry)
                    } else {
                        Err(CoreError::Audio("voice reply timed out".into()))
                    };
                }
            };
            match event {
                Some(RealtimeEvent::Audio(pcm)) if !pcm.is_empty() => {
                    got_audio = true;
                    let _ = out.send(AudioClip {
                        samples: pcm,
                        sample_rate: RATE,
                    });
                }
                Some(RealtimeEvent::TurnComplete) => return Ok(Said::Done),
                Some(RealtimeEvent::Error(e)) => {
                    return Err(CoreError::Audio(format!("voice: {e}")));
                }
                Some(RealtimeEvent::Closed) | None => {
                    return Ok(if got_audio { Said::Done } else { Said::Retry });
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
            let reused = guard.is_some();
            if !reused {
                *guard = Some(self.connect().await?);
            }
            let conn = guard.as_mut().expect("just connected");
            match Self::speak_on(conn, text, out, reused).await {
                Ok(Said::Done) => return Ok(()),
                Ok(Said::Retry) if attempt == 0 => *guard = None,
                Ok(Said::Retry) => break,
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
#[path = "tts_tests.rs"]
mod tests;
