# Architecture

## Layers
```
                 ┌────────────────────── crates/app (cclinux) ──────────────────────┐
                 │ cli · daemon · host · back · overlay (D-Bus sink) · notify ·     │
                 │ ipc · secrets · doctor · wakeword                                │
                 └───────┬──────────────┬──────────────┬──────────────┬─────────────┘
                         │              │              │              │
   crates/ui (GTK4) ◄────┤              │        crates/desktop       │
   panel, peek, tray     │              │        Desktop (portals)    │
                         ▼              ▼                             ▼
                 ┌─────────────── crates/assistant (cc-assistant) ──────────────────┐
                 │ messages · wiring · voice · overlay (bridge) · background · peek │
                 │ memory · schedule · privacy · narrate · confirm                  │
                 │ seams: Host, BackHost, Secrets, OverlaySink, PeekSource, Notifier│
                 └───────┬──────────────┬──────────────┬────────────────────────────┘
                         │              │              │
                 crates/providers   crates/audio   crates/tools
                 ChatModel,         STT/TTS,       Tool
                 RealtimeModel      mic/speaker

   crates/capture: pure screen/input helpers (used by crates/desktop)
   crates/embed:   Embedder (memory search, used by crates/assistant)
                         └──────────────── all implement traits from ────────────────┘
                                         crates/core (cc-core)
```
`cc-core` has no platform code. Everything outside it is an adapter. That keeps the agent loop fully
testable with `cc_core::testing` mocks.

`cc-core`, `cc-audio`, `cc-embed`, `cc-capture`, `cc-tools` and `cc-assistant` also build on Windows (the `windows` CI
job), for a Windows binary that shares them. `cc-assistant` is the whole assistant without a platform: the binary
builds a `Host` (desktop, back desk as `BackHost`, the tools' `Platform`, `Secrets`, the hidden-apps policy) and an
`OverlaySink` with its `OverlayCaps`, and `cc-assistant` does the rest. On Linux these are `app/src/host.rs`,
`app/src/back/adapters.rs` (the back desk's lifecycle and peek view over `BackDesktop`) and `app/src/overlay/mod.rs`
(D-Bus). `cc-ui` depends on `cc-assistant` for the message types; desktop crates never do. `cc-tools` reaches the desktop only through `cc-core` traits:
`AppLauncher` (find, raise, launch, open with the default app), `BackDesk` (the back desk as a `Desktop`
plus its browser, opening and launching there, the current URL and the task lifecycle) and the optional
`FileIndex` (words inside files). `cc-desktop` implements them (`apps::Launcher`, `BackDesktop`,
`files::LocalSearch`), `app/src/host.rs` builds them and `assistant/src/wiring.rs` passes them in as `cc_tools::Platform` and `Arc<dyn BackDesk>`.
The fuzzy app matcher is `cc_core::app_match::find_best` over `AppEntry`s, so a Windows launcher listing
Start-menu `.lnk` shortcuts matches spoken names by the same rules. `cc-capture` holds the platform-neutral screen and input helpers that
`cc-desktop` used to own (geometry, monitor layout, composing frames, the hidden-app blur, type or paste),
so a Windows desktop crate can reuse them; `cc-desktop` re-exports them at their old paths. Shared code names things after `cc_core::app::current()` (cclinux unless a binary
chooses another) and finds the home folder through `cc_core::home`, never `$HOME`.

## Threads and runtimes (`crates/app/src/daemon.rs`)
- **Main thread**: the GTK4 main loop (`cc_ui::panel::run`).
- **Background Tokio runtime**: providers, desktop portals, IPC socket, global shortcuts, voice, and the
  session (`cc_assistant::session::run`), which owns the coordinator, the event fan-out and the command loop.
  The daemon only connects the platform to it:
  ```text
   tray / panel / overlay signals ──UiCommand──┐
   IPC socket / GlobalShortcuts ───Request─────┴► session::run ──UiEvent──► overlay::forward_linked ─► overlay, panel
  ```
  `Request` is `Toggle` (IPC `toggle`), `TalkKey` (the talk shortcut: voice on → listen, otherwise the
  overlay's text box or the panel) and `Command(UiCommand)` (`talk`, `stop`, `show`, `quit`, `ask …`, the
  stop shortcut). `Shell` carries the overlay (`link`, one that comes and goes, or a fixed sink with its caps) and
  the notifier (used only while no overlay shows cards).
- **An overlay that comes and goes** (GNOME turns extensions off on the lock screen; at login they load after us; the
  shell restarts): `cc_desktop::shell::watch::owners` watches its name (`NameOwnerChanged`, no polling) ─►
  `app/overlay/keep.rs` connects (3 s between tries, only while the name has an owner) and subscribes its signals
  afresh ─► `OverlayLink` ─► `forward_linked` sends `Bridge::snapshot`: the pill's state, the background chip, the
  hidden apps and the cards that still wait. While it is away everything goes to the panel, also the questions it had
  up as it went. A review counts down only on the overlay it was first shown on, or in the panel where the extension
  is not installed: in the panel otherwise, and shown again after an unlock, it waits for an answer (an `Ask` card),
  since the screen was probably locked and no step runs with nobody looking.
- **Audio threads**: the microphone backend and cpal's output stream run on their own threads and talk
  through channels. `Microphone` runs a `MicSource` (`audio/io/source.rs`) on its thread: cpal on Linux,
  raw WASAPI on Windows (`audio/io/wasapi/`), which opens a Communications-category stream, asks the
  engine for mono PCM16 at the pipeline rate, and tries the OS echo canceller
  (`IAcousticEchoCancellationControl`, reference = the default speaker). Whether it took is
  `MicHub::os_echo_cancel()` (always false on Linux). That holds only for the default speaker: with a
  configured `voice.output_device`, ask `MicHub::os_echo_cancel_for(device)`, which is then false. When
  false, talking over the assistant must use the keyword-only fallback. The voice logs which it is when
  the microphone opens (`voice/echo.rs`) and keeps it (`Voice::os_echo_cancel`). The read loop
  (`audio/io/wasapi/pump.rs`) drains after every wait, so an unplugged mic ends the thread and closes
  the chunk channel. Software echo cancellation would sit in that seam (not built).
- UI ⇄ runtime: `async_channel` with `UiEvent` (to the UI) and `UiCommand` (from the UI).
- The tray (ksni) runs on its own D-Bus connection. With no StatusNotifier host the app runs without the icon;
  it is registered each time a host's name appears (`ui/tray.rs`).
- `status` on the socket is answered without the session: one line of JSON, whether the running copy has its overlay
  and tray icon (`doctor::running::Status`). `cclinux doctor` asks it.

## Stop
Every Stop is `UiCommand::StopFrom(StopSource)`: the stop shortcut (`Shortcut`), the pill's and the panel's button and
Esc twice (`Button`), the tray, `cclinux stop` (`Pipe`), and his words (`Voice`): "stop" to a spoken question, to the
running turn (as `interpret` takes it), over our own line, going on after a command, or alone with nothing running
(`is_bare_stop`: "stop", "please stop"; "stop the music" is a request). `session/stop.rs` then, in this order:

0. The waits for downloads and copies (`Transfers::stop`; once more after the voice, for a step that was just beginning one).
1. `Voice::stop` (`voice/stopping.rs`): the line being said and those waiting, the Talk key's recording, a live
   session, any spoken question, and what the hands-free loop listens to besides the wake word. That loop awaits its
   wake check, command, follow-up and carry-on itself, so each runs in `until_stopped`, which drops it there (a
   recording, a transcription, the turn check, the 4 s wait, "was that for me?"). Words are submitted in
   `unless_stopped`, under the lock the Stop counts in: before the Stop (which then ends the turn) or never.
2. The turn and its queue (`Coordinator::cancel_all`) and a task the assistant chose the background for just now
   (`stop_chosen`). In the turn, `Turn::unless_stopped` ends the model call, a tool and the pause before a step; no
   card goes up and no step runs after it, also after a yes or a countdown's end; "show this hidden app?" is not
   asked any more either. A card that went up at that moment is dropped with the wait for it (`confirm/board.rs`).
3. The foreground's cards, answered Stop (never approved).
4. `UiEvent::Stopped(resting state)`: the overlay gets its whole resting state again, not a difference (so a second
   Stop repairs anything stale), and what the stopped turns still send is ignored until they end (`bridge/showing.rs`).
   The fan-out says none of it either (`session/begun.rs`), nor what the memory learnt from it (kept and shown), and
   offers no report. Background cards and the chip stay, the count as it is now.
5. The `stopped` tone (with `voice.state_cues`), "Stopped." and one INFO line in fixed words:
   `stop (shortcut): ended speech, listening, turn, cards, chosen background task`, or `ended nothing`.

A chosen background task that goes on is told of aloud once (`Coordinator::tell_of_chosen`; shown each time), without
the follow-up window: after a Stop only the wake word is listened for. "Stop" said while the foreground is at work and
a background step asks is a Stop; with the foreground at rest it answers that step and ends its task.

A desktop call already begun (a paste, a few typed characters) finishes: cutting it could leave a key held down.

## A turn (text or pipeline voice)
`Coordinator::submit(text)` first asks the interceptor ("snooze" or "done" after a reminder, "show me" after a
hand-off, "stop the background task", "no, do it here"), then `route()` picks the primary assistant or the background queue. Background is chosen when the
request starts with "in the background", "background task", "meanwhile", "in parallel", "at the same time"
or "simultaneously", or ends with "in the background". A request for later ("every morning …", "in 20
minutes …", "remind me …") always goes to the primary assistant, the only one that can schedule. With a back desk, background tasks run one at a
time, each on a fresh agent (`Coordinator::with_background`). Without one, they run on extra assistants
that share the screen (at most 3 in total).

"In the background" in the middle of a request, or a request that needed a question first ("Do you mean
FreeBSD?" / "yes"), reaches the primary assistant. It starts the task itself with the `background` tool, which
takes the same path (`BackgroundDoor` → `Coordinator::start_background`). `workers::Asked` holds the user's own
words for the turn, including those before our last (up to 3) questions when he answered them within 5 minutes (a no, a stop, a stopped
turn or a new request ends it, and "not in the background" takes it back); unless they
ask for the background the tool starts only what the assistant may choose it for (below), and the step's message reminds the model of the way (`prompt::BACKGROUND_NOTE`).
`schedule` refuses or redirects there a task for the next 5 minutes when he named no time.

**Background by context** (`background.by_context`, on by default). When the session has a back desk that can run
(`BackDeskLife::ready`) it sets
`AgentSettings::by_context` (the prompt's "WHERE TO DO IT") and connects `BackgroundDoor::connect_chosen`.
`Asked::place()` says where his words put the request (`Where::{Background, Here, NoDesktop, Open}`); only `Open` leaves the
choice to the model, and only before the turn has worked on his screen. A chosen task runs on `Asked::task()`, his own words, through
`Coordinator::start_chosen` (`workers/chosen.rs`), which is `None` without a back desk: never an assistant beside him.
"No, do it here" (`Coordinator::bring_here`, tried in the interceptor before a waiting step's answer) cancels that
task, also while it waits its turn, but only while his words can be about it (`Coordinator::chosen_heard`), and queues a primary turn (`Agent::run_moved`) that keeps the consent. The task's text travels
as `session::Carried` beside its consent, because it may quote a question of ours: neither a place nor a
consent is ever read out of it. A chosen task that ends with a question goes on the same way after his answer.
**Words the app acts on by itself.** `session/controls.rs` `is_control` says whether the interceptor would take the words at
once (a stop alone, one that ends the background tasks, "do that here", a yes or no to our question, to the
waiting step or to the offer of a retry; `Coordinator::{would_take, stops_background}`) and does nothing. The voice asks it (`voice/control.rs`) before the turn check and the
follow-up check, so neither delays such words. The price: an overheard "stop", "no" or "yes" in the follow-up window
counts, as it does while a spoken approval listens. Said as he goes on after a command (`voice/carry.rs`), such words are submitted
too, even when the turn has answered; a yes or no is not, since he began it before the question (`Voice::is_order`).
**The task list.** `Coordinator::{background_tasks, stop_background_task}` reach the `background_tasks` tool through the
door (`BackgroundDoor::connect_tasks`, `session/door.rs`). A stop there is a call-off: the task's open card goes and
nothing more is said of it.
A task he took back ends with `BackDesk::release_task` instead of `finish_task` (`Coordinator::was_withdrawn`), so its browser
does not go on downloading. When the back desk did not start (`BackDeskLife::could_not_start`) the fan-out queues the task on his screen
(`Hub::redo_here`), unless he pressed Stop since (`Coordinator::keep_off_screen`). A turn that goes on with such a task emits `AgentEvent::Carried` after `Started`: its prompt is not
all his words, so nothing is learnt from it, reported as said or sent again.
The rule itself is in `docs/ACTIONS.md`, "Where a request is done".

A tool that sets something up says who tells the user (`ToolOutput::confirm`). The line is one sentence of at
most 15 words that names the thing (`cc_core::spoken`); the whole text goes to the panel and the history.

While the primary assistant is working, a request for it is not queued: it goes into the running turn as a
note (`CancelFlag::note_if_running`), which the next step shows the model as "The user just said: …"; a stop
word cancels instead. A turn that repeats the same step three times is told so, its last step asks for an
answer, and a turn that fails is kept in the history (`session/recovery.rs`). A foreground failure is spoken
(`narrate/failure.rs`); after a step limit it offers a retry on `model.escalate_model`
(`session/retry.rs`, answered in the interceptor after the spoken-approval check), which
`Coordinator::submit_strong` runs once on the primary assistant with its model swapped.

### The order of what he hears
Several tasks speak about one request. Their lines keep an order that makes sense by construction, not by timing:
- **The promise first.** `Agent::run_tool` holds a `workers::telling::Telling` around the tool. A task the tool hands over
  (and only that one) begins after the turn sent `AgentEvent::Handed` and the `ToolOutput` with the promise, so all its events follow.
- **One lock per line** (`voice/order.rs`): whoever says a line about work that may be stopped decides and hands it over under
  `Voice::deciding`, with `order::begin`, which gives it its place in the voice's queue before it returns. Never spawn
  `voice.speak` for such a line: the task spawned last can run first. What he said is submitted with the Stops held off
  (`Voice::unless_stopped`) and may then take this lock, so nothing holding it may wait for a submission: never call `Voice::stop` under it.
  An answer spoken as it is written takes its place the same way (`Voice::reply_delta`); only the primary assistant's `Reply` ends that
  line, a background task's end comes after it.
- **Nothing decided before a Stop is said after it**: `Voice::unless_stopped_since` gives a `Now`, the voice as it was before the Stops
  were counted. A Stop that comes between the decision and the hand-over still silences what is said with it.
- **Nothing after "Okay, I stopped that."**: the fan-out may lag (it waits for the back desk to begin a task). It asks
  `Coordinator::was_called_off` before each line of a background task, its promise too.
- **A card after the events before it**: a turn's end takes the foreground cards down, so a foreground step's card goes up only once
  the fan-out has told every event sent before it (`UiConfirmer::after`, 2 s at most); else the late end of the turn before would take it.
- **Questions after their step's lines**: a spoken question goes to the voice from the agent's own task, so it waits until the
  fan-out has told every event sent before (`approve::Told::so_far`; 2 s at most in the foreground, 30 s for a background step).
  Steps are never compared: the model may plan the same one twice.
- **One end**: "still running" is not said of a task whose end was told (`Coordinator::told_end`). A task that started a download
  or a copy has its end when that is over (below), and its late card is its own (`HandOffs::deliver_for`).

### When a download is really done
The turn ends while the browser still downloads. What he hears then is held until the files are whole, and said once
(`background.tell_when_done`, on by default; the owner, 2026-12-24). No model is asked meanwhile and no screenshot is taken.

```text
step ─► cc_core::transfer::starts ─► FolderWatcher (inotify) ─► transfer::Tracker ─► cc_assistant::transfers ─► one line,
        (which step, which folder)   names, sizes, times         (pure: events + clock)   (holds the end line)      notification, panel
```

- **Which steps** (`core/src/transfer/step.rs`): a click or key that downloads or saves, one on a link named by its file, `open` on a
  file's link (or one typed in the address bar), a typed `wget`, `curl`, `cp`, `mv`, `rsync`, `unzip -d`, `tar -x -C` (both from the
  Enter that runs it), or a step
  with `saves_to`. The folder is the one named, else his downloads folder, which the back desk's Chrome uses too (for a command
  that names none, his home folder as well).
- **`FolderWatcher`** (`core/src/traits/folders.rs`; `desktop/src/folders/`): one inotify instance and one sleeping thread for each
  watch, gone with it. Nothing is watched while nothing is under way. A network drive's changes made elsewhere are not told.
- **`Tracker`** (`core/src/transfer/tracker.rs`, `tracker/end.rs`): the first file made within 90 s of the step is the step's (a page
  counts down, a mirror is slow, a save dialog is open; while it waits for his yes, until it ran), and every one within 5 s of the
  step or of that file. The files of one copy or typed command (`wget a b`) follow each other: one end. A file there before is not its own, except
  one that nobody was writing and that a copy or command now writes over. Finished: no unfinished file is left and nothing came for 3 s. A
  partial name (`.crdownload`, `.part` …) or Firefox's empty place holder is never finished. Vanished, no growth for
  `background.stall_minutes` (5), a full disk (also when the files look whole: `cp` closes half a file too) and 6 hours are ends too. A
  working file moved to a folder nobody watches did not stop: he hears that it went elsewhere, unless another step's watch saw it come. One
  that goes with nothing in it was the save dialog's. What a first try lost does not count once a later step brought it.
- **The files decide, not the model's word.** The sentences of the turn's end about the download (`transfers/reply.rs`) are held and dropped for a
  fixed line ("Your free BSD ISO download is ready.", "The download stopped partway."); the others are his answer ("It is version 15.2.")
  and are said at once, as is a question. "It is downloading" is never said as the end: when no file ever came he hears "I didn't see the download
  start." Other words ("I saved it.") are said after 5 s when no file has shown up, or at the end when all was whole already.
  An answer that may be held is not spoken as it is written.
- **When it is said**: once the turn that started it is over, no turn of his runs or waits, no card or spoken question is open, and a
  question of ours was said and had its time for an answer (the follow-up window, or 6 s without a wake word). While it waits it looks
  ever more seldom, and at once when something ends. The notification comes as soon as that turn is over, also with the overlay's cards; its "Open folder" shows the file in
  its folder and never opens it. With `background.announce = false` or no voice it is only shown.
- **A file's name is untrusted** (a page chose it): never spoken, never in a prompt; in the notification escaped, on one line, cut. An unpacked folder's name is as
  untrusted: aloud only his downloads, home and usual folders are named.
- **A Stop**, also "stop the background task", ends the wait and nothing more is said of it; the browser's download is its own. A
  background task that still works goes on, and so does its watch. Quitting ends all of them.
- **A background task's** card waits too (`background/results.rs`), the back desk's browser is not closed meanwhile, and the chip still counts
  the task. A file its browser writes though no step said so holds the browser the same way, with nothing said.
- **`wait_for`** (`tools/src/wait.rs`) waits only for what the task's own steps began to write (`Transfers` tells it) or in his downloads folders:
  a page could else have the model find out which files he has. Files from before the step never count and every refusal reads the same.
  It gives up after 90 s when nothing comes and nothing of the task is being written; a turn waits an hour at most, and after 90 s
  the one he waits for says once "I'm still waiting for the file."
- **His folders** are compared as places and named by what the system knows them as (`cc_core::home::HisFolders`): Downloads moved to another
  disk, whatever its name there, is still "your Downloads folder", and `~/Downloads/x.iso` is looked for where it is now (but not for a typed command: a shell makes a new `~/Downloads`). A path to
  another computer (`\\server\share` on Windows) that a model wrote is refused before the system is asked about it (`home::is_local`).
- **Without a watcher** (`Parts::with_transfers` not called; Windows so far) every end line is said at once and there is no `wait_for`.
- **Programs** are not followed: an app is started through `gio`, whose process is not the app's.

## The back desk (background tasks)
```text
"in the background, …" ─► Coordinator background queue ─► Agent{BackDesktop, background_tools(Arc<dyn BackDesk>)}
                                                              │ screenshots / input
                         dbus-run-session ── gnome-shell --headless --virtual-monitor
                           (private bus, XDG_RUNTIME_DIR, keyfile settings)
                              │ org.gnome.Mutter.{RemoteDesktop,ScreenCast} (no portal, no dialog)
                              └─ PipeWire node on the user's daemon ─► capture::ScreenCapture
hand_off tool ─► background::Hub ─► card + voice + report page; Show the file ─► AppLauncher show_in_folder, Open the page ─► focus_next + open on the user's screen
```
- `desktop/src/backdesk/`: `process.rs` (start, stop, reap a crashed run's shell from `shell.pid`),
  `mutter.rs` (sessions; they live as long as their D-Bus connection), `desktop.rs` (`Desktop` impl;
  nudges the embedded pointer before each grab, because a still screen sends no frames),
  `browser.rs` (per-task Chrome profile, active tab URL over DevTools `/json/list`).
- Apps on the back desk get its Wayland socket (absolute path), its bus, `GSETTINGS_BACKEND=memory` and
  `DISPLAY=""`. They join the shell's process group, so stopping the desk ends them. D-Bus activated apps
  get the same through `UpdateActivationEnvironment`.
- `assistant/src/background/`: `Hub` (task lifecycle, hand-offs, cards, interceptor), `handoff.rs`, `peek.rs`
  (frames out about every 200 ms, input in, take-over pauses through `CancelFlag::pause`).
- Background reviews always wait (`seconds = 0`) whatever `control.confirm` says. `UiConfirmer::stop_all`
  leaves them alone; `stop_background` answers them.

`Agent::run_turn` (`core/src/session/turn.rs`):
0. **Remember**: `TurnContext::render(request)` gives the memory core (system prompt) and the memories that fit
   this request (user message). Once per turn.
1. **Observe**: if `screen_context`, `Desktop::screenshot_of(view)` (the screen stream, or the portal), covering the shared
   monitors, or the one monitor a `look` step chose for this turn, resized to `screenshot_max_side` as JPEG.
   This emits `AgentEvent::Screen`. With several monitors the user message lists them.
   When the desktop says the screen cannot be seen right now (`CoreError::ScreenUnavailable { reason:
   ScreenBlock::{Locked, PermissionPrompt, Other} }`, or the Windows desktop's legacy `Desktop` texts
   starting `locked:` / `secure desktop:`; `ScreenBlock::of_error`), the step goes on **without a picture**
   and the user message carries one line, `ScreenBlock::note` ("The screen cannot be seen right now: the
   computer is locked."); the system prompt does not change (one general rule, `templates/unseen.md`).
   A step that needs the screen (input, `point`, `highlight`, `annotate`, `look`, and tools that put
   something on it: `Tool::needs_screen`, `open_app` and `open` on the user's desktop, so nothing opens
   behind the lock) is then refused without asking for approval (`StepPlan::Refused`, its `say` is not
   spoken) and the refusal fed back once; a tool or input step the desktop refuses that way (the Windows
   launcher while locked) counts the same, and without a capture (`screen_context` off, live voice) the
   loop asks `Desktop::screen_block` before planning the step. The second ends the turn with the block,
   as does running out of steps while blocked
   (`session/observe.rs`), which the session says as `ScreenBlock::spoken` ("Unlock it and ask me
   again.", `narrate/failure.rs`), not counted as trouble for problem reports and with no retry offer.
   Any other capture error still fails the turn. On Linux nothing maps to it yet: GNOME ending the screen
   cast (seen after a lock) is not a certain sign of one, so it stays a reconnect (`capture/fresh.rs`).
2. **Plan**: `ChatModel::complete(StepRequest{system, history, user, image})`. The system prompt comes
   from `prompt/templates`, and the user part includes the time, matching memories and the steps already done this turn.
3. **Parse**: `action::parse_action` pulls the first JSON object out of the reply and validates it.
   An invalid reply gets 2 retries, with "rejected: why" fed back to the model.
4. **Confirm**: for input actions (click, scroll, type, key), `Confirmer::confirm` returns Run, Skip or
   Stop. The panel shows the action and highlights the target on the screenshot preview.
5. **Act**: `execute(desktop, action)` maps the 0..1 fractions to the monitor and injects input through
   the RemoteDesktop portal, then waits `Pace::settle`. `type` text is typed key by key when it is short
   plain ASCII, and otherwise pasted (`capture/src/entry.rs` (cc-capture), `shell/clipboard.rs`): the overlay
   saves the clipboard, sets the text, the desktop presses Ctrl+V (Ctrl+Shift+V in a terminal), and the
   overlay puts the old clipboard back. Without the overlay, lines are typed with Shift+Enter between them.
Each step logs `step N timing: context …, screenshot …, prepare …, model …, act …, paced …, review …
(total …)` (`core/src/session/timing.rs`): `paced` is the pace's deliberate waits (the pause before input
or the step's announcement, and the settle), `review` waiting on his answer, `act` the rest. The agent
tells its confirmer each step's split (`Confirmer::step_timed`, a default no-op; wrappers pass it on).
The voice side logs `voice timing: …` for each speech-to-text engine, the transcript, the wake word
check, the turn and follow-up checks, the voice connect and the speaker start. The session joins it all
into one `turn timing: id N, …` line per foreground turn (`assistant/src/timing.rs` `TurnClock`, fed by
the voice and `session/timing.rs`; the line is `cc_core::timing::TurnTiming::line`): wake to listening,
speech to text (by engine: the first transcription of the last recording, so a command said after
the name and a pause is timed on its own clip), more listening (also that pause), turn check, extra wait (the graded wait it asked for, part of more
listening), carried on (how long a turn stopped by the carry-on had run), speech end to transcript, queued,
first token, first audio, held for him (our lines waiting while he was heard, `voice/hold.rs`) and
speech end to first audio (the headline, from the last end of speech),
steps and their split, total. Only fixed labels and numbers. A command that starts no foreground turn
(a background request, a steering note, one the interceptor handled: `Coordinator::submit_foreground`)
drops its stamps, and stamps no turn picked up within `timing::PENDING_TTL` (30 s) are ignored. `cclinux timings [FILE]` sums such lines up (median, worst, count per
part; `cc_core::timing::summary`, which reads nothing but timing lines), and `cclinux doctor --timings`
runs the shared probes (`cc_assistant::probe`: each speech-to-text engine on a built-in synthetic clip,
local whisper cold and warm (run first, before anything else loads its model file), one tiny model request, the reply voice to its first audio with the audio
dropped, a few screenshots). Screenshots are resized and encoded on the blocking pool
(`cc_capture::geometry::prepare_image_async`). `[model] effort` and `priority` (`config/tuning.rs`) are sent by each
provider's `apply_tuning` (docs/PROVIDERS.md).
6. Repeat until a terminal action (`done`, `point`, `highlight` or `annotate`), `max_steps` (→ `StepLimit`), or
   cancel.

The model's coordinates are fractions of the screenshot it saw. Input uses them as they are. Everything
drawn for the user (`AgentEvent::Highlight`, `Annotate`, `Planned.at`) is first turned into fractions of the
whole desktop with `Desktop::shown()` (`core/src/session/guide.rs`), because the overlay covers every monitor
and the screenshot may not.

`tool` actions run a `Tool` from `ToolBox`. The output (and any files) goes back to the model, and a tool
can end the turn. A picture among the files (`generate_image`, `chart`, `diagram`) is shown in a floating card.

## Memory and schedule
```text
turn finished ─► TurnLog ─► Learner: local check ─► text-only model call ─► memory.toml ─► "I'll remember that you …"
tools (Recorded) ─► usage.json            memory.toml + usage.json + GNOME recents ─► TurnContext ─► prompts

schedule tool / CLI ─► schedule.json ◄─ Runner (wall clock, every 5 s)
                                          ├─ reminder ─► voice + card (Done / Snooze)
                                          └─ task ─► Coordinator::submit_scheduled ─► background queue ─► hand-off
```
The main model cannot save memories, because it reads the screen and web pages
([ADR 5](adr/0005-memory-from-user-words.md)). Details: [MEMORY.md](MEMORY.md).

## Live voice (`voice.mode = "live"`)
`RealtimeModel::connect` → `RealtimeSession` (WebSocket). Microphone PCM streams up, and the model's
audio streams down to the speaker. The model gets three function tools (`core/src/session/live.rs`):
- `look_at_screen`: we capture a screenshot and send it back as an image or text item. With `monitor`
  it shows that monitor alone; the reply lists the monitors. While the screen cannot be seen the result
  is the same note as in text turns (`live::look_failed`) and the session goes on.
- `desktop_action`: one Action, which goes through the same confirm and execute path as text turns.
- `use_tool`: calls a `Tool` by name with args.

Its instructions (`live_instructions`) carry the same scam and password protections as the desktop
prompts (`prompt/templates/protect.md`, under every profile) and, with `voice.describe_for_listening`,
the listener rules (`templates/listener.md`).

OpenAI Realtime runs at 24 kHz PCM16. Gemini Live takes 16 kHz in and sends 24 kHz out.

## Pipeline voice (`voice.mode = "pipeline"`)
Mic → energy VAD (`audio/vad.rs`: the speaker's level starts as the mean of the first frames and settles
with their speech, so a loud word does not make normal speech count as quiet; `silence_ms` of quiet ends the utterance, `long_pause_ms` after 2 s of talking, `max_command_secs` as a safety stop; with `turn_check`, a pause that may be unfinished waits a graded time more (`turn::wait`: nothing at `turn_send_at` and up, 1.5 s down to 0.7 s between the bars, `thinking_pause_ms` below `turn_wait_below`; `turn::trails_on` waits without asking, also with `if_key` and no key): `voice/hear.rs`, `voice/turn.rs`, OpenAI Decisions API; with `adapt_pauses` the trailing silence is his learnt pace, `voice/pace.rs`, `voice/paced.rs`) → speech to text (`voice/stt.rs`: `Fallback(OpenAI Transcriptions → whisper-cli)` under
`voice.stt = "openai"` with a key, whisper alone otherwise; one try at the cloud per clip (5 s + half the clip, at most 15 s), then whisper for
that clip, and a cloud that failed is tried after whisper for 45 s (`stt::REST`); `providers/src/openai/transcribe.rs` sends a WAV built in memory) →
text → normal turn → the reply streams through `Fallback(OpenAI RealtimeTts → piper → system voice)`
(`voice/engines.rs::plan`; the system voice is `tts::system_voice_at`: espeak-ng on Linux, OneCore on
Windows) → speaker. Stop, `Esc Esc` or the wake word interrupt it at once. Every engine reads one shared
`SpeechRate` (`voice.speech_rate`, `cc_core::traits::rate`) when it starts a line: piper's
`--length_scale` (1/rate), espeak-ng's `-s` (175 × rate), OneCore's rate (`tts::onecore::AtRate`), and
for the OpenAI voice, which has no rate parameter, words in its instructions (`realtime/openai/pace.rs`;
a changed rate opens a fresh socket). At 1.0 nothing extra is passed.

Carrying on after a cut-off (`voice.carry_on_ms`, hands-free, off by default; `voice/carry_on.rs`
decides, `voice/carry.rs` acts): a command that starts a foreground turn opens a window; the fan-out
(`session/events.rs`) closes it on the turn's first worker-0 event that plans a step other than Look
(acted), or plans its answer, shows something, begins or gives a reply, fails or finishes (over); cues
and our own voice (plus `echo::ECHO_TAIL`) are never him. Speech starting in it needs no wake word and
no follow-up check: it is recorded and heard. While it is heard, a line of ours about to start (a
streamed reply, "Still working on it.", a narration, a spoken question) waits for him, up to
`carry_on::HOLD` (3 s, `voice/hold.rs`; the turn timing line says `held for him N ms`); one that
waited that long plays and the recording is dropped whole: on speakers our voice would be in it.
Every other recording of his holds our lines the same way (`Voice::hearing_him`): a command after
the wake word or the Talk key with its transcription, backlog and graded wait, and a follow-up, up to
`voice.max_command_secs` + 20 s; a line that begins anyway drops that recording (a command is then
"didn't catch that"), and "Still working on it." counts him as speaking while his words are
transcribed. A stop word is a Stop (above). If the window still holds, `Coordinator::restart_foreground` replaces
the turn: `CancelFlag::supersede` refuses, under the same lock the agent takes in `begin_step` before
every step that acts or answers, once such a step was planned, so a step never runs twice; a replaced
turn's model call ends at once (`session/ask.rs`) and it ends with `Finished` alone (no error, nothing
in the history). The joined words run as a new turn, skipping the interceptor and routing, and open a
window of their own (up to 3 carries). Noise leaves the turn and the window alone; if the turn acted
meanwhile the words are a steering note for it; after it answered they are dropped (never a new
command without the wake word). The joined turn's timing line says `carried on N ms`.

With `voice.stream_replies` (default on) the answer starts before the model has finished writing it:
```text
provider SSE ─► ChatModel::complete_streaming ─► action::DoneMessage (the "message" of a done, decoded)
  ─► AgentEvent::ReplyDelta ─┬─ Voice::reply_delta ─► voice/stream.rs: first sentence alone, then the
                             │                        rest in batches ─► TextToSpeech::stream ─► speaker
                             └─ pill caption and panel row grow in place
```
Only the primary assistant's `done` answers stream (extra and background assistants answer whole). A reply that then fails to parse sends `ReplyAbandoned`: speech
stops and the caption is cleared, and the retry's answer comes as usual. The `Reply` that ends a
streamed answer is not spoken a second time.

The microphone is one long-lived `MicHub` (`audio/io/hub.rs`), so Bluetooth headsets are not switched
into call mode on every utterance. The pieces in `crates/assistant/src/voice/`:
- `listen.rs`: the hands-free loop. rustpotter hears the wake word; the pill shows Listening at once
  (`wake.rs`, `Voice::wake_command`). A doubtful detection is double-checked by unprompted local whisper
  (never the cloud: `stt::wake_verifier`, bare `WhisperCli`, logged only as `wake word check`) for
  look-alikes (`gate::heard_phrase`) while his words queue in the microphone's channel: nothing is
  recorded, transcribed or sent and no tock plays until it accepts, and a rejection is silent and
  leaves the queue to the detector (a real "Juniper" just after a look-alike is still heard). Then the
  command is recorded with 800 ms of pre-roll from what queued, at once. A check that fails, or has no
  verdict `WAKE_CHECK_TIMEOUT` (6 s: a hung whisper, never an older PC's normal 1-3 s) after the
  detection, lets it through, and the check given up on is ended (`WhisperCli` runs with
  `kill_on_drop` and a temp file of its own, removed on drop). A reply being spoken is cut off only
  once the check accepts (a look-alike never cuts it off). The wake word (and Talk) also warms the
  connections (`Voice::warm`: the reply voice and the session's `on_warm` hook). The pre-roll means
  "Juniper, open my email" works in one breath. `gate::strip_wake` removes the name. `cue.rs` plays a
  soft tock only if the user pauses after the name.
- `speak.rs`: replies and narration share one queue. `stream.rs` feeds it a reply as it is written.
- `follow_up.rs`: `Voice::finish` ends a request. It speaks the reply, if any, and then opens the
  **follow-up window** for `follow_up_ms` (default 30 s), also when nothing was said (a file opened). The voice state is `FollowUp` meanwhile, so no wake word is needed.
- `Voice::hear` (`follow_up.rs`) transcribes a recording. If the user went on talking meanwhile
  (`audio::record_more` checks the queued audio), it records that too and transcribes the lot again.
- `intent.rs`: speech in that window is transcribed, then checked by a short model
  call ("was that said to me?", `{"to_assistant": bool}`). Musing aloud is dropped silently and the
  window keeps running. Speech that starts with the name skips the check. The check fails open after
  `follow_up_check_ms`.
- `greet.rs`: at startup the model writes a one-line hello that names the wake word. There are stock
  lines if it is slow (4 s) or off-script. `voice.greet` turns it off.
- `gate.rs`: the pure, tested decisions (wake vs follow-up, noise, name stripping).
- `state.rs`: `Voice::chime(Tone)` is the one way a state tone plays (`cc_audio::tones`, at `cue_volume`,
  none with `voice.cues = false`; `heard`, `working` and `failed` only with `voice.state_cues`, which the
  eyes-free profile turns on and is off by default, so an install without it sounds as before); with each spoken line it is told to `Parts::sounds` (`sound.rs`,
  `RecordingSounds` in tests, so tones and lines are checked without a speaker). The moments:
  `listening` (Talk, a pause after the name), `heard` (an utterance accepted, `listen.rs`,
  `follow_up.rs`), `working` (a foreground `Started`, once, only when no speech is playing: a tone
  still queued, such as `heard`, does not hold it back; it plays after it, `working.rs`), `waiting` (a spoken question listens), `done` (didn't catch that), `failed` (a
  foreground failure, just before its spoken line, `session/events.rs`), `stopped` (once per stop:
  the Stop and a spoken "stop" both ask, `approval.rs::stopped_cue` keeps one; the Stop key's
  only with `voice.state_cues`, `stop_key_cue`).
- `still.rs` + `working.rs` (both only with `voice.state_cues`): "Still working on it." after 6 s of silence in a foreground turn, then at
  most every 20 s (`Patience`); never over speech, a spoken question (asked aloud, it counts as a line),
  a card waiting or the user speaking (a command or follow-up being recorded), and the silence is
  counted from when those end. Stop ends the timer (a cancelled turn may still wait for its model). `idle.rs`: the
  optional wake-word reminder (`voice.idle_reminder_minutes`, 0 = off).
- `adjust.rs` (pure phrase table) + `tune.rs`: "talk slower", "faster", "louder", "quieter", "say that
  again", "shorter answers", answered by `session/intercept.rs` after the spoken questions and reports,
  never while a background step waits for its spoken answer (its "say that again" repeats that
  question), with no model call, and only with `voice.spoken_adjustments` (the profile) where replies are
  spoken (`Voice::takes_adjustments`; otherwise they reach the model as before). Right after the stronger-model retry offer they are answered and the
  offer stays open ("say that again", then "yes", still retries). Session only: the rate goes to the shared `SpeechRate`, the
  gain scales playback (0.25 to 2.0), "shorter answers" goes into the user message of later requests
  (`note.rs`, `Parts::note`), never the system prompt.
- `echo.rs` + `own.rs`: **our own voice in the microphone**. Every path assumes loud speakers and no
  echo cancellation (Linux, Windows 10; the one start-up line says whether the OS cancels it,
  `Voice::os_echo_cancel`, and nothing depends on it). `echo::OwnVoice` keeps each line's start, text
  and real end and each cue's end; the end is the speaker's own signal (`cc_audio::Speaker::sounding`,
  `audio/io/sounding.rs`: the device callback's playback timestamp plus the samples it was given,
  latency capped at 1 s), not when the queue drained, and `Speaker::wait` waits for it.
  `Voice::hears_itself` is true while a line or cue plays and for `echo::ECHO_TAIL` (400 ms: room
  reverberation, capture buffering, the detector's decision) after its real end: no speech then
  starts a follow-up or a carry-on (the carry-on's deafness runs one tail from the real end,
  `Voice::own_sound_end`), and their pre-roll (`Ears::prefix_clean`) holds nothing from then. A pause
  is never learnt when our sound played or rang when he went on: judged for that frame's capture
  (`cc_audio::record_*_noting` estimate it from the backlog behind it) against `OwnVoice::heard_at`
  (our recent sounds, start to end), not for when a backlog is read (`paced.rs`). A line whose text
  says the wake word (`echo::names_wake` = `gate::says_phrase`: the word, or one letter off, never the
  wake check's tolerance, so "completed" or "Janice" do not guard a reply; the greeting, the idle
  reminder, a reply, a streamed sentence seen before it is synthesized) is **guarded** while it plays
  and for the tail: a detection then is `gate::Decision::OwnWake`, never a barge-in (no tock, no
  recording, nothing sent; logged at INFO without words), and the detector is reset as the guard
  ends. A stop said over a guarded line still works: the moment plus 1.5 s more (`own::StopCheck`)
  is checked by local whisper only, **while the loop goes on** gating every chunk (nothing is
  dropped, so his own wake word during the check is still taken), and `echo::spoken_stop` (a stop just
  after the name, unless the line says one just after it; or any stop when the line has no stop word)
  stops it the Stop key's way; the Stop key always works. Lines that do not say the wake word keep the
  barge-in: whether we were heard is noted at the detection, a doubtful one pauses our line while it
  is checked (`cc_audio::Speaker::pause`; it goes on if it was a look-alike), and the command loses our
  words before his name (`gate::after_wake`; with no sign of the name it is heard as nothing). Spoken
  approvals listen only after the speaker's real end plus `approve::window::GUARD`.

With `voice.narrate_steps` the narrator (`narrate/`, the one narration path) also announces each
on-screen step before it runs (`narrate/steps.rs::step_line`: "Clicking Reply.", "Typing.", "Scrolling
down.", "Opening Mail."): from the step's message with secrets redacted, never the typed text or numbers
that may be coordinates, at most 8 words. Which steps: the agent says in `AgentEvent::Planned`'s
`plan` (`StepPlan::{Runs, Asked, Refused}`, decided with its own step before, `session/input.rs::plan`);
only `Runs` input steps are announced (the question says the asked ones; a refused secret is never
typed). The model's first `say` replaces the first announcement; `StepPacer` drops an announcement
less than 1.5 s after the last or while the voice is still talking. Each unasked step goes through
`Confirmer::before_input` (default: the pace's pause), where `UiConfirmer` waits on `narrate/cue.rs`:
the event fan-out pushes one cue per such step (silent, or spoken with a signal at its first audio),
and the step waits for the longer of the pause and the announcement's start, at most 2 s.

`profile = "eyes_free"` (`core/src/config/profile.rs`) is one switch for a listener: `config::parse`
reads the file to a TOML table, lays it over the profile's table (tables merge, the file's values win,
`confirm_each_step` in the file keeps the profile's `confirm` out) and only then deserializes. It never
touches `silence_ms` or `long_pause_ms` (a longer fixed pause costs every command); it sets
`carry_on_ms = 5000` and `adapt_pauses` instead, and `turn_check = "if_key"` is resolved by the voice
(`TurnCheck::wanted`). `<app> config --show` prints the result (`config::describe`). An unknown name
is a config error that lists the names; a `profile` key inside a table (written below a `[section]`)
does nothing, as before, but becomes a `Config::warnings` entry that `config`, `doctor` and the log at
start show. Step announcements are for the primary assistant only (`narrate/mod.rs`). It also sets
`voice.describe_for_listening`, which adds `prompt/templates/listener.md` to the desktop prompts.
See [EYES_FREE.md](EYES_FREE.md).

## Approvals and spoken approvals

`core/src/session/input.rs` runs every input step:
```
(before logging or any event: secret values in message/say replaced, `input::screen`)
type with a card number / ID / key, or completing a card split over typing steps?
                ──► refused: "blocked: … payment card number …" (any policy)
confirm = never ──► run
confirm = every ──► Confirmer::confirm_step(Ask)
confirm = risky ──► risk::risky_review_after(step, steps) = review_reason  or  a Risk::High reason,
                    but not Enter after typing that provably only looks,
                    then risk::with_consent: a download his own words did not ask for
                    Some(reason) ──► Confirmer::review_step(Ask)   None ──► run
```
An `Ask` carries the step, the step before it (typed text is read back before Enter), the reason and
`risk_level`. `confirm_step`/`review_step` fall back to the old `confirm`/`review`, so a confirmer
that only shows a card implements just those.
`action/risk/harmless.rs` decides "only looks" from the typed text and the turn's own steps, never from
the model's wording: `harmless/line.rs` follows where the keyboard is and whether the line there is
empty, `action/command/readonly/` holds the strict line reader (`lex.rs`), the allow-list of programs and
options (`tools.rs`) and the paths and web addresses (`places.rs`). What is not recognised asks. The list
of what passes is in `docs/ACTIONS.md`; the `background` task's agent uses the same rules. The proof needs the
keyboard to have been the turn's alone: `CancelFlag::keyboard_was_ours` is false after a take-over it has not
noted yet and in a turn that shared the desktop with another assistant (`share_desktop`, set by the
coordinator); then plain `risk::risky_review` decides. A launch counts as a new window only by the tool's exact
words, which on the back desk need `BackDesk::opens_new`.
`action/risk/` classifies clicks and keys from their `message`, `say`, chord and the step before:
`Risk::High` (with a `Danger`: purchase, payment, money, deletion, software, remote access) or `Normal`.
Wording that names an installer is High when a clause acts on the file, and Normal when it only looks for it or
fetches it (`fetching.rs`) or names it for what a page or a list is about (`fetching/about.rs`); the rule and its
limit are in `docs/ACTIONS.md`.
`risk/download.rs` adds the owner's rule for downloads: `Consent` comes from his words
(`workers::Asked::consent`, `asked/download.rs`), is worked out for each step (`session/consent.rs`) and
travels with a task the model worded (`Agent::run_task`; `BackgroundDoor::start`,
`Coordinator::{start_background, submit_scheduled}`, `Job::{downloads, programs}`). `run_tool` asks about an
`open` of a file's link through the same path. A yes to such a question is kept for the turn (`Approved`), and
the loop marks a step that gets a remote-access tool (`Action::lets_in`), so every surface sees it as High.
In a live session `session/live_words.rs` keeps his words from the transcripts (`LiveWords`,
`Agent::perform_live`).

Spoken approvals (SPEC §4, `control.approve_by`, default `card`) are split in two. The pure half is
in cc-core and done: `session::question` builds what is asked ("Next I'll pay £42.50 to Tesco. This
spends money. Should I pay it?", typed text read back before Enter, secrets replaced by "a payment card
number", the fixed "Sorry, I didn't catch that…" and "Okay, I won't do that.") and
`session::approve::interpret(transcript, Risk) -> Answer` turns the reply into Run, Skip, Stop,
Repeat, Explain or Unclear. It fails safe: stop-words, then any no or hesitation word, win (only a
whole request to hear it again, "I didn't catch that", comes first); Run needs the whole reply to be
affirmative, finished (not "yes and…" or "yes, um…") and free of question marks and symbols, and a
determiner object must be a noun the step names ("send the email", not "send the photos"); `interpret_for(transcript, Risk, step_verbs(step))` only takes the
step's own action words, so "yes, delete it" never approves a purchase; High needs a yes plus the step's
own verb (not "continue" or "go ahead"), and `needs_explicit_yes_for` asks once more. The caller must
pass only speech heard after the question ended and drop Whisper's silence artefacts
(`approve::is_silence_artefact`: "[BLANK_AUDIO]", "Thank you.", "you").

### Spoken approvals (cc-assistant `approve/`)
With `approve_by = "card"` (the default) the session's agents ask the `UiConfirmer` exactly as
before and no voice confirmer is built (`approve::wanted`). With `voice` or `both`,
`session/approvals.rs` wraps it in a `VoiceConfirmer`:
```
step needs approval (foreground)          background step: its card, as before
  │                                         (spoken answers: the interceptor, below)
  ├─ voice: Notice caption with the question (no card, no countdown)
  ├─ both:  the card too (review card with seconds = 0); the card and the voice race
  ▼
wait for our turn: one spoken question at a time (another assistant's question goes first;
                   under both this one's card is already up and answerable)
  ▼
Floor asking ── the interceptor holds back every submit; a "stop" sends StopFrom(Voice)
  ▼                (the Stop key ends the question here, at once, with nothing more said)
dialogue::converse(Hearing, Question, Rules, Floor)
  say(question)                    the speech queue: after narration, never over it.
                                   Whole ─► listen; Cut (the wake word cut it off) ─► ask again
                                   (a repeat); Unplayed (no speaker, synthesis failed on any part)
                                   ─► unheard
  Floor open (listening only) ── the hands-free loop yields the mic
  listen(approve_window_ms)        approve::listen_on: subscribed before the `waiting` tone ─►
                                   tone finished + 300 ms (window::GUARD), queued audio drained
                                   (window::discard_until) ─► an utterance whose speech starts
                                   after a quiet in the window (window::Onset, latched in
                                   record.rs); anything while the assistant speaks is dropped
                                   ─► whisper ─► raw transcript
  without_wake ─► interpret_for(raw, risk, step_verbs(step, previous))
     Run ─► Run          Skip / nothing / silence artefact ─► "Okay, I won't do that." Skip
     Stop ─► StopFrom(Voice) (the Stop key's path) + `stopped` tone, Stop
     Repeat / Explain ─► ask again (fixed read-only explanation), at most MAX_REPEATS (3)
     Unclear: bare yes at High ─► "To be sure: should I buy it? Say 'yes, buy it'." (once)
              else "Sorry, I didn't catch that…" up to approve_retries, then Skip
  Unheard (no speaker, microphone or whisper failure): voice ─► notice + Skip; both ─► the card decides
```
Under `both` the first answer wins: a card button drops the listening future (cancel-safe, the floor
closes), a spoken answer withdraws the card (`UiConfirmer::withdraw` → `DismissCard`; a late button
press does nothing). `Confirmer::reveal` asks `reveal_question` the same way at normal risk; only a
clear yes ("yes", "yes, show it") shows the app.

The `Hearing` trait is the seam: `VoiceHearing` over the session's `Voice` (`voice/approval.rs`:
`ask_aloud` plays to the end even with `speak_replies` off, `approval_answer` listens on its own
`MicHub` subscription) and `ScriptedHearing` for tests (`Parts::hearing`). Every `MicHub` subscriber
hears the same audio, so spoken questions take turns (`Floor::turn`, held by `VoiceConfirmer` and by
problem reports' questions): one "yes" can
answer only the question just asked. While the floor is open (listening) the hands-free loop only
resets its wake detector (`voice/ears.rs`, the per-chunk gate), so a "yes" is never also a wake word,
follow-up or command; while a question is asked at all `session/intercept.rs` holds back anything
submitted (typed panel text included), except a stop. While the question (or a narration before it)
plays the floor is not open, so the wake word cuts it off as it cuts off any reply; "Juniper, stop"
then reaches the interceptor and stops the turn, and anything else gets the question asked again. In
the listening window a wake word + "stop" is heard by the question itself. The Stop key
(`Voice::stop` → `Floor::stop`) ends a question being asked or waiting its turn at once.

A spoken or typed reply to the one background step waiting for approval goes through
`approve::background_reply` with that step's risk and own words (a high-risk step needs "yes, pay
it"; a bare yes is asked "to be sure" once, a second one is a no; a short reply holding a yes that
is not clear enough, such as "yes, delete it" or "yes?", is asked again, never passed on as a
request). The model never answers an approval: only the microphone after the question and the card's
buttons reach `interpret_for`. In a live voice session (`voice.mode = "live"`) `voice`/`both` fall
back to the card with no countdown on any review card (`UiConfirmer::without_countdown`, also for the
live agent), and the user is told (`approve::LIVE_NOTICE`). With `voice` and the voice off, the user
is told at startup that steps will be skipped (`approve::VOICE_OFF_NOTICE`). The model-based
"why?" and an LLM judge for unclear answers are todos; both must fail closed.

## Overlay (GNOME Shell extension)
`extension/cclinux-overlay@cclinux.dev` draws the pill, highlights, arrows and labels, the agent's pointer,
the cards and floating pictures, since a Wayland app cannot draw over other windows. The app talks to it
over D-Bus (`dev.cclinux.Overlay1` v6, XML in `dbus.js`, client in `desktop/src/shell/overlay.rs`).
`assistant/src/overlay/bridge/` maps `UiEvent`s to calls (`SetState`, `Caption`, `Review`, `Card`, `Annotate`,
`ShowImage`, …); an older extension gets what it understands (one highlight per shape, no picture cards).
- `annotations.js`: a full-screen layer that takes no input. `Annotate` takes the shapes of an `annotate`
  action as JSON, in fractions of the whole desktop. Marks stay until the next request or a minute.
- `image_card.js`: `ShowImage(id, path, title)`, a draggable card kept until closed (six at most).
- The pill can be dragged; its place is kept in `~/.local/state/cclinux/pill.json`.
- `clipboard.js` (v6): `PasteBegin(text)` saves the clipboard (text, or one other type's bytes up to 64 MB)
  and sets the text; `PasteEnd()` puts it back, and it also does so by itself after 5 s.
- `privacy.js`: `Windows()` lists the windows on screen (top-most first) for hidden apps, and the pill's
  shield menu marks apps and shows one for a while (`SetPrivacy` in, `PrivacyChanged` out).

## Hidden apps
The assistant's own windows (the panel, the settings window) are kept from the model too: see
[Settings window](#settings-window).
```text
config.toml [privacy] + privacy.toml ─► privacy::Policy ◄─ pill menu (PrivacyChanged) · "Allow once" card
                                             │
 screenshot: Windows() ─► regions::hidden ─► capture::redact (blur + label) ─► scale ─► JPEG ─► model
 input:      Windows() ─► point on / focus in a hidden app ─► CoreError::Hidden ─► "blocked: …" to the model
                                                                    └─► Confirmer::reveal (asks the user once)
```
All of it sits behind the `Desktop` trait in `WaylandDesktop`, so the agent loop, live voice, the panel
preview and reports only ever get the blurred picture. Without the extension's window list nothing is
captured while an app is marked. The model cannot change the policy. Details and limits: `docs/PRIVACY.md`.
- States: idle, armed, followup, listening, thinking, speaking, acting, live. Armed and followup shrink
  to a quiet dot. While idle or armed with a background task counted, the dot has its own look
  (`look.js` `dotLook`: `cclinux-background`, gold with a white ring, the slow breathe; the caption
  says "Working on 1 task in the background", counted, or "A background task needs your answer" while one
  waits (`needsAnswer`, read from the chip's words), in `background_status`'s words, and never the wake word
  meanwhile). The extension draws it from `SetBackground`'s count and text, so the
  protocol is unchanged and an older extension just shows the chip. The chip's words come from
  `overlay::background_words` ("1 background task needs you" while `UiEvent::BackgroundWaiting`).
- Review and confirm cards' words are `confirm::review_text` over `cc_core::action::about::About`
  (`UiEvent::Review` and `UiEvent::Confirm` both carry it; the same for the v3 card, an older
  overlay's Allow card and the panel's bar): the title says what will happen and where, the detail
  the content at stake (quoted, bounded, redacted; "a password"), the reason when it adds something,
  and `PEEK_HINT` only on a background card that has a Peek button (`confirm::Peek::Offered`: the v3
  card's `peek=Peek`, the panel bar's Peek, which sends `UiCommand::PeekBackground`). The Windows
  overlay must mirror: cards from `review_text` (with `Peek::NotOffered` unless its card has Peek),
  the background dot and its caption ("Working on N tasks in the background", "A background task needs your answer" while one waits, no wake word) while
  idle/armed with tasks counted, `set_background_text`'s words on its chip,
  and the panel line from `background_status`.
- Captions with the roles `status` and `notice` show in the pill. The `user` and `assistant` roles go
  to a hidden transcript behind a temporary button, which expands it in the pill and hides itself 30 s
  after things go quiet. The GTK history window keeps the full conversation.

## Settings window
```text
tray Settings… · panel gear · `cclinux settings` (socket) ─► UiCommand::Settings ─► session ─► UiEvent::Settings
                                                                                        │
   cc-ui settings/ (GTK: pages, rows) ◄──── renders ──── cc_core::settings::Form ◄──────┘
     │  edits, Save                                        │ schema (entries, NOT_SHOWN), read (value, Source, problem)
     ▼                                                     │ edit (toml_edit, only what differs), write (checked, backup, atomic)
   Form::save ─► config.toml + keyring (Keys over Secrets) │ keys (Secret: never shown)
     ▼
   apply::decide(outcome, running, Activity) ─► apply::checked(can_start) ─► idle: UiCommand::Restart
     │                                                busy: ask "Restart now / Later" · cannot start: no restart
     ▼
   session::run_restartable ─► Ended::Restart (turns stopped, waiting steps skipped) ─► cclinux quits its UI
   and starts again in place (exec, same arguments)
```
- All rules are in `cc_core::settings` (pure, tested; the Windows window renders the same form). The
  GTK window only builds widgets from `Form::sections`, `Form::profile` and `Form::keys`.
- Every config key is an entry or on `NOT_SHOWN` with a reason (`tests/settings_schema.rs`).
- `Activity` (cc-assistant) follows every UI event in the daemon (`daemon::follow`, also the cards only
  the overlay shows) so the window knows whether a restart would stop something.
- Privacy: the host names the app's own windows (`Policy::with_own_app(APP_ID)`); input on them is
  refused whenever the window list can be had (`ListNeed::Try`; `Must` with hidden apps or while the
  window is open). The window holds `Policy::private_window()` and the `cclinux-settings.lock` lock
  while open; every policy built by `host::build` (the daemon, `cclinux ask`) asks the lock too
  (`Policy::with_open_elsewhere`): the own windows are hidden in screenshots, no allowance uncovers
  them, and without the list there is no screenshot (`shield::SETTINGS_OPEN` says why). Under `Try` a
  missing extension is not asked for again for 30 s (`shield::Backoff`).
- The session ignores `UiCommand::Settings` while `Coordinator::foreground_running()` and no step waits
  for the user (`SETTINGS_BUSY`): the tray menu is the shell's and the panel is unguarded without the
  extension, so the click could be the model's.
- The pill, its chip, menu and text box, the cards and the floating pictures are shell actors, not windows. The
  extension lists them first in `Windows` (`own.js`, under the app's id, named `privacy::OVERLAY_NAME`), so the same check
  refuses input there. They are never blurred and uncover nothing below them. An extension installed before
  2026-12-24 does not list them: then such a click goes through, and nothing can tell. Reinstall it, log out and in.
  The prompt says too that they are not for the model (`templates/own_controls.md`).
- Without the overlay extension the panel is NOT protected from the model's input (no window list).
  `settings::guard::is_private_path` keeps `open` and `draft_email` off the config folder.
  Nothing model-visible names the writer (`assistant/tests/settings_reach.rs`).

## Problem reports

Off by default (`[report] enabled = false`); setup in [REPORTS.md](REPORTS.md), contents in
[PRIVACY.md](PRIVACY.md#problem-reports). The pure half is `cc_core::report`, the voice half
`cc_assistant::report`, the GitHub backend `cc_providers::github` behind `cc_core::traits::IssueTracker`.

```
AgentEvents ──► Reporter::on_event (TurnLog + the turn's error) ──┐
submits ──► interceptor ──► Reporter::intercept ──────────────────┤ Signal
retry offer declined, "I didn't catch that", last run crashed ────┘   │
                                                                      ▼
                    report::trouble::Detector (pure, fake clock in tests) ─ Moment (asking, turn,
                                                                      │     reminder, retry open,
                                                                      │     reports today)
                                                    Offer {reason, evidence}, or "report a problem"
                                                                      ▼
   Consent: aloud through approve::converse (interpret_for, Risk::Normal; only Run is a yes)
            or a card / notification (only Send) ──► second question for a picture (files_repo set)
                                                                      ▼
   report::build (redaction, hidden apps out, 60,000 chars) ──► report::deliver ──► IssueTracker
        (attach picture → find open duplicate by labels → comment, else file)          │
                                       Busy / Unreachable ──► report::outbox (private, retried)
```
- The order with the stronger-model retry: the detector waits while the retry offer is open
  (`Moment::retry_open`); a declined retry (`Taken::Declined`) or a failed retried turn
  (`RetryEnd::Failed`, the prompt carries `retry::RETRY_NOTE`) may then lead to an offer.
- A user's Stop is a cancelled turn, never a failure (`Trouble::of`). A background task that ended in
  an error counts as a failed hand-off.
- Only the user's submitted words reach `Reporter::intercept` (the coordinator's interceptor); a
  model's reply, `say` and tool output never do. There is no tool for reports. It swallows only a
  direct request, or a whole complaint ("that didn't work") that starts an offer while no turn runs;
  any other text still runs, and a due offer follows its turn.
- No offer while another question is open (`Moment::asking`: the floor, `UiConfirmer::background_waiting`,
  `Hub::handoff_waiting`), a foreground turn runs (`Moment::turn`, from Started/Finished events), or
  reporting is not set up or was refused. Questions hold the floor's turn and end on the Stop key
  (`Floor::stops`, cards too); an unheard question falls back to the card.
- The detector's cool-down and offers are `Remembered` in `outbox.json` (survive a restart).
- `cc_providers::github` checks `GET /repos/{owner}/{repo}` says `private: true` before its first
  request to each repository (`NotSetUp` otherwise).
- `crates/app` writes the run marker (`report::marker`, only with reports on) and installs a panic
  hook that marks it `panicked`; `Parts::crashed` tells the session. `cclinux report [--dry-run]`
  builds the same report without the voice.

## Process entry points
- `cclinux run`: daemon (panel, tray, hotkeys, IPC at `$XDG_RUNTIME_DIR/cclinux.sock`). One per session:
  it holds `cclinux.lock` there for its life and removes the socket on exit only if it is still its own
  (`app/src/instance.rs`); a second start sends `show` and exits. Before any portal call it registers as
  `dev.cclinux.Assistant` (`desktop/src/portal/mod.rs`), which GlobalShortcuts needs, and it owns that bus
  name (`desktop/src/shell/presence.rs`): the overlay clears the pill when the name goes.
- `cclinux toggle|talk|stop|quit|settings`: send one line over IPC to the running daemon.
  `settings` with no daemon opens the settings window alone (`cclinux-settings.lock`: one at a time).
- After a save that needs it, the daemon ends through `session::run_restartable` and `cclinux run`
  starts itself again in place (`app/src/settings.rs::restart`, exec with the same arguments).
- `cclinux ask`: a one-shot turn in the terminal with `TerminalConfirmer`, without the daemon. It learns too.
  `ask --background` builds the back desk and runs `cc_assistant::background::ask` (one task, report written).
- `cclinux memory` / `cclinux schedule`: read and change the data files directly; a running daemon notices.
- `cclinux doctor`: environment checks.
- `cclinux report [--dry-run] "<what happened>"`: build (and print, or send) a problem report for the
  helper to check the `[report]` setup.

## Files on disk
`cclinux` below is `cc_core::app::name()`; another binary gets its own folders.

| Path | What |
|---|---|
| `~/.config/cclinux/config.toml` | settings (no secrets); `CCLINUX_CONFIG` names another file |
| `~/.config/cclinux/config.toml.*.bak` | the settings window's backups of the file (newest five) |
| GNOME keyring, service `cclinux` | API keys, and the `github` token for problem reports |
| `~/.local/share/cclinux/reports/` | problem reports waiting to be sent, and the day's count (private) |
| `~/.local/share/cclinux/run-marker` | with reports on: whether the last run crashed |
| `~/.local/share/cclinux/remote-desktop.token` | portal restore token (skips the consent dialog) |
| `~/.local/share/cclinux/models/`, `voices/` | whisper, piper and embedding models |
| `~/.local/share/cclinux/memory/` | memories, usage, schedule ([MEMORY.md](MEMORY.md)) |
| `~/Pictures/cclinux/` | charts, diagrams, generated pictures, drafts |
| `~/.local/state/cclinux/pill.json` | where the pill was dragged to (delete it to centre the pill again) |
