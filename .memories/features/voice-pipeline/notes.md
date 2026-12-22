# voice-pipeline: Notes

> Local voice: crates/audio (mic, VAD, whisper.cpp, piper/espeak) and crates/assistant/src/voice/.

- Flow: Microphone (16 kHz) → Vad → record_utterance (300 ms pre-roll) → WAV temp file → `whisper-cli -nt -np -l auto` → text.
- TTS: piper `-m voice -f out.wav` with text on stdin. Fallback is `espeak-ng --stdout -v en-us --stdin`. `speakable()` strips markdown and code.
- Models are downloaded by scripts/download-models.sh into ~/.local/share/cclinux/{models,voices}.

## Narration of unseen work (2026-12-16)
- `assistant/src/narrate.rs` (`Narrator`, pure, tested) picks a spoken line for work the user can't see:
  web_search ("Searching the web for <query>"), find_files, draft_email, chart, diagram, unknown tools,
  and the start of a background task. Clicks/typing/open/open_app/calculator/hand_off stay quiet.
  Once per tool per turn; background workers only announce their start (hand-off speaks the end).
- `Voice::narrate` shares a `tokio::sync::Mutex` queue with `speak`, so a narration finishes before the
  reply starts; it never opens the follow-up window. `voice.narrate = true` turns it off/on.
- Asked for after a research task ran a silent web search and the only feedback was the pill text.

## Listening cue only on a pause (2026-12-17)
- The old two-note chime played ~1 s after "Juniper" (whisper wake check) and landed mid-sentence.
  Now `voice/cue.rs` `PauseCue` watches the frames recorded after the wake (`record_utterance_with`
  hook): speech starting after the 150 ms wake tail = no sound; 600 ms of quiet = one soft tock.
- Decided on **audio time**: the audio queued during the whisper check is processed at once, so a
  one-breath command is recognised before any sound could play.
- Tones are soft tocks (`tones.rs`: 587/440 Hz, faint octave, 12 ms attack, peak < 2500).
  `voice.cue_volume` scales them (0 = pill only); `cclinux say --cue` previews.

## Follow-up window and greeting (2026-12-17)
- Asked for because 6 s was too short to think, and musing aloud got answered. The model used for the
  "was that for me?" check is `parts.model` (the main one), passed into `start_hands_free`; with a slow
  provider the check can take a second or two (the audio keeps queueing, nothing is lost).
- `Voice::last_exchange` = (last submitted request, last spoken reply) feeds the check.

## Silent finishes open the window too (2026-12-17)
- Reported by the user: after "open my resume" it no longer listened. Cause: only `say` opened the window,
  and it returns early on an empty reply (also with `speak_replies = false` or no speaker).
- `Voice::finish` (`voice/follow_up.rs`) now ends every foreground request. With nothing to speak it waits
  for a narration to end, gives way to Stop or a command being recorded (`Voice::shown`), then opens it.
  Background results still open it only when spoken. Failed turns do not open it.

## Long requests were cut off at the first pause (2026-12-17)
- Reported by the user ("flights from Denver to Japan", pause, more details: it had already answered).
  Any 900 ms pause ended the recording. Two changes, neither slows a short command:
  - `VadConfig::long_silence_ms` / `long_after_ms`: after 2 s of talking the pause must reach
    `voice.long_pause_ms` (1600).
  - `Voice::hear` + `audio::record_more`: audio queued while whisper ran is checked; if speech started in
    it, recording continues and the whole clip is transcribed again (also gets past the VAD's 30 s cap).
- Rejected: raising `silence_ms` for everything (every command slower); cancelling a running turn to merge
  a late addition (steps may already have run).
- The "was that for me?" check had `max_tokens = 20`; the reasoning model returned "" or HTTP 400 and the
  check failed open, so it let everything through (seen in run.log). Now 300.

## Background voices kept the recording open (2026-12-17, same day)
- The first version of `Voice::hear` extended commands on any speech heard during transcription. With a video
  and people talking in the room it extended four times in a row (run.log: "the user went on talking").
- Now loudness decides who is talking: `Vad` keeps the speaker's `level` and treats sound under 30 % of it as
  a pause (`BACKGROUND`); `hear` only extends on sound at least half as loud as the command (`SAME_SPEAKER`),
  at most `MAX_EXTRA` (3) times.
- Limit: a second person as loud and as close as the user still counts as the user.

## Speaking while the model writes (2026-12-18)
- Asked for so speech starts before the whole reply arrives. The user's choices: only `done` messages stream (not
  point/highlight/annotate or `say`); a reply that fails to parse after speaking started is accepted (it is cut off
  and the retry is spoken); captions grow live; on by default (`voice.stream_replies`).
- Core: `action::DoneMessage` reads the `"message"` of a partial JSON action once `"action":"done"` was seen (holds
  it if written first). `session/ask.rs` emits `AgentEvent::ReplyDelta` for **worker 0 only** (extra assistants 1–2
  are not "background" ids and would mix into one voice line), `ReplyAbandoned` when the step is not a valid done.
- App: `Voice::reply_delta` opens one line fed by a channel (`streaming` slot); `Reply` calls `end_stream` and is not
  spoken again; `Finished{0}` also closes it. `say` now goes through the same `speak_from`.
- Batching for speed (`stream::synthesize`): the first whole sentence goes to the voice alone, then everything that
  arrived meanwhile in one call. A Realtime response cannot take more text once started, so "one response fed
  as text arrives" is impossible; per-sentence calls would pay the round trip (or piper's startup) each time.
- Logs: `answer began N ms into the model call` (core) and `voice timing: first audio N ms after the line was ready`.

## Long requests were cut off at 30 s (2026-12-18)
- Cause: `VadConfig::default().max_ms = 30_000` (from speech start, pauses count) and `Voice::vad_config`
  never overrode it. `hear()`'s `record_more` could resume only after transcribing, so it felt like a cut-off.
- Fix: `voice.max_command_secs` (default 120) → `max_ms`; `follow_up.rs` uses the same limit (was
  `MAX_COMMAND_SECS`). VAD default raised to 120 s. Test: `vad::tests::a_long_request_is_not_capped_at_30s`.
- Voice input is not streamed (only replies are): record until silence, then one whisper pass.

## Done, or thinking? (2026-12-18)
- User: long thinking pauses ended commands. `voice.turn_check`: after a pause, `hear()` (`voice/hear.rs`) asks
  OpenAI's Decisions API (`POST /v1/decisions`, one `predicate`, model in `default_decision_model`) whether the
  words so far are finished; under 0.5 it waits `thinking_pause_ms` (4000) for more. Fails to "finished" after 2 s.
- `traits::Judge` is the seam; `providers/src/openai/decisions.rs` implements it. Off by default (sends words to OpenAI).
- Since C5 voice lives in `crates/assistant/src/voice/` (cc-assistant). `Voice::new(cfg, ui, secrets)` takes the keys from a `Secrets`; the greeting's local hour comes from `jiff::ZonedDateTime::now()` (was `date +%H`); hints use `cc_core::app::current().command(..)`.

## Microphone backends and system voice (2026-12-20, phase C4)
- `Microphone` now runs a `MicSource` backend (`audio/io/source.rs`); on Linux it is the same cpal code, moved to
  `io/cpal_mic.rs`. `MicHub::os_echo_cancel()` is always false here. Windows details: `features/audio-windows/`.
- `tts::system_voice()` is the platform's last voice (espeak-ng here). The app still builds its own chain.
- State sounds `tones::{heard, working, waiting, failed}` and `stopped` exist but are not played yet.
- 2026-12-21 (C7): tones go through `Voice::chime(Tone)` (`voice/state.rs`), lines and tones are told to `Parts::sounds`; spoken adjustments, "still working", step announcements: see `../eyes-free/notes.md`.

## Speech to text in the cloud (`voice.stt = "openai"`, 2026-12-22)
- Asked for so the eyes-free PC (modest Windows box) does no heavy work. `voice/stt.rs`: `plan` =
  [OpenAi, Whisper] only with stt = openai AND an OpenAI key, else [Whisper] (a key alone sends nothing).
  `Fallback` tries in order; an error falls through silently (logged), `Ok("")` is an answer (gate.rs
  calls it noise); all failing returns the FIRST error (the chosen engine's honest reason).
- `Voice::new` uses `stt::engines(cfg, secrets, wake_phrase)` for `self.stt`, so commands (`hear.rs`),
  follow-ups and spoken approvals (`approval.rs`) all go through the chain. The cloud gets whisper's
  language (`WhisperCli::new(..).language`: "en" for `.en` models, else none) and the wake phrase as
  `keywords[]` (gpt-transcribe) or `prompt` (older models).
- `stt::wake_verifier` is local whisper only: audio from a bare wake-word detection never leaves the
  machine. Missing whisper there = the existing fail-open.
- Follow-up window audio (no wake word, right after an exchange) does go to the cloud under stt = openai,
  before the "was that for me?" check. Accepted as "the user has started talking to the assistant";
  flagged to the owner and stated in README, EYES_FREE.md and PRIVACY.md (review fix). So does the
  recording after a wake detection the local check accepts or skips (confident score, wake_verify off,
  no whisper: fail-open).
- Latency on a dead network (review fix): `Fallback` rests a failed engine for `stt::REST` (45 s): it
  is tried after the others, never dropped (no whisper = the cloud is still the one chance), and an
  answer ends the rest; among resting engines the chain's order holds, and the error said is the
  lowest-index one's. The client's timeout is `transcribe::timeout_for(clip length)` = 5 s + half the
  clip, capped at `TRANSCRIPTION_TIMEOUT` (15 s); `with_timeout` fixes it (tests). So a silent packet
  drop costs one ~6 s wait per 45 s, not 15 s on every clip and every `hear()` round.
- Client: `providers/src/openai/transcribe.rs` (`Transcriptions`), multipart built by hand (no reqwest
  `multipart` feature, so Cargo.lock is unchanged), WAV in memory (a plain copy, ~1 MB per 30 s: no
  blocking work worth a thread), the shared `http::client()` with a per-request timeout (`timeout_for`) and an outer
  `tokio::time::timeout`; one try, no retry (whisper is the retry). The key is masked out of every error.
- Doctor: `stt::health(stt, whisper_ready, has_key)`; cclinux prints it via `app/src/doctor/stt.rs`
  (a `!` note for Warn, not counted as a problem).

## Pauses: fewer cut-offs without a longer wait (2026-12-22, P2)
- Owner: "one of the first prompts I was speaking was cut off" / "I just pause longer than you expect".
  His log: every turn check said finished, three weakly (0.52, 0.69, 0.73), one of them the cut-off.
- Graded wait (`turn::wait`, `turn::Bars` from `voice.turn_send_at` 0.8 / `turn_wait_below` 0.5): at or
  above 0.8 nothing is added (a clear command costs what it did), below 0.5 the full `thinking_pause_ms`
  (as before), between a linear 1.5 s (just above 0.5) down to 0.7 s (just under 0.8): 0.52 → 1.45 s,
  0.69 → 0.99 s, 0.73 → 0.89 s. None / NaN / failure / timeout = send now, as before. Equal bars = the
  old single threshold. `turn::trails_on` ("…and/but/or/so/because/to/the/a/an/my/um/uh" with no stop
  after it, or a trailing comma/dash/ellipsis) waits the full pause without asking, whenever a judge
  is set or `turn_check` is not `false` (so `if_key` with no key still has it; cclinux's defaults,
  `false`, are unchanged); it never decides "finished".
- Carry-on (`voice.carry_on_ms`, 0 default, eyes-free 5000): see CLAUDE.md "Voice" and
  docs/ARCHITECTURE.md. How it meets the old paths: the stop path is `restart_foreground`
  (`CancelFlag::supersede` + generation bump + take_notes, as `cancel_all` for the primary alone); a
  turn that acted first gets the words as a **steering note** (`Coordinator::note_foreground`, not
  routed); after it answered (`Closed::Over`, or `supersede` says `Answered`) they are dropped; the
  follow-up listener is not involved (the window closes on Reply; carry-on wins over a stale follow-up
  window in the gate); spoken approvals: `ears.yields()` plus the Planned event closing it; a stop word
  in the new words is a stop (`stop_foreground` + `Voice::stop`), never joined.
- Review fixes (2026-12-22): our voice beginning during the carry-on's recording or hearing drops it
  (`until_saying` polls `Voice::talking`; speakers have no echo cancel on Linux). The race between a
  step's Planned event and the fan-out is closed in core: `begin_step` (before every non-Look Planned)
  and `supersede` share one lock, so a replaced turn never acts and an acting one is never replaced.
  A replaced turn emits `Finished` only (no Error, no history entry: `is_superseded`). The queue loop
  rechecks the generation after `reset` (a stop between the check and the reset was lost). A joined
  request opens its own window (`MAX_CARRIES` 3), ignoring the replaced turn's events until its own
  `Started` (matched by prompt).
- `session/ask.rs` now races the step's model call against `CancelFlag::cancelled()` and drops deltas
  of a cancelled turn: without it the joined turn waited for the stopped turn's model (seconds), and the
  stale answer streamed into the voice. Also makes Stop end a model call at once (cclinux too).
- Pace (`voice.adapt_pauses`, `pace::Pace`, `voice/paced.rs`): pauses he went on after = `Vad::take_pause`
  (inside a recording, ≥ 250 ms, only those the short silence governs: begun before `long_after_ms` of
  talking unless `long_silence_ms` is no longer; via `record_utterance_noting` / `record_more_noting`)
  and, when he went on
  after a recording ended, `silence_ms + lead_in_ms` of the new audio (queued while transcribing: sample
  count; after a graded wait: wall clock from the last end). 90th percentile + 150 ms, clamped to
  `silence_ms..=max(silence_ms, 2000)`, 5 needed, last 40 kept; a pause over 2000 ms is never learnt
  (and ignored if an older file has one): no silence it can ask for bridges it, and a few would make
  every command wait 2 s. `pace.json` in data_dir, written with spawn_blocking; numbers only.
- Rejected again: a longer `silence_ms` in the profile (every command pays it).
- The race between a step's Planned event and the fan-out closing the window is closed (see the review
  fixes above): `restart_foreground` returns `Supersede::Acted` / `Answered` and the voice falls back.
