# privacy: Notes

> Hidden ("sensitive") apps: crates/core/src/privacy, session/hide.rs; desktop/src/shell/shield.rs, wayland.rs; capture/src/redact.rs (cc-capture); assistant/src/privacy.rs, confirm.rs; extension privacy.js. User docs: docs/PRIVACY.md.

- 2026-12-18, the user's decisions: whole apps only (desktop ID, no window-title patterns); heavy blur
  + "Hidden: <name>" label (not a solid block); input blocked too (no exception for Alt+Tab); marked in
  config.toml and from the pill menu; allowed from an ask-me card (that request) and the pill menu
  (5 min / 30 min / until hidden again); fail closed without the extension; windows only (banners and
  the overview are a documented limit).
- `Policy` (core) is shared in an `Arc` by `WaylandDesktop`, the foreground agents and the daemon.
  IDs compare lower case without `.desktop`. Config IDs are locked; pill marks live in
  `~/.local/share/cclinux/privacy.toml` (`StoreFile`, re-read when edited). Allowances are in memory
  only: `Request(worker)`, `Time`, `Off`.
- `regions::hidden`: windows top-most first; a hidden window's rect (+4 px) minus every non-hidden
  window above it. Hidden windows above do not subtract (they are blurred anyway).
- Capture (`wayland.rs` `cast_screenshot`): window list, `Repaint`, grab, window list again; both
  lists are blurred; if they differ it goes round once more. Blur is on the composed image before
  `prepare_image`. The portal fallback blurs the whole-desktop picture before the crop.
- Blur: each region is shrunk to cells of max(48 px, longest side / 40), blurred, scaled back.
  The label is an SVG rendered with resvg and system fonts; no font → an empty plate.
- Input: `guard_point` / `guard_keys` ask for a fresh window list on every step. `check` must not
  drop the input session on `CoreError::Hidden`.
- The model is told twice: a line in `templates/desktop.md`, and "Hidden by the user …: <names>" in
  each step message while one is on screen. A refused step is recorded as "blocked: …".
- The ask-me card reuses `UiEvent::HandOff` with `approve=` / `skip=` buttons, so the daemon's
  existing fall-through (`UiCommand::Card` → `confirmer.answer`) answers it. Its id is a confirm id.
- `assistant/src/privacy.rs` `watch` pushes `SetPrivacy` once a second while the snapshot changes
  (countdowns, request allows ending, file edits).
- Overlay protocol v5: `Windows() -> s`, `SetPrivacy(s)`, signal `PrivacyChanged(app, action, seconds)`.

- 2026-12-22 (settings window): `privacy::own` names the app's own windows (`Policy::with_own_app`,
  cclinux: `dev.cclinux.Assistant`). Input on them is refused when the window list can be had
  (`ListNeed::Try`, `Shield::with_list`); `Policy::private_window()` (held by the settings window)
  hides them like an app no allowance uncovers and makes `is_active` true. See
  `.memories/features/settings-window/`.
- 2026-12-24: the overlay's parts are in the window list as the app's own, named `OVERLAY_NAME`. `regions::hidden` skips them: see-through, so
  they uncover nothing, and never blurred themselves. `check_point` / `check_keys` look at them before the hidden apps.
