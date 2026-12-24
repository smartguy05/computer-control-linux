# Privacy: hidden apps and problem reports

- [Hidden apps](#hidden-apps)
- [Problem reports](#problem-reports)

## Hidden apps

Every screenshot goes to your model provider. Mark an app as **hidden** (sensitive) and its windows
are blurred in what the model sees, labelled "Hidden: <app>", and the assistant cannot click, scroll
or type in it. Only you can show a hidden app again. The model has no action, tool or phrase for it,
because it reads pages and documents that could ask it to.

### Marking apps
- **Config**: desktop IDs, with or without `.desktop`, case ignored.
  ```toml
  [privacy]
  sensitive_apps = ["org.signal.Signal", "org.keepassxc.KeePassXC"]
  allow_minutes = 5      # how long "Allow once" lasts in live voice
  ```
  Find an ID with `ls /usr/share/applications ~/.local/share/applications | grep -i signal`.
- **Pill**: the shield button lists the apps that are open. **Hide** marks one; **Unhide** unmarks it.
  These are kept in `~/.local/share/cclinux/privacy.toml`. Apps from `config.toml` show "config" and
  are changed there.

The list is empty by default, and then nothing changes.

### Showing one for a while
- **Card**: when a step lands on a hidden app, or your request names one that is on screen ("reply in
  Signal"), a card asks "Signal is hidden … Show it until the request is done?" **Allow once** lasts
  for that request. You are asked at most once per app per request. In live voice there is no single
  request, so it lasts `allow_minutes`.
- **Pill menu**: **5 min**, **30 min** or **Until I hide it**, with a countdown and **Hide again**.
  The shield becomes an eye, and the pill stays on screen, while anything is shown.
- Every allow ends when cclinux restarts.
- With spoken approvals (`control.approve_by = "voice"` or `"both"`) the question is asked aloud:
  "Signal is hidden. Should I show it until we're done?" (`cc_core::session::question::reveal_question`).
  Only a clear spoken yes (or the card's **Allow once** under `both`) shows it; silence, an unclear
  answer or a missing microphone keeps it hidden. The model still has no way to.
- Spoken answers are recorded only after the question has finished playing (plus 300 ms), on the
  same local microphone stream as the wake word, and transcribed by the local whisper (by OpenAI under `voice.stt = "openai"`, with local whisper as
  the fallback). Nothing is kept.
- Under `voice.stt = "openai"` every recording the assistant transcribes goes to OpenAI: requests after
  the wake word or Talk, spoken answers, and speech in the follow-up window after a reply
  (`voice.follow_up_ms`), which is sent **before** it is judged whether it was meant for the assistant,
  so side talk in the room just after an answer is uploaded too. A wake-word detection the local double
  check accepts, or does not run (a very confident score, `wake_verify = false`, no whisper installed),
  starts a recording that is uploaded, so after a false detection what the room says next is sent. The
  detection itself and its double check never leave the computer. `voice.stt = "whisper"` keeps all
  speech local.
- With `voice.carry_on_ms` (the eyes-free profile sets 5000), speech that starts within that time of a
  command being sent, before its turn did anything, is taken without the wake word as the rest of that
  command. Under `voice.stt = "openai"` it goes to OpenAI like any command: it is speech addressed to
  the assistant (he was mid-sentence). The joined words go to the model in place of the first part.
  If the assistant starts speaking while he goes on, that recording is dropped unheard by the model
  (it may hold the assistant's own voice); after the turn answered, words without the wake word are
  dropped too, though under `voice.stt = "openai"` they were already transcribed there.
- With `voice.adapt_pauses` (the eyes-free profile sets it) the length of the pauses he went on talking
  after is kept in `pace.json` in the data folder: up to 40 numbers of milliseconds, no audio and no
  words. Deleting the file starts over.

### How it works
| step | where |
|---|---|
| what is hidden, what is allowed | `core/src/privacy/policy.rs` (`Policy`) |
| windows → areas to blur (what a window on top covers stays readable) | `core/src/privacy/regions.rs` |
| window list from the shell (`Windows`, top-most first) | `extension/.../privacy.js`, `desktop/src/shell/shield.rs` |
| blur and label, before scaling and JPEG | `capture/src/redact.rs` (cc-capture), called from `desktop/src/wayland.rs` |
| input refused (`CoreError::Hidden`) | `desktop/src/wayland.rs` (`guard_point`, `guard_keys`) |
| asking you, telling the model | `core/src/session/hide.rs`, `Confirmer::reveal`, `assistant/src/confirm.rs` |
| pill menu | `extension/.../privacy.js`, `assistant/src/privacy.rs` |

The window list is read before and after the frame is grabbed and both are blurred, so a window that
moves in between is covered in both places. The panel preview, hand-off reports and
`cclinux doctor --screenshot` show the same blurred picture the model gets.

**It fails closed.** Only the shell knows where windows are, so hiding needs the overlay extension,
version 5 or newer. While any app is marked and the extension is missing, old or not answering, no
screenshot is taken at all and input is refused. `cclinux doctor` says which it is.

Background tasks run on the back desk, which has no extension: hidden apps are never launched there.

### Limits
- **Notifications**: a banner from a hidden app ("Sam: see you at 8") is drawn by the shell, not by the
  app's window, and is not blurred. Turn off previews for such apps in Settings › Notifications.
- **Overview and Alt+Tab** show small live pictures of every window. Not blurred.
- **Workspace switches and window animations**: for a fraction of a second a window is drawn where the
  shell's list does not say it is.
- **Whole apps only.** A bank's site in a normal browser window is not hidden; use a separate browser
  (or profile with its own desktop file) for that and mark it.
- **See-through windows**: a translucent terminal on top of a hidden app shows it through.
- A blur still shows how big the window is and its main colours.
- This is about the screen. The clipboard, files and memory are separate (see the README).
- **Paste** (long `type` text): the text is on the clipboard for about 0.4 s, then what was there comes
  back. The model never reads the clipboard, and nothing of what you had copied leaves the shell. A
  clipboard history extension may still record the pasted text. A paste into a hidden app is refused
  like any typing there.
- Not yet checked on a real desktop: fractional scaling, and menus or popups of hidden apps
  (`.memories/features/privacy/gotchas.md`).

### The assistant's own windows
The panel and the settings window are the assistant's own (`dev.cclinux.Assistant`), and so are the pill, the
cards and the floating pictures the extension draws. The model's clicks and keys are refused on them (`own window: …`) whenever the overlay extension can say where they are;
without the extension, or for the pill and cards with one installed before 2026-12-24, input works as before. While the settings window is open they are also blurred
like a hidden app that cannot be allowed, and without the extension no screenshot is taken. See
[SETTINGS.md](SETTINGS.md#privacy).

## Problem reports

Off by default (`[report] enabled = false`). Setup for the helper: [REPORTS.md](REPORTS.md).

**Nothing is sent without a yes.** A report is sent only after the user's clear spoken yes (read with
the same fail-safe rules as approvals: "no", "stop", an unclear answer, silence, a timeout or no
microphone all mean *don't send*), the **Send** button on its card when the voice is off, or the
helper's own `cclinux report` command. The model can never cause, word, attach to or answer a
report: there is no tool for it, and nothing from a page, a tool or the model's reply reaches the
decision.

**Where it goes**: an issue in the helper's private GitHub repository (`report.repo`), over HTTPS
with the token from the keyring or `CCLINUX_GITHUB_TOKEN`. Before the first request to each
repository the assistant asks GitHub whether it is private; nothing is sent to one that is not. A screenshot, only after a second yes
each time, is committed to a second private repository (`report.files_repo`) and linked (a plain
link to its page there, never an address carrying a token). A "stop" or the Stop key at that second
question sends nothing at all.

**What it contains** (everything passes through the secrets redaction: keys and tokens, card
numbers, ID numbers are replaced, also inside URLs):
- the reporter's name and email (from `[report]`), the computer's name, the app and its version,
  the OS, the time with its time zone;
- why it was sent, in plain words (e.g. "the same kind of failure happened more than once");
- the user's own words for the last few requests (at most five), whether each finished, and for a
  failed one the error ("it used all 20 steps"), not the steps' details. An error that quotes the
  model's reply or refusal says only its kind ("the model's reply could not be read", "the model
  declined", "the model request failed (HTTP 400)");
- the steps' labels ("click Send", "type the text", "open_app Firefox"); never typed text or
  coordinates. A file opened shows only its extension ("open *.pdf"), a web page only its site
  ("open https://bank.example/…");
- file paths anywhere (steps, errors, the log) keep only where they start and the file's extension:
  `/home/harold/Documents/Last Will.pdf` becomes `~/…/*.pdf`, `C:\Users\Harold\Taxes.xlsx` becomes
  `~\…\*.xlsx`, also verbatim (`\\?\C:\…`), rooted (`\Users\…`), variable (`%USERPROFILE%\…`,
  `$HOME/…`) and relative (`Documents/…`) shapes; web addresses, with a scheme or without
  (`www.bank.example/…`), keep only their scheme and host (their path and query can carry tokens
  and private ids);
- the provider and model ids and a few settings (voice mode, approvals, whether actions and the
  screen are on, how many apps are hidden: not which); never keys, the endpoint URL or the email;
- the last 100 shareable lines of the log file, when there is one (cclinux logs to the terminal
  only, so the report says no log file is known). Shareable means warnings and errors, and a short
  list of INFO lines that carry no user content (timings, state changes, start-up, devices,
  versions); every other line is left out, so transcripts of what was heard (also speech not meant
  for the assistant) and the model's replies never go in. Quoted text in a kept line becomes `"…"`,
  and so does what follows an error that quotes the model ("the model declined: …").

**What it never contains**: names of hidden apps (taken out wherever they appear; a log line that
mentions one is left out whole), window titles or content of hidden apps, clipboard text, what is
remembered (memory), file contents, API keys or the GitHub token. A screenshot is taken through the
same path as the model's, at the moment of the yes, never from the back desk, with **every** hidden
app blurred, even one the user allowed for a while or for a request (`Policy::strict` while it is
taken).

**Kept on this computer**: reports that could not be sent yet wait in
`~/.local/share/cclinux/reports/` (redacted, 0600, with their screenshot) until sent or given up
after 7 days and one more failed try (the helper gets a notice); the count of reports sent in the last day; with reports on, a run marker
(`run-marker`) that tells a crash on the last run apart from a clean exit.
