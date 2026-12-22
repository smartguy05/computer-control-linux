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
