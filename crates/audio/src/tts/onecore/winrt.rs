//! The OneCore calls (Windows only, all safe WinRT): synthesize to an in-memory
//! stream and read it out (spike C4, `spikes/audio/src/tts.rs`). Blocking: run it
//! with `spawn_blocking`. WinRT activation initialises the MTA itself when the
//! thread has no apartment, so a tokio blocking thread needs no setup.

use cc_core::{CoreError, Result};
use windows::Media::SpeechSynthesis::SpeechSynthesizer;
use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};
use windows::core::HSTRING;

fn err(what: &str, e: windows::core::Error) -> CoreError {
    CoreError::Audio(format!(
        "OneCore {what} failed: 0x{:08X} {}",
        e.code().0 as u32,
        e.message().trim()
    ))
}

/// Speak `text` at `rate` with the voice whose name contains `voice` (if any);
/// returns the stream's content type and bytes.
pub(super) fn speak(text: &str, rate: f64, voice: Option<&str>) -> Result<(String, Vec<u8>)> {
    let synth = SpeechSynthesizer::new().map_err(|e| err("SpeechSynthesizer", e))?;
    synth
        .Options()
        .and_then(|o| o.SetSpeakingRate(rate))
        .map_err(|e| err("SetSpeakingRate", e))?;
    if let Some(wanted) = voice {
        choose_voice(&synth, wanted)?;
    }
    let stream = synth
        .SynthesizeTextToStreamAsync(&HSTRING::from(text))
        .and_then(|op| op.join())
        .map_err(|e| err("synthesis", e))?;
    let content_type = stream
        .ContentType()
        .map_err(|e| err("ContentType", e))?
        .to_string();
    let size = stream.Size().map_err(|e| err("Size", e))?;
    let size = u32::try_from(size)
        .map_err(|_| CoreError::Audio(format!("OneCore audio too long ({size} bytes)")))?;
    let buffer = Buffer::Create(size).map_err(|e| err("Buffer", e))?;
    let read = stream
        .ReadAsync(&buffer, size, InputStreamOptions::None)
        .and_then(|op| op.join())
        .map_err(|e| err("ReadAsync", e))?;
    let len = read.Length().map_err(|e| err("Length", e))?;
    let mut bytes = vec![0u8; len as usize];
    DataReader::FromBuffer(&read)
        .and_then(|r| r.ReadBytes(&mut bytes))
        .map_err(|e| err("DataReader", e))?;
    Ok((content_type, bytes))
}

/// Use the installed voice whose display name contains `wanted` (any case); keep
/// the default and say so if there is none.
fn choose_voice(synth: &SpeechSynthesizer, wanted: &str) -> Result<()> {
    let wanted_lc = wanted.to_lowercase();
    let voices = SpeechSynthesizer::AllVoices().map_err(|e| err("AllVoices", e))?;
    for v in &voices {
        let name = v.DisplayName().map(|n| n.to_string()).unwrap_or_default();
        if name.to_lowercase().contains(&wanted_lc) {
            return synth.SetVoice(&v).map_err(|e| err("SetVoice", e));
        }
    }
    tracing::warn!("OneCore: no voice matching \"{wanted}\"; using the default voice");
    Ok(())
}
