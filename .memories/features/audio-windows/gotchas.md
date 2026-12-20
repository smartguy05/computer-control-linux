# audio-windows: Gotchas

> Traps found while making cc-audio work on Windows.

- `forbid(unsafe_code)` in `[workspace.lints]` cannot be overridden by `#![allow]` in a module: that is why
  cc-audio has its own `[lints]` table. If the workspace lints change, change cc-audio's too.
- The dev VM's only capture endpoint is a Line In with no APOs: the OS echo canceller is never offered there
  (E_NOINTERFACE). Whether a real laptop/USB mic offers it is **unverified**: run `mic_check` on the real PC.
- The capture packet's byte length is `frames * block_align`; a silent packet (`AUDCLNT_BUFFERFLAGS_SILENT`) may
  have a null data pointer: `sys::Capture::drain` passes an empty slice and `packet_pcm16` makes zeros.
- If the device goes away mid-stream (`AUDCLNT_E_DEVICE_INVALIDATED`), the backend logs a warning and its thread
  ends; MicHub then gets no more audio (same as a dead cpal stream). No reopen yet.
- The VM's audio output is the user's real room speaker: never play speech or loud tones from tests there.
- `x86_64-pc-windows-msvc` check from Linux type-checks the windows crate code but cannot link or run it.
