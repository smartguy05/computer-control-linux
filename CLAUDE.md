# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

`AGENTS.md` is a symlink to this file. Read this first, then the `.memories/` folder for the area you
are touching.

## What this is
`cclinux` is a Rust voice and vision desktop assistant for Ubuntu 26.04, GNOME and Wayland, modelled
on OpenAI Skydive. It captures the screen, asks a model for **one JSON action**, confirms the step when
policy requires it, injects input through XDG portals, and repeats.

Voice runs either as a local pipeline (wake word → whisper.cpp → model → OpenAI or piper voice) or
through live speech-to-speech APIs (OpenAI Realtime, Gemini Live). The on-screen UI is a GNOME Shell
extension (`extension/`), and the GTK panel is a fallback and history window.

## Crate map (dependencies point inward to `cc-core`)
```
crates/core       cc-core       pure logic + traits. No platform or network I/O.
  action/           Action schema, parse (JSON extraction), keys (chords), pace, shape (annotate, look),
                    risk/ (review_reason, Risk Normal|High, Danger, risky_review; fetching: wording that
                    only looks for or downloads an installer, or names it for what a page is about, is not High; download: Consent, a download his own words
                    did not ask for is asked; remote: names of remote-access tools), about/ (About: what an approval
                    is for, the content at stake bounded and redacted, a password never kept, Place: where a
                    background step happens; one value for the card, the panel's bar and the spoken question),
                    command/ (a typed command in plain words from a fixed table, never the model's; Warning from
                    the whole command, always said, raising its risk via risk::Danger)
  traits/           ChatModel, Desktop, Tool, SpeechToText, TextToSpeech, RealtimeModel, Embedder, TurnContext,
                    AppLauncher (+ AppEntry), BackDesk (a Desktop plus browser, open/launch, task lifecycle), FileIndex
  app_match.rs      find_best: matching a user's words to an AppEntry (.desktop ids on Linux, .lnk names on Windows)
  uri.rs            percent_decode, file:// URI lines
  screen_block.rs   ScreenBlock (Locked, PermissionPrompt, Other) for CoreError::ScreenUnavailable: note, spoken,
                    of_error/in_message (also the legacy Windows `Desktop` texts `locked:` / `secure desktop:`)
  session/          Agent::run_turn (observe→plan→confirm→act), observe (screenshot; a blocked screen: no picture,
                    one refusal then the end), input (typed-secret block, approval, execute), history, confirm,
                    cancel, live bridge, live_words (his words in live voice), hide (hidden apps), timing; approve (interpret spoken answers), question (what is asked aloud)
  privacy/          hidden ("sensitive") apps: Policy (marked, allowed; strict: all hidden while a report's picture is taken),
                    regions (windows → areas to blur), own (the app's own windows, and the overlay's pill and cards: input refused `own window:`,
                    hidden while a private window is open; ListNeed None/Try/Must)
  settings/         the settings window's shared half: schema/ (Entry, Kind, Section; entries/ by section,
                    NOT_SHOWN with reasons, check), value, read (Reading: value, Source, problem, over_profile),
                    edit (toml_edit: only what differs, profile first), write (checked atomic save, backups),
                    form/ (Form both windows drive: views, edits, save), keys (Secret, Keys: never a value),
                    apply (restart now / ask / nothing; the question), guard (is_private_path)
  workers/          Coordinator (primary queue, background queue, extras), queue (the back desk's), routing
                    ("in the background …", requests for later), asked (the user's own words behind a turn, also
                    before our question; redirect: "do it here" / "stop that", naming: which words name a task, stop: for the tool, follow: "use Chrome"), door (how a turn starts a background task now),
                    tasks (list and stop them; would_take: words the app acts on by itself)
  transfer/         when a download or copy is over, from file events and a clock: starts (which step, which folder),
                    Tracker, names (partial files); traits/folders.rs: FolderWatcher
  spoken/           how long a line the app says may be, and what is never read out: title, naming,
                    fact (his own facts: whole, "and more", or not at all), brief, announcement
  prompt/           system/user prompt rendering, templates/*.md
  config/           Config (serde, TOML), XDG paths (<PREFIX>_CONFIG names another file), tuning (model effort,
                    priority), profile (`profile = "eyes_free"`: defaults under the file's own keys; describe)
  app.rs            AppId (cclinux by default): folder, temp file, thread and command names; set once in main
  home.rs           home_dir (via `directories`, never $HOME), expand_home (`~/`, and `~\` on Windows), collapse_home;
                    home/place.rs: is_within, is_named_in, is_local (compare his folders only with these: one place has
                    several spellings, `\\?\C:\…` on Windows); home/his.rs: HisFolders (where his Downloads … are,
                    and how they are called)
  timing/           TurnTiming (`turn timing:` line), StepTimes (a step's model/act/paced/review);
                    summary (the `timings` reader: median, worst, count; reads only timing lines)
  memory/           what is remembered: entries, usage, search (select), learning check (cue), guard
  schedule/         reminders and scheduled tasks: jobs, next times, times in words, title (an honest short name)
  report/           problem reports, pure: trouble (detector), phrases, build (redacted report; paths: file paths
                    and addresses cut down), log (shareable log lines), duplicate, deliver, outbox (private
                    queue, backs off, gives up after 7 days), marker (crash on the last run); traits/issues.rs: IssueTracker
  store_file.rs     locked, atomic, hand-editable data files
  testing/          MockModel, MockDesktop, ScriptedConfirm, EchoTool, used by every test;
                    platform.rs: MockLauncher, MockBackDesk, MockFileIndex (call logs LaunchCall, BackCall)
crates/providers  cc-providers  anthropic/ openai/ (+ transcribe: speech to text) gemini/ demo/ (HTTP), image (generate_image) + realtime/{openai,gemini} (WebSocket),
                                github/ (IssueTracker: issues, labels, comments, screenshots in a files repo)
crates/capture    cc-capture    platform-neutral screen/input helpers shared by the desktop crates: geometry (fit, crop, JPEG),
                                layout (monitors, fractions), frame (compose monitors), redact (hidden-app blur),
                                entry (type or paste). cc-core + image + resvg, and tokio's rt for
                                prepare_image_async (resize + JPEG on the blocking pool)
crates/desktop    cc-desktop    Wayland: portal/{screenshot,remote_desktop,global_shortcuts,tokens}, capture/ (PipeWire frames),
                                shell/overlay (D-Bus client for the extension), shell/clipboard (paste), display (Mutter),
                                input/ (keysym, chords), apps/ (Launcher: AppLauncher via .desktop, gio, shell/focus),
                                files.rs (LocalSearch: FileIndex via localsearch), folders/ (FolderWatcher on inotify), backdesk/ (hidden headless desktop for
                                background tasks; backdesk/tools.rs implements cc_core's BackDesk for BackDesktop).
                                Re-exports cc-capture at the old paths (geometry, layout, capture::{frame,redact}, input::entry)
crates/audio      cc-audio      io/{capture,playback,hub,device,resample}: Microphone runs a MicSource backend
                                (io/source.rs seam) on its own thread: cpal (io/cpal_mic.rs) everywhere but Windows,
                                raw WASAPI there (io/wasapi/: Communications category, OS echo canceller probe,
                                MicStatus/MicHub::os_echo_cancel); vad, record, wake/ (rustpotter),
                                tones (listening, done + state sounds), exe (.exe names on Windows; `command`: the one place a program is started), stt/whisper,
                                tts/{piper,espeak,onecore,rate} + Fallback (streaming; warm: first engine), tts::system_voice{,_at}(),
                                io/start (StartClock: `voice timing: speaker start`), io/wasapi/duck (ducking opt-out, unverified)
crates/tools      cc-tools      calculator, chart/, diagram/, apps (open/launch, main or back desk), drafts/ (.eml),
                                handoff/ (background result + report page), memory/ (recall, usage counting),
                                schedule/, background (start a task there now), background_tasks (list them, stop one at his word), wait (wait_for: only what the task's steps began to write, or his downloads folders), svg → png (resvg). Platform-neutral: the platform comes in as
                                cc_tools::Platform (Arc<dyn AppLauncher>, Option<Arc<dyn FileIndex>>) and Arc<dyn BackDesk>
crates/embed      cc-embed      local sentence embeddings (fastembed / ONNX Runtime) for memory search
crates/assistant  cc-assistant  the platform-neutral assistant (builds on Windows): messages (UiEvent, UiCommand, VoiceState),
                                session/ (run: the daemon's orchestration; Request, Shell, Channels; approvals, intercept, events, begun, commands, stop, shell),
                                wiring (Parts, agents, ask_once), timing (TurnClock: one turn's stamps → TurnTiming),
                                probe (`doctor --timings`: stt per engine, whisper cold/warm, model, voice, screenshot),
                                voice/{listen,wake,build,speak,approval,live,gate,cue,follow_up,intent,greet,hear,turn,
                                engines,stt,state,sound,still,working,idle,adjust,tune,echo,own,hold,stopping}, note (later requests' user-message line),
                                overlay/ (forward, link: one that comes and goes, bridge/ mapping + showing: the whole state, OverlaySink + OverlayCaps), memory/ (learning), schedule/ (runner, cards),
                                transfers/ (told when a download or copy is really done: reply (which sentences are held), tell (the end), say (when it is said), notification; words),
                                background/ (hub, hand-offs, results: the card now or after its download, place: where a task's step happens, terminal: `ask --background`), peek/ (types, PeekSource, stream), narrate/ (+ steps, cue), confirm/ (UiConfirmer, Card, PlaceSource, text: review_text, the card's words), privacy (pill menu),
                                approve/ (spoken approvals: VoiceConfirmer, converse, Hearing seam, listening window, Floor),
                                report/ (problem reports: Reporter, consent aloud or by card, send/queue, dry-run preview),
                                settings (SecretKeys: Keys over Secrets; Activity: Busy from UiEvents);
                                session::run_restartable (UiCommand::Restart → Ended::Restart(Channels)).
                                Seams the binary fills: host.rs (Host, BackHost, BackDeskLife, Notifier), Secrets, OverlaySink, PeekSource
crates/ui         cc-ui         GTK4 panel/ (window, transcript, input, step_confirm, preview), peek (back desk view), tray,
                                settings/ (the settings window: window, rows, pages, focus; renders cc_core::settings::Form).
                                Re-exports cc-assistant's UiEvent, UiCommand, VoiceState, ConfirmId and Peek* types at the old paths
crates/app        cclinux       the Linux binary: cli, daemon (runtime, overlay, portal, IPC, shortcuts, tray, GTK → session::run), host (Wayland desktop, launcher, keys, policy → cc_assistant::Host),
                                back/ (back desk + adapters, CLI), overlay/ (D-Bus OverlaySink, caps, signals; keep: connected as it appears), notify (notify-send),
                                wakeword, ipc, secrets (KeyStore, named `github`; store/remove), doctor (+ doctor/timings: `--timings`),
                                settings (`cclinux settings`, the window's host: keys, cc-audio devices; restart in place),
                                cli/ (report: `report [--dry-run]`; timings: `timings [FILE]`)
extension/cclinux-overlay@cclinux.dev   GNOME Shell extension (GJS, ESM): pill, captions, highlights, review cards,
                                        arrows and labels (annotations.js), floating pictures (image_card.js), own.js (where its own parts are, for the input guard),
                                        window list and hidden-apps menu (privacy.js), paste (clipboard.js)
```
Rule: platform crates implement `cc-core` traits and never depend on each other. Desktop crates (`cc-desktop`, and future
Windows desktop crates) never depend on `cc-assistant`; the one exception is UI crates (`cc-ui`), which depend on
`cc-assistant` for the `UiEvent`/`UiCommand`/`VoiceState`/`ConfirmId`/`Peek*` message types. Only `app` wires them
together: it builds the platform pieces and hands them to `cc-assistant` (`Host`, `OverlaySink`, `Notifier`). `cc-assistant`
has **no platform dependency** (no cc-desktop, cc-ui, GTK, D-Bus, keyring, `std::os::unix`; `tests/portable.rs`), and
names the app through `cc_core::app::current()`. `cc-tools` has **no platform dependency**: anything a tool needs from the desktop is a `cc-core`
trait (`AppLauncher`, `BackDesk`, `FileIndex`) that `cc-desktop` implements, `app/src/host.rs` builds and `assistant/src/wiring.rs` passes in;
never add `cc-desktop` to `crates/tools/Cargo.toml` or run platform programs (`gio`, `localsearch`, …) there. `ui` talks to the rest through `UiEvent`/`UiCommand` over async-channel.

## How the pieces connect (read several files to see this)
- **Session**: `cc_assistant::session::run(cfg, parts, shell, channels)` is the running assistant on every OS: it
  builds the hub, reminders, voice, learner and coordinator, answers spoken shortcuts first (`session/intercept.rs`),
  fans agent events out (`session/events.rs`) and carries out `UiCommand`s and `Request`s (`session/commands.rs`)
  until `Quit`. `app/src/daemon.rs` only makes the runtime and channels, connects the overlay (`Shell`), and starts
  the IPC socket and GlobalShortcuts portal, which send `Request::{Toggle, TalkKey, Command}`, the tray and GTK.
  Tests: `assistant/tests/session*.rs` (mocks, voice off).
- **UI events**: everything sends `UiEvent`s (`assistant/src/messages.rs`) to one channel. `cc_assistant::overlay::forward_linked`
  sends them to the overlay through an `OverlaySink` and to the GTK panel; on Linux the sink is
  `app/src/overlay/mod.rs` (D-Bus `dev.cclinux.Overlay1` v6, XML in `extension/.../dbus.js`), with
  `OverlayCaps` from the extension's version. `Bridge::map` (`assistant/src/overlay/bridge/`) is the pure, tested mapping. With the overlay up, Confirm/Review go only to it and the
  panel starts hidden. Overlay signals (Stop, Talk, Decided, TextSubmitted) come back as `UiCommand`s.
  The overlay comes and goes (lock screen, login): `desktop/shell/watch.rs` → `app/overlay/keep.rs` → `OverlayLink`,
  and gets `Bridge::snapshot` each time; the session asks `Shell::link` when it needs it, never once at the start.
- **Stop** is `UiCommand::StopFrom(StopSource)` from everywhere (docs/ARCHITECTURE.md, Stop): `session/stop.rs` stops
  the voice (`voice/stopping.rs`: anything new that listens runs in `until_stopped` and submits in `unless_stopped`),
  the turn, its cards, then `UiEvent::Stopped`. A line said later from a task of its own checks `Voice::stops` first. Anything a turn waits for goes in `Turn::unless_stopped` (cc-core).
- **Confirmation**: `control.confirm = every|risky|never` (`ConfirmPolicy`; legacy `confirm_each_step`
  maps to it). `core/src/session/input.rs` decides: under `risky`, `action::risk::risky_review_after` picks the
  steps that get `Confirmer::review` (countdown card, auto-run unless cancelled): what `review_reason` flags
  plus every `Risk::High` step (purchases, payments, money, permanent or bulk deletion, installing software,
  remote access), whatever the model said. The model can flag steps with `"review": true`.
  Enter after typing is not held when the typed text and the turn's steps prove it only looks (`risk/harmless.rs`,
  the allow-list in `command/readonly/`; anything not recognised asks, wording never makes a step safer).
  A download is held unless HIS words asked for one (`risk/download.rs`, `workers/asked/download.rs`,
  `session/consent.rs`; a task inherits it as a `Consent`, never from its text; it covers no run and no
  remote-access tool, and a program's file only when he asked for a program). A `type` of a
  card number, ID number or key (`memory::guard::secret_value`) is refused before anything is asked, under
  every policy. **Spoken approvals** (SPEC §4, `control.approve_by = card|voice|both`, default `card`): the
  pure half is in cc-core: `session::approve::interpret` (fails safe: a no-word wins, a yes must be the whole
  answer, High needs the step's own verb, "yes, buy it", via `interpret_for` + `step_verbs`) and
  `session::question` (the words asked aloud). The agent loop asks `Confirmer::{confirm_step, review_step}`
  with an `Ask` (previous step, reason, risk; they default to `confirm`/`review`). The voice half is
  `assistant/src/approve/`: with `voice`/`both` the session wraps the `UiConfirmer` in a `VoiceConfirmer`
  (`card` builds none). It asks aloud, listens without the wake word only after playback really ended (the speaker's own signal) + 300 ms
  (`approve/window.rs`), interprets the raw transcript with `interpret_for`, and fails safe: silence,
  noise, a timeout, no mic/speaker/STT = Skip, never Run; under `voice` there is no card or countdown,
  under `both` the card (no countdown) races the voice. Spoken questions take turns (one microphone, one
  answer). A spoken "stop" sends `StopFrom(Voice)`; the Stop key ends an open question (`Floor::stop`). While a
  question is asked the interceptor holds back submits (a "stop" stops); only while it listens does the
  hands-free loop yield (`voice/ears.rs`), so the wake word still cuts the question off. Live voice
  falls back to the card with no review countdown. Tests drive it through `approve::Hearing` (`ScriptedHearing`). Secret values in any step's `message`/`say`/tool `args` are
  redacted before it is logged or shown (`input::screen`), and so are streamed `done` answers
  (`DoneMessage` holds back an unfinished number), parse errors and `say`/shape text before they are cut
  to length. See `.memories/features/spoken-approvals/`.
- **Screen**: the RemoteDesktop+ScreenCast session (`portal/remote_desktop.rs`) is used for input
  **and** for silent screenshots. `capture/stream.rs` reads its PipeWire nodes on a dedicated thread,
  and `capture/src/frame.rs` (cc-capture) composes the monitors. The Screenshot portal (which flashes and plays a sound)
  is only a fallback. The daemon calls `Desktop::warm_up` at startup. The `look` action shows one monitor
  (`Desktop::screenshot_of`); the model's fractions are of the last screenshot, and `Desktop::shown` turns
  them into whole-desktop fractions for everything drawn for the user (`core/src/session/guide.rs`).
- **Background tasks**: "in the background …" goes to the coordinator's background queue, which runs
  one fresh agent at a time on the **back desk** (`desktop/src/backdesk/`). That is a headless
  gnome-shell in its own `dbus-run-session` and `XDG_RUNTIME_DIR`, driven through Mutter's private
  RemoteDesktop and ScreenCast APIs (no portal dialog). cclinux hands it to the assistant as a `BackHost`
  (`app/src/back/adapters.rs`). The agent ends with the `hand_off` tool;
  `assistant/src/background/` turns that into a card, speech and a report (a `Notifier` without cards). Background events never drive the
  pill (`overlay/bridge/`), and their reviews always wait. Every review says what it is for
  (`core/src/action/about/`: the text Enter sends, what a command does in plain words with its
  warnings (`action/command/`; the command itself only on the card and after "read the command"), the
  button by its label, and for a background step where; `confirm::review_text` for the cards and the
  panel, the spoken question says the gist, never the step's own `say`; confirm cards under "every" carry
  the same `About`). Its question falls silent the moment it is answered (`voice::Hush`). A task speaks
  a short start, its questions and one short end line (`background::ending::end_line`); "Show me" shows
  its result: a file selected in its folder (`HandOff::file`, `AppLauncher::show_in_folder`), else its
  page. A background
  card with a Peek button (v3 card, panel bar) says Peek shows the hidden desk, and the place is given only
  while known to be current (`background/place.rs`). While the
  foreground rests and a task works the pill's dot has its own look (the extension's `look.js`, drawn
  from the chip count: no protocol bump), and the chip and panel say when one needs an answer
  (`UiEvent::BackgroundWaiting`, `overlay::background_words` / `background_status`).
  `docs/ARCHITECTURE.md` has the diagram.
- **Voice**: one long-lived `MicHub` per session. Opening the mic per utterance flips Bluetooth headsets
  into call mode. Hands-free loop: `voice/listen.rs` (wake word → record with pre-roll → whisper with
  `--prompt <phrase>` → `gate::strip_wake` → `Coordinator::submit_foreground`); the pill shows Listening at
  the detection, and a doubtful one's local double check runs while his words queue, before anything is
  recorded, transcribed or sent (`voice/wake.rs`; a rejection leaves the queue to the detector). After every finished request, spoken reply or not (`Voice::finish`), a follow-up window
  (`follow_up_ms`, `VoiceState::FollowUp`) takes speech without the wake word, but `voice/follow_up.rs`
  first asks the model whether it was meant for the assistant (`voice/intent.rs`, fails open). With
  `voice.turn_check`, a pause that sounds unfinished keeps recording (`voice/hear.rs`, `voice/turn.rs`:
  OpenAI's Decisions API behind `traits::Judge`, fails to "finished"): the wait is graded (`turn::wait`:
  at or above `voice.turn_send_at` 0.8 nothing, below `turn_wait_below` 0.5 `thinking_pause_ms`, between
  1.5 s down to 0.7 s), and `turn::trails_on` ("…and", "um", a comma) waits without asking, never the other
  way; it needs no judge (`turn_check = "if_key"` with no key still uses it; `false` and no judge: off). **Carry-on** (`voice.carry_on_ms`, 0 = off; eyes-free 5000): `take_command` opens
  `carry_on::CarryOn` when a command starts a foreground turn; the session's fan-out closes it on any
  worker-0 event that plans a non-Look step (`Closed::Acted`), plans its answer, shows, replies, fails or
  finishes (`Closed::Over`; `carry_on::closes`); our voice, cues and `echo::ECHO_TAIL` after them are
  deaf; speech in it (`gate::Window::CarryOn`) is recorded and heard (`voice/carry.rs`); our lines wait
  meanwhile (`voice/hold.rs`, up to `carry_on::HOLD` 3 s, `held for him` in the timing line), and it is
  dropped whole if one starts anyway (`Voice::talking`: on speakers it would be in the clip). Every
  recording of his holds them (`Voice::hearing_him`: wake/Talk commands with their transcription and
  graded wait, follow-ups, up to `max_command_secs` + 20 s) and is dropped if a line begins in it
  (`Voice::until_new_line`). A stop word
  (`session::interpret`) stops everything as the Stop key does (`Voice::said_stop`). Else, if still
  open, joined (`carry_on::join`) and sent with `Coordinator::restart_foreground`: `CancelFlag::supersede`
  refuses under one lock with `begin_step` once the turn planned a step that acts or answers (the
  agent calls `begin_step` before every non-Look `Planned`), and a replaced turn ends with only
  `Finished` (no Error, no history: `is_superseded`). The joined request opens its own window
  (`CarryOn::carried`, `MAX_CARRIES` 3; the replaced turn's last events are ignored until the joined
  turn's `Started`). Closed by `Acted`: a steering note (`Coordinator::note_foreground`); by `Over`:
  dropped. No follow-up check. A stopped turn's model call ends at once and streams nothing
  (`session/ask.rs`). **Pace** (`voice.adapt_pauses`): `Vad::take_pause` (only pauses the short
  silence governs: begun before `long_after_ms`) and the quiet before a resumption feed `pace::Pace`
  (numbers only, `pace.json` via `Voice::keep_pace`; pauses over 2 s are never learnt), which lengthens
  `silence_ms` up to 2 s (`voice/paced.rs`); never a pause our own sound ended. **Our own voice**
  (`voice/echo.rs` decides, `voice/own.rs` acts; speakers and no echo cancellation assumed everywhere):
  `Voice::hears_itself` = a line or cue plays, or ended (the speaker's own end signal,
  `Speaker::sounding`/`sounding_until`, not the queue draining) less than `echo::ECHO_TAIL` (400 ms)
  ago: no follow-up or carry-on, and `Ears::prefix_clean` for their pre-roll; a pause is judged for
  its frame's capture instant against `OwnVoice::heard_at`, never learnt over our sound. A line that
  says the wake word (`echo::names_wake` = strict `gate::says_phrase`, seen piece by piece in
  `stream::synthesize` before audio) is guarded while it plays and for the tail: a detection is
  `Decision::OwnWake` (never a barge-in; the detector is reset as the guard ends); only a stop said
  over it (`own::StopCheck`, `STOP_LISTEN` more, local whisper while the loop keeps gating every chunk,
  `echo::spoken_stop`: a stop after the name) stops it. Other lines keep the barge-in (`over_us` noted
  at detection, the line paused by `Speaker::pause` while a doubtful one is checked);
  `gate::after_wake` drops our words before his name and fails closed with no sign of it. The startup hello is `voice/greet.rs`. The pill hides `user`/`assistant` captions behind a transcript button.
  Replies stream through `Fallback(OpenAI RealtimeTts → piper → system voice)` (`voice/engines.rs`;
  espeak-ng on Linux, OneCore on Windows), all at the shared `SpeechRate` (`voice.speech_rate`). `RealtimeTts`
  (`providers/src/realtime/openai/tts.rs`) uses out-of-band responses because OpenAI's
  `/v1/audio/speech` models shut down on 2027-01-06.
  Speech to text is `voice/stt.rs`: `voice.stt = "whisper"` (default, local) or `"openai"` (the eyes-free
  profile): `Fallback(OpenAI Transcriptions → whisper)` with a key (`providers/src/openai/transcribe.rs`,
  `voice.stt_model`, empty = `DEFAULT_TRANSCRIPTION_MODEL`; one try within `transcribe::timeout_for` the clip (5 s + half its length, at most 15 s), then whisper for
  that clip; a failed engine rests `stt::REST` (45 s): tried after whisper, never dropped; the error
  said is the cloud's). Commands, follow-ups (before the "for me?" judge) and spoken approvals use it:
  **their audio goes to OpenAI**, also after a false wake detection the local check accepts or skips.
  The wake word check (`stt::wake_verifier`) is local whisper only. `stt::health` is doctor's verdict on
  every platform (openai without whisper or without a key: a note, not a failure; neither: a failure).

- **Eyes-free** (`profile = "eyes_free"`, opt-in, `docs/EYES_FREE.md`): `config::parse` lays the file
  over the profile's TOML table, so anything the file sets wins; it never changes `silence_ms`/`long_pause_ms`
  (it sets `carry_on_ms = 5000` and `adapt_pauses` instead: they cost a clear command nothing).
  An unknown profile name is a `CoreError::Config` listing the names; a `profile` key inside a table is ignored
  as before but lands in `Config::warnings` (`#[serde(skip)]`), shown by `config`, `config --show`, `doctor` and
  one log line at session start (no `deny_unknown_fields`: old files must keep parsing).
  Tones go through `Voice::chime(Tone)` (`voice.cues` silences all) and, with every spoken line, to
  `Parts::sounds` (`RecordingSounds`). **New sounds are opt-in**: `voice.state_cues` (default false, the profile
  sets it) gates the heard/working/failed tones (`Tone::tells_state`), the Stop key's stopped tone
  (`Voice::stop_key_cue`) and "Still working on it."; without it an install makes exactly the sounds and lines it
  made before the phase (`tests/session_default_sounds.rs`). With `voice.narrate_steps` the narrator
  announces each on-screen step (`narrate/steps.rs`) the primary assistant (worker 0 only: never an extra or
  background worker) runs unasked (`AgentEvent::Planned`'s `StepPlan`), and
  the step waits for it to start (`Confirmer::before_input`, `narrate/cue.rs`, at most 2 s).
  Spoken adjustments (`voice/adjust.rs`, session only) are taken by the interceptor after the spoken questions,
  never while one is open, and only with `voice.spoken_adjustments` (off by default, on in the profile) where
  replies are spoken (`Voice::takes_adjustments`); otherwise "louder" or "pardon" reach the model as before
  (`tests/session_adjust_opt_in.rs`). `voice.describe_for_listening` adds `prompt/templates/listener.md` (request-independent);
  the scam and password rules (`templates/protect.md`) are in every desktop prompt and the live voice's instructions. See `.memories/features/eyes-free/`.

- **Screen cannot be seen** (locked PC, permission prompt; C8): a desktop says so with
  `CoreError::ScreenUnavailable { reason: ScreenBlock, detail }` (`detail` is for logs only, never shown).
  The turn goes on without a picture, the user message says why (`ScreenBlock::note`), the system prompt
  only has the one rule (`templates/unseen.md`); a step that needs the screen (input, point/highlight/
  annotate, `look`, a tool with `Tool::needs_screen` such as `open_app`/`open` on the main desktop) is
  refused once, then the turn ends and the session says `ScreenBlock::spoken`; so does a tool or input the
  desktop refuses that way, and running out of steps while blocked. Without a capture (screen_context off,
  live voice) `Desktop::screen_block` (default `None`) is asked first so no approval is asked; a refused
  step's `say` is never spoken (`StepPlan::Refused`). It is not trouble (`Trouble::of` is `None`) and
  offers no retry. Hidden apps (`CoreError::Hidden`) and other capture errors are not this. Linux maps
  nothing to it yet. See `.memories/bugs/locked-screen-fails-turn/`.
- **Memory**: `core/src/memory` (`Memory` implements `TurnContext`, rendered once per turn). The core goes at the
  end of the system prompt and must not depend on the request (prompt caching); matches go in the user
  message. **Never give the main model a way to save memories**: it reads untrusted pages. Saving happens in
  `assistant/src/memory/learn.rs` from the user's words only. See `docs/MEMORY.md`. (`.memories/` is for developers.)
- **Hidden apps**: `core/src/privacy` decides, `desktop/src/shell/shield.rs` asks the extension where the
  windows are, `capture/src/redact.rs` (cc-capture) blurs them inside `WaylandDesktop` before the image is
  scaled, and input there fails with `CoreError::Hidden`. It fails closed (no window list, no
  screenshot). **Never give the model a way to show a hidden app**: only `Confirmer::reveal` (a card)
  and the pill menu (`assistant/src/privacy.rs`) do. Anything new that shows the screen or window titles to a
  model must go through `Desktop`. See `docs/PRIVACY.md`.
- **Settings window** (`docs/SETTINGS.md`): every rule is in `cc_core::settings` (the Windows window renders
  the same `Form`); cc-ui only builds widgets. A new config key must get an entry in
  `settings/schema/entries/` or a reason on `NOT_SHOWN` (`tests/settings_schema.rs` fails otherwise).
  **Never give the model a way to open, read or write the settings**: nothing model-visible names
  `settings::edit`/`write`/`form` (`assistant/tests/settings_reach.rs`); `open`/`draft_email` refuse the
  config folder; the window holds `Policy::private_window()` and `cclinux-settings.lock` while open
  (every `host::build` policy checks the lock: `Policy::with_open_elsewhere`); input on the app's own
  windows is refused (`privacy::own`; NOT without the overlay extension: no window list); the session
  ignores `UiCommand::Settings` while the model works on the desktop. A restart for new settings
  answers waiting steps Stop, and never happens into settings that cannot start (`apply::checked`).
- **Problem reports** (`[report]`, off by default; `docs/REPORTS.md`): `cc_core::report::trouble::Detector`
  (pure, `now` passed in) is told finished turns, the retry offer's end, the user's own words, "didn't
  catch that" and a crash on the last run; it offers only after trouble, never during another question
  (the floor, a background step, a fresh hand-off), a running turn, a reminder or the open retry offer
  (the retry goes first), with a cool-down and a daily cap kept across restarts. Report questions take
  the floor's turn (`Floor::turn`, shared with `VoiceConfirmer`) and end on the Stop key. Only a direct
  request or a whole complaint is swallowed by `Reporter::intercept`; anything else still runs.
  `cc_assistant::report::Reporter` asks aloud through `approve::converse` (only a clear yes sends,
  whatever `approve_by` says) or on a card, asks again for a screenshot, builds the redacted report
  (`report::build`) and files it through `IssueTracker` (`cc_providers::github`), else queues it
  (`report::outbox`). **The model can never cause, word or answer a report**: no tool, and only submitted
  user text reaches `Reporter::intercept`. GitHub must say a repository is private before anything is
  sent to it. Tests: `assistant/tests/session_report{,_guard}.rs`, `providers/tests/github{,_setup}.rs`.
- **Background from a turn** (B3): a request that said "in the background" but needed a question first goes on in
  the answer (`workers::Asked`: his words before our question count, when his next words really answer it within
  5 minutes; `session::Exchange` records how each turn ended, a stopped one asks nothing; the newest words win, so
  "not in the background" ends it; an offer of ours counts only after a plain yes). The turn starts it with the `background`
  tool (`cc_tools::background` → `BackgroundDoor` → `Coordinator::start_background`, connected by the session).
  Only HIS words open it (never the model's or a page's), only worker 0, and its agent and approvals are those
  of any background task. Its text is the model's: ids from `HANDED_BASE` / `HANDED_EXTRA_BASE`
  (`is_model_worded`), never learnt from and never reported as said. A background task that ends with a
  question leaves it in the primary assistant's history (`workers/queue.rs`: dropped after 30 minutes or by a stop).
  Live voice has no such tool (`ToolBox::for_live`).
- **Background by context** (B4, `background.by_context`, default on, only with a back desk): his words place a request
  first (`Asked::place` → `Where`, `workers/asked/{whereabouts,pointing}.rs`); only `Where::Open` lets the model choose the back desk
  (`prompt/templates/place.md`, the `background` tool, `Coordinator::start_chosen` in `workers/chosen.rs`). What runs is
  `Asked::task`, HIS words, never the model's; the choice is no wish or consent of his. "No, do it here" →
  `Coordinator::bring_here`, "never mind" → `call_off`, both only while the task's line is the last thing said or its step
  asks (`chosen_heard`); a task taken back is closed (`release_task`). Never chosen where the back desk cannot run
  (`BackDeskLife::{ready, could_not_start}`). Signed-in apps never open on the back desk (`backdesk/accounts.rs`). A task's text may quote our question: read nothing out of it (`session::Carried`).
- **What the app says** (B3): a tool sets `ToolOutput::confirm` (`Say(line)`, default `Model`); its
  `message` is for the panel, the card and the model and is NEVER spoken. Build the line with
  `cc_core::spoken::naming` (at most 15 words, nothing in it cut), a reminder's or a memory's words with `fact`, and any text someone
  else wrote with `brief`/`announcement`. No task text, link, path, checksum or list is read out.
- **Order of spoken lines** (ARCHITECTURE "The order of what he hears"): a line about work that may be stopped is decided and
  handed over under `Voice::deciding` with `voice::order::begin`, never by spawning `voice.speak`, and said with the `Now` of
  `Voice::unless_stopped_since`; a question waits for the events before it (`Told::so_far`); a handed task begins after its
  turn told it (`workers/telling.rs`); nothing is said of a task `was_called_off`.
- **Downloads and copies** (ARCHITECTURE "When a download is really done"; `background.tell_when_done`): a turn that started one has its end line held
  (`Transfers::at_reply`) until the files are whole. The files decide, never the model's word. Never look at the screen or ask a model for
  progress, and never put a file's name into a prompt or a spoken line. A new way to stop must end the waits (`Transfers::stop`).
- **Schedule**: the `schedule` tool is for a time the user named (a task within 5 minutes of now that he gave no
  time for starts in the background, or is refused); `Job::name()` is its short name (a checked title, else the
  text's first words, or the act they leave out, "and more"). A task's whole text is shown on a card when it is
  set (`Reminders::set`). It writes `schedule.json`; `assistant/src/schedule/runner.rs` polls it and delivers by
  voice, card or the background queue (`Coordinator::submit_scheduled`, ids from `SCHEDULED_BASE`).

## Commands
```bash
scripts/dev-check.sh                 # fmt --check, clippy -D warnings, tests (what CI runs)
cargo test -p cc-core                # fast: the agent loop against mocks
cargo test -p cc-audio wake::enroll  # one module's tests (filter by path or test name)
cargo run -p cclinux -- --demo ask "draw a bar chart"   # end-to-end without a key or desktop
cargo run -p cclinux -- doctor [--screenshot] [--input] [--background]  # --screenshot saves $TMPDIR/cclinux-doctor.jpg
cargo run -p cclinux -- back shot /tmp/d.jpg --url https://example.com   # start the back desk, open a page, capture, stop
cargo run -p cclinux -- ask --background "find X"                       # one background task in the terminal
cargo run -p cclinux -- say --engine openai --voice cedar "hello"   # try the reply voice
cargo test --release -p cc-embed -- --ignored --nocapture           # memory search quality (needs the model)
cargo run -p cclinux -- memory list                                 # what is remembered; also `schedule list`
cargo run -p cclinux -- report --dry-run "test"                     # the problem report as it would be sent
cargo run -p cclinux -- config --show                               # the settings in effect (a profile filled in)
cargo run -p cclinux -- wakeword setup --phrase "juniper"          # record a wake word (needs a mic)
scripts/install-extension.sh         # pack + install the overlay; GNOME loads it after log out/in
```
Build deps (Ubuntu): `libgtk-4-dev libasound2-dev libdbus-1-dev libpipewire-0.3-dev libclang-dev pkg-config`.

To run the installed copy after a change: `cargo build --release -p cclinux`, stop the running
`cclinux run`, `install -m 755 target/release/cclinux ~/.local/bin/cclinux`, and start it again.

## Conventions
- **TDD**: write or extend a test first. Core logic is tested against `cc_core::testing` mocks, HTTP
  providers with `wiremock`, renderers with structural asserts. Never hit real APIs in tests.
- Errors: `cc_core::CoreError` (thiserror) in libraries (including `cc-assistant`), `anyhow` only in `crates/app`.
- One responsibility per file. Keep files under about 400 lines and split into a module folder before
  they grow past that.
- `unsafe` is forbidden (workspace lint). Clippy warnings are errors in CI. **One exception:** cc-audio
  has its own `[lints]` (`unsafe_code = "deny"`, clippy as the workspace) because `forbid` cannot be
  relaxed per module, and allows `unsafe` only in `crates/audio/src/io/wasapi/sys.rs` (`cfg(windows)`,
  safe wrappers, a `// SAFETY:` comment on every block). `crates/audio/tests/unsafe_scope.rs` enforces
  that; keep cc-audio's clippy lints in step with `[workspace.lints]`.
- **Secrets**: API keys come only from env vars (`ANTHROPIC_API_KEY`, `OPENAI_API_KEY`,
  `GEMINI_API_KEY`) or the keyring (`cclinux key set`). Named secrets (the `github` token for problem
  reports) come from `Secrets::named`: `CCLINUX_GITHUB_TOKEN` (`AppId::secret_var`) or `cclinux key set github`. Shared code asks a `cc_assistant::Secrets` (cclinux:
  `secrets::KeyStore`). Never put them in config, logs, errors or tests.
  `http.rs` redacts `key=`.
- **Safety defaults stay off**: `screen_context=false`, `allow_actions=false`, `confirm` = `every`,
  `approve_by=card`, `voice.wake=false`, `voice.tts=piper`, `voice.stt=whisper`, `memory.learn=false`,
  `memory.gnome_recents=false`, `privacy.sensitive_apps=[]`, `report.enabled=false`. Only a user's own config turns them on
  (`profile = "eyes_free"` is such a choice: it is opt-in, and a config without it is unchanged).
  The model never types passwords (prompt rule), typed card numbers are refused (`session/input.rs`), and window
  titles are passed as untrusted data.
- No model identifiers in commit messages. Model IDs live only in `config/model.rs`
  (`ProviderKind::default_model`, `default_image_model`, `default_decision_model`) and `providers/src/realtime/*/mod.rs` (`DEFAULT_MODEL`, `TTS_MODEL`), `providers/src/openai/transcribe.rs`
  (`DEFAULT_TRANSCRIPTION_MODEL`).
  They go stale fast, so check them against the provider docs.
- The action protocol is a public contract. If you change it, update `prompt/templates/*.md`,
  `docs/ACTIONS.md`, `core/src/session/live.rs` (the live tool schema) and the parser tests together.
- The overlay D-Bus interface is a contract too. Change `extension/.../dbus.js` (XML), its handler in
  `extension.js` and `desktop/src/shell/overlay.rs` together. A new `.js` file must be added to
  `scripts/install-extension.sh` (`--extra-source`).
- **Portable shared crates**: `cc-core`, `cc-audio`, `cc-embed`, `cc-capture`, `cc-tools` and `cc-assistant` must also build on Windows (CI job
  `windows`). Never read `$HOME` (use `cc_core::home`) or write `cclinux` in shared code (use
  `cc_core::app::current()`); put unix-only calls behind `cfg(unix)`. Start a helper
  program only with `cc_audio::exe::command` (no console window on Windows; `crates/audio/tests/spawn_scope.rs`). Check with
  `cargo clippy -p cc-core --all-targets --target x86_64-pc-windows-msvc -- -D warnings`.
  Crates that use `cc-providers` (`cc-assistant`) stop in the `aws-lc-sys` C build there; skip that build
  script for a check with `--config 'target.x86_64-pc-windows-msvc.aws_lc_0_48_0.rustc-cfg=["x86_64_pc_windows_msvc"]'
  --config 'target.x86_64-pc-windows-msvc.aws_lc_0_48_0.include="/nonexistent"'` (check and clippy only, it cannot link).
- `Cargo.lock` pins `half` to 2.4.1: rustpotter's old candle-core does not build with newer `half`.

## Things that cannot be tested in CI or containers
Portals, GNOME dialogs, audio devices, whisper/piper binaries and live APIs. Use
`docs/TROUBLESHOOTING.md` (manual checklist) on a real Ubuntu desktop and record results in
`.memories`.

The extension can be exercised in a throwaway headless shell:
`gnome-shell --headless --virtual-monitor 1920x1080 --wayland --no-x11` inside `dbus-run-session`, then
call its methods with `gdbus`. **Set `XDG_DATA_HOME`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME` and
`GSETTINGS_BACKEND=keyfile` *before* `dbus-run-session`.** Otherwise the private bus's dconf-service writes
to the user's real `~/.config/dconf`. GNOME 50 removed `affectsInputRegion` from `addChrome`, so
full-screen non-interactive layers go straight into `uiGroup`. Details are in
`.memories/features/overlay/gotchas.md`.

## Memories (`.memories/`)
Working knowledge that outlives a session. **Update it as you work, not just at the end.**
- `.memories/features/<feature>/` and `.memories/bugs/<bug-slug>/`, each holding
  `todos.md`, `notes.md`, `gotchas.md`, `completed.md` and `plans.md`.
- Before touching an area, read its folder. When you finish a todo, move it to `completed.md` with the
  date. Record surprises in `gotchas.md`.
- For a new bug, create `bugs/<short-slug>/` with all five files (`.memories/README.md` has the
  template). Note the root cause and the regression test.
