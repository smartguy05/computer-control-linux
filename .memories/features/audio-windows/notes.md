# audio-windows: Notes

> cc-audio on Windows: crates/audio/src/io/{source,capture,cpal_mic}.rs, io/wasapi/, tts/onecore*, exe.rs, tones.rs.

- **Mic seam**: `io/source.rs` `MicSource::run(self, device, rate, chunks, stop, ready)` runs on the mic thread
  (cpal streams and COM objects stay on the thread that made them). `Microphone::start_with` spawns it and waits
  for `ready` (`Result<MicStatus>`). `start_on` picks `cpal_mic::Cpal` off Windows, `wasapi::Wasapi` on Windows.
  Linux behaviour is the old code moved into `io/cpal_mic.rs` unchanged.
- **WASAPI backend** (`io/wasapi/source.rs`, safe): `Com::init` (MTA) → endpoint by `device::choose` over the
  friendly names (empty = default eCommunications capture, else eConsole) → `Capture::open` (IAudioClient2,
  `SetClientProperties(AudioCategory_Communications)`, `Initialize(shared, STREAM_FLAGS = EVENTCALLBACK |
  AUTOCONVERTPCM | SRC_DEFAULT_QUALITY, 100 ms, mono PCM16 @ rate)`) → `echo_cancel(default render id)` → Start →
  `pump.rs` (pure, tested on Linux): wait on the event 100 ms at a time and `drain` after **every** wait, timed
  out or not → `packet_pcm16` → one chunk per packet. No resampler of ours.
- **OS echo canceller**: `GetService::<IAcousticEchoCancellationControl>` then
  `SetEchoCancellationRenderEndpoint(default console render id, or NULL if none)`. Outcome `wasapi::echo::EchoCancel`
  (Active / NotOffered = E_NOINTERFACE / Failed(hr)); `describe()` is logged at info every time.
  `MicStatus.os_echo_cancel` → `Microphone::status()` → `MicHub::status()` / `os_echo_cancel()` (false on Linux).
  The reference is always the default console speaker, so `os_echo_cancel_for(output_device)` is false for any
  configured `voice.output_device` (safe answer: keyword-only fallback). The app/doctor should use that one.
- `sys::Com` holds a `PhantomData<*const ()>` so it is `!Send`/`!Sync` (CoUninitialize must run on the thread
  that initialised); a `const _` ambiguity check in sys.rs stops the build if it ever becomes `Send`.
- **unsafe**: only `io/wasapi/sys.rs` (`#![allow(unsafe_code)]`, `#![warn(clippy::undocumented_unsafe_blocks)]`).
  cc-audio's Cargo.toml has its own `[lints]` (`unsafe_code = "deny"` + workspace clippy). `tests/unsafe_scope.rs`
  fails on `unsafe` anywhere else, if sys.rs stops being `cfg(windows)`, or on a block without `SAFETY:`.
- **OneCore voice** (`tts/onecore.rs` pure; `tts/onecore/winrt.rs` Windows, safe WinRT): new SpeechSynthesizer per
  call, `Options.SpeakingRate` (clamped 0.5..6.0), optional voice by display-name substring, then
  `SynthesizeTextToStreamAsync().join()` → `ReadAsync(Buffer).join()` → `DataReader::FromBuffer` → bytes →
  `decode(content_type, bytes)` (audio/wav, 16 kHz mono PCM16). Runs in `spawn_blocking`. No `windows-future` dep
  needed: `join()` is inherent on the async types. WinRT inits the MTA itself on a thread with no apartment.
- `tts::system_voice()` / `system_voice_name()`: espeak-ng off Windows, OneCore on Windows. The app's engine order
  is unchanged (cclinux still builds `Fallback(... piper, espeak)` itself).
- **Starting programs**: `exe::command(bin)` is the one place (whisper.rs, piper.rs, espeak.rs): `program(bin)`, and on
  Windows `CREATE_NO_WINDOW`. Arguments, pipes and `kill_on_drop` are the caller's. Not for a program he is to see
  (those go through `AppLauncher` / `Desktop`).
- **exe names**: `exe::program(bin)`, used by `exe::command` (`.exe` appended on Windows unless the
  name ends in .exe/.com/.cmd/.bat; unchanged elsewhere). `exe::locate(bin)` = PATH / configured-path check.
- **State tones** (`tones.rs`, 24 kHz, `glide()` notes with a 15 ms fade-out): heard = 2 rising notes 170 ms,
  working = 3 even pulses 320 ms, waiting = 1 rising glide 280 ms, failed = short + long lower 290 ms,
  stopped = 1 falling octave glide 200 ms. `listening`/`done` untouched (test pins them).
- **Verified in the VM (2026-12-20, Windows 11 26300, desktop session)**: `examples/mic_check` opened "Line In (High
  Definition Audio Device)" in 29 to 68 ms, 195 chunks / 31.7k samples in 2 s at 16 kHz; echo canceller
  NotOffered (0x80004002) as in the spike. `examples/system_voice`: 2.68 s of audio in 108 ms at rate 1.0,
  2.93 s at 0.9. `cargo test -p cc-audio` and the ignored OneCore tests pass there.
