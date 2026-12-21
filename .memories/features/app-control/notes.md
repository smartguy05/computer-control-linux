# app-control: Notes

> Launching and opening: crates/desktop/src/apps/*, crates/tools/src/{apps.rs,drafts/}, calculator.rs.

- open_app does a fuzzy match on installed apps (`cc_core::app_match::find_best` over `AppEntry`: Name,
  GenericName, id without `.desktop`/`.lnk`, Keywords) through `AppLauncher` (`cc_desktop::apps::Launcher`:
  .desktop entries, `gio launch`, `shell/focus` to raise). On the back desk it calls `BackDesk::launch`
  (`backdesk/tools.rs`: Chrome gets the task profile, else `gio launch` there); hidden apps are refused first.
- `open` on the back desk: http(s) → `BackDesk::open_browser`, else `BackDesk::open(target)` with the target
  as written; the desk expands `~` and its error says `could not open <target as written>` (gio open there).
- cc-tools has no cc-desktop dependency (C3); tests use `MockLauncher`/`MockBackDesk` with `start_paused`
  (the tools sleep 500–2500 ms for windows to appear).
- open allows only http(s), absolute and ~/ paths (no file:// or shell). `Path::is_absolute`, so on Windows
  drive paths and `~\` too, but not `\foo` (current drive) or network shares (`\\server`, `//server`).
- draft_email writes an X-Unsent .eml (CR/LF stripped from headers, RFC 2047 subject) and opens it.
