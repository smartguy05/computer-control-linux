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
- 2026-12-22: a carry-on recording is dropped whole when a line of ours begins in it (no hold-back of the
  reply yet): on speakers his words are lost then and he says the wake word again. **unverified by voice.**
