# computer-control-linux (`cclinux`)

A voice and vision assistant for **Ubuntu 26.04 (GNOME on Wayland)**. It can talk to you, look at your
screen and, when you allow it, click, type, scroll and press keys for you, one confirmed step at a time.
It can also remember your preferences, remind you of things, run tasks in the background or on a schedule, draw
charts and diagrams, make pictures, point things out on screen with arrows and labels, do maths, open apps
and files, and write email drafts.

It is a from-scratch Rust rewrite inspired by [airglide](https://github.com/castor639/airglide) (macOS).
None of airglide's code is used. Only the ideas carried over: the JSON action protocol, pacing, parallel
assistants and the tools.

- **Fast and light**: one native binary (`cclinux`) with GTK4, Tokio and no web runtime.
- **Models**: Anthropic Claude, any OpenAI-compatible server (OpenAI, Ollama, LM Studio, vLLM…),
  Google Gemini, plus an offline `--demo` model.
- **Voice**:
  - `pipeline`: local whisper.cpp, then any model, then piper (or OpenAI's natural voice). Works with Claude.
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
desktop entry, whisper.cpp, piper, and the default speech and memory search models. Use `--no-voice` to skip the
speech tools and all models (memory then finds things by exact words only).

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
consent dialogs. `doctor --timings` also times speech to text, the model, the reply voice (never played)
and a screenshot, and `journalctl --user -u cclinux | cclinux timings` sums up the log's timing lines.

## Use

| What | How |
|---|---|
| Show/hide the panel | `cclinux toggle` (or `Super+Alt+Space` when voice is off) |
| Stop everything | `Super+Alt+Escape` or `cclinux stop` |
| Correct it while it works | just say it ("no, the other site"): it goes into the running task |
| Quit the assistant | the tray's Quit, or `cclinux quit` (the pill goes with it) |
| Change settings | the tray's **Settings…**, the gear in the panel, or `cclinux settings` ([docs/SETTINGS.md](docs/SETTINGS.md)) |
| Talk | `Super+Alt+Space` (a soft tock, then speak; it ends when you go quiet, press again to cancel), the mic button on the pill or in the panel, `cclinux talk`, or say your wake word |
| One-off question in a terminal | `cclinux ask "what is 17% of 2300?"` |
| Ask about the screen | `cclinux ask --screen "what's this error?"` |
| Let it act (confirmed per step) | `cclinux ask --screen --act "open a new tab in Firefox"` |
| Be shown how | "Show me how to change the wallpaper": arrows, boxes and labels over the screen (needs the overlay) |
| Enter long text | "Paste this paragraph into my email": long, multi-line or non-ASCII text is pasted through the clipboard (needs the overlay), and what you had copied is put back |
| Hear the answer sooner | on by default: the reply is spoken from its first sentence and the caption grows while the model writes; `[voice] stream_replies = false` waits for the whole reply |
| Make it quicker | `[model] effort = "low"` (less thinking, cheaper) and `priority = true` (costs more); `journalctl --user -b -t cclinux \| grep timing` shows where the time goes |
| Read one monitor closely | "Read the small text on my right monitor": it looks at that monitor alone, at full detail |
| Make a picture | "Make a picture of a red fox in snow" (needs an OpenAI or Gemini key; `[image]` in the config) |
| Try without a key | `cclinux --demo ask "draw a pie chart"` |
| Background task | "In the background, find …" or "… in the background" (also "meanwhile …"); runs on a hidden desktop. Also chosen by itself for "find …", "download …", "look up …" |
| See a background task | click the pill's "1 background task" chip, or Peek on its card |
| Remember something | "I prefer metric units", "remember this is my budget" (needs `learn = true`, see below) |
| Reminder or scheduled task | "Remind me at three to …", "every weekday at eight, …" |
| Hands-free | `cclinux wakeword setup` once (say your phrase 6 times), then `wake = true` under `[voice]` |
| Try the reply voice | `cclinux say --engine openai --voice cedar "Hello there"` |
| Stop the agent | the pill's stop button, or press `Esc` twice while it works |

### Background tasks
Say "in the background, compare the three cheapest flights to Denver" (or end a request with "in the
background") and keep working. You often need not say it: asked to find, download or look something up, Juniper
works in the background by itself when nothing about it is open on your screen. Juniper runs it on a **back desk**: a hidden GNOME desktop with its own
screen, pointer, keyboard and windows, started on demand (about 2 s) and stopped after
`background.idle_minutes`. Nothing moves on your screen.

- When Juniper chooses the background it says one line, "I'll find the latest FreeBSD ISO and tell you when it's
  ready." Say "no, do it here" right away to have it on your screen instead, or "never mind" to end it. Later, "stop the
  background task" ends it.
- "Download the correct version from this page", "open …", "show me …" and "on my screen" stay on your screen,
  and so does anything that needs your accounts (email, bank, shopping). Timers and reminders use neither.
- `by_context = false` under `[background]` turns the choice off: then only your words "in the background" do it.
- Its Chrome starts with a fresh, logged-out profile each task, deleted afterwards. Other browsers, mail and chat
  apps are not opened there, since you are signed in to them: ask for those on your screen.
- A step that sends, submits, buys or deletes waits for your approval on a card, with no countdown.
  The card says what it is for: the text that Enter will send, or the whole command it will run, the
  button it will press, and where (the app or the website) when Juniper knows it for sure. A password,
  or text that looks like one, is never shown or read out, only "a password".
  Press **Peek** on the card (or on the history window's bar) to look at the hidden desk before you answer.
- While a task works and Juniper is otherwise resting, the pill's dot turns gold with a white ring and
  breathes slowly, and the chip says "1 background task" ("… needs you" while it waits for your answer).
- When it is done, Juniper says the result, and a card offers **Show me** (opens the page in your own
  browser; saying "show me" works too), **Report** (a self-contained page in
  `~/Pictures/cclinux/reports/` with the findings, links and a final screenshot), **Peek** and **Dismiss**.
- A download or copy is told when it is really done, not when it starts: see below.
- **Peek** opens "Juniper's desk", a live view of the back desk. Click it, or press **Take over**, to use it
  yourself; the task waits until you **Hand back**.
- "Stop the background task" stops it. `Esc` twice only stops work on your own screen.

It needs `screen_context` and `allow_actions` on. Try it with `cclinux doctor --background`,
`cclinux back shot /tmp/desk.jpg --url https://example.com`, or `cclinux ask --background "…"`.
No VM is involved: it is a second `gnome-shell --headless` under your user, on its own D-Bus session and
runtime folder, so it shares your files and apps but never your screen or settings.

### Told when it is done
Ask for a download or a copy ("download the free BSD ISO", "copy my photos to the backup drive"), on your screen or in the
background, and go on with something else. When the files are really there you hear one short line, "Your free BSD ISO download
is ready.", and get a notification with the file's name, its folder and **Open folder** (which never opens the file). If it
stops partway or the disk is full, you are told that instead, once; nothing is tried again by itself. What else you asked for ("and tell me which version it is") is
answered right away.

- Juniper hears of the files from the system: it does not look at your screen or ask the model meanwhile, sees only names,
  sizes and times, and watches a folder only while something you asked for is under way.
- It never talks into your question or its own. "Stop" ends the wait; the browser's download goes on.
- Under `[background]`: `tell_when_done = false` turns it off, `stall_minutes` (5) is how long nothing may come before it
  counts as stopped, and `announce = false` keeps only the notification.

### Memory
With `learn = true` under `[memory]`, Juniper remembers lasting things you say and tells you when it does:
- "I prefer metric units", "remember this is my budget", "forget that".
- Routines: "when I say start my workday, open Slack and my calendar", then "start my workday".
- It counts the files, apps and sites it opens for you (and, with `gnome_recents = true`, GNOME's recent
  files), so "open my budget" finds the right one. After longer tasks it keeps a short note on what worked.

Everything is in `~/.local/share/cclinux/memory/`. `memory.toml` can be edited by hand, and
`cclinux memory list | forget <id> | clear` work too. Memories are found by meaning with a small model that
runs on your computer (`scripts/download-models.sh`). Details: [docs/MEMORY.md](docs/MEMORY.md).

### Reminders and scheduled tasks
- "Remind me at three to call the dentist", "in 20 minutes …", "every weekday at eight …". It repeats the
  time back, then speaks up and shows a card when it is due. Answer "snooze 20 minutes" or "done".
- "Every morning at eight, summarize the Linux news" runs as a background task and hands you the result.
  Risky steps still wait for your approval.
- If the computer was off or asleep, missed reminders come when it is back, and missed tasks are offered on a
  card instead of run. The assistant has to be running (`--autostart`); it does not wake the computer.
- `cclinux schedule list | cancel <id>`, or just ask.

### Overlay
With the GNOME Shell extension installed (`scripts/install-extension.sh`, then log out and back in), the
assistant appears as a small pill at the top of the screen instead of a window. Drag it by its dot,
caption or edge to put it anywhere; it stays there. The pill shows its
state, short status lines and a text box (click the caption). The overlay also draws highlights, arrows
and labels over other apps, the agent's cursor,
and a review card that counts down before any step that sends, deletes or buys
(`control.confirm = "risky"`). What you said and what it answered are not shown as it talks: a small
speech-bubble button appears instead, which opens the transcript in the pill (click again or `Esc` to
close). It goes away about 30 s after things go quiet. The shield button lists the apps hidden from the
assistant (see Hidden apps below). The panel is still available as a history window
from the tray.

Pictures the assistant makes (generated images, charts, diagrams) float in a card you can drag anywhere,
with Open, Show in Files and Close. They are also saved in `~/Pictures/cclinux`.

### What you hear
- Say the command in one breath ("Juniper, open a new tab") and there is no sound: the pill turns blue
  and it just happens. Pause after the name and a soft tock tells you it is listening
  (`voice.cue_volume`, 0 to turn it off; try it with `cclinux say --cue`).
- Work you can't see is announced first ("Checking tomorrow's weather…"), a task of several steps gets
  a one-line summary up front and "All done" at the end, and a highlight comes with its location in
  words ("top right of your left monitor"). A single visible step stays silent. `voice.narrate = false`
  keeps only the answers.
- At startup it says a short hello that names the wake word, a new one each time (`voice.greet = false`
  turns it off).
- After a reply, or after doing something silently (opening a file), it keeps listening for
  `voice.follow_up_ms` (30 s) without the wake word; the dot
  breathes softly in blue meanwhile. Each thing it hears is checked first ("was that said to me?"), so
  "hmm, I'll have to think about that" does nothing and the window keeps running. A follow-up that
  starts with the name is always taken. If the check takes longer than `voice.follow_up_check_ms` it
  accepts the speech, so a real question is never lost.
- Pausing mid-sentence: a pause of `voice.silence_ms` (900 ms) ends a short command. With
  `voice.turn_check` a quick check asks whether the words sound finished: a clear yes is sent at once,
  a doubtful one listens 0.7 to 1.5 s more for the rest (`voice.turn_send_at`, `turn_wait_below`), an
  unfinished one `voice.thinking_pause_ms` (4 s); words ending "…and", "…the", "um" or a comma wait
  without asking. Hands-free, with `voice.carry_on_ms` (5 s under the eyes-free profile), going on
  talking soon after a command was sent, before it did anything, stops it and sends the whole sentence
  instead, with no wake word (a pause after that is carried on too; "stop" stops it). If it already
  did something, what you say steers it; once it answered, say the wake word again.
  `voice.adapt_pauses` learns how long you pause mid-sentence and waits longer for you, up to 2 s. `cclinux timings` shows what this costs (`extra wait`, `carried on`).
- A background task says when it starts, asks aloud when a step needs your OK (answer "yes" / "no" or
  use the card), says if it fails, and reads its summary when it is done. The question says what the
  step is for ("…wants to press Enter to run this command in Terminal: wget …"); long text is shortened,
  and "what is it" reads all of it.

### Hidden apps
Mark apps the model must never see, in `[privacy] sensitive_apps` or from the shield button on the pill.
Their windows are blurred in every screenshot and the assistant cannot click or type in them. When a
request needs one, a card asks you; **Allow once** shows it for that request, and the shield menu can
show it for 5 or 30 minutes. This needs the overlay extension: without it, no screenshot is taken while
any app is marked. Notification banners and the Activities overview are not covered. See
[docs/PRIVACY.md](docs/PRIVACY.md).

### Problem reports (off by default)
For someone who cannot describe a bug: when things keep going wrong, the assistant offers aloud to tell
their helper, and only on a clear yes files an issue in the helper's **private** GitHub repository
(what was asked, what went wrong, recent log lines, all redacted; a screenshot only after a second yes).
"Report a problem" or "tell Anthony it's broken" asks at any time. Setup: [docs/REPORTS.md](docs/REPORTS.md).

### Privacy and cost
The wake word and speech-to-text run locally, so nothing is sent until you say your phrase.
With `voice.stt = "openai"` (the eyes-free profile sets it) what is recorded after the wake word or
Talk is sent to OpenAI to be transcribed, which keeps the CPU free; local whisper is the fallback when
that fails. That includes speech that carries a command on (`voice.carry_on_ms`) and speech in the
follow-up window after a reply (`voice.follow_up_ms`): it is
sent before the assistant decides whether it was meant for it, so side talk in the room just after an
answer is uploaded too. A wake-word detection the local double check accepts (or does not run: a very
confident score, `wake_verify = false`, or no whisper installed) starts such a recording, so after a
false detection what the room says next is uploaded as well. The wake word and its double check
always stay local. Only the transcribed request goes to the model. Each generated picture is a paid request to OpenAI or Gemini
(`[image] provider = "off"` removes the tool). `voice.tts = "openai"` sends reply text to OpenAI for a natural
voice, at a small cost per reply. `piper` is the free, offline alternative. With hands-free on, the
startup hello and the follow-up check ("was that said to me?") are two more short model calls. The
check sends the transcript of what was heard in the follow-up window, together with the last exchange.

Memory is stored on your computer, but the parts that fit a request go to the model with it, including names
of files you use often. By default that is at most about 2,500 characters of memories per step. Learning (off by default) makes
one short extra call when something you said sounds worth keeping, decided locally, and one after tasks of
four or more steps. Passwords, keys and card numbers are never saved.

Config file: `~/.config/cclinux/config.toml`. Change it in the settings window (tray › Settings…,
`cclinux settings`; see [docs/SETTINGS.md](docs/SETTINGS.md)), or by hand: run `cclinux config --init`
to create one, and see [`packaging/config.example.toml`](packaging/config.example.toml) for every option.

## Docs

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): crates, data flow, voice modes
- [docs/ACTIONS.md](docs/ACTIONS.md): the JSON action protocol the model speaks
- [docs/PROVIDERS.md](docs/PROVIDERS.md): models, endpoints, keys, local servers
- [docs/MEMORY.md](docs/MEMORY.md): what is remembered, how it is found, and the schedule
- [docs/WAYLAND.md](docs/WAYLAND.md): portals, permissions, GNOME limits
- [docs/SETTINGS.md](docs/SETTINGS.md): the settings window, saving, restarting, privacy
- [docs/PRIVACY.md](docs/PRIVACY.md): hidden apps, how they are blurred, and the limits; what a problem report holds
- [docs/REPORTS.md](docs/REPORTS.md): problem reports, setup for the helper (private repo, token, labels)
- [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md): problems and a manual test checklist
- [docs/adr/](docs/adr/): design decisions
- [CLAUDE.md](CLAUDE.md) / [AGENTS.md](AGENTS.md): guide for AI coding agents
- [.memories/](.memories/): working notes per feature and bug

## License

MIT, see [LICENSE](LICENSE).
