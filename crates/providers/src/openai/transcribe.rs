//! OpenAI's transcription API (`POST {base}/audio/transcriptions`, multipart):
//! speech to text in the cloud for `voice.stt = "openai"`, so a modest PC does
//! no heavy work. The clip goes up as a 16-bit PCM WAV; the wake word (when
//! hands-free is on) is passed as a hint the way local whisper gets it.
//!
//! `gpt-transcribe` (the default) takes `languages[]` and `keywords[]`; the
//! older models (`whisper-1`, `gpt-4o-*-transcribe`) take `language` and
//! `prompt` instead (OpenAI's API reference, checked 2026-12-22).
//!
//! One try per clip, within [`timeout_for`] the clip's length (a short command
//! waits a few seconds, never the whole [`TRANSCRIPTION_TIMEOUT`]): on any
//! failure the assistant falls back to local whisper for that clip, which is
//! quicker than a second try. The key never reaches a log, an error or `Debug`.

use super::DEFAULT_BASE;
use crate::http;
use async_trait::async_trait;
use cc_core::traits::{AudioClip, SpeechToText};
use cc_core::{CoreError, Result};
use std::time::Duration;

/// The model used when `voice.stt_model` is empty.
pub const DEFAULT_TRANSCRIPTION_MODEL: &str = "gpt-transcribe";

/// The longest one clip may take, end to end, before the local fallback is used.
pub const TRANSCRIPTION_TIMEOUT: Duration = Duration::from_secs(15);

/// What every clip gets before its length counts: the round trip and the reply.
const TIMEOUT_BASE: Duration = Duration::from_secs(5);

/// How long a clip of `length` may take: [`TIMEOUT_BASE`] plus half its length
/// (the upload and the hearing grow with it), at most [`TRANSCRIPTION_TIMEOUT`].
/// A two second command waits 6 s.
pub fn timeout_for(length: Duration) -> Duration {
    (TIMEOUT_BASE + length / 2).min(TRANSCRIPTION_TIMEOUT)
}

/// `clip`'s length.
fn length(clip: &AudioClip) -> Duration {
    let rate = u64::from(clip.sample_rate.max(1));
    Duration::from_millis(clip.samples.len() as u64 * 1000 / rate)
}

/// A transcription client.
pub struct Transcriptions {
    key: String,
    model: String,
    base: String,
    language: String,
    hint: Option<String>,
    /// A fixed timeout (tests); `None` = [`timeout_for`] each clip.
    timeout: Option<Duration>,
}

impl Transcriptions {
    /// `model` empty = [`DEFAULT_TRANSCRIPTION_MODEL`]; `base` is the API root
    /// that contains `/audio/transcriptions` (default `https://api.openai.com/v1`).
    pub fn new(key: String, model: &str, base: Option<String>) -> Self {
        let model = match model.trim() {
            "" => DEFAULT_TRANSCRIPTION_MODEL,
            m => m,
        };
        let base = base.unwrap_or_else(|| DEFAULT_BASE.into());
        let base = base
            .trim_end_matches('/')
            .trim_end_matches("/audio/transcriptions")
            .to_string();
        Self {
            key,
            model: model.to_string(),
            base,
            language: String::new(),
            hint: None,
            timeout: None,
        }
    }

    /// The language as local whisper has it (`"en"`, or `"auto"` / empty for
    /// none: the service detects it).
    pub fn with_language(mut self, language: &str) -> Self {
        self.language = language.trim().to_string();
        self
    }

    /// Vocabulary hint (the wake word), so names are spelled right. Blank = none.
    pub fn with_hint(mut self, hint: Option<String>) -> Self {
        self.hint = hint.map(|h| h.trim().to_string()).filter(|h| !h.is_empty());
        self
    }

    /// One timeout for every clip in place of [`timeout_for`] (tests).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// The model in use.
    pub fn model(&self) -> &str {
        &self.model
    }

    fn url(&self) -> String {
        format!("{}/audio/transcriptions", self.base)
    }

    /// `text` with the key masked, whatever a server or proxy echoed back.
    fn masked(&self, text: &str) -> String {
        let text = http::redact(text);
        if self.key.is_empty() {
            text
        } else {
            text.replace(&self.key, "***")
        }
    }

    /// One try, no retry: the caller's fallback is local whisper.
    fn timeout(&self, clip: &AudioClip) -> Duration {
        self.timeout.unwrap_or_else(|| timeout_for(length(clip)))
    }

    async fn send(&self, clip: &AudioClip, timeout: Duration) -> Result<String> {
        let fields = form_fields(&self.model, &self.language, self.hint.as_deref());
        let form = Multipart::new(&fields, &wav_bytes(clip));
        let resp = http::client()
            .post(self.url())
            .timeout(timeout)
            .header("authorization", format!("Bearer {}", self.key))
            .header("content-type", form.content_type())
            .body(form.body)
            .send()
            .await
            .map_err(|e| self.unreachable(&e))?;
        let status = resp.status();
        let text = resp.text().await.map_err(|e| self.unreachable(&e))?;
        if !status.is_success() {
            return Err(CoreError::Audio(self.masked(&format!(
                "OpenAI speech to text failed (HTTP {status}): {}",
                http::error_message(&text)
            ))));
        }
        let reply: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| CoreError::Audio(format!("OpenAI speech to text: bad reply: {e}")))?;
        reply["text"]
            .as_str()
            .map(|t| t.trim().to_string())
            .ok_or_else(|| CoreError::Audio("OpenAI speech to text: no text in the reply".into()))
    }

    fn unreachable(&self, e: &reqwest::Error) -> CoreError {
        let why = if e.is_timeout() {
            "timed out".to_string()
        } else {
            self.masked(&e.to_string())
        };
        CoreError::Audio(format!("could not reach OpenAI speech to text: {why}"))
    }
}

impl std::fmt::Debug for Transcriptions {
    /// Everything but the key.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Transcriptions")
            .field("model", &self.model)
            .field("base", &self.base)
            .field("language", &self.language)
            .field("hint", &self.hint)
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

/// Whether `model` is `gpt-transcribe` (or a dated snapshot of it), which
/// takes `languages[]` and `keywords[]` instead of `language` and `prompt`.
fn takes_lists(model: &str) -> bool {
    model.starts_with("gpt-transcribe")
}

/// The form's text fields (all but `file`), in order, for `model`, `language`
/// (as local whisper has it) and the hint.
pub fn form_fields(model: &str, language: &str, hint: Option<&str>) -> Vec<(&'static str, String)> {
    let lists = takes_lists(model);
    let mut fields = vec![
        ("model", model.to_string()),
        ("response_format", "json".to_string()),
    ];
    let language = language.trim();
    if !language.is_empty() && !language.eq_ignore_ascii_case("auto") {
        let key = if lists { "languages[]" } else { "language" };
        fields.push((key, language.to_string()));
    }
    if let Some(hint) = hint.map(one_line).filter(|h| !h.is_empty()) {
        let key = if lists { "keywords[]" } else { "prompt" };
        fields.push((key, hint));
    }
    fields
}

/// `clip` as a mono 16-bit PCM WAV file in memory, at its own sample rate.
/// A plain copy (about 1 MB for 30 s at 16 kHz): cheap enough for an async task.
pub fn wav_bytes(clip: &AudioClip) -> Vec<u8> {
    let data = (clip.samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&clip.sample_rate.to_le_bytes());
    out.extend_from_slice(&(clip.sample_rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in &clip.samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// `hint` on one line without `<` or `>`: the API rejects the whole request for
/// any of them in a keyword, and a form field's value must not break the form.
fn one_line(hint: &str) -> String {
    let kept: String = hint
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !matches!(c, '<' | '>'))
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A `multipart/form-data` body: the text fields, then the clip as `file`.
struct Multipart {
    boundary: String,
    body: Vec<u8>,
}

impl Multipart {
    fn new(fields: &[(&'static str, String)], wav: &[u8]) -> Self {
        let boundary = boundary();
        let mut body = Vec::with_capacity(wav.len() + 512);
        for (name, value) in fields {
            body.extend_from_slice(
                format!(
                    "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
                )
                .as_bytes(),
            );
        }
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"clip.wav\"\r\nContent-Type: audio/wav\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(wav);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        Self { boundary, body }
    }

    fn content_type(&self) -> String {
        format!("multipart/form-data; boundary={}", self.boundary)
    }
}

/// A boundary that will not turn up in a clip by chance.
fn boundary() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    format!("cc-stt-{nanos:x}-{n:x}-{:x}", std::process::id())
}

#[async_trait]
impl SpeechToText for Transcriptions {
    /// The text heard, trimmed; `""` for an empty clip, without a request.
    async fn transcribe(&self, clip: &AudioClip) -> Result<String> {
        if clip.samples.is_empty() {
            return Ok(String::new());
        }
        let timeout = self.timeout(clip);
        match tokio::time::timeout(timeout, self.send(clip, timeout)).await {
            Ok(result) => result,
            Err(_) => Err(CoreError::Audio(
                "could not reach OpenAI speech to text: timed out".into(),
            )),
        }
    }
}
