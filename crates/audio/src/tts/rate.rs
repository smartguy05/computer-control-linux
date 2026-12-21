//! `voice.speech_rate` for the local engines (SPEC §3, §5.1). Each engine reads
//! the shared [`SpeechRate`](cc_core::traits::SpeechRate) when it starts a line,
//! so "talk slower" applies to the next one:
//!
//! - piper: `--length_scale`, the inverse of the rate (2.0 = half speed);
//! - espeak-ng: `-s` words per minute, its normal 175 times the rate;
//! - OneCore (Windows): its own rate, already within its range.
//!
//! At 1.0 no option is passed at all, so Linux behaviour is unchanged.

use cc_core::traits::rate::clamp;

/// espeak-ng's normal speed, in words per minute.
pub const ESPEAK_WPM: f32 = 175.0;

/// piper's `--length_scale` for `rate` (clamped like
/// [`SpeechRate`](cc_core::traits::SpeechRate)): 1 / rate.
pub fn piper_length_scale(rate: f32) -> f32 {
    1.0 / clamp(rate)
}

/// espeak-ng's `-s` for `rate` (clamped): 175 × rate, rounded.
pub fn espeak_words_per_minute(rate: f32) -> u32 {
    (ESPEAK_WPM * clamp(rate)).round() as u32
}

/// A number for a command line: at most three decimals, no trailing zeros.
pub(crate) fn arg(value: f32) -> String {
    ((value * 1000.0).round() / 1000.0).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tts::{Espeak, Piper};
    use cc_core::traits::SpeechRate;
    use std::path::{Path, PathBuf};

    #[test]
    fn piper_stretches_speech_by_the_inverse_of_the_rate() {
        assert_eq!(piper_length_scale(1.0), 1.0);
        assert_eq!(piper_length_scale(0.5), 2.0);
        assert_eq!(piper_length_scale(2.0), 0.5);
        assert!((piper_length_scale(0.9) - 1.111).abs() < 0.01);
        assert_eq!(piper_length_scale(0.1), 2.0, "clamped");
        assert_eq!(piper_length_scale(f32::NAN), 1.0);
    }

    #[test]
    fn espeak_speaks_175_words_a_minute_times_the_rate() {
        assert_eq!(espeak_words_per_minute(1.0), 175);
        assert_eq!(espeak_words_per_minute(0.9), 158);
        assert_eq!(espeak_words_per_minute(2.0), 350);
        assert_eq!(espeak_words_per_minute(0.1), 88, "clamped to 0.5");
        assert_eq!(espeak_words_per_minute(f32::NAN), 175);
    }

    fn piper(rate: f32) -> Piper {
        Piper {
            bin: "piper".into(),
            voice: PathBuf::from("v.onnx"),
            rate: SpeechRate::new(rate),
        }
    }

    #[test]
    fn at_normal_speed_the_commands_are_unchanged() {
        let out = Path::new("out.wav");
        let args: Vec<String> = piper(1.0).args(out);
        assert_eq!(args, ["-m", "v.onnx", "-f", "out.wav"]);
        assert_eq!(
            Espeak::default().args(),
            ["--stdout", "-v", "en-us", "--stdin"]
        );
    }

    #[test]
    fn a_slower_rate_reaches_the_command_line() {
        let args = piper(0.8).args(Path::new("out.wav"));
        let at = args
            .iter()
            .position(|a| a == "--length_scale")
            .expect("{args:?}");
        assert_eq!(args[at + 1], "1.25");
        let espeak = Espeak {
            rate: SpeechRate::new(0.9),
            ..Espeak::default()
        };
        let args = espeak.args();
        let at = args.iter().position(|a| a == "-s").expect("{args:?}");
        assert_eq!(args[at + 1], "158");
    }

    #[test]
    fn a_change_to_the_shared_rate_applies_to_the_next_line() {
        let rate = SpeechRate::new(1.0);
        let espeak = Espeak {
            rate: rate.clone(),
            ..Espeak::default()
        };
        rate.set(0.5);
        assert!(espeak.args().contains(&"88".to_string()));
    }
}
