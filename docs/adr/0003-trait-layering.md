# ADR 0003: traits in cc-core, adapters at the edges

**Status**: accepted (2026-12)

**Context.** airglide's flat source folder mixes UI, platform calls and logic. The user asked for a
properly structured layout.

**Decision.** `cc-core` defines `ChatModel`, `RealtimeModel`, `Desktop`, `Tool`, `SpeechToText`,
`TextToSpeech` and `Confirmer`, and contains the agent loop. Every other crate implements one concern.
Only `crates/app` knows all of them. There is one responsibility per file and files stay under
about 400 lines.

**Consequences.** The whole agent loop runs in tests with mocks (`cc_core::testing`). Swapping a
backend (X11, another TTS) touches one crate. There is some boilerplate at the wiring layer.
