# Speed: notes

- One `turn timing:` line per foreground turn: fixed labels and numbers only. Field order and
  names are in `core/src/timing/mod.rs` (`TurnTiming::line`); the reader is `timing::summary`.
- Step parts reach the turn clock through `Confirmer::step_timed` (a default no-op), not a new
  `AgentEvent` variant: the Windows transcript matches `AgentEvent` exhaustively and `Agent` is
  built with struct literals in ~30 places. Wrappers (VoiceConfirmer) must forward it.
- Speech to text names the engine that answered with `SpeechToText::transcribe_by` (default `"stt"`;
  `stt::Fallback` gives `Ear::label`).
- whisper.cpp `-ac/--audio-ctx` (pinned v1.9.2): the flag exists ("audio context size (0 - all)",
  examples/cli/README.md) and whisper.h says only "overwrite the audio context size (0 = use
  default)" under "these can significantly reduce the quality of the output". Its unit and its
  speed effect are not documented for that version, so it is NOT passed (brief: only if confirmed).
- Anthropic caching: explicit `cache_control: {type: ephemeral}` on the system block
  (platform.claude.com/docs/en/build-with-claude/prompt-caching, read 2026-12-22). Automatic
  (top-level) caching would put the breakpoint on the per-step user message, which never repeats.
  Minimum cacheable length is 512 tokens on the Claude 5.x models, 1024-4096 on older ones.
- The turn clock keeps the voice's stamps as `pending` until submit; a turn takes them only when its
  command was submitted, so a typed request never inherits a half-spoken command's stamps.
- `first audio` counts every line spoken for the turn except "Still working on it." (`speak.rs`
  `timed`), including narration and spoken approval questions: the first thing he hears.
- Probes: `cc_assistant::probe::{kit, run}`; `PROBE_TIMEOUT` 90 s each; the model probe sends
  "Reply with the word OK." with 16 max tokens and no JSON mode; the voice probe says one fixed sentence.
