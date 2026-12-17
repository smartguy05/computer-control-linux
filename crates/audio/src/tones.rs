//! Short UI sounds, synthesized so no asset files are needed.

use cc_core::traits::AudioClip;

const RATE: u32 = 24_000;

/// A soft "tock": a warm sine with a faint octave, a gentle 12 ms attack (no
/// click) and a quick decay, so it registers without startling.
fn tock(freq: f32, ms: u32, gain: f32) -> Vec<i16> {
    let n = (RATE * ms / 1000) as usize;
    let tau = std::f32::consts::TAU;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let attack = (t / 0.012).min(1.0);
            let env = attack * attack * (-t * 28.0).exp();
            let wave = (tau * freq * t).sin() + 0.18 * (tau * 2.0 * freq * t).sin();
            (wave / 1.18 * env * gain * 32767.0) as i16
        })
        .collect()
}

/// "I'm listening": one soft tock. Played only when the user pauses after the
/// wake word (see `voice/cue.rs` in the app).
pub fn listening() -> AudioClip {
    AudioClip {
        samples: tock(587.0, 90, 0.07),
        sample_rate: RATE,
    }
}

/// "Didn't catch that" / "going back to sleep": the same tock, lower and quieter.
pub fn done() -> AudioClip {
    AudioClip {
        samples: tock(440.0, 120, 0.055),
        sample_rate: RATE,
    }
}

/// `clip` at `volume` (0 = silent, 1 = as made).
pub fn scaled(clip: AudioClip, volume: f32) -> AudioClip {
    let v = volume.clamp(0.0, 2.0);
    AudioClip {
        samples: clip
            .samples
            .iter()
            .map(|s| (f32::from(*s) * v).clamp(-32768.0, 32767.0) as i16)
            .collect(),
        sample_rate: clip.sample_rate,
    }
}

#[cfg(test)]
mod tests {
    fn peak(c: &cc_core::traits::AudioClip) -> u16 {
        c.samples.iter().map(|s| s.unsigned_abs()).max().unwrap()
    }

    #[test]
    fn cues_are_short_soft_and_start_without_a_click() {
        for c in [super::listening(), super::done()] {
            assert!(c.seconds() < 0.15, "{}", c.seconds());
            let p = peak(&c);
            assert!(p > 500 && p < 2500, "{p}");
            // The first millisecond stays near silence: no click at the start.
            let first: u16 = c.samples[..24]
                .iter()
                .map(|s| s.unsigned_abs())
                .max()
                .unwrap();
            assert!(first < p / 10, "{first} vs {p}");
        }
        assert!(peak(&super::done()) < peak(&super::listening()));
    }

    #[test]
    fn scaling_changes_loudness() {
        let c = super::listening();
        assert_eq!(peak(&super::scaled(c.clone(), 0.0)), 0);
        let half = peak(&super::scaled(c.clone(), 0.5));
        assert!(half.abs_diff(peak(&c) / 2) <= 1);
    }
}
