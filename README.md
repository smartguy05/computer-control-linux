# computer-control-linux (`cclinux`)

A voice and vision assistant for **Ubuntu 26.04 (GNOME on Wayland)**. It can talk to you, look at your
screen and, when you allow it, click, type, scroll and press keys for you, one confirmed step at a time.
It can also draw charts and diagrams, do maths, open apps and files, and write email drafts.

It is a from-scratch Rust rewrite inspired by [airglide](https://github.com/castor639/airglide) (macOS).
None of airglide's code is used. Only the ideas carried over: the JSON action protocol, pacing, parallel
assistants and the tools.

- **Fast and light**: one native binary (`cclinux`) with GTK4, Tokio and no web runtime.
- **Models**: Anthropic Claude, any OpenAI-compatible server (OpenAI, Ollama, LM Studio, vLLM…),
  Google Gemini, plus an offline `--demo` model.
- **Voice**:
  - `pipeline`: local whisper.cpp, then any model, then piper. Works with Claude.
  - `live`: OpenAI Realtime or Gemini Live, speech to speech, with tool calls for screen and actions.
- **Wayland-native**: uses XDG desktop portals (Screenshot, RemoteDesktop+ScreenCast,
  GlobalShortcuts). GNOME asks once and remembers.
- **Safe by default**: screen access and actions are off until you turn them on. Each action is shown
  and confirmed before it runs. A global stop hotkey cancels everything.

## Install

```bash
git clone https://github.com/smartguy05/computer-control-linux && cd computer-control-linux
```

```bash
scripts/install.sh --autostart
```

The script installs apt dependencies, Rust (if missing), the `cclinux` binary in `~/.local/bin`, a
desktop entry, whisper.cpp, piper and the default speech models. Use `--no-voice` to skip the speech
tools.

```bash
cclinux key set anthropic      # paste the key, then Ctrl-D (stored in the GNOME keyring)
```

```bash
cclinux doctor --screenshot --input
```

```bash
cclinux run
```

`doctor` checks portals, audio, models and keys. `--screenshot` and `--input` show GNOME's one-time
consent dialogs.

## Use

| What | How |
|---|---|
| Show/hide the panel | `Super+Alt+Space` (GlobalShortcuts portal) or `cclinux toggle` |
| Stop everything | `Super+Alt+Escape` or `cclinux stop` |
| Talk | mic button in the panel, or `cclinux talk` |
| One-off question in a terminal | `cclinux ask "what is 17% of 2300?"` |
| Ask about the screen | `cclinux ask --screen "what's this error?"` |
| Let it act (confirmed per step) | `cclinux ask --screen --act "open a new tab in Firefox"` |
| Try without a key | `cclinux --demo ask "draw a pie chart"` |
| Parallel task | start a request with "meanwhile …" (up to 3 assistants) |
| Hands-free | `cclinux wakeword setup` once (say your phrase 6 times), then `wake = true` under `[voice]` |
| Try the reply voice | `cclinux say --engine openai --voice cedar "Hello there"` |
| Stop the agent | the pill's stop button, or press `Esc` twice while it works |

### Overlay
With the GNOME Shell extension installed (`scripts/install-extension.sh`, then log out and back in), the
assistant appears as a small pill at the top of the screen instead of a window. The pill shows its
state, live captions, a text box (click the caption), highlights over other apps, the agent's cursor,
and a review card that counts down before any step that sends, deletes or buys
(`control.confirm = "risky"`). The panel is still available as a history window from the tray.

### Privacy and cost
The wake word and speech-to-text run locally, so nothing is sent until you say your phrase. Only the
transcribed request goes to the model. `voice.tts = "openai"` sends reply text to OpenAI for a natural
voice, at a small cost per reply. `piper` is the free, offline alternative.

Config file: `~/.config/cclinux/config.toml`. Run `cclinux config --init` to create one, and see
[`packaging/config.example.toml`](packaging/config.example.toml) for every option.

## Docs

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): crates, data flow, voice modes
- [docs/ACTIONS.md](docs/ACTIONS.md): the JSON action protocol the model speaks
- [docs/PROVIDERS.md](docs/PROVIDERS.md): models, endpoints, keys, local servers
- [docs/WAYLAND.md](docs/WAYLAND.md): portals, permissions, GNOME limits
- [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md): problems and a manual test checklist
- [docs/adr/](docs/adr/): design decisions
- [CLAUDE.md](CLAUDE.md) / [AGENTS.md](AGENTS.md): guide for AI coding agents
- [.memories/](.memories/): working notes per feature and bug

## License

MIT, see [LICENSE](LICENSE).
