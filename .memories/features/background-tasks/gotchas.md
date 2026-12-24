# Background tasks: gotchas

- Mutter sessions die with the D-Bus connection that made them: `gdbus call` one-liners can't hold one
  (use a persistent client; `MutterSession` keeps `_conn`).
- `org.gnome.Shell.Screenshot` on the headless shell answers "Screenshot is not allowed". Use the ScreenCast stream.
- **Still screens send no frames**, and `ScreenCapture` only copies a frame when asked: a window that appeared
  between looks was missed (blank desk in screenshots). `BackDesktop::frame` nudges the embedded pointer 1 px
  first. Found 2026-12-16 with Calculator and Files.
- Every gnome-shell writes `$XDG_RUNTIME_DIR/gnome-shell-disable-extensions` for its first 60 s. If the user's
  real shell crashes while it exists, GNOME's systemd unit disables their extensions. A back desk killed early
  leaves it behind, hence the private `XDG_RUNTIME_DIR`. The private dir also holds the document portal's
  FUSE mount `doc/`: **never `remove_dir_all` it**. Only `cclinux-back-*` files are cleaned.
- D-Bus activated apps (Nautilus, Calculator) start from the private bus with its environment:
  `UpdateActivationEnvironment` must provide WAYLAND_DISPLAY (absolute path). Set DISPLAY="" too: a
  DISPLAY=:0 would put X11 apps on the user's screen.
- `gio launch`'s app inherits gio's stdout/stderr: waiting with `.output()` on a pipe hangs forever. Use
  `.status()` with output to `apps.log`.
- Chrome's DevTools server ignores HTTP/1.0 requests and keeps the connection open: send HTTP/1.1 with
  `Host: 127.0.0.1:PORT` and read Content-Length bytes.
- Processes spawned by cclinux live in cclinux's process group unless moved: apps now join the shell's group
  (`process_group(pgid)`), so a reap or a stop ends Chrome too.
- "Files" matches Nemo on this machine (it's the user's default file manager, per `xdg-mime`), not Nautilus.
- The headless shell starts in the activities overview; the prompt says to press escape when no window is open.
- **Unverified on the desktop yet** (needs a daemon restart plus a log-out/in for overlay v3): the card and chip
  in the real shell, "show me" by voice, the peek window and take-over, the notify-send fallback, and the idle stop.
- B1 (2026-12-22) is **unverified** on a desktop: the background dot's St box (`width: 8px` plus a 2px
  border meant to make 12px) and its colour against the pill, the card's multi-line detail, the panel
  bar's three lines. Tests cover the words and the dot's look only as pure functions (`look.test.js`).
- `UiEvent::BackgroundWaiting(false)` is sent from the confirmer task after the answer arrives
  (`UiConfirmer::background_settled`), never from `answer()`, which is synchronous. Each is sent once:
  the flag flips only with `pending` locked.
- `session_report_guard::a_request_that_mentions_trouble_still_runs` raced (failed most runs, also before
  B1): the request's own failure is offered as soon as its turn ends. It now checks the real property
  (no complaint question over the request) after the turn.
- B1 review fixes (2026-12-22): `TaskPlace::place(step, previous)` leaves the reviewed step's own effect
  out (its `Planned` event may or may not have been followed when the card goes up; a repeated step is
  idempotent, so the current focus is right then). `Action` equality is what tells them apart.
- Credential look-alikes ("Hunter2!", "Ubuntu24.04", "iPhone15") are said as "a password": a heuristic
  that hides some ordinary words on purpose. **Unverified** with real background tasks.
- Under `confirm = "every"` a background step's confirm card is now asked aloud (with
  `background.announce`) and answerable by voice like a review: it was silent and voice-deaf before.

## B2 (2026-12-22) — unverified on the desktop
- **unverified**: `FileManager1.ShowItems` selects the file in Files on GNOME 50 (else the folder opens).
- **unverified**: the back desk's browser saves into `~/Downloads` (its `XDG_CONFIG_HOME` is private, so
  a renamed downloads folder from `user-dirs.dirs` is not known to it; the hub looks in both).
- **unverified**: a hushed question stops mid-line on real speakers (`play_lines` clears the speaker
  when its hush is silenced; there is no fake speaker in tests, only the "never started" half is tested).
- The newest download since the task began is taken only when the task's OWN steps downloaded
  something (`background::downloads::downloads_something`: a click/key/tool whose words name a download
  or a save, a typed command that `command::fetches`, an `open` of a file link). Otherwise a file he
  saved meanwhile is never its result. Even then it is a guess (his own download in the same minutes
  could be newer); it is only ever shown in its folder, never opened, and the page stays on the card.
- A download still being written at hand-off (`.crdownload`, `.part` … newer than the task's start)
  holds the back desk: no `release_task` (cards, the next task's `begin_task`) and no `finish_task`
  (so no idle stop) until it is gone; a task begun meanwhile reuses the old browser profile. When the
  task's own steps downloaded it, its card and the line "Your download is done. It is in …" come after
  (`Hub::on_speak`); a file that has not grown for 30 minutes is "stopped". **unverified** with
  Chrome on the back desk (its `Unconfirmed N.crdownload` naming falls back to the newest file).
- A step whose task is aborted leaves its `Pending` entry in `UiConfirmer` (pre-existing): its speech is
  now silenced (`SilenceOnDrop`), but a spoken "yes" could still be matched to it until the next card.

- (B3) A time is recognised by words (`workers/asked.rs::names_a_time`), in doubt yes: a missed form only
  matters for a task within 5 minutes of now. Live voice has no words for a turn (`Asked::is_known` false):
  the `background` tool is not offered there (`ToolBox::for_live`) and `schedule` works as before, only told in the
  prompt never to stand in for "now".
- (B3 review) `answer.rs`'s list of request verbs cannot be complete: an unknown one-word order after a yes-or-no
  question reads as a choice. It then only lets the model start what he had asked for minutes before.
- (B3) **unverified** with a real model: that it uses `background` after a question, and asks short ones.
- (2026-12-24) The event fan-out waits in `Hub::on_event` while the back desk begins or releases a task (300 ms or more). Anything
  said past it (the interceptor, a question, a Stop) can overtake what it still has to say: use `Voice::deciding`,
  `was_called_off` and `approve::Told`. Tests force this with `tests/common/gate.rs`.
- (2026-12-24) Lock order: a submission from the voice holds `Stopping::submitting` and its interceptor takes `Voice::deciding`. The
  fan-out reads `Voice::stops()` under `deciding`, so that is an atomic: with the submission's lock both waited for each other for ever.
- (2026-12-24) Cards go to the UI straight from the confirmer, agent events through the fan-out: a background step's `Review` can
  come before its task's `Started`. A test must take both in either order (`session_place` lost the card once in 40 runs).
- (2026-12-24) A step is not known by its content: he skips it, asks again and the model plans the identical one, so waiting for "that
  step was told" matched the old one. `Told::so_far` waits for the events sent before instead (`UnboundedReceiver::len`).
- (2026-12-24) Session tests have no speaker, so nothing streams in them. `voice::testing::aloud` (unit tests) has a silent one
  (`Speaker::silent`, no device) and records what is synthesized, in order.
- (2026-12-24) A request is queued a moment before its turn runs (`primary_cancel.is_running`): "is he waiting for something else" must
  count `Coordinator::waiting` too, or a Stop in that moment ends the background task (`session_place_back` failed once in 20 runs).
- (2026-12-24) A new phrase the interceptor takes must be added to `session/controls.rs` too, or the voice makes him wait for the checks.
- (2026-12-24) **unverified** by voice: that his sentences are now caught in the running assistant. Scripted tests only.
- (2026-12-24, review) `session::interpret` says Stop for any text with "stop" or "cancel" in it: a control phrase that holds one must be
  looked for before it (`voice/carry.rs`, `Coordinator::{route, stops_foreground}` with `names_background_stop`), or it ends the turn on his screen.
- (2026-12-24, review) `route` takes any "… in the background" for a new task: "cancel the flight search in the background" would start one.
- (2026-12-24, review) `download::download` reads "Stop, do it here" as ending the download: `Asked::consent` skips words that only bring it here.
- (2026-12-24, review) The word grammar drops "the" before "background" (`redirect::said_words`): phrases in `redirect/lists.rs` are written without it.
- (2026-12-24, review) A yes or no begun in the carry-on window is still dropped: he began it before our question.
