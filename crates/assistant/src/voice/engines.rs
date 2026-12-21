//! Which reply voices are tried, in order (`Fallback`): the OpenAI voice when
//! chosen and a key exists, then piper, then the platform's last-resort voice
//! (`cc_audio::tts::system_voice`: espeak-ng on Linux, OneCore on Windows), so
//! the Windows build always has a working fallback. On Linux the order and the
//! engines are what they always were.

use cc_core::config::Config;

/// One reply voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Engine {
    /// OpenAI's realtime voice (`voice.tts = "openai"` with a key).
    OpenAi,
    Piper,
    /// `cc_audio::tts::system_voice_at`: espeak-ng, or OneCore on Windows.
    System,
}

/// The voices for `cfg`, in the order they are tried.
pub fn plan(cfg: &Config, has_openai_key: bool) -> Vec<Engine> {
    let mut plan = Vec::with_capacity(3);
    if cfg.voice.tts == cc_core::config::TtsEngine::OpenAi && has_openai_key {
        plan.push(Engine::OpenAi);
    }
    plan.push(Engine::Piper);
    plan.push(Engine::System);
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::config::TtsEngine;

    #[test]
    fn the_chain_always_ends_in_the_system_voice() {
        let mut cfg = Config::default();
        assert_eq!(plan(&cfg, false), [Engine::Piper, Engine::System]);
        assert_eq!(plan(&cfg, true), [Engine::Piper, Engine::System]);
        cfg.voice.tts = TtsEngine::OpenAi;
        assert_eq!(
            plan(&cfg, true),
            [Engine::OpenAi, Engine::Piper, Engine::System]
        );
        assert_eq!(
            plan(&cfg, false),
            [Engine::Piper, Engine::System],
            "no key: piper, as before"
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn on_linux_the_last_resort_is_still_espeak() {
        assert_eq!(cc_audio::tts::system_voice_name(), "espeak-ng");
    }
}
