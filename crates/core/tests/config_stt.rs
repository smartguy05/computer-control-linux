//! `voice.stt` and `voice.stt_model`: speech to text by local whisper (the
//! default: nothing is sent anywhere) or by OpenAI's transcription API, which
//! the eyes-free profile picks so a modest PC does no heavy work.

use cc_core::config::{self, Config, Profile, SttEngine, profile_defaults};

fn parsed(text: &str) -> Config {
    config::parse(text).unwrap_or_else(|e| panic!("{text:?} should parse: {e}"))
}

#[test]
fn a_new_install_transcribes_locally() {
    let d = Config::default();
    assert_eq!(
        d.voice.stt,
        SttEngine::Whisper,
        "nothing new is sent anywhere"
    );
    assert_eq!(
        d.voice.stt_model, "",
        "empty = the provider's default model"
    );
    let c = parsed("");
    assert_eq!(c.voice.stt, SttEngine::Whisper);
    let c = parsed("[voice]\nwake = true\n");
    assert_eq!(c.voice.stt, SttEngine::Whisper, "no profile, no cloud");
}

#[test]
fn stt_is_written_as_a_word() {
    assert_eq!(
        parsed("[voice]\nstt = \"openai\"\n").voice.stt,
        SttEngine::OpenAi
    );
    assert_eq!(
        parsed("[voice]\nstt = \"whisper\"\n").voice.stt,
        SttEngine::Whisper
    );
    let c = parsed("[voice]\nstt = \"openai\"\nstt_model = \"some-model\"\n");
    assert_eq!(c.voice.stt_model, "some-model");
    for bad in ["\"OpenAI\"", "\"cloud\"", "\"\"", "true"] {
        let text = format!("[voice]\nstt = {bad}\n");
        assert!(config::parse(&text).is_err(), "{text:?} should not parse");
    }
}

#[test]
fn the_eyes_free_profile_transcribes_in_the_cloud() {
    let c = parsed("profile = \"eyes_free\"\n");
    assert_eq!(c.voice.stt, SttEngine::OpenAi);
    assert_eq!(c.voice.stt_model, "", "the provider's default model");
    let table = profile_defaults(Profile::EyesFree);
    assert_eq!(table["voice"]["stt"].as_str(), Some("openai"));
}

#[test]
fn the_file_can_keep_speech_local_under_the_profile() {
    let c = parsed("profile = \"eyes_free\"\n[voice]\nstt = \"whisper\"\n");
    assert_eq!(c.voice.stt, SttEngine::Whisper, "explicit whisper wins");
    assert!(
        c.voice.narrate_steps,
        "the rest of the profile still applies"
    );
}

#[test]
fn stt_round_trips_through_a_saved_file() {
    let mut c = Config::default();
    c.voice.stt = SttEngine::OpenAi;
    c.voice.stt_model = "m".into();
    let text = toml::to_string(&c).unwrap();
    let back = parsed(&text);
    assert_eq!(back.voice.stt, SttEngine::OpenAi);
    assert_eq!(back.voice.stt_model, "m");
}
