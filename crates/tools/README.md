# cc-tools

Tools the model can call with `{"action":"tool","name":…,"args":{…}}`. Each one implements
`cc_core::traits::Tool`. `registry::default_tools(output_dir)` builds the basic set and
`background_tools` the one for background tasks. `app/src/wiring.rs` adds `web_search` and `generate_image` (both in `cc-providers`), `recall` and `schedule`.

| file | tool |
|---|---|
| `calculator.rs` | `calculator`: a recursive-descent parser (no eval) |
| `chart/` | `chart`: bar, line or pie as SVG, rendered to PNG with resvg (Okabe–Ito palette) |
| `diagram/` | `diagram`: layered layout (back edges broken by DFS), boxes and arrows |
| `apps.rs` | `open_app` (best-matching .desktop entry; never a hidden app on the back desk) and `open` (http(s), `/`, `~/` only) |
| `drafts/` | `draft_email`: an `.eml` with `X-Unsent: 1`, header injection stripped, RFC 2047 subject |
| `files/` | `find_files`: read-only search in the home folder. `recents.rs` reads GNOME's recent files for memory |
| `handoff/` | `hand_off`: ends a background task with its result and report page |
| `memory/` | `recall`, and `Recorded`, the wrapper that counts what the user has opened |
| `schedule/` | `schedule`: add, list and cancel reminders and background tasks |
| `svg.rs` | shared SVG helpers and PNG output |

Output goes to `~/Pictures/cclinux` by default. With the overlay (v4), a picture a tool writes is also shown
in a floating card. Test: `cargo test -p cc-tools`.
