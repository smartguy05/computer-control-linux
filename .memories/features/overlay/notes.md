# overlay: Notes

> Skydive-style on-screen UI drawn by a GNOME Shell extension (`extension/cclinux-overlay@cclinux.dev`).

- Normal Wayland apps can't draw always-on-top or over other windows on GNOME, so the shell draws it.
- D-Bus: the extension owns `dev.cclinux.Overlay` at `/dev/cclinux/Overlay` (interface `dev.cclinux.Overlay1`, XML in `dbus.js`). The Rust proxy is in `desktop/src/shell/overlay.rs`.
- Every UiEvent goes through `cc_assistant::overlay::forward` (`assistant/src/overlay/`): `Bridge::map` (`bridge/`, pure, tested) turns it into `Call`s and `apply` makes them on an `OverlaySink`. `Bridge::new` takes `OverlayCaps { cards, marks, privacy }`; cclinux's `app/src/overlay/mod.rs` is the D-Bus sink (`DbusOverlay`), `caps(version)` (v3 cards, v4 marks, v5 privacy) and the signal pump. With the overlay up, Confirm/Review go only to the overlay, and the GTK panel starts hidden (tray › Show, or the pill's history button).
- Coordinates are fractions of the whole stage. Actions are fractions of the last screenshot, so core converts them first (see the 2026-12-17 note below).
- Esc Esc: `global.display.grab_accelerator('Escape')` only while state is thinking/acting, released otherwise.
- Install: `scripts/install-extension.sh` (pack + install + enable). New extensions load only after log out/in on Wayland.
- 2026-12-16: v3 adds Card, SetBackground, CardResult and BackgroundClicked (background tasks, see ../background-tasks/). Card cards are sticky through Dismiss(0).
- 2026-12-17: `Caption` roles `user`/`assistant` feed the pill's hidden transcript (button + expandable label in `pill.js`); `status`/`notice` still show as captions. States include `followup` (after a reply, no wake word needed). An older installed extension maps `followup` to idle and hides the pill, so reinstall it with the app.
- 2026-12-17: `UiEvent::DismissCard(id)` → `Dismiss(id)` takes down a reminder card answered by voice. No D-Bus change.
- 2026-12-17: Overlay coordinates are fractions of the whole stage, but actions are fractions of the last screenshot (one monitor after `look`, or only the shared ones). `core/src/session/guide.rs` converts with `Desktop::shown()` before anything reaches the bridge. `bridge.rs` is now `bridge/{mod,agent}.rs`.
- 2026-12-18: v5 adds `Windows`, `SetPrivacy` and `PrivacyChanged` for hidden apps (`privacy.js`: `listWindows`, `PrivacyMenu`; shield button on the pill). See ../privacy/. New `.js` files must be listed in `scripts/install-extension.sh`.
- 2026-12-18: the pill's pointer handling moved out of `pill.js`: `pointer.js` (`Drag`, `OutsideClick`), `tooltip.js` (`Tooltip`, hover text from each button's `accessible_name`) and `geometry.js` (pure `placeAt`, `outside`, `tipAt`; tested by `extension/tests/geometry.test.js`, which `scripts/dev-check.sh` runs when gjs is installed). A click away from the pill closes the hidden-apps menu and the text box (`Pill.collapse`); the transcript stays open until its button is pressed.
- 2026-12-18: v6 adds `PasteBegin(s)` (async: saves the clipboard, sets the text) and `PasteEnd()` (restores; also
  by itself after 5 s) in `clipboard.js`. The app checks `CLIPBOARD_VERSION` (6) and otherwise types the text.
  Verified only in the headless harness (capped); see gotchas for the OOM it caused before the fix.
- 2026-12-18: streamed replies need no D-Bus change: the pill's transcript holds one exchange and every
  `Caption("assistant", text)` replaces the reply, so the bridge sends the growing text (`ReplyDelta`) and `""` on
  `ReplyAbandoned`. The panel reuses `Transcript::append_partial` (+ `discard_partial`).
- 2026-12-24: `own.js` (`ownEntries`, pure, `extension/tests/own.test.js`): the pill and the floating pictures come first in `Windows`, so the app
  refuses the model's input there. No protocol bump (same JSON). Needs a reinstall and a log out. **unverified** in a real shell:
  `get_transformed_position`/`_size` and `stage.key_focus` were not run there.
