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
    no cc-desktop dependency. The hub (`app/src/background/`) still holds the concrete `BackDesk`.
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
- `crates/app/src/background/`: `Hub` (on_event: Started → begin_task, a Reply without a hand-off → hand off the answer,
  Finished → finish_task + chip count), `handoff.rs` (ids from `HANDOFF_BASE` = 2^40, buttons, "show me", notify-send
  fallback), `peek.rs` (frames every 200 ms, input, take-over → pause).
- Overlay v3: `Card(t id, s title, s detail, as "key=Label")` → `CardResult(t, s)`; `SetBackground(u count, s text)` chip
  → `BackgroundClicked`. Card cards are sticky: `Dismiss(0)` leaves them. "peek" doesn't close a card.
- `wiring::back_desk_wanted`: background.enabled && Wayland && vision model && screen_context && allow_actions.
- Background agents: confirm forced to Risky; `UiConfirmer` sends seconds 0 for background workers; the panel's bar
  treats 0 as "wait"; v2 overlays get an Ask card (never a countdown).

## CLI
`cclinux back shot FILE [--url U] [--app NAME]`, `cclinux ask --background "…"`, `cclinux doctor --background`.
