# overlay: Gotchas
- GNOME 50 `addChrome/addTopChrome` params are only `trackFullscreen` and `affectsStruts`. `affectsInputRegion` throws, and chrome is always part of the input region. The full-screen annotation layer is therefore added to `uiGroup` directly as a non-reactive actor, so clicks pass through.
- Headless test harness: run gnome-shell `--headless --virtual-monitor 1920x1080 --wayland --no-x11` inside `dbus-run-session`, with XDG_DATA_HOME/XDG_CONFIG_HOME/XDG_CACHE_HOME **and GSETTINGS_BACKEND=keyfile set before dbus-run-session**. Otherwise the private bus's dconf-service writes to the user's real ~/.config/dconf. That happened once (enabled-extensions was overwritten; reset to default).
- For screenshots in the harness, set `global.context.unsafe_mode = true` in a test copy only, then call org.gnome.Shell.Screenshot.
- While the agent is thinking/acting, Escape is a global accelerator for the double-Esc stop, so it never reaches the text entry; `_onEscape` must close the entry first.
- GNOME focus-stealing prevention: `gio launch` of an already running single-instance app (Sublime Text, Chrome) only raises a "… is ready" notification. Only the shell can raise it: `Shell.App.activate()` or `Main.activateWindow` on `window-demands-attention`.
- The picture card is chrome (`addTopChrome`, reactive) and is dragged with `global.stage.grab(actor)`; dragging cannot be tried in the headless harness. **Unverified** on a real session.
- 2026-12-18: a click on the shield button left the pill following the pointer. The pill started a drag on any press and waited for a bubbling `button-release-event`, which a button (or the caption) keeps to itself. `Drag` in `pointer.js` now never starts on a button, entry, the menu or cards, ends on the release in the capture phase, and ends on any motion with no button held. **Unverified** with a real pointer (the headless harness has none); the same goes for `OutsideClick` and `Tooltip`.
- The shell gets no event for a click on a client window, so `OutsideClick` reads `global.get_pointer()` every 60 ms while the menu or text box is open. A click shorter than that can be missed.
- 2026-12-18: **the OOM that killed the user's session came from `clipboard.js`** (v6 paste restore). Keeping
  the `GLib.Bytes` from `St.Clipboard.get_content`'s callback and passing it to `set_content` later made
  gnome-shell allocate without bound (2 GB in ~3 s, reproduced under a cap). Fix: copy it in the callback
  (`Uint8Array.from(bytes.toArray())`) and restore with `new GLib.Bytes(copy)`; saved content capped at 64 MB.
  Verified capped: text restore, two begins, 5 s self-restore, 7 B and 1 MB `image/png` restore, RSS flat.
  **Always run harness shells capped**: `systemd-run --user --scope -p MemoryMax=2G -p MemorySwapMax=0 ./harness.sh`,
  use `gdbus call -t 10` (`timeout` cannot run a shell function, so `timeout 10 ev …` silently does nothing).
- 2026-12-18: the picture card dragged on any press and swallowed its buttons' clicks; now uses `Drag` (see ../../bugs/image-card-buttons/).
- Harness: set the XDG_* env **inside** the capped scope (`systemd-run --user --scope … env XDG_RUNTIME_DIR=… dbus-run-session -- ./run.sh`). Exporting a private XDG_RUNTIME_DIR before `systemd-run --user` makes it fail ("Failed to connect to user scope bus").
