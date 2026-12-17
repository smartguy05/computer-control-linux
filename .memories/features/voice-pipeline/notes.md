# voice-pipeline: Notes

> Local voice: crates/audio (mic, VAD, whisper.cpp, piper/espeak) and crates/app/src/voice/.

- Flow: Microphone (16 kHz) → Vad → record_utterance (300 ms pre-roll) → WAV temp file → `whisper-cli -nt -np -l auto` → text.
- TTS: piper `-m voice -f out.wav` with text on stdin. Fallback is `espeak-ng --stdout -v en-us --stdin`. `speakable()` strips markdown and code.
- Models are downloaded by scripts/download-models.sh into ~/.local/share/cclinux/{models,voices}.

## Narration of unseen work (2026-12-16)
- `app/src/narrate.rs` (`Narrator`, pure, tested) picks a spoken line for work the user can't see:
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
