//! The speech-to-text chain: what is tried, in which order, what a failure
//! falls back to, and what `doctor` makes of it. No test here sends audio
//! anywhere: the chain is checked with fake engines, and the real chain only
//! by the engines it holds.

use super::*;
use cc_core::CoreError;
use cc_core::config::{ProviderKind, SttEngine};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// A key for OpenAI only (made up; never used on the wire here).
struct OpenAiKey;

impl Secrets for OpenAiKey {
    fn get(&self, provider: ProviderKind) -> Option<String> {
        (provider == ProviderKind::OpenAi).then(|| "sk-test-not-real".into())
    }
}

fn cloud() -> Config {
    let mut cfg = Config::default();
    cfg.voice.stt = SttEngine::OpenAi;
    cfg
}

/// An engine with a fixed answer that counts its calls.
struct Fixed {
    answer: Result<&'static str, &'static str>,
    calls: Arc<AtomicUsize>,
}

#[async_trait]
impl SpeechToText for Fixed {
    async fn transcribe(&self, _clip: &AudioClip) -> cc_core::Result<String> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.answer
            .map(str::to_string)
            .map_err(|e| CoreError::Audio(e.into()))
    }
}

fn fixed(
    ear: Ear,
    answer: Result<&'static str, &'static str>,
) -> ((Ear, Box<dyn SpeechToText>), Arc<AtomicUsize>) {
    let calls = Arc::new(AtomicUsize::new(0));
    let engine = Fixed {
        answer,
        calls: calls.clone(),
    };
    ((ear, Box::new(engine)), calls)
}

fn speech() -> AudioClip {
    AudioClip {
        samples: vec![100; 16_000],
        sample_rate: 16_000,
    }
}

#[test]
fn a_new_install_hears_with_whisper_alone() {
    let cfg = Config::default();
    assert_eq!(plan(&cfg, false), [Ear::Whisper]);
    assert_eq!(
        plan(&cfg, true),
        [Ear::Whisper],
        "a key alone sends nothing"
    );
}

#[test]
fn the_cloud_comes_first_with_whisper_behind_it() {
    assert_eq!(plan(&cloud(), true), [Ear::OpenAi, Ear::Whisper]);
    assert_eq!(
        plan(&cloud(), false),
        [Ear::Whisper],
        "no key: whisper, as before"
    );
}

#[test]
fn the_real_chain_follows_the_plan() {
    let cfg = cloud();
    assert_eq!(
        engines(&cfg, &OpenAiKey, Some("juniper".into())).ears(),
        [Ear::OpenAi, Ear::Whisper]
    );
    assert_eq!(
        engines(&cfg, &crate::NoSecrets, None).ears(),
        [Ear::Whisper]
    );
    assert_eq!(
        engines(&Config::default(), &OpenAiKey, None).ears(),
        [Ear::Whisper]
    );
}

#[test]
fn the_wake_word_check_never_uses_the_cloud() {
    let mut cfg = cloud();
    cfg.voice.wake = true;
    cfg.voice.wake_verify = true;
    let verifier = wake_verifier(&cfg).expect("a check with wake_verify");
    // Local whisper itself, unprompted: detections stay local.
    assert_eq!(verifier.model, expand_home(&cfg.voice.whisper_model));
    assert_eq!(verifier.prompt, None);
    cfg.voice.wake_verify = false;
    assert!(wake_verifier(&cfg).is_none());
    cfg.voice.wake_verify = true;
    cfg.voice.wake = false;
    assert!(wake_verifier(&cfg).is_none(), "no hands-free, no check");
}

#[tokio::test]
async fn the_first_engine_that_hears_it_answers() {
    let (a, a_calls) = fixed(Ear::OpenAi, Ok("open my email"));
    let (b, b_calls) = fixed(Ear::Whisper, Ok("open my e-mail"));
    let chain = Fallback::new(vec![a, b]);
    assert_eq!(chain.ears(), [Ear::OpenAi, Ear::Whisper]);
    assert_eq!(chain.transcribe(&speech()).await.unwrap(), "open my email");
    assert_eq!(a_calls.load(Ordering::SeqCst), 1);
    assert_eq!(b_calls.load(Ordering::SeqCst), 0, "whisper not run");
}

#[tokio::test]
async fn a_cloud_failure_falls_back_to_whisper_for_that_clip() {
    let (a, a_calls) = fixed(Ear::OpenAi, Err("could not reach OpenAI: timed out"));
    let (b, b_calls) = fixed(Ear::Whisper, Ok("open my email"));
    let chain = Fallback::new(vec![a, b]);
    assert_eq!(chain.transcribe(&speech()).await.unwrap(), "open my email");
    assert_eq!(a_calls.load(Ordering::SeqCst), 1);
    assert_eq!(b_calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn after_a_cloud_failure_whisper_answers_at_once_for_a_while() {
    // A network that drops packets silently costs the timeout once, not on
    // every clip and every round of one request.
    let (a, a_calls) = fixed(Ear::OpenAi, Err("could not reach OpenAI: timed out"));
    let (b, b_calls) = fixed(Ear::Whisper, Ok("open my email"));
    let chain = Fallback::new(vec![a, b]);
    for _ in 0..3 {
        assert_eq!(chain.transcribe(&speech()).await.unwrap(), "open my email");
    }
    assert_eq!(a_calls.load(Ordering::SeqCst), 1, "the cloud rests");
    assert_eq!(b_calls.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn after_the_rest_the_cloud_is_tried_again() {
    let (a, a_calls) = fixed(Ear::OpenAi, Err("could not reach OpenAI: timed out"));
    let (b, b_calls) = fixed(Ear::Whisper, Ok("open my email"));
    let chain = Fallback::new(vec![a, b]).with_rest(Duration::ZERO);
    assert_eq!(chain.transcribe(&speech()).await.unwrap(), "open my email");
    assert_eq!(chain.transcribe(&speech()).await.unwrap(), "open my email");
    assert_eq!(
        a_calls.load(Ordering::SeqCst),
        2,
        "one failure is not a switch"
    );
    assert_eq!(b_calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_resting_cloud_is_still_tried_when_whisper_cannot_hear() {
    // No whisper installed: resting the cloud would leave nothing at all.
    let (a, a_calls) = fixed(Ear::OpenAi, Err("could not reach OpenAI: offline"));
    let (b, b_calls) = fixed(Ear::Whisper, Err("whisper model not found at /x"));
    let chain = Fallback::new(vec![a, b]);
    for _ in 0..2 {
        let err = chain.transcribe(&speech()).await.unwrap_err().to_string();
        assert!(err.contains("could not reach OpenAI"), "{err}");
    }
    assert_eq!(a_calls.load(Ordering::SeqCst), 2, "tried last, not dropped");
    assert_eq!(b_calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_resting_cloud_that_answers_is_used() {
    // Both failed once, so both rest: the chain's own order holds among them.
    let calls = Arc::new(AtomicUsize::new(0));
    let flaky = Flaky {
        calls: calls.clone(),
    };
    let (b, b_calls) = fixed(Ear::Whisper, Err("whisper failed"));
    let chain = Fallback::new(vec![(Ear::OpenAi, Box::new(flaky)), b]);
    assert!(
        chain.transcribe(&speech()).await.is_err(),
        "first try fails"
    );
    assert_eq!(chain.transcribe(&speech()).await.unwrap(), "back");
    assert_eq!(chain.transcribe(&speech()).await.unwrap(), "back");
    assert_eq!(
        b_calls.load(Ordering::SeqCst),
        1,
        "the cloud is first again"
    );
}

/// Fails its first call, then hears "back".
struct Flaky {
    calls: Arc<AtomicUsize>,
}

#[async_trait]
impl SpeechToText for Flaky {
    async fn transcribe(&self, _clip: &AudioClip) -> cc_core::Result<String> {
        match self.calls.fetch_add(1, Ordering::SeqCst) {
            0 => Err(CoreError::Audio("could not reach OpenAI: offline".into())),
            _ => Ok("back".into()),
        }
    }
}

#[tokio::test]
async fn an_empty_transcript_is_an_answer_not_a_failure() {
    // Silence heard by the cloud is "" (gate.rs calls it noise); asking
    // whisper again would only cost time.
    let (a, _) = fixed(Ear::OpenAi, Ok(""));
    let (b, b_calls) = fixed(Ear::Whisper, Ok("[BLANK_AUDIO]"));
    let chain = Fallback::new(vec![a, b]);
    assert_eq!(chain.transcribe(&speech()).await.unwrap(), "");
    assert_eq!(b_calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn when_everything_fails_the_reason_is_the_chosen_engines() {
    let (a, _) = fixed(Ear::OpenAi, Err("could not reach OpenAI: offline"));
    let (b, _) = fixed(
        Ear::Whisper,
        Err("whisper model not found at /x (run scripts/download-models.sh)"),
    );
    let err = Fallback::new(vec![a, b])
        .transcribe(&speech())
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("could not reach OpenAI"), "{err}");
    assert!(!err.contains("download-models"), "{err}");
}

#[tokio::test]
async fn whisper_alone_fails_as_it_always_did() {
    let (b, _) = fixed(Ear::Whisper, Err("whisper failed: bad model"));
    let err = Fallback::new(vec![b])
        .transcribe(&speech())
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("whisper failed: bad model"), "{err}");
}

#[tokio::test]
async fn an_empty_chain_is_an_error() {
    assert!(
        Fallback::new(Vec::new())
            .transcribe(&speech())
            .await
            .is_err()
    );
}

#[test]
fn doctor_meanings() {
    use Health::*;
    use SttEngine::{OpenAi, Whisper};
    // Local whisper: as before, whatever keys exist.
    assert_eq!(health(Whisper, true, false), Ready);
    assert_eq!(health(Whisper, true, true), Ready);
    assert_eq!(health(Whisper, false, true), Fail, "a key does not help");
    assert_eq!(health(Whisper, false, false), Fail);
    // The cloud: whisper is only the offline fallback.
    assert_eq!(health(OpenAi, true, true), Ready);
    assert_eq!(health(OpenAi, false, true), Warn, "no offline fallback");
    assert_eq!(health(OpenAi, true, false), Warn, "no key: whisper instead");
    assert_eq!(health(OpenAi, false, false), Fail, "neither is usable");
}

#[test]
fn each_engine_has_a_fixed_label() {
    assert_eq!(Ear::OpenAi.label(), "openai");
    assert_eq!(Ear::Whisper.label(), "whisper");
}

#[tokio::test]
async fn the_chain_says_which_engine_heard_it() {
    let (cloud, _) = fixed(Ear::OpenAi, Ok("open my email"));
    let (local, _) = fixed(Ear::Whisper, Ok("local"));
    let chain = Fallback::new(vec![cloud, local]);
    assert_eq!(
        chain.transcribe_by(&speech()).await.unwrap(),
        ("open my email".to_string(), "openai")
    );
}

#[tokio::test]
async fn a_failed_cloud_is_heard_by_whisper_and_says_so() {
    let (cloud, _) = fixed(Ear::OpenAi, Err("offline"));
    let (local, _) = fixed(Ear::Whisper, Ok("open my email"));
    let chain = Fallback::new(vec![cloud, local]);
    assert_eq!(
        chain.transcribe_by(&speech()).await.unwrap(),
        ("open my email".to_string(), "whisper")
    );
    // Plain transcription gives the same text.
    assert_eq!(chain.transcribe(&speech()).await.unwrap(), "open my email");
}

#[tokio::test]
async fn when_every_engine_fails_the_first_error_is_kept() {
    let (cloud, _) = fixed(Ear::OpenAi, Err("could not reach OpenAI"));
    let (local, _) = fixed(Ear::Whisper, Err("whisper model not found"));
    let chain = Fallback::new(vec![cloud, local]);
    let e = chain.transcribe_by(&speech()).await.unwrap_err();
    assert!(e.to_string().contains("could not reach OpenAI"), "{e}");
}

#[tokio::test(flavor = "current_thread")]
async fn the_wake_word_check_is_not_logged_as_speech_to_text() {
    // Its own line (`voice timing: wake word check`) is the check's time; as
    // `speech to text whisper` it would mix short detection clips into the
    // commands' numbers in `timings`.
    let logs = crate::testlog::Capture::start();
    let mut cfg = Config::default();
    cfg.voice.wake = true;
    cfg.voice.wake_verify = true;
    cfg.voice.whisper_model = "/no/such/model.bin".into();
    let verifier = wake_verifier(&cfg).unwrap();
    let clip = AudioClip {
        samples: vec![0; 16_000],
        sample_rate: 16_000,
    };
    assert!(verifier.transcribe(&clip).await.is_err(), "no model here");
    for line in logs.lines() {
        assert!(!line.contains("speech to text"), "{line}");
    }
}
