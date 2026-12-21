# cc-tools

Tools the model can call with `{"action":"tool","name":…,"args":{…}}`. Each one implements
`cc_core::traits::Tool`. `registry::default_tools(output_dir, &platform)` builds the basic set and
`background_tools(output_dir, &platform, back_desk, sink, hidden)` the one for background tasks.

The crate has no platform dependency and builds on Windows. What tools need from the desktop comes in as
`cc-core` trait objects: `Platform { launcher: Arc<dyn AppLauncher>, index: Option<Arc<dyn FileIndex>> }`
and `Arc<dyn BackDesk>` for the back desk. `crates/app` builds them from `cc-desktop` and `cc-assistant` passes them in; tests use
`cc_core::testing::{MockLauncher, MockBackDesk, MockFileIndex}`. `assistant/src/wiring.rs` adds `web_search` and `generate_image` (both in `cc-providers`), `recall` and `schedule`.

| file | tool |
|---|---|
| `calculator.rs` | `calculator`: a recursive-descent parser (no eval) |
| `chart/` | `chart`: bar, line or pie as SVG, rendered to PNG with resvg (Okabe–Ito palette) |
| `diagram/` | `diagram`: layered layout (back edges broken by DFS), boxes and arrows |
| `apps.rs` | `open_app` (`AppLauncher::find`, shared matcher; never a hidden app on the back desk) and `open` (http(s), `/`, `~/` only; web pages on the back desk go to its browser) |
| `drafts/` | `draft_email`: an `.eml` with `X-Unsent: 1`, header injection stripped, RFC 2047 subject |
| `files/` | `find_files`: read-only search in the home folder, plus the `FileIndex` if there is one. `recents.rs` reads GNOME's recent files for memory |
| `handoff/` | `hand_off`: ends a background task with its result and report page |
| `memory/` | `recall`, and `Recorded`, the wrapper that counts what the user has opened |
| `schedule/` | `schedule`: add, list and cancel reminders and background tasks |
| `svg.rs` | shared SVG helpers and PNG output |

Output goes to `~/Pictures/cclinux` by default. With the overlay (v4), a picture a tool writes is also shown
in a floating card. Test: `cargo test -p cc-tools`. `tests/contract.rs` pins tool names, order and usage text to
`tests/fixtures/tool_usage.json` (a public contract); `tests/portable.rs` keeps platform code out.
