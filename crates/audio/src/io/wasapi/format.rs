//! What the capture stream asks WASAPI for, and how a packet becomes PCM16.
//!
//! We ask the shared-mode engine for mono PCM16 at the pipeline's rate and let it
//! convert (AUTOCONVERTPCM | SRC_DEFAULT_QUALITY): no resampler of our own, and no
//! dropped samples per chunk (spike C4).

use cc_core::{CoreError, Result};

/// The highest rate the engine's converter goes to.
const MAX_RATE: u32 = 384_000;

/// `WAVE_FORMAT_PCM`.
pub(crate) const WAVE_FORMAT_PCM: u16 = 1;

/// `AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM |
/// AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY`.
pub(crate) const STREAM_FLAGS: u32 = 0x0004_0000 | 0x8000_0000 | 0x0800_0000;

/// `AUDCLNT_BUFFERFLAGS_SILENT`: the packet is to be treated as silence.
pub(crate) const BUFFER_SILENT: u32 = 0x2;

/// Engine buffer length, in 100 ns units (100 ms, as in the spike).
pub(crate) const BUFFER_HNS: i64 = 1_000_000;

/// The fields of a `WAVEFORMATEX` (`cbSize` is always 0 here).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WaveFormat {
    pub tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
}

/// Mono PCM16 at `rate`. Errors on a rate WASAPI cannot convert to (0, or above
/// 384 kHz).
pub(crate) fn capture_format(rate: u32) -> Result<WaveFormat> {
    if rate == 0 || rate > MAX_RATE {
        return Err(CoreError::Audio(format!(
            "microphone rate {rate} Hz is not one WASAPI can convert to (1 to {MAX_RATE})"
        )));
    }
    Ok(WaveFormat {
        tag: WAVE_FORMAT_PCM,
        channels: 1,
        samples_per_sec: rate,
        avg_bytes_per_sec: rate * 2,
        block_align: 2,
        bits_per_sample: 16,
    })
}

/// One capture packet of `frames` mono PCM16 frames as samples. A packet flagged
/// [`BUFFER_SILENT`] is `frames` zeros whatever its bytes hold. Bytes are
/// little-endian; a short buffer yields what it holds (never more than `frames`).
pub(crate) fn packet_pcm16(bytes: &[u8], frames: usize, flags: u32) -> Vec<i16> {
    if flags & BUFFER_SILENT != 0 {
        return vec![0; frames];
    }
    let (pairs, _) = bytes.as_chunks::<2>();
    pairs
        .iter()
        .take(frames)
        .map(|b| i16::from_le_bytes(*b))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_for_mono_pcm16_at_the_pipeline_rate() {
        assert_eq!(
            capture_format(16_000).unwrap(),
            WaveFormat {
                tag: WAVE_FORMAT_PCM,
                channels: 1,
                samples_per_sec: 16_000,
                avg_bytes_per_sec: 32_000,
                block_align: 2,
                bits_per_sample: 16,
            }
        );
        let f = capture_format(48_000).unwrap();
        assert_eq!((f.samples_per_sec, f.avg_bytes_per_sec), (48_000, 96_000));
    }

    #[test]
    fn refuses_rates_it_cannot_convert_to() {
        assert!(capture_format(0).is_err());
        assert!(capture_format(384_001).is_err());
        assert!(capture_format(384_000).is_ok());
    }

    #[test]
    fn stream_is_event_driven_and_engine_converted() {
        assert_eq!(STREAM_FLAGS, 0x8804_0000);
        assert_eq!(BUFFER_HNS, 1_000_000);
    }

    #[test]
    fn decodes_little_endian_samples() {
        let bytes = [0x01, 0x00, 0xFF, 0xFF, 0x00, 0x80, 0xFF, 0x7F];
        assert_eq!(packet_pcm16(&bytes, 4, 0), vec![1, -1, i16::MIN, i16::MAX]);
    }

    #[test]
    fn silent_packets_are_zeros() {
        let bytes = [0x34, 0x12, 0x34, 0x12];
        assert_eq!(packet_pcm16(&bytes, 2, BUFFER_SILENT), vec![0, 0]);
        // Silent with other flags set too (e.g. DATA_DISCONTINUITY = 0x1).
        assert_eq!(packet_pcm16(&[], 3, BUFFER_SILENT | 0x1), vec![0, 0, 0]);
    }

    #[test]
    fn never_reads_past_the_frames_or_the_bytes() {
        let bytes = [1, 0, 2, 0, 3, 0];
        assert_eq!(packet_pcm16(&bytes, 2, 0), vec![1, 2]);
        assert_eq!(packet_pcm16(&bytes[..5], 3, 0), vec![1, 2]);
        assert_eq!(packet_pcm16(&[], 0, 0), Vec::<i16>::new());
    }
}
