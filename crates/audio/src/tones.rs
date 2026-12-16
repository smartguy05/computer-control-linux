//! Short UI sounds, synthesized so no asset files are needed.

use cc_core::traits::AudioClip;

const RATE: u32 = 24_000;

fn tone(freq: f32, ms: u32, gain: f32) -> Vec<i16> {
    let n = (RATE * ms / 1000) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            // Smooth attack and exponential decay: a soft "ding", not a beep.
            let env = (t * 200.0).min(1.0) * (-t * 9.0).exp();
            ((2.0 * std::f32::consts::PI * freq * t).sin() * env * gain * 32767.0) as i16
        })
        .collect()
}

/// Rising two-note chime: "I'm listening".
pub fn listening() -> AudioClip {
    let mut samples = tone(660.0, 110, 0.18);
    samples.extend(tone(990.0, 260, 0.18));
    AudioClip {
        samples,
        sample_rate: RATE,
    }
}

/// Single low note: "didn't catch that" / "going back to sleep".
pub fn done() -> AudioClip {
    AudioClip {
        samples: tone(520.0, 220, 0.12),
        sample_rate: RATE,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn chimes_are_short_and_quiet() {
        let c = super::listening();
        assert!(c.seconds() < 0.5);
        let peak = c.samples.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!(peak > 1000 && peak < 8000, "{peak}");
    }
}
