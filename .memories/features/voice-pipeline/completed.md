# voice-pipeline: Completed

> Local voice: crates/audio (mic, VAD, whisper.cpp, piper/espeak) and crates/assistant/src/voice/.

- 2026-12-16: Microphone/Speaker on their own threads with a resampler
- 2026-12-16: Energy VAD with tests
- 2026-12-16: WhisperCli STT and Piper/espeak TTS with Fallback
- 2026-12-16: Pipeline wired into the daemon (mic button, `cclinux talk`)
- 2026-12-16: Natural reply voice (`voice.tts = "openai"`, streamed realtime TTS, piper/espeak fallback). `cclinux say` to try voices.
- 2026-12-16: Hands-free wake word (rustpotter, personal recordings): `audio/src/wake/`, `cclinux wakeword setup|test`, loop in `assistant/src/voice/listen.rs`, follow-up window, barge-in, chimes (`audio/src/tones.rs`).
- 2026-12-16: `voice.input_device` / `output_device` (`audio/src/io/device.rs`); doctor lists devices.
- 2026-12-16: Split `assistant/src/voice.rs` into `voice/{mod,listen,speak,live,gate}.rs`.
- 2026-12-16: One-breath commands ("Juniper, open my email"). Recording starts at detection with no chime wait or drain, and uses 800 ms pre-roll. `gate::strip_wake` removes the phrase, clipped tails and near-misses (edit distance ≤ 2). If only the name was said, it listens once more. whisper gets `--prompt <phrase>` and `-l en` for `.en` models.
- 2026-12-16: Stop, barge-in and the wake word now cancel speech immediately: `Voice::speech` generation counter, and `RealtimeTts` drops the socket when a reply is abandoned (test `an_abandoned_reply_does_not_leak_into_the_next`).
- 2026-12-16: Wake detections are double-checked by unprompted whisper on the last 1.6 s (`voice.wake_verify`, `gate::heard_phrase`). This rejects look-alikes such as "paper" and "June" that rustpotter accepted. `wakeword test` shows the check.
- 2026-12-16: Wake check loosened after real misses ("Jennifer go ahead and" was the user saying Juniper): words or two joined words within ~a third of the letters (same first letter, similar length) pass; detections scoring ≥ max(threshold+0.2, 0.6) skip the whisper check. Scores are now logged for tuning.
- 2026-12-17: Startup greeting (`voice/greet.rs`): the model writes one line naming the wake word (random mood, time of day from `date +%H`), 4 s timeout, stock lines as the fallback; `voice.greet`. Spawned from `daemon.rs` after `start_hands_free`; says it with `say(_, false)` (no follow-up window).
- 2026-12-17: Follow-up window is 30 s by default (`voice.follow_up_ms`) and each utterance is judged first (`voice/intent.rs`, `voice/follow_up.rs`): noise and "not for me" are dropped silently and the window stays open (not extended); one starting with the name (`gate::addressed_by_name`) skips the check; the check fails open after `voice.follow_up_check_ms` (3 s). New `VoiceState::FollowUp` ("followup"); `rest_state()` returns it while the window is open, and the loop sends the rest state when it runs out.

- 2026-12-18: Talk key is tap-to-talk: Super+Alt+Space starts `listen_once` with a soft tock; the wake loop is
  already paused while it records (`button_listening`); a second press cancels. Timing lines added:
  `voice timing: speech end to transcript`, `wake word check`, `follow-up check`; core logs `step N timing`.
- 2026-12-18: Replies are spoken while the model writes them (`voice/stream.rs`, `audio/tts/sentences.rs`,
  `core/action/stream.rs` + `session/ask.rs`). See notes.
- 2026-12-18: Spoken commands are no longer capped at 30 s: `voice.max_command_secs` (120) is the safety stop; trailing silence ends a command.
- 2026-12-18: Turn check (`voice.turn_check`, Decisions API): a pause that sounds unfinished keeps listening `thinking_pause_ms` longer.
- 2026-12-22: Cloud speech to text (`voice.stt = "openai"`, `voice.stt_model`; eyes-free profile sets it): OpenAI transcription first, local whisper per clip on any failure; wake word check stays local; doctor notes instead of failing when one of the two is missing.
- 2026-12-22 (P2): graded turn-check wait (`turn::wait`, `voice.turn_send_at`/`turn_wait_below`), the local
  trailing-word rule (`turn::trails_on`), carry-on after a cut-off (`voice.carry_on_ms`, `Coordinator::restart_foreground`),
  learnt pace (`voice.adapt_pauses`, `pace.json`), `extra wait` / `carried on` in the turn timing line.
- 2026-12-22 (P3, echo on speakers): the speaker's real end of sound (`cc_audio::Speaker::sounding`,
  `audio/io/sounding.rs`; `Speaker::wait` waits for it); `voice/echo.rs` (`OwnVoice`, `names_wake`,
  `spoken_stop`, `ECHO_TAIL`) + `voice/own.rs`: lines that name the wake word are guarded while they play
  and for 400 ms (`Decision::OwnWake`: never a barge-in, detector reset at the guard's end, a stop said
  over it is checked by local whisper and stops it); follow-ups, carry-ons and their pre-roll
  (`Ears::prefix_clean`) and the learnt pace ignore our sound and its tail; a barge-in's command loses
  our words before his name (`gate::after_wake`); lines wait up to 3 s for his carry-on
  (`voice/hold.rs`, `held for him` in the turn timing line).
- 2026-12-22 (P3 review fixes): strict `names_wake` (`gate::says_phrase`); `spoken_stop` takes a stop
  after the name; the stop check (`own::StopCheck`) runs while the hands-free loop keeps gating;
  `over_us` noted at detection and our line paused (`Speaker::pause`) during a doubtful barge-in's
  check; `after_wake` fails closed; every recording of his holds our lines (`Voice::hearing_him`) and
  is dropped if one begins (`until_new_line`); learnt pauses judged at their capture instant
  (`OwnVoice::heard_at`); the carry-on's echo tail paid once.
