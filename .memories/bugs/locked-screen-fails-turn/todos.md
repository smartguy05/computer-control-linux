# locked-screen-fails-turn: Todos

> see notes.md

- [ ] ccwin: switch desktop-win's `refusal.rs` to `CoreError::ScreenUnavailable` when it re-pins; then the
      legacy prefixes in `ScreenBlock::of_legacy` can go.
- [ ] Linux: map a lock only if a certain signal is found (e.g. org.gnome.ScreenSaver `GetActive` checked
      when the cast ends); not done, unverified.
- [ ] ccwin: implement `Desktop::screen_block` from its lock / secure-desktop state when it re-pins, so
      live voice and screen_context off ask no approval for a step that cannot run.
