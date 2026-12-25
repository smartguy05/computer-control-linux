# audio-windows: Todos

> Open work for cc-audio on Windows.

- [ ] Software echo canceller when `os_echo_cancel()` is false: **sonora** (pure-Rust WebRTC AEC3, builds on MSVC,
  24 to 27 dB in the spike). Feed it in the `io/source.rs` seam with the samples `Speaker` writes as reference
  (QPC-timestamped, 10 ms frames at 16 kHz), and report it in `MicStatus`. Tune the suppressor: the spike lost
  the first word of "Stop. Stop talking." during double-talk.
- [ ] Follow device changes (`IMMNotificationClient`, `IAudioEffectsChangedNotificationClient`): a headset plugged
  in changes both the default endpoint and the echo-cancel answer.
- [ ] `crates/app/src/doctor.rs` `on_path` misses `.exe` and `C:\` paths on Windows: swap it for
  `cc_audio::exe::locate` (left out of phase C4, which could not touch crates/app).
- [ ] Use `MicHub::os_echo_cancel_for(voice.output_device)` (not `os_echo_cancel()`) in `doctor` (the voice uses it since C7: `voice/echo.rs`).
  Better later: point the canceller at the render endpoint `Speaker` really opens (pass its id into the mic).
- [ ] `wav::read` spins on espeak-ng's streamed WAV header (pre-existing): stop at the first sample error.
- [ ] Run `mic_check` on the real PC to see whether the OS echo canceller is offered on a real microphone.
- [ ] **ccwin, when its shared rev moves past the no-terminal fix**: nothing to change to compile; whisper-cli, piper and
  espeak-ng then run without a console window. Check on the real PC (installed copy, ccwinw.exe) that no terminal shows
  when he speaks and when it answers. ccwin's own crates are not covered by `spawn_scope.rs`: a helper started
  there needs the flag too. Optional: let its one-shot commands (`ccwin say`) handle Ctrl+C by dropping the running
  future, so `kill_on_drop` ends the helper (gotchas: Ctrl+C no longer reaches it).
