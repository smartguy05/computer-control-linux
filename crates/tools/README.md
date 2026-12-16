# cc-tools

Tools the model can call with `{"action":"tool","name":…,"args":{…}}`. Each one implements
`cc_core::traits::Tool`. `registry::default_tools(output_dir)` builds the set.

| file | tool |
|---|---|
| `calculator.rs` | `calculator`: a recursive-descent parser (no eval) |
| `chart/` | `chart`: bar, line or pie as SVG, rendered to PNG with resvg (Okabe–Ito palette) |
| `diagram/` | `diagram`: layered layout (back edges broken by DFS), boxes and arrows |
| `apps.rs` | `open_app` (best-matching .desktop entry) and `open` (http(s), `/`, `~/` only) |
| `drafts/` | `draft_email`: an `.eml` with `X-Unsent: 1`, header injection stripped, RFC 2047 subject |
| `svg.rs` | shared SVG helpers and PNG output |

Output goes to `~/Pictures/cclinux` by default. Test: `cargo test -p cc-tools`.
