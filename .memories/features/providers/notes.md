# providers: Notes

> Chat model clients: crates/providers/src/{anthropic,openai,gemini,demo}, http.rs, catalog.rs; ProviderKind in crates/core/src/config/model.rs.

- All three send the screenshot as JPEG and ask for JSON output where the API supports it.
- OpenAI official endpoints use `max_completion_tokens`, and custom endpoints use `max_tokens` (Ollama/LM Studio compatibility).
- A custom OpenAI endpoint may run without a key (local servers).
- Gemini sends the key in the `x-goog-api-key` header, never in the URL. Thought parts are skipped when reading replies.
- The demo provider is keyword-driven (chart/pie/diagram/calc/where) and is used for end-to-end tests without keys.
- OpenAI caches the system prompt by itself on Chat Completions (1160 of about 1200 tokens, 2026-12-17). Keep anything that changes out of it.
- 2026-12-17: `image.rs` is the `generate_image` tool for OpenAI and Gemini; see ../image-gen/.
- 2026-12-18: `[model] effort` and `priority` (`core/src/config/tuning.rs`, `apply_tuning` in each request.rs).
  OpenAI `reasoning_effort` + `service_tier:"priority"` (official API only); Anthropic `output_config.effort` +
  `speed:"fast"` (refused on models without fast mode → resent once without it, then never asked again);
  Gemini `thinkingConfig.thinkingLevel`, no priority. Field names checked against the docs on 2026-12-18.
- 2026-12-18: **Streaming** (`voice.stream_replies`, default on). `ChatModel::complete_streaming(req, on_text)`;
  the default sends the whole reply once (mock, other models). Anthropic `"stream": true` (text_delta; the
  fast-mode fallback only retries before any text arrived), OpenAI chat `"stream": true` + `stream_options.include_usage`
  (official API only; compatible servers may reject it), Gemini `:streamGenerateContent?alt=sse`. `http::send` retries
  429/5xx/connect once, but only before the reply starts. Event shapes came from memory of the docs, **not checked
  against the live APIs** yet. The demo model streams 6 characters at a time.

## OpenAI transcription API (voice.stt = "openai"; checked in OpenAI's docs 2026-12-22)
- `POST {base}/audio/transcriptions`, `multipart/form-data`, `Authorization: Bearer <key>`.
  Fields: `file` (with a filename and extension; flac, mp3, mp4, mpeg, mpga, m4a, ogg, wav, webm;
  up to 25 MB), `model`, `response_format` (`json`, the only one `gpt-transcribe` takes), optional
  `temperature`. Reply: `{"text": "...", "usage": {...}}`.
- Models: `gpt-transcribe` is the recommended one (our default). `whisper-1`, `gpt-4o-transcribe`,
  `gpt-4o-mini-transcribe`, `gpt-4o-transcribe-diarize` are legacy; whisper-1 and the diarize model
  shut down on 2027-02-26.
- `gpt-transcribe` takes `languages[]` (array, ISO 639-1; replaces singular `language`, never send
  both) and `keywords[]` (literal terms expected: the wake word) plus `prompt` (free context). The
  older models take `language` and `prompt`. Live audio would be Realtime `gpt-live-transcribe`
  (not used).
- Sources: developers.openai.com/api/reference/resources/audio/subresources/transcriptions/methods/create
  and developers.openai.com/api/docs/guides/speech-to-text.
