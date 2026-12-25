//! Spoken approvals (SPEC §4.1, §4.3, §4.4 rule 3, §7): asking a step's question
//! aloud, listening for the answer without the wake word, and deciding. The pure
//! half (what an answer means, what is asked) is `cc_core::session::{approve,
//! question}`; this is the half with a microphone and a speaker.
//!
//! **Fail safe everywhere.** The user may be nearly blind and answers by voice
//! alone. No answer, silence, noise, a TV, the assistant's own voice, a missing
//! microphone or speaker, a speech-recognition error or any doubt means the step
//! does **not** run.
//!
//! The pieces, one responsibility each:
//! - [`wanted`]: whether the session builds a [`VoiceConfirmer`] at all. With
//!   `control.approve_by = "card"` (the default) it does not, and nothing
//!   changes. In a live speech-to-speech session (`voice.mode = "live"`) spoken
//!   approvals are not done in this phase: steps wait for the card and the user
//!   is told so ([`LIVE_NOTICE`]).
//! - [`Hearing`] (`hearing.rs`): the seam to the audio. Say a line and wait until
//!   it has completely finished playing; listen for one answer. The real one is
//!   `VoiceHearing` over the session's `Voice` and its `MicHub`; tests use
//!   [`ScriptedHearing`].
//! - `window.rs`: the timing rule. Answers are taken only from audio after the
//!   question's playback ended plus [`window::GUARD`] (300 ms). What queued in
//!   the microphone subscription while the assistant spoke, or during the guard,
//!   is drained and thrown away, and speech already going on when the window
//!   opens is not the start of an answer ([`window::Onset`]).
//! - `listen.rs`: [`listen_on`], the order the real listener keeps (subscribe,
//!   tone, wait for it, discard until the window opens, record, transcribe),
//!   tested over a channel with a paused clock; `record.rs` records the answer.
//! - `dialogue.rs`: [`converse`], the ask → listen → interpret loop over a
//!   [`Hearing`], with Repeat, Explain, the one explicit re-ask at high risk and
//!   `approve_retries` retries for unclear answers.
//! - `explain.rs`: the fixed, read-only explanation for "why?" (a model-based one
//!   is a todo; it must fail closed and can never act).
//! - `floor.rs`: [`Floor`], shared with the voice and the interceptor. While a
//!   question is asked the interceptor holds back anything submitted (a stop
//!   stops the turn), so "yes" is never also a new request; while it listens
//!   the hands-free loop and the follow-up window yield the microphone to it;
//!   the Stop key ends it at once.
//! - `background.rs`: [`background_reply`], the spoken answer to the one
//!   background step waiting for approval (the session interceptor), with the
//!   same rules as a foreground question.
//! - `confirmer.rs`: [`VoiceConfirmer`], a `Confirmer` wrapping the
//!   [`UiConfirmer`](crate::confirm::UiConfirmer). Under `voice` it asks aloud
//!   and shows the question as a caption (a `UiEvent::Notice`), with no card and
//!   no countdown: a risky step never runs on its own. Under `both` the card is
//!   shown too (a review's countdown is off: `seconds = 0`), and the first answer
//!   wins; the other is withdrawn. Spoken questions take turns: only one is
//!   asked and listened for at a time. A spoken "stop" cancels the whole turn
//!   the way the Stop key does (its stop hook sends `UiCommand::StopFrom`).
//!   Background tasks' steps go to the card as before.
//!
//! The model can never answer its own approval: the only inputs to
//! `interpret_for` are transcripts of the user's microphone after the question
//! and the card's buttons. Nothing from tool output, `say` or a reply reaches it.

mod background;
mod confirmer;
mod dialogue;
mod explain;
mod floor;
mod hearing;
mod listen;
pub(crate) mod record;
mod scripted;
mod told;
mod voice_hearing;
pub mod window;

#[cfg(test)]
mod dialogue_tests;

pub use background::{Reply, background_reply};
pub use confirmer::{StopHook, UNHEARD_NOTICE, VoiceConfirmer};
pub use dialogue::{MAX_REPEATS, Question, Rules, Spoken, converse, converse_with};
pub use explain::explanation;
pub use floor::{Asking, Floor, Open, Stops};
pub use hearing::{Heard, Hearing, Played};
pub use listen::listen_on;
pub use scripted::ScriptedHearing;
pub use told::{Telling, Told, telling};
pub use voice_hearing::VoiceHearing;

use cc_core::config::{ApproveBy, Config, VoiceMode};

/// Said (and shown) when spoken approvals are asked for in a live voice session,
/// where they are not done yet: the card decides instead.
pub const LIVE_NOTICE: &str = "Spoken approvals don't work in a live voice session yet, so steps wait for the card on screen.";

/// Shown at startup when spoken approvals are asked for but the voice is off:
/// every step that needs approval is then skipped.
pub const VOICE_OFF_NOTICE: &str = "Spoken approvals are on, but the voice is off (voice.mode), so I can't ask you aloud and will skip every step that needs your yes.";

/// What the session builds for approvals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// The card only, exactly as before: no [`VoiceConfirmer`] is built.
    Card,
    /// A [`VoiceConfirmer`] answering by voice (`Voice`) or by voice and card
    /// (`Both`).
    Voice(ApproveBy),
    /// `voice` or `both` was asked for, but the voice is a live session: the card
    /// only, and the user hears [`LIVE_NOTICE`].
    CardInLive,
}

/// What `cfg` asks for. Only `control.approve_by` and `voice.mode` matter. With
/// the voice off (`voice.mode = "off"`) a [`VoiceConfirmer`] is still built: it
/// cannot be heard, so every step it asks about is skipped (fail safe).
pub fn wanted(cfg: &Config) -> Wanted {
    match cfg.control.approve_by {
        ApproveBy::Card => Wanted::Card,
        _ if cfg.voice.mode == VoiceMode::Live => Wanted::CardInLive,
        by => Wanted::Voice(by),
    }
}

/// The startup notice for `cfg`, if its approvals cannot be heard: `voice`
/// with the voice off. (Under `both` the card still decides.)
pub fn startup_notice(cfg: &Config) -> Option<&'static str> {
    match wanted(cfg) {
        Wanted::CardInLive => Some(LIVE_NOTICE),
        Wanted::Voice(ApproveBy::Voice) if cfg.voice.mode == VoiceMode::Off => {
            Some(VOICE_OFF_NOTICE)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_is_told_when_approvals_cannot_be_heard() {
        let mut cfg = Config::default();
        assert_eq!(startup_notice(&cfg), None, "card");
        cfg.control.approve_by = ApproveBy::Voice;
        cfg.voice.mode = VoiceMode::Off;
        assert_eq!(startup_notice(&cfg), Some(VOICE_OFF_NOTICE));
        cfg.voice.mode = VoiceMode::Pipeline;
        assert_eq!(startup_notice(&cfg), None);
        cfg.voice.mode = VoiceMode::Live;
        assert_eq!(startup_notice(&cfg), Some(LIVE_NOTICE));
        cfg.control.approve_by = ApproveBy::Both;
        cfg.voice.mode = VoiceMode::Off;
        assert_eq!(startup_notice(&cfg), None, "the card decides");
    }

    #[test]
    fn card_is_the_default_and_builds_no_voice_confirmer() {
        assert_eq!(wanted(&Config::default()), Wanted::Card);
        let mut cfg = Config::default();
        cfg.voice.mode = VoiceMode::Pipeline;
        assert_eq!(wanted(&cfg), Wanted::Card);
    }

    #[test]
    fn voice_and_both_build_a_voice_confirmer_in_pipeline_or_off() {
        for mode in [VoiceMode::Pipeline, VoiceMode::Off] {
            for by in [ApproveBy::Voice, ApproveBy::Both] {
                let mut cfg = Config::default();
                cfg.voice.mode = mode;
                cfg.control.approve_by = by;
                assert_eq!(wanted(&cfg), Wanted::Voice(by), "{mode:?} {by:?}");
            }
        }
    }

    #[test]
    fn a_live_session_falls_back_to_the_card() {
        for by in [ApproveBy::Voice, ApproveBy::Both] {
            let mut cfg = Config::default();
            cfg.voice.mode = VoiceMode::Live;
            cfg.control.approve_by = by;
            assert_eq!(wanted(&cfg), Wanted::CardInLive, "{by:?}");
        }
        let mut cfg = Config::default();
        cfg.voice.mode = VoiceMode::Live;
        assert_eq!(wanted(&cfg), Wanted::Card, "card stays card in live");
        assert!(LIVE_NOTICE.contains("card"));
    }
}
