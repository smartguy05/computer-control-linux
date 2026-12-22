# Providers

Choose one with `[model] provider = …` in the config or `--demo`. Keys come from the env var or the
keyring:

```bash
cclinux key set anthropic
```
```bash
cclinux key status
```

| provider | key env var | default model (`config/model.rs`) | endpoint |
|---|---|---|---|
| `anthropic` | `ANTHROPIC_API_KEY` | `claude-sonnet-5-5` | api.anthropic.com/v1/messages |
| `openai` | `OPENAI_API_KEY` | `gpt-6.3-astra` | api.openai.com/v1/chat/completions, or `endpoint` |
| `gemini` | `GEMINI_API_KEY` | `gemini-flash-latest` | generativelanguage.googleapis.com |
| `demo` | none | offline keyword replies | none |

> **Model IDs change often.** These defaults were checked in December 2026. If you get a 404 or
> "model not found", set `model = "…"` to a current ID from the provider's model list.

## OpenAI-compatible local servers
```toml
[model]
provider = "openai"
endpoint = "http://localhost:11434/v1"   # Ollama; LM Studio: http://localhost:1234/v1
model = "qwen3-vl:8b"
```
A custom endpoint may run without a key. Vision is guessed from the model name (`providers/src/catalog.rs`:
`-vl`, `llava`, `gemma3`, `pixtral`…). For a text-only model, keep `screen_context = false`.
Official endpoints get `max_completion_tokens`, and other endpoints get `max_tokens`.

## Live voice (`[voice] mode = "live"`)
| live_provider | default model | voice | audio |
|---|---|---|---|
| `openai` (Realtime, GA protocol) | `gpt-realtime-2` | `marin` | PCM16 24 kHz both ways |
| `gemini` (Live, BidiGenerateContent) | `gemini-3.8-live` | `Kore` | 16 kHz in, 24 kHz out |

Override with `live_model` and `live_voice`. Claude has no speech-to-speech API, so with
`provider = "anthropic"` use `mode = "pipeline"`.

## Requests
- One retry on 429, 5xx or connection errors (`providers/src/http.rs`), with a 90 s timeout.
- The screenshot is sent as JPEG: image first, then text for Anthropic; `image_url` data URL for
  OpenAI; `inlineData` for Gemini.
- JSON mode is requested where supported (`response_format`, `responseMimeType`).
- Each call logs its tokens: `tokens (openai/…): 1197 in, 1160 of them cached, 35 out`.
- The system prompt stays the same between requests, and the time, matching memories and screenshot come after
  it, so OpenAI caches it by itself (prompts over 1,024 tokens). Anthropic gets the system prompt as one
  text block with `cache_control: {type: ephemeral}` (`anthropic/request.rs`; an empty prompt is sent as
  before): the breakpoint is on the part that repeats, never on the per-step message. What the model sees
  is unchanged. Its logged input counts cache reads and writes.
- When he starts talking (wake word, Talk), the model's host is warmed (`ChatModel::warm`,
  `http::warm`: a bare HEAD with no key, no body, at most `WARM_TIMEOUT` 5 s), and so is the OpenAI
  transcription host under `voice.stt = "openai"`. The OpenAI reply voice opens its socket then too
  (`RealtimeTts::warm_timed`, `voice timing: voice connect N ms`); its connect gives up after
  `CONNECT_TIMEOUT` (3 s). A reply on a socket left open (warmed or idle) with no audio after
  `FIRST_AUDIO_TIMEOUT` (2 s) is asked again once on a fresh socket, so a socket that died while idle
  costs about 2 s and the reply is still this voice; on a fresh socket the first audio may take
  `FRESH_FIRST_AUDIO_TIMEOUT` (5 s: an API slowdown is not a reason to switch to a local voice), then
  the next voice takes over (the 15 s stall still holds between chunks).
- Error bodies are shortened and `key=` query values are redacted before logging.

## Retry on a stronger model (`[model] escalate_model`)
When a request runs out of steps the assistant offers to try once more on a stronger model, thinking harder
(effort `high`). Empty means `ProviderKind::default_strong_model` (`config/model.rs`): Anthropic's Opus; for
OpenAI and Gemini none is listed yet, so the retry uses the same model at effort `high`. Name a model to use it,
or `"off"` to turn the offer off.

## Speed (`[model] effort`, `priority`)
`core/src/config/tuning.rs`; each provider maps them in its `request.rs` (`apply_tuning`):

- `effort` (empty = the provider's default):
  - OpenAI: `reasoning_effort` (`max` is sent as `xhigh`), official API only.
  - Anthropic: `output_config.effort` (`none` and `minimal` are sent as `low`).
  - Gemini: `generationConfig.thinkingConfig.thinkingLevel` (`MINIMAL`…`HIGH`; `xhigh` and `max` are sent as `HIGH`).
    Gemini 2.5 models take a token budget instead and may reject it.
- `priority = true` costs more:
  - OpenAI: `service_tier: "priority"`, official API only.
  - Anthropic: `speed: "fast"` (fast mode, only some models). If it is refused, that request is sent again at
    standard speed, and fast mode is not asked for again until restart.
  - Gemini: no such option; a log line says so.
- Each step logs where its time went: `step 1 timing: context …, screenshot …, model …, act … (total …)`, and
  the voice side `voice timing: speech end to transcript …`, `wake word check …`, `follow-up check …`.
  Compare them with `journalctl --user -b | grep timing`.

## Pictures (`generate_image`)
| `[image] provider` | Default model | API |
|---|---|---|
| `openai` | `gpt-image-2.6-flare` | `POST /v1/images/generations`, base64 PNG back |
| `gemini` | `gemini-nano-banana-3` | `generateContent` with `responseModalities: ["TEXT","IMAGE"]`, `inlineData` back |

`provider = "auto"` (the default) uses the chat provider when it is OpenAI or Gemini and has a key,
else OpenAI, else Gemini. Without either key there is no tool. `"off"` removes it. Override the model
with `[image] model`. Each picture is a paid request. Ids checked against the provider docs on
2026-12-17 (`core/src/config/model.rs`, `default_image_model`).

## Other models in use
- `[memory] learn_model`: a cheaper model of the same provider for learning ([MEMORY.md](MEMORY.md)).
- Memory search uses a small local model (`crates/embed`), not a provider.

## Adding a provider
1. Create `crates/providers/src/<name>/{mod,request,response}.rs` implementing `cc_core::traits::ChatModel`.
2. Add a `ProviderKind` variant (key name, env var, default model) and the match arm in `providers/src/lib.rs`.
3. Add wiremock tests in `crates/providers/tests/`.
