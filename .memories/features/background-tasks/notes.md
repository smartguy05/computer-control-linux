# Background tasks (back desk): notes

What: "in the background, …" (or "meanwhile …", or "… in the background") runs on a hidden GNOME
desktop and hands the result back. User decisions (2026-12-16): a hidden desktop, not a VM; all four
hand-offs (open the page on my screen, report page, card and voice, live peek); the browser fresh and
logged out each task; risky steps wait for approval with **no timeout**.

## Pieces
- `crates/desktop/src/backdesk/`
  - `process.rs`: `dbus-run-session -- sh -c 'echo $DBUS_SESSION_BUS_ADDRESS; exec gnome-shell --headless
    --virtual-monitor WxH --wayland --no-x11 --wayland-display cclinux-back-PID'`. The first stdout line is
    the bus address. Before the bus starts it sets `XDG_CONFIG_HOME=backdesk/config`, `GSETTINGS_BACKEND=keyfile`
    (seeded: no welcome tour, `disable-user-extensions`), a private `XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR/cclinux-backdesk`
    and `PIPEWIRE_RUNTIME_DIR` = the user's (so frames still reach our PipeWire client). Ready = `org.gnome.Mutter.ScreenCast`
    owned, then `UpdateActivationEnvironment` (WAYLAND_DISPLAY absolute, GDK_BACKEND, DISPLAY="").
    `shell.pid` + `reap()` stop a shell a crashed run left (checks `/proc/PID/cmdline`).
  - `mutter.rs`: RemoteDesktop.CreateSession → SessionId → ScreenCast.CreateSession({remote-desktop-session-id})
    → RecordMonitor("", cursor-mode 1 = embedded) → subscribe PipeWireStreamAdded → RD.Start. Input via
    NotifyPointerMotionAbsolute(stream, x, y) in monitor pixels, NotifyPointerButton(evdev), NotifyPointerAxisDiscrete,
    NotifyKeyboardKeysym. `capture::ScreenCapture::start_default` reads the node from the user's PipeWire daemon.
  - `desktop.rs`: `BackDesktop` implements `Desktop`; also used by the peek window (move_pixels, button, keysym, wheel).
  - `tools.rs`: `BackDesktop` implements `cc_core::traits::BackDesk` (open_browser, open, launch, current_url,
    task lifecycle) for the tools: `background_tools` and `hand_off` take `Arc<dyn BackDesk>`, so cc-tools has
    no cc-desktop dependency. The hub (`assistant/src/background/`) still holds the concrete `BackDesk`.
  - `browser.rs`: Chrome with `--user-data-dir=backdesk/profiles/PID-N`, `--remote-debugging-port=0`; the URL comes from
    `DevToolsActivePort` + `GET /json/list` (HTTP/1.1, read by Content-Length).
  - `mod.rs`: `BackDesk` — ensure/start, `command()` (app env + shell's process group, output → `apps.log`),
    `begin_task` (releases the previous one) / `finish_task` (windows kept for Peek) / `release_task` (kill + delete profile),
    `watch_idle`, `reap_leftovers`.
- `crates/core/src/workers/`: `Route::Background`, `Coordinator::with_background` (one task at a time, fresh agent each,
  ids from `BACKGROUND_BASE` = 1_000_000, `is_background`), `cancel_background`, `pause_background`, `set_interceptor`.
  `cancel_all` (Esc Esc) leaves background tasks alone.
- `crates/core/src/session/cancel.rs`: `CancelFlag::pause/resume/wait_while_paused`; `drive()` waits between steps and
  then tells the model the user took over.
- `crates/core/src/prompt/templates/background.md`: browsing allowed, logged out, never ask, finish with `hand_off`.
- `crates/tools/src/handoff/`: the `hand_off` tool (sink callback runs before the Reply event) and `report.rs`
  (self-contained, escaped, CSP, embedded JPEG). `apps::Target::Back` launches on the back desk.
- `crates/assistant/src/background/`: `Hub` (on_event: Started → begin_task, a Reply without a hand-off → hand off the answer,
  Finished → finish_task + chip count), `handoff.rs` (ids from `HANDOFF_BASE` = 2^40, buttons, "show me" through
  `AppLauncher::focus_next` + `open`). Since C5 the hub takes a `BackHost` (`desk`: cc-core `BackDesk`, `life`:
  `BackDeskLife`, `peek`: `PeekSource`) and an optional `Notifier` (cclinux: `app/src/notify.rs`, notify-send) for
  hand-offs without cards. `crates/assistant/src/peek/stream.rs`: frames every 200 ms, input, take-over → pause.
  cclinux's adapters over `BackDesktop` are `app/src/back/adapters.rs`; `app/src/back/mod.rs::host` builds the BackHost.
- Overlay v3: `Card(t id, s title, s detail, as "key=Label")` → `CardResult(t, s)`; `SetBackground(u count, s text)` chip
  → `BackgroundClicked`. Card cards are sticky: `Dismiss(0)` leaves them. "peek" doesn't close a card.
- `cc_assistant::back_desk_wanted(cfg, desktop, vision)`: background.enabled && a desktop (Wayland on cclinux) && vision
  model && screen_context && allow_actions. `app/src/host.rs` builds the back desk when it could be wanted (vision
  assumed); `Parts::new` drops it unless the model can see.
- Background agents: confirm forced to Risky; `UiConfirmer` sends seconds 0 for background workers; the panel's bar
  treats 0 as "wait"; v2 overlays get an Ask card (never a countdown).

## CLI
`cclinux back shot FILE [--url U] [--app NAME]`, `cclinux ask --background "…"`, `cclinux doctor --background`.

## Background from a turn (B3): judgement calls
- `route` was NOT widened to "in the background" anywhere in a request: the back desk's agent cannot ask, and
  "move the chair in the background left" is not a task. Such a request goes to the assistant he talks to,
  which may ask once and then starts it.
- Safety, checked in code: the tool's text is written by the model, as a scheduled task's was, and runs the
  same way (fresh `background_agent`: confirm forced to Risky with no timeout, hidden apps never opened there,
  no `schedule`/`background`/memory saving). New and stricter than `schedule`: his own words must ask for the
  background, and only worker 0 may start one. Learning and problem reports skip its words
  (`is_model_worded`), which a plain background id would have let in as his.
- (review) What counts as his words (`workers/asked/`): an earlier request counts only when his next words answer
  our question (`answer.rs`: a yes, a short choice, a correction; in doubt it is a new request, which costs at
  most one more question) within 5 minutes, three back at most. The question is the reply's last sentence, or its
  first (the owner's had an explanation after it), recorded in `session::Exchange` as the turn ends; a stopped or
  failed turn, or one the app answered, has none. Our own question carries the background or a time only after a
  plain yes, only as the reply's last sentence, and only as an offer ("Shall I …", never "here or …").
- (review) The newest words win (`place.rs`): "not in the background", "do it here" take an earlier wish back.
- (review) `background` refuses when he named a time (`names_a_time`), also when it may only be part of what to
  look up ("a hotel for two weeks"): the model then asks whether to start now, and "now" or that yes settles it.
  `route` sends a request that OPENS with a time ("Tomorrow, …") to the assistant that can schedule.
- (review) The tool always says the start itself (once, also with `background.announce` off: it answers his
  "yes"); the narrator skips `is_handed` ids and any `say` on `background` and `schedule` add/cancel.
- Without a back desk the task runs on an extra assistant, as "in the background, …" does there.
- A background task that ends asking something: only that one sentence (40 words) enters the primary
  history. It is model text that may come from a page, like any answer in that history: its app-made "In the
  background: …" is never his words; only his answer to it opens the background. Dropped after 30 minutes, by
  `cancel_background` and by `cancel_all`.

## B4 (2026-12-23): why "find and download the latest FreeBSD ISO" stayed on his screen
- `route` knows only the marked prefixes and suffixes, so it was a primary turn. The `background` tool's usage said
  "when they asked for that", `BACKGROUND_NOTE` was not added, and `start_now` refuses with "the user did not ask for
  the background; do it here yourself" unless `Asked::wants_background`. Every way out led to his screen. The log of
  the build with download consent (10:15) agrees: a dozen model calls in a row and no step held.
- The agent has no window list: only the screenshot (and `Desktop::focused_app`, which cc-desktop does not
  implement). "Something related is open" is therefore the model's reading of the picture.
- Decisions the tests fix: his words decide first (`Where`: Background, Here, NoDesktop, Open), the model only where
  they leave it Open. A chosen task runs on HIS words (`Asked::task`), never the model's wording, so a page cannot
  redirect or enlarge it; it can only be chosen before the turn acts on his screen. Choosing is not his asking
  (`wants_background` stays false), and the consent is his request's.
- How it is built: `asked/whereabouts.rs` (place, task), `asked/pointing.rs` (his screen), `asked/redirect.rs` (`brings_here`, `calls_off`),
  `workers/chosen.rs` (the open chosen tasks; a taken one that still waits is skipped by the queue),
  `session::Carried` + `Words::Task` (the text beside its consent), `Agent::run_moved`.
- A chosen task's text can quote a question of ours, which a page may have influenced. So place, time and consent are
  never read out of it. A turn brought here says `AgentEvent::Carried`: the learner, the report and the
  retry offer leave its text alone.
- The code decides explicit words only. Accounts on websites (rule D) are the prompt's: a miss ends at the login page of a logged-out
  browser, and the task hands off with one line.
- (review) "Do it here" and "never mind" count for 60 s after the task began and only until the next primary request, or
  while the task's own step asks. Before, "here" said to any later question cancelled a task 15 minutes old.
- With `background.announce = false` the first line is still said (it answers him); the end is then only the card.
- A day in a look-up or a question is its subject ("the weather tomorrow"). In a download it is when ("download it tonight")
  only where no noun follows and no "for" or "from" comes before (`time::says_when`: "get the Monday crossword" is now). "At 7:06" and "in 20 minutes" are always when.
- Eyes-free profile: left on. He sees neither screen, hears the one line and the result either way, and what he had
  open stays as it was.
- (review) `asked/orders.rs`: after the start of a sentence that looks something up or fetches, "open", "close", "display",
  "press", "type", "launch" and "tap" are orders only with an object ("open it"). "Download the ISO and open Files" is therefore
  left to the model, whose prompt says "open …" is for his screen.
- (review) `Asked` has two cuts: `this_task` for consent, `request` for the task and its place. "Yes, and download it" is new
  for consent (its own words must ask) but keeps the request it answers.
- (review) Accounts are code's now, not only the prompt's: the back desk's apps run with his HOME, so Firefox or Thunderbird
  opened his real profile. An empty HOME was not used: snaps ignore it, and files would be saved out of his reach.
- (review) Stop after the window does not end a chosen task (a long download he waits for), but says it goes on.
- (2026-12-24) Order of the lines: a chosen task began while its turn was still between `start_chosen` and sending the promise, so
  its failure ("I'll do that on your screen instead.") or end could come first. Fixed in core (`workers/telling.rs`), see
  ARCHITECTURE "The order of what he hears". Decision: always the promise, then the correction. A failure known when the task
  is chosen never promises (`session/door.rs`, `could_not_start`); waiting longer to find out would delay every promise.
- (2026-12-24, his journal) "Actually do that here instead of the background." went to the model: `brings_here` knew only fixed phrases.
  Now a small grammar in `asked/redirect.rs` (phrases in `redirect/lists.rs`): lead-ins, what he wants, perhaps a reason, and nothing else. "Don't stop" used to call the
  task off; fixed. The words that name the background (`stops_the_background`) work at any time.
- (2026-12-24) The two sentences scored 0.40 and 0.69 on the turn check, which gets only the words and not that a task runs (our reading; not
  measured), then the follow-up check took 1.8 s. Recognised words now skip both (`voice/control.rs`, `session/controls.rs`).
- (2026-12-24) The model's click "Stop the background download task" was most likely the Stop button on the background step's own card:
  that card's review ended 52 ms after the click, the chip only opens Peek, and the panel is guarded. Inferred; no log line names it.
- (2026-12-24) The download he asked for was held in the FOREGROUND turn both times, never in the background task: "do that here" had
  become a new request without consent. Now it is caught, and a follow-up of only where, how or which keeps the consent
  (`asked/follow.rs`, `Exchange::finished`: never after a request he stopped). "download the free BSD ISO" always counted.
