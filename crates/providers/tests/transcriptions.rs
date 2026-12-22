//! OpenAI's transcription API on the wire (`voice.stt = "openai"`), against a
//! local mock server only: these tests never reach OpenAI.

use cc_core::traits::{AudioClip, SpeechToText};
use cc_providers::openai::transcribe::{
    TRANSCRIPTION_TIMEOUT, form_fields, timeout_for, wav_bytes,
};
use cc_providers::openai::{DEFAULT_TRANSCRIPTION_MODEL, Transcriptions};
use serde_json::json;
use std::time::{Duration, Instant};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

/// A made-up key, so a leak would show in the assertions.
const KEY: &str = "sk-test-NOT-A-REAL-KEY-4242";

/// Half a second of a quiet tone at 16 kHz.
fn clip() -> AudioClip {
    AudioClip {
        samples: (0..8000).map(|i| ((i % 40) as i16 - 20) * 100).collect(),
        sample_rate: 16_000,
    }
}

fn client(server: &MockServer) -> Transcriptions {
    Transcriptions::new(KEY.into(), "", Some(server.uri()))
}

async fn replying(template: ResponseTemplate) -> MockServer {
    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .and(path("/audio/transcriptions"))
        .respond_with(template)
        .mount(&server)
        .await;
    server
}

fn ok_text(text: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"text": text}))
}

/// The one request the server got.
async fn only_request(server: &MockServer) -> Request {
    let mut got = server.received_requests().await.unwrap();
    assert_eq!(got.len(), 1, "exactly one request");
    got.remove(0)
}

/// The value of the multipart text field `name` in `body`.
fn field(body: &[u8], name: &str) -> Vec<String> {
    let text = String::from_utf8_lossy(body);
    let marker = format!("name=\"{name}\"");
    text.match_indices(&marker)
        .filter_map(|(i, _)| {
            let rest = &text[i + marker.len()..];
            let start = rest.find("\r\n\r\n")? + 4;
            let end = rest[start..].find("\r\n")?;
            Some(rest[start..start + end].to_string())
        })
        .collect()
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

#[tokio::test]
async fn sends_the_clip_as_wav_with_the_key_and_returns_the_text() {
    let server = MockServer::builder().start().await;
    Mock::given(method("POST"))
        .and(path("/audio/transcriptions"))
        .and(header("authorization", format!("Bearer {KEY}").as_str()))
        .respond_with(ok_text(" Open the files app. "))
        .expect(1)
        .mount(&server)
        .await;
    let stt = client(&server).with_language("en");
    let text = stt.transcribe(&clip()).await.unwrap();
    assert_eq!(text, "Open the files app.", "trimmed");

    let req = only_request(&server).await;
    let kind = req.headers.get("content-type").unwrap().to_str().unwrap();
    assert!(kind.starts_with("multipart/form-data"), "{kind}");
    let body = &req.body;
    assert_eq!(field(body, "model"), [DEFAULT_TRANSCRIPTION_MODEL]);
    assert!(
        contains(body, b"filename=\"clip.wav\""),
        "the file part is named with its extension"
    );
    assert!(
        contains(body, &wav_bytes(&clip())),
        "the clip as WAV, unchanged"
    );
    assert!(
        !contains(body, KEY.as_bytes()),
        "the key only in the header"
    );
}

#[tokio::test]
async fn the_default_model_is_the_current_one() {
    assert_eq!(DEFAULT_TRANSCRIPTION_MODEL, "gpt-transcribe");
    let server = MockServer::builder().start().await;
    assert_eq!(client(&server).model(), "gpt-transcribe");
    let named = Transcriptions::new(KEY.into(), "gpt-4o-mini-transcribe", None);
    assert_eq!(named.model(), "gpt-4o-mini-transcribe");
    assert!(
        TRANSCRIPTION_TIMEOUT <= Duration::from_secs(20),
        "a short clip must not hang a turn: {TRANSCRIPTION_TIMEOUT:?}"
    );
}

#[test]
fn a_short_clip_waits_less_than_a_long_one() {
    // A two second command must not wait the whole cap before whisper is tried.
    let short = timeout_for(Duration::from_secs(2));
    assert!(short <= Duration::from_secs(8), "{short:?}");
    assert!(
        short >= Duration::from_secs(4),
        "room for an upload: {short:?}"
    );
    let long = timeout_for(Duration::from_secs(20));
    assert!(long > short, "{long:?}");
    assert_eq!(timeout_for(Duration::from_secs(600)), TRANSCRIPTION_TIMEOUT);
}

#[test]
fn gpt_transcribe_gets_languages_and_keywords() {
    let f = form_fields("gpt-transcribe", "en", Some("juniper"));
    assert!(f.contains(&("languages[]", "en".into())), "{f:?}");
    assert!(f.contains(&("keywords[]", "juniper".into())), "{f:?}");
    assert!(f.contains(&("model", "gpt-transcribe".into())), "{f:?}");
    assert!(
        !f.iter().any(|(k, _)| *k == "language"),
        "never both language fields: {f:?}"
    );
    assert!(f.contains(&("response_format", "json".into())), "{f:?}");
}

#[test]
fn a_hint_is_one_line_without_angle_brackets() {
    // The API rejects the whole request for `<`, `>` or a line break in a keyword:
    // a wake word saved with one would otherwise switch the cloud off for good.
    let f = form_fields("gpt-transcribe", "en", Some(" hey <juniper>\r\nnow "));
    let hint = &f.iter().find(|(k, _)| *k == "keywords[]").unwrap().1;
    assert_eq!(hint, "hey juniper now");
    let f = form_fields("gpt-transcribe", "en", Some("<>\n"));
    assert!(f.iter().all(|(k, _)| *k != "keywords[]"));
}

#[test]
fn older_models_get_language_and_prompt() {
    for model in ["whisper-1", "gpt-4o-transcribe", "gpt-4o-mini-transcribe"] {
        let f = form_fields(model, "en", Some("juniper"));
        assert!(f.contains(&("language", "en".into())), "{model}: {f:?}");
        assert!(f.contains(&("prompt", "juniper".into())), "{model}: {f:?}");
        assert!(
            !f.iter()
                .any(|(k, _)| *k == "languages[]" || *k == "keywords[]"),
            "{model}: {f:?}"
        );
    }
}

#[test]
fn auto_language_and_no_hint_send_neither() {
    for language in ["auto", ""] {
        for model in ["gpt-transcribe", "whisper-1"] {
            let f = form_fields(model, language, None);
            let keys: Vec<&str> = f.iter().map(|(k, _)| *k).collect();
            for absent in ["language", "languages[]", "prompt", "keywords[]"] {
                assert!(!keys.contains(&absent), "{model} {language:?}: {f:?}");
            }
        }
    }
}

#[tokio::test]
async fn the_hint_and_language_reach_the_form() {
    let server = replying(ok_text("Juniper, open mail.")).await;
    let stt = client(&server)
        .with_language("en")
        .with_hint(Some("juniper".into()));
    stt.transcribe(&clip()).await.unwrap();
    let req = only_request(&server).await;
    assert_eq!(field(&req.body, "keywords[]"), ["juniper"]);
    assert_eq!(field(&req.body, "languages[]"), ["en"]);
}

#[tokio::test]
async fn a_blank_hint_is_no_hint() {
    let server = replying(ok_text("hi")).await;
    let stt = client(&server).with_hint(Some("  ".into()));
    stt.transcribe(&clip()).await.unwrap();
    let req = only_request(&server).await;
    assert!(field(&req.body, "keywords[]").is_empty());
    assert!(field(&req.body, "prompt").is_empty());
}

#[tokio::test]
async fn an_empty_clip_is_not_sent() {
    let server = replying(ok_text("should not be asked")).await;
    let empty = AudioClip {
        samples: Vec::new(),
        sample_rate: 16_000,
    };
    assert_eq!(client(&server).transcribe(&empty).await.unwrap(), "");
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn an_error_never_carries_the_key() {
    // A server that echoes the key back in its error (OpenAI masks it; a
    // proxy might not).
    let echoed = format!("Incorrect API key provided: {KEY}");
    let server =
        replying(ResponseTemplate::new(401).set_body_json(json!({"error": {"message": echoed}})))
            .await;
    let err = client(&server).transcribe(&clip()).await.unwrap_err();
    let text = err.to_string();
    assert!(!text.contains(KEY), "{text}");
    assert!(text.contains("401"), "the reason is still told: {text}");
}

#[tokio::test]
async fn a_server_error_fails_at_once_for_the_local_fallback() {
    let server = replying(ResponseTemplate::new(500)).await;
    assert!(client(&server).transcribe(&clip()).await.is_err());
    only_request(&server).await; // one try: whisper is the retry
}

#[tokio::test]
async fn a_slow_server_times_out_quickly() {
    let server = replying(ok_text("late").set_delay(Duration::from_secs(10))).await;
    let stt = client(&server).with_timeout(Duration::from_millis(300));
    let started = Instant::now();
    let result = stt.transcribe(&clip()).await;
    assert!(result.is_err(), "{result:?}");
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "no second try after a timeout: {:?}",
        started.elapsed()
    );
}

#[tokio::test]
async fn offline_is_an_error_not_a_hang() {
    // Port 1 is privileged and unused. (Not a dropped mock server's address:
    // wiremock pools its servers, so a parallel test may be served there.)
    let uri = "http://127.0.0.1:1".to_string();
    let stt = Transcriptions::new(KEY.into(), "", Some(uri)).with_timeout(Duration::from_secs(2));
    let started = Instant::now();
    let err = stt.transcribe(&clip()).await.unwrap_err();
    assert!(!err.to_string().contains(KEY));
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[tokio::test]
async fn a_reply_without_text_is_an_error() {
    let server = replying(ResponseTemplate::new(200).set_body_json(json!({"x": 1}))).await;
    assert!(client(&server).transcribe(&clip()).await.is_err());
}

#[test]
fn debug_never_shows_the_key() {
    let stt = Transcriptions::new(KEY.into(), "", None);
    let shown = format!("{stt:?}");
    assert!(!shown.contains(KEY), "{shown}");
    assert!(shown.contains("gpt-transcribe"), "{shown}");
}

#[test]
fn wav_bytes_is_a_mono_16_bit_pcm_file_at_the_clip_rate() {
    let clip = AudioClip {
        samples: vec![1, -2, 3],
        sample_rate: 16_000,
    };
    let wav = wav_bytes(&clip);
    assert_eq!(wav.len(), 44 + 6);
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()), 36 + 6);
    assert_eq!(&wav[8..16], b"WAVEfmt ");
    assert_eq!(u16::from_le_bytes([wav[20], wav[21]]), 1, "PCM");
    assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 1, "mono");
    assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16_000);
    assert_eq!(u32::from_le_bytes(wav[28..32].try_into().unwrap()), 32_000);
    assert_eq!(u16::from_le_bytes([wav[32], wav[33]]), 2, "block align");
    assert_eq!(u16::from_le_bytes([wav[34], wav[35]]), 16, "bits");
    assert_eq!(&wav[36..40], b"data");
    assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 6);
    assert_eq!(&wav[44..], &[1, 0, 0xfe, 0xff, 3, 0]);
}
