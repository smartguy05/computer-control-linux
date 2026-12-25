# audio-windows: Gotchas

> Traps found while making cc-audio work on Windows.

- `forbid(unsafe_code)` in `[workspace.lints]` cannot be overridden by `#![allow]` in a module: that is why
  cc-audio has its own `[lints]` table. If the workspace lints change, change cc-audio's too.
- The dev VM's only capture endpoint is a Line In with no APOs: the OS echo canceller is never offered there
  (E_NOINTERFACE). Whether a real laptop/USB mic offers it is **unverified**: run `mic_check` on the real PC.
- The capture packet's byte length is `frames * block_align`; a silent packet (`AUDCLNT_BUFFERFLAGS_SILENT`) may
  have a null data pointer: `sys::Capture::drain` passes an empty slice and `packet_pcm16` makes zeros.
- An invalidated endpoint (mic unplugged) **stops signalling the event**, so a loop that only drains after a
  signalled wait never sees `AUDCLNT_E_DEVICE_INVALIDATED` and spins on timeouts forever. `pump.rs` drains after
  every wait; then `GetNextPacketSize` fails, the backend logs "microphone stopped" and its thread ends, which
  drops the sender and closes the chunk channel (MicHub's fan-out task ends). No reopen yet.
- `wav::read` on espeak-ng's `--stdout` WAV (data length 0x7FFFF000, streamed) iterates hound's error items
  ~1e9 times: far too slow for a test (pre-existing, Linux too). So `the_system_voice_can_end_a_fallback` is a
  Windows-only ignored test.
- The VM's audio output is the user's real room speaker: never play speech or loud tones from tests there.
- A console program started by a program without a console (ccwinw.exe) gets a **new console window** unless it is
  started with `CREATE_NO_WINDOW`: whisper-cli, piper and espeak-ng made a black terminal flash up on the owner's PC
  (2026-12-25). Start helpers only with `exe::command`; `tests/spawn_scope.rs` fails on any other spawn in the crates
  Windows builds. `tests/no_console_window.rs` (Windows) cannot fail for a missing flag when the test process has no
  console window itself, so the flag's line is held by `spawn_scope.rs` too. That the terminal is gone on the real PC
  is **unverified**.
- `creation_flags` **replaces** the flags set before, it does not add to them: a second call on `exe::command`'s
  command (a priority, a process group) would bring the terminal back. `spawn_scope.rs` forbids it outside `exe.rs`;
  another flag belongs in `exe::creation_flags_for`.
- `CREATE_NO_WINDOW` also takes the helper off the caller's console, so Ctrl+C in a terminal does not reach it.
  A one-shot command without a Ctrl+C handler (`ccwin say`) then ends without running destructors, `kill_on_drop`
  does nothing, and piper or whisper-cli runs on until its text is done (piper may leave a `tts-*.wav` in %TEMP%).
  Accepted: it ends by itself, and Stop, dropped futures and the daemon's Ctrl+C are not affected. Found by reading,
  **unverified**. The cure is ccwin's (handle Ctrl+C there by dropping the running future), never removing the flag.
- `x86_64-pc-windows-msvc` check from Linux type-checks the windows crate code but cannot link or run it.
