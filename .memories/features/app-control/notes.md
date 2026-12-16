# app-control: Notes

> Launching and opening: crates/desktop/src/apps/*, crates/tools/src/{apps.rs,drafts/}, calculator.rs.

- open_app does a fuzzy match on installed .desktop entries (Name, GenericName, Keywords) and runs `gio launch`.
- open allows only http(s), absolute and ~/ paths (no file:// or shell).
- draft_email writes an X-Unsent .eml (CR/LF stripped from headers, RFC 2047 subject) and opens it.
