//! WAV helpers for the speech subprocesses.

use cc_core::traits::AudioClip;
use cc_core::{CoreError, Result};
use std::path::Path;

/// Encode a clip as WAV bytes (mono PCM16).
pub fn to_bytes(clip: &AudioClip) -> Result<Vec<u8>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: clip.sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut w =
            hound::WavWriter::new(&mut buf, spec).map_err(|e| CoreError::Audio(e.to_string()))?;
        for s in &clip.samples {
            w.write_sample(*s)
                .map_err(|e| CoreError::Audio(e.to_string()))?;
        }
        w.finalize().map_err(|e| CoreError::Audio(e.to_string()))?;
    }
    Ok(buf.into_inner())
}

pub fn write(path: &Path, clip: &AudioClip) -> Result<()> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: clip.sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w =
        hound::WavWriter::create(path, spec).map_err(|e| CoreError::Audio(e.to_string()))?;
    for s in &clip.samples {
        w.write_sample(*s)
            .map_err(|e| CoreError::Audio(e.to_string()))?;
    }
    w.finalize().map_err(|e| CoreError::Audio(e.to_string()))
}

/// Read a WAV (any channel count, int or float) as mono PCM16. Reading stops at the
/// first sample that is not there: a streamed WAV (espeak-ng `--stdout`) claims 2 GB.
pub fn read(bytes: &[u8]) -> Result<AudioClip> {
    let mut r = hound::WavReader::new(std::io::Cursor::new(bytes))
        .map_err(|e| CoreError::Audio(e.to_string()))?;
    let spec = r.spec();
    let floats: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().map_while(|s| s.ok()).collect(),
        hound::SampleFormat::Int => {
            let max = (1i64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>()
                .map_while(|s| s.ok())
                .map(|s| s as f32 / max)
                .collect()
        }
    };
    let mono = crate::io::resample::to_mono(&floats, spec.channels as usize);
    Ok(AudioClip {
        samples: crate::io::resample::f32_to_i16(&mono),
        sample_rate: spec.sample_rate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// espeak-ng `--stdout` writes a header that claims 0x7FFFF000 bytes of data.
    #[test]
    fn a_streamed_wav_with_a_huge_claimed_length_reads_at_once() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&0x7FFF_F024u32.to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes()); // PCM
        bytes.extend_from_slice(&1u16.to_le_bytes()); // mono
        bytes.extend_from_slice(&22050u32.to_le_bytes());
        bytes.extend_from_slice(&44100u32.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&0x7FFF_F000u32.to_le_bytes());
        for s in [100i16, -200, 300] {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        let started = std::time::Instant::now();
        let clip = read(&bytes).unwrap();
        assert_eq!(clip.samples.len(), 3);
        assert_eq!(clip.sample_rate, 22050);
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
    }

    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join(format!("cclinux-wav-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.wav");
        let clip = AudioClip {
            samples: vec![0, 1000, -1000],
            sample_rate: 16_000,
        };
        write(&path, &clip).unwrap();
        let back = read(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(back.sample_rate, 16_000);
        assert_eq!(back.samples.len(), 3);
        assert!((back.samples[1] - 1000).abs() <= 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
