# tools-charts: Notes

> crates/tools/src/chart/*, svg.rs.

- Bar, line and pie with one or more series. nice_scale picks the axis ticks. Okabe–Ito palette (colour-blind safe).
- Writes both SVG and PNG (resvg with the system fonts) to ~/Pictures/cclinux.

## find_files (2026-12-16)
- `crates/tools/src/files/`: `search.rs` walks the home folder by name (all words must appear, kind → extension
  groups, `days` age filter). Hidden dirs and build/cache dirs (node_modules, target, venv…) are skipped;
  depth 10, 300k entries max. About 0.2 s on the user's home.
- `index.rs` asks GNOME LocalSearch (`localsearch search --files --limit N words`, output is `file://` URIs,
  percent-encoded) when `contents:true` or the name walk found nothing. A missing or slow index (8 s) is ignored.
- `folder` must canonicalize inside `$HOME` (no `/etc`, no `~/../`). Read-only.
- Prompt (`tools.md`): find_files, then open, edit, ctrl+s, then draft_email with the same path.
