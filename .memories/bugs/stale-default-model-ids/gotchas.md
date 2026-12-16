# stale-default-model-ids: Gotchas

> Default model IDs (gpt-5.2, gemini-3-flash, gpt-realtime, a Gemini native-audio preview) were stale by Dec 2026.

- Keep IDs only in config/model.rs and realtime/*/mod.rs. Users can override them in config.
