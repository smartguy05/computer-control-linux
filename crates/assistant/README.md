# cc-assistant

The platform-neutral assistant behind `cclinux`, shared with a Windows binary: the UI messages, voice,
narration, confirmation, memory learning, the schedule runner, background tasks, the overlay mapping and
the wiring of model, tools and agents. It builds on Windows (the `windows` CI job) and depends on no
platform crate: no `cc-desktop`, `cc-ui`, GTK, D-Bus, PipeWire or keyring. `tests/portable.rs` keeps it
that way (manifests, followed through the workspace crates, and source).

## What the binary passes in
- `Host` (`host.rs`): the desktop (`Option<Arc<dyn Desktop>>`), the back desk (`Option<BackHost>`), the
  tools' `cc_tools::Platform`, the `Secrets` and the hidden-apps `Policy`. `Parts::new(&cfg, host)` keeps
  the back desk only when `back_desk_wanted(cfg, desktop, vision)` says so.
- `BackHost`: the back desk as `Arc<dyn cc_core::traits::BackDesk>` (the agent's desktop and tools),
  `Arc<dyn BackDeskLife>` (reap leftovers, idle watch, stop) and `Arc<dyn PeekSource>` (raw frames out,
  pixel input in, for the peek window).
- `Secrets` (`secrets.rs`): a key by provider, and `named(name)` for other secrets (`"github"`: the
  problem reports' token; `None` by default). Never log a key or put it in an error. `NoSecrets` for
  the demo and tests.
- On `Parts`, for problem reports: `about` (`report::About`: the binary's version and log file),
  `crashed` (the last run panicked) and `reports` (`report::ReportHost`: a tracker and outbox folder;
  tests put a `MockTracker` there, otherwise GitHub is built from `[report]` and the token).
- `OverlaySink` and `OverlayCaps` (`overlay/sink.rs`): one method per overlay operation, and what the
  connected overlay can show (cards, marks, the hidden-apps menu). `overlay::forward` drives it.
- `Notifier` (`host.rs`): notifications with buttons, for hand-offs and reminders when the overlay has
  no cards. "Show me" opens pages through `AppLauncher` (`focus_next`, then `open`).

## Running it
`session::run(cfg, parts, shell, channels)` is the assistant a binary runs (until `UiCommand::Quit`, which
stops the agents, the back desk and the voice and closes the UI channel). The binary passes:
- `Shell`: the overlay (`Option<Arc<dyn OverlaySink>>`), its `OverlayCaps`, and a `Notifier` that is used
  only when the overlay has no cards.
- `Channels`: the `UiEvent` sender, a `UiCommand` sender and receiver (spoken shortcuts become commands),
  and a receiver of `Request`s from its IPC and global shortcuts (`Toggle`, `TalkKey`, `Command`).
Inside: `session/mod.rs` (building it), `approvals.rs` (the confirmer `control.approve_by` asks for),
`intercept.rs` (nothing while a spoken approval is asked, except a stop, reminder answers, answers to the one waiting
background review via `approve::background_reply`, "show me", "stop the background task"), `events.rs` (fan-out to hub, narrator, turn log
and learner, voice, UI), `commands.rs` (the command loop and the talk key). `background::ask` runs one
background task in the terminal (`<app> ask --background`).

## Modules
- `report/`: problem reports, the half with a voice (`docs/REPORTS.md`). `reporter.rs` (`Reporter`:
  signals into `cc_core::report::Detector`, when to offer), `follow.rs` (the turns, which are running),
  `exchange.rs` (one report's questions, sending, the lines after), `consent.rs` (aloud through
  `approve::converse_with` with any voice, whatever `approve_by`, holding `Floor::turn` and ending on
  the Stop key; else, or when unheard, a card with Send / Don't send, or a notification; only a clear
  yes or Send sends), `ask.rs` (`offer_question`, `picture_question`,
  `agree`, the lines), `send.rs` (deliver now or queue), `facts.rs` (the report's facts, hidden app
  names, the log tail), `preview.rs` (`<app> report --dry-run`). Built only when `report.enabled`.
- `messages.rs`: `UiEvent`, `UiCommand`, `VoiceState`, `ConfirmId` (cc-ui re-exports them).
- `peek/`: the peek types (cc-ui re-exports them), `PeekSource` and `stream` (frames at about 5 fps,
  take-over pauses the background task).
- `wiring.rs`: `Parts` (model, tools, settings, memory, schedule, back desk), `agent`,
  `background_agent`, `ask_once`. Adds `web_search` and `generate_image` when their keys exist. The
  demo model gets no memory or schedule.
- `voice/`: the hands-free loop (`listen`; `ears`, its per-chunk gate, which yields while an approval
  listens), spoken approvals' audio
  (`approval`), follow-ups (`follow_up`, `intent`), replies (`speak`,
  `stream`), cues, the startup hello (`greet`), pure decisions (`gate`), the turn check and its graded wait (`hear`, `turn`), carrying on after a cut-off (`carry_on`, `carry`), his learnt pace (`pace`, `paced`)
  and live sessions (`live`). The reply voices in order (`engines::plan`, ending in the system voice).
  State tones through `Voice::chime` (`state`), told with every spoken line to `Parts::sounds`
  (`sound`: `Sounds`, `RecordingSounds` for tests). "Still working on it." (`still`, `working`), the
  idle reminder (`idle`), spoken adjustments ("talk slower", "say that again": `adjust` is the pure
  phrase table, `tune` applies them for the session), the echo-cancel start-up line (`echo`).
- `narrate/`: the one narration path: out-of-sight work, failures (`failure`; a turn that
  ended because the screen cannot be seen says `ScreenBlock::spoken`, "Unlock it and ask me again.") and, with
  `voice.narrate_steps`, each on-screen step (`steps`: `step_line`, `StepPacer`). `note.rs`: the line
  "shorter answers" adds to later user messages (`Parts::note`).
- `overlay/`: `forward`, `apply` and `bridge/`, the pure `UiEvent` to `Call` mapping (`agent.rs`: an
  agent's events, including shapes and pictures).
- `approve/`: spoken approvals (SPEC §4): `wanted` (card / voice / both, live falls back to the card),
  `Hearing` (the audio seam: `VoiceHearing`, `ScriptedHearing`), `window` (playback end + 300 ms,
  draining, `Onset`), `listen` (`listen_on`: tone, guard, drain, record, transcribe, in that order),
  `record` (one answer over the VAD), `dialogue` (`converse`: ask, listen,
  interpret, re-ask), `explain`, `floor` (asking, listening and the Stop key), `background` (spoken answers to a
  background step), `confirmer` (`VoiceConfirmer`, the card race). `tests/approve_*.rs` and
  `tests/session_voice.rs`/`session_approve.rs` drive them through the real agent loop and session with a scripted voice.
- `background/`: background tasks (`Hub`), hand-off cards and their buttons.
- `memory/`: learning from the user's words (`learn`), notes on longer tasks (`howto`), `turns`.
- `schedule/`: finds what is due (`runner`), delivers it (`deliver`), "snooze" / "done" (`phrases`).
- `confirm/` (`UiConfirmer` and its raceable `Card`s, `TerminalConfirmer`), `privacy.rs` (the pill's menu).

User-facing hints name the running app through `cc_core::app::current()`, never `cclinux`. Errors are
`cc_core::CoreError`. Test: `cargo test -p cc-assistant` (`tests/turn.rs` runs a demo turn with no
desktop and a fake key store; `tests/session.rs`, `tests/session_safety.rs` and `tests/ask_background.rs`
drive the session and `background::ask` with mocks, voice off and no speaker).
