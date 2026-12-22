# cc-audio

Microphone, speaker, VAD and local speech engines. Implements `SpeechToText` and `TextToSpeech`.

- `io/capture.rs`: `Microphone::start_on(device, rate)` runs a backend on its own thread →
  `Vec<i16>` chunks (mono PCM16 at `rate`). The backend is a `MicSource` (`io/source.rs`, the seam):
  `io/cpal_mic.rs` everywhere but Windows, `io/wasapi/` on Windows. `Microphone::status()` /
  `MicHub::os_echo_cancel()` say whether the OS cancels the default speaker's playback (false on
  Linux); `MicHub::os_echo_cancel_for(output_device)` is the answer for a configured speaker (false
  unless it is the default, because the canceller's reference is the default speaker).
- `io/wasapi/` (Windows): raw WASAPI, because cpal cannot set the stream category. Communications
  category, shared mode, event-driven, mono PCM16 at the requested rate converted by the engine
  (`format.rs`), and an `IAcousticEchoCancellationControl` probe (`echo.rs`; E_NOINTERFACE is an info
  line, not an error). `sys.rs` holds **all of cc-audio's `unsafe`** (safe wrappers, a SAFETY comment
  per block; `tests/unsafe_scope.rs` checks it). The pure parts compile and are tested on Linux.
- `io/playback.rs`: `Speaker` (`play`, `push` streaming PCM, `interrupt`, `wait`).
- `io/hub.rs`: `MicHub`, one microphone kept open and shared. `io/device.rs`: picks devices by name.
- `io/resample.rs`: linear resampling between device and model rates.
- `vad.rs`: energy VAD (900 ms of silence ends an utterance, 200 ms minimum speech, 120 s maximum);
  `Vad::take_pause` tells a pause (≥ 250 ms) the speaker went on after, for `voice.adapt_pauses`.
  `record.rs`: `record_utterance` with 300 ms pre-roll (the hands-free loop keeps 800 ms of its own);
  the `_noting` variants also report those pauses.
- `wake/`: local wake word detection (rustpotter) and enrolment. `tones.rs`: the listening cues
  (`listening`, `done`) and the state sounds of spec §5.2 (`heard`, `working`, `waiting`, `failed`,
  `stopped`), played by cc-assistant's `Voice::chime`.
- `exe.rs`: `program(bin)` is the name to run (`.exe` added on Windows, unchanged elsewhere);
  `locate(bin)` finds it on `PATH` or at a configured path.
- `stt/whisper.rs`: `WhisperCli` runs whisper.cpp `whisper-cli` on a temp WAV.
- `tts/piper.rs`, `tts/espeak.rs`: subprocess TTS, chained by `tts::Fallback` (after the OpenAI
  voice from cc-providers, when chosen). `speakable()` strips markdown.
- `tts/onecore.rs`: the Windows system voice (Windows.Media.SpeechSynthesis to memory, 16 kHz mono,
  `rate` 0.5 to 6.0, optional voice name). `tts::system_voice()` is espeak-ng off Windows and OneCore
  on it, so a `Fallback` can end with it without `cfg`; `system_voice_at(&SpeechRate)` follows the
  shared rate (`onecore::AtRate` on Windows). `tts/rate.rs`: `voice.speech_rate` as piper's
  `--length_scale` and espeak-ng's `-s`; nothing extra at 1.0.

Test: `cargo test -p cc-audio` (VAD, WAV, resample, text cleaning, tones, exe names, WASAPI and OneCore
decisions). Devices and binaries are checked by `cclinux doctor`. On Windows, in a desktop session:
`cargo run -p cc-audio --example mic_check` (opens the mic for 2 s, prints chunks, rate and OS echo
cancellation; plays nothing), `cargo run -p cc-audio --example system_voice -- 0.9` (synthesizes to memory,
plays nothing) and `cargo test -p cc-audio onecore -- --ignored`.
