//! OpenAI's transcription API (`POST {base}/audio/transcriptions`, multipart):
//! speech to text in the cloud for `voice.stt = "openai"`, so a modest PC does
//! no heavy work. The clip goes up as a 16-bit PCM WAV; the wake word (when
//! hands-free is on) is passed as a hint the way local whisper gets it.
//!
//! `gpt-transcribe` (the default) takes `languages[]` and `keywords[]`; the
//! older models (`whisper-1`, `gpt-4o-*-transcribe`) take `language` and
//! `prompt` instead (OpenAI's API reference, checked 2026-12-22).
//!
//! One try per clip, within `timeout`: on any failure the assistant falls back
//! to local whisper for that clip, which is quicker than a second try. The key
//! never reaches a log, an error or `Debug`.

use async_trait::async_trait;
use cc_core::Result;
use cc_core::traits::{AudioClip, SpeechToText};
use std::time::Duration;

/// The model used when `voice.stt_model` is empty.
pub const DEFAULT_TRANSCRIPTION_MODEL: &str = "gpt-transcribe";

/// How long one clip may take, end to end, before the local fallback is used.
pub const TRANSCRIPTION_TIMEOUT: Duration = Duration::from_secs(15);

/// A transcription client.
pub struct Transcriptions {
    #[allow(dead_code)]
    key: String,
    model: String,
    #[allow(dead_code)]
    base: String,
    #[allow(dead_code)]
    language: String,
    #[allow(dead_code)]
    hint: Option<String>,
    #[allow(dead_code)]
    timeout: Duration,
}

impl Transcriptions {
    /// `model` empty = [`DEFAULT_TRANSCRIPTION_MODEL`]; `base` is the API root
    /// that contains `/audio/transcriptions` (default `https://api.openai.com/v1`).
    pub fn new(key: String, model: &str, base: Option<String>) -> Self {
        let _ = (key, model, base);
        todo!("Transcriptions::new")
    }

    /// The language as local whisper has it (`"en"`, or `"auto"` / empty for
    /// none: the service detects it).
    pub fn with_language(self, language: &str) -> Self {
        let _ = language;
        todo!("Transcriptions::with_language")
    }

    /// Vocabulary hint (the wake word), so names are spelled right. Blank = none.
    pub fn with_hint(self, hint: Option<String>) -> Self {
        let _ = hint;
        todo!("Transcriptions::with_hint")
    }

    /// Replace [`TRANSCRIPTION_TIMEOUT`] (tests).
    pub fn with_timeout(self, timeout: Duration) -> Self {
        let _ = timeout;
        todo!("Transcriptions::with_timeout")
    }

    /// The model in use.
    pub fn model(&self) -> &str {
        &self.model
    }
}

impl std::fmt::Debug for Transcriptions {
    /// Everything but the key.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let _ = f;
        todo!("Transcriptions: Debug without the key")
    }
}

/// The form's text fields (all but `file`), in order, for `model`, `language`
/// (as local whisper has it) and the hint.
pub fn form_fields(model: &str, language: &str, hint: Option<&str>) -> Vec<(&'static str, String)> {
    let _ = (model, language, hint);
    todo!("form_fields")
}

/// `clip` as a mono 16-bit PCM WAV file in memory, at its own sample rate.
pub fn wav_bytes(clip: &AudioClip) -> Vec<u8> {
    let _ = clip;
    todo!("wav_bytes")
}

#[async_trait]
impl SpeechToText for Transcriptions {
    /// The text heard, trimmed; `""` for an empty clip, without a request.
    async fn transcribe(&self, clip: &AudioClip) -> Result<String> {
        let _ = clip;
        todo!("Transcriptions::transcribe")
    }
}
