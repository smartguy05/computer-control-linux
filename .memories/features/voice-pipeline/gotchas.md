# voice-pipeline: Gotchas

> Local voice: crates/audio (mic, VAD, whisper.cpp, piper/espeak) and crates/assistant/src/voice/.

- cpal streams are not Send, so they live on dedicated threads and only channels cross into Tokio.
- whisper.cpp renamed `main` to `whisper-cli`. Older builds have a different binary name (config: whisper_bin).
- Piper from pipx (`piper-tts`) provides the `piper` binary. The voice needs both the .onnx and the .onnx.json next to it.
- Not verified in the container (no audio devices).
- 2026-12-16: OpenAI's /v1/audio/speech models (tts-1, tts-1-hd, gpt-4o-mini-tts) shut down 2027-01-06. Natural voice therefore uses a Realtime socket in read-aloud mode (`providers/src/realtime/openai/tts.rs`, out-of-band `response.create` with `conversation: "none"` so history never grows). Model id: `TTS_MODEL` in `realtime/openai/mod.rs`.
- The mic now stays open for the whole session (`audio/src/io/hub.rs` MicHub). Opening/closing per utterance flipped Bluetooth headsets into HFP "call" mode and back.
- WirePlumber's `bluetooth.autoswitch-to-headset-profile` (default true) exposes a virtual `bluez_input` mic. Any capture on it forces call mode. Prefer `voice.input_device` = a webcam/USB mic.
- cpal's ALSA host lists raw hw devices only (no Bluetooth, odd names). Name matching for `input_device` is much better with cpal's `pipewire` feature (needs libpipewire-0.3-dev + libclang-dev). **Not enabled yet.**
- rustpotter 3.0.2 pulls candle-core 0.2.2, which breaks with `half` >= 2.5. Cargo.lock pins half 2.4.1 (`cargo update -p half --precise 2.4.1`).
- Wake word fixtures in `audio/tests/fixtures/wake/` are synthetic (piper/espeak "hey computer" + negatives). Real-voice accuracy is **unverified**.
- whisper base.en heard "Juniper" as "tuniper". With `--prompt "Juniper"` it drops the name and returns just the command. The user's chosen wake word is "juniper".
- Unprompted whisper on a 1.6 s clip mishears names badly ("Jennifer", "Thank you.", "(indistinct chatter)"). Keep the wake verifier lenient; a strict edit distance of 2 rejected real wakes.
- 2026-12-17 **unverified on real hardware**: the 30 s follow-up window and the intent check (false accepts of TV/room talk, latency of the check), and the startup greeting (does the realtime TTS connect in time at login autostart?).
- A follow-up that whisper hears as noise is silent now (no "didn't catch that"); only wake-word commands say that.
- 2026-12-17 **not yet tried by voice**: the window after a silent action (unit-tested only).
- 2026-12-17 **not confirmed by voice**: longer thinking pauses, talking on during transcription, and the loudness rule that keeps background voices out (synthetic audio in tests only; the first version failed in a noisy room).
- 2026-12-18 **unverified by voice**: turn check latency (Decisions API) and its verdicts on real transcripts; watch `turn check:` lines in run.log.
- 2026-12-22: OpenAI transcription (`gpt-transcribe`, `languages[]`/`keywords[]`) is tested only against a local mock server. Against the live API it is **unverified** (field names from the docs, see providers/notes.md). Never send both `language` and `languages[]`.
- 2026-12-22 **unverified by voice**: the graded wait's numbers for older speakers, the carry-on on
  speakers (echo: our voice, cues and a 400 ms tail are deaf; a long room echo may still count), and
  whether the learnt pace settles (it learns from cut-offs too, so it can only lengthen up to 2 s).
- 2026-12-22: a carry-on recording is dropped whole when a line of ours begins in it: on speakers his
  words are lost then and he says the wake word again. Now our lines wait up to `carry_on::HOLD` (3 s)
  while he is heard (`voice/hold.rs`), so only a continuation longer than that loses him.
  **unverified by voice.**
- 2026-12-22 **speakers, no echo cancellation** (the owner's setup, and the normal one for the people
  this is for; Windows 10 has none either): the assistant woke itself on its greeting (journal 17:43:42
  first audio, 17:43:47 `wake word (score 0.52)` after a 744 ms check that agreed, because the word
  really was said, then it answered its own greeting). Fixed by the own-voice guard (`voice/echo.rs`,
  `voice/own.rs`). What remains **unverified by ear**:
  - `echo::ECHO_TAIL` (400 ms) against a real room's reverberation at full volume; a longer echo would
    still start a follow-up (the "was that for me?" check is then the only filter).
  - `Speaker::sounding_until` relies on cpal's reported playback timestamp. PipeWire's should be right;
    a Bluetooth speaker whose latency is under-reported plays past it, and a spoken approval's window
    (real end + 300 ms) could then open on the question's own last words. They could approve only if
    they began after a quiet in the window, and "Should I go ahead?" / "Should I send it?" /
    "Say 'yes, buy it'." do end on words that would be a yes: a reordering of the questions was left
    out on purpose (it changes the SPEC's wording and would reject natural answers like "go ahead").
  - The spoken stop over a guarded line: whisper must hear "stop" over our own voice in a 3 s clip.
    Without a local whisper (`wake_verifier` none) only the Stop key stops such a line.
  - Review fixes (2026-12-22): the stop check runs while the loop keeps gating (nothing dropped);
    lines are guarded only when they say the name (one letter off at most), so a reply naming
    "Jennifer" is not guarded: a detection on it is a barge-in, checked, and with our line paused
    during the check and `after_wake` failing closed only a few of our words after the name could
    become a command. **unverified by ear.**
  - The detector reset at the guard's end loses a wake word he began inside the 400 ms tail (as any
    speech in the tail): he says it again.
  - `Speaker::pause` (a doubtful barge-in's check) holds our line up to `WAKE_CHECK_TIMEOUT` (6 s) of
    silence on a hung whisper. **unverified by ear.**
  - A learnt pause's capture instant is estimated from the queue behind it (chunks × the last
    chunk's length): exact for a steady backend, off by a chunk or two otherwise.
