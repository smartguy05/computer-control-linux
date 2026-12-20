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

// State sounds (spec §5.2). Each is short, soft like the tocks, and differs from
// the others and from `listening`/`done` in its pitch contour or rhythm, so the
// state can be told by ear alone. Not played by the app yet.

/// "Heard you": two quick rising notes (E5 → A5), bright and short.
pub fn heard() -> AudioClip {
    clip(&[
        Part::Note(659.0, 659.0, 70, 7.0),
        Part::Rest(30),
        Part::Note(880.0, 880.0, 70, 7.0),
    ])
}

/// "Working on it": three soft, even pulses on one low note.
pub fn working() -> AudioClip {
    clip(&[
        Part::Note(523.0, 523.0, 60, 10.0),
        Part::Rest(70),
        Part::Note(523.0, 523.0, 60, 10.0),
        Part::Rest(70),
        Part::Note(523.0, 523.0, 60, 10.0),
    ])
}

/// "Waiting for your answer": one long note that glides up, like a question.
pub fn waiting() -> AudioClip {
    clip(&[Part::Note(440.0, 660.0, 280, 4.0)])
}

/// "Couldn't do it": a short note, then a longer lower one (B4 → F#4).
pub fn failed() -> AudioClip {
    clip(&[
        Part::Note(494.0, 494.0, 90, 8.0),
        Part::Rest(40),
        Part::Note(370.0, 370.0, 160, 6.0),
    ])
}

/// "Stopped": one note that falls an octave (C5 → C4).
pub fn stopped() -> AudioClip {
    clip(&[Part::Note(523.0, 262.0, 200, 6.0)])
}

/// A piece of a state sound.
enum Part {
    /// From `.0` Hz gliding to `.1` Hz over `.2` ms, decaying at rate `.3` per second.
    Note(f32, f32, u32, f32),
    /// `.0` ms of silence.
    Rest(u32),
}

/// Loudness of the state sounds (a little under `listening`).
const STATE_GAIN: f32 = 0.06;

fn clip(parts: &[Part]) -> AudioClip {
    let mut samples = Vec::new();
    for part in parts {
        match *part {
            Part::Note(from, to, ms, decay) => samples.extend(glide(from, to, ms, decay)),
            Part::Rest(ms) => samples.extend(std::iter::repeat_n(0, (RATE * ms / 1000) as usize)),
        }
    }
    AudioClip {
        samples,
        sample_rate: RATE,
    }
}

/// Like [`tock`], but the pitch can glide and the end fades out over 15 ms, so a
/// note followed by silence never clicks.
fn glide(from: f32, to: f32, ms: u32, decay: f32) -> Vec<i16> {
    let n = (RATE * ms / 1000) as usize;
    let dur = n as f32 / RATE as f32;
    let tau = std::f32::consts::TAU;
    let mut phase = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let freq = from + (to - from) * (t / dur);
            phase = (phase + tau * freq / RATE as f32) % tau;
            let attack = (t / 0.012).min(1.0);
            let release = ((dur - t) / 0.015).clamp(0.0, 1.0);
            let env = attack * attack * release * release * (-t * decay).exp();
            let wave = phase.sin() + 0.18 * (2.0 * phase).sin();
            (wave / 1.18 * env * STATE_GAIN * 32767.0) as i16
        })
        .collect()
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

    /// The listening cues must not change (users know them by now).
    #[test]
    fn the_two_cues_are_unchanged() {
        assert_eq!(super::listening().samples, super::tock(587.0, 90, 0.07));
        assert_eq!(super::done().samples, super::tock(440.0, 120, 0.055));
        assert_eq!(super::listening().samples.len(), 2160);
        assert_eq!(super::done().samples.len(), 2880);
        assert_eq!(super::listening().sample_rate, 24_000);
        assert_eq!(super::done().sample_rate, 24_000);
    }

    fn states() -> Vec<(&'static str, cc_core::traits::AudioClip)> {
        vec![
            ("heard", super::heard()),
            ("working", super::working()),
            ("waiting", super::waiting()),
            ("failed", super::failed()),
            ("stopped", super::stopped()),
        ]
    }

    fn all() -> Vec<(&'static str, cc_core::traits::AudioClip)> {
        let mut v = vec![("listening", super::listening()), ("done", super::done())];
        v.extend(states());
        v
    }

    /// Notes in a clip: 5 ms frames whose level rises above half the loudest frame
    /// after falling below a fifth of it (the clip starts "below").
    fn onsets(c: &cc_core::traits::AudioClip) -> usize {
        let frame = (c.sample_rate / 200) as usize;
        let rms: Vec<f32> = c
            .samples
            .chunks(frame)
            .map(|f| (f.iter().map(|s| f32::from(*s).powi(2)).sum::<f32>() / f.len() as f32).sqrt())
            .collect();
        let top = rms.iter().cloned().fold(0.0, f32::max);
        let (mut count, mut low) = (0, true);
        for r in rms {
            if low && r > top * 0.5 {
                count += 1;
                low = false;
            } else if r < top * 0.2 {
                low = true;
            }
        }
        count
    }

    #[test]
    fn state_sounds_are_short_soft_and_click_free() {
        for (name, c) in states() {
            assert_eq!(c.sample_rate, 24_000, "{name}");
            assert!(!c.samples.is_empty(), "{name}");
            assert!(c.seconds() < 0.6, "{name}: {} s", c.seconds());
            let p = peak(&c);
            assert!(p > 500 && p < 3000, "{name}: peak {p}");
            let ms = 24;
            let first = c.samples[..ms]
                .iter()
                .map(|s| s.unsigned_abs())
                .max()
                .unwrap();
            assert!(
                first < p / 10,
                "{name}: starts with a click ({first} vs {p})"
            );
            let n = c.samples.len();
            let last = c.samples[n - ms..]
                .iter()
                .map(|s| s.unsigned_abs())
                .max()
                .unwrap();
            assert!(last < p / 10, "{name}: ends with a click ({last} vs {p})");
        }
    }

    #[test]
    fn all_seven_sounds_differ() {
        let all = all();
        for (i, (a, ca)) in all.iter().enumerate() {
            for (b, cb) in &all[i + 1..] {
                assert_ne!(ca.samples, cb.samples, "{a} and {b} are the same");
            }
        }
    }

    /// Told apart by rhythm: no two share both their number of notes and (within
    /// 30 ms) their length.
    #[test]
    fn all_seven_sounds_differ_in_rhythm() {
        let all = all();
        for (i, (a, ca)) in all.iter().enumerate() {
            for (b, cb) in &all[i + 1..] {
                let same_notes = onsets(ca) == onsets(cb);
                let close = ca.samples.len().abs_diff(cb.samples.len()) < 720;
                assert!(
                    !(same_notes && close),
                    "{a} ({} notes, {} samples) and {b} ({} notes, {} samples) sound alike",
                    onsets(ca),
                    ca.samples.len(),
                    onsets(cb),
                    cb.samples.len()
                );
            }
        }
    }

    #[test]
    fn the_cues_count_as_one_note() {
        assert_eq!(onsets(&super::listening()), 1);
        assert_eq!(onsets(&super::done()), 1);
    }

    #[test]
    fn scaling_changes_loudness() {
        let c = super::listening();
        assert_eq!(peak(&super::scaled(c.clone(), 0.0)), 0);
        let half = peak(&super::scaled(c.clone(), 0.5));
        assert!(half.abs_diff(peak(&c) / 2) <= 1);
    }
}
