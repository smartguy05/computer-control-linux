# Action protocol

For each step the model replies with **exactly one JSON object**. Surrounding prose is ignored, and the
first balanced `{…}` is used (`core/src/action/parse.rs`). A reply with no JSON is treated as
`{"action":"done","message":<the text>}`.

Coordinates are **fractions of the screenshot** from 0 to 1, with the origin at the top left. The
screenshot spans every monitor shared for input, laid out as in Settings › Displays, and each point
goes to the monitor under it.

| action | fields | effect | needs `allow_actions` |
|---|---|---|---|
| `done` | `message` | final answer to the user (spoken in voice mode); empty after a visible desktop task, so nothing is spoken | no |
| `point` | `x`,`y`,`message` | show a spot on the preview and end the turn | no |
| `highlight` | `x`,`y`,`width`,`height`,`message` | show a rectangle and end the turn | no |
| `click` | `x`,`y`, optional `button`: left/right/middle, `double` | move and click | yes |
| `scroll` | `x`,`y`,`pixels` (positive = up, \|p\| ≤ 1200) | move and scroll (~100 px per wheel step) | yes |
| `type` | `text` (≤ 240 chars, single line) | type Unicode text | yes |
| `key` | `text`: chord like `ctrl+l`, `super`, `alt+f4`, `shift+tab` | press a key chord | yes |
| `tool` | `name`, `args` (object) | run a tool; its output goes back to the model | no |

Any action may carry `"say"`: one short line (≤ 160 characters, longer is cut) spoken as the step
starts. The model uses it before work the user can't see ("Checking tomorrow's weather.") and as a
first-person summary on the first step of a multi-step task. `app/src/narrate.rs` speaks it: only the
first `say` on an input step per turn, each tool's first one, and a generic line for unseen tools that
have none. A turn that announced itself and acted but ends with an empty `done` gets "All done.". On a
background task's `review` step, `say` is the yes/no question asked aloud.

Any input action may carry `"review": true`. The model sets it on steps that send, submit, post,
delete, buy or are otherwise hard to undo. Under `control.confirm = "risky"` those steps pause with a
cancellable countdown (`control.review_seconds`, default 3) and everything else runs straight away.
As a backstop, `core/src/action/risk.rs` also reviews Enter right after typing, Ctrl+Enter,
Shift+Delete, and clicks or keys whose `message` mentions sending, deleting, buying and so on.
`confirm = "every"` (the default) asks before every input step, and `"never"` never asks.

Limits are in `core/src/action/mod.rs`: `MAX_TYPE_CHARS=240`, `MAX_SCROLL=1200`,
`MAX_MESSAGE_CHARS=4096`.

Key names: `return/enter tab escape backspace delete space up down left right home end pageup
pagedown insert f1…f12`, single characters, and the modifiers `ctrl alt shift super`
(`core/src/action/keys.rs`, mapped to X keysyms in `desktop/src/input/keysym.rs`).

## Tools (`crates/tools`)
| name | args | output |
|---|---|---|
| `calculator` | `{"expression":"(3+4)*2^3"}` | number |
| `chart` | `{"kind":"bar"\|"line"\|"pie","title","labels":[…],"values":[…]}` or `"series":[{"name","values":[…]}]` | PNG+SVG in `~/Pictures/cclinux` |
| `diagram` | `{"title","direction":"right"\|"down","nodes":["A","B"],"edges":[[0,1],[1,2,"label"]]}` | PNG+SVG |
| `open_app` | `{"name":"firefox"}` | launches the best-matching .desktop entry, or brings it to the front if it is already open (overlay v2) |
| `open` | `{"target":"https://…" \| "/path" \| "~/path"}` | opens with the default app |
| `draft_email` | `{"to","subject","body","attachments":[paths]}` | `.eml` draft (X-Unsent), opened in the mail client |
| `find_files` | `{"query","kind"?,"days"?,"folder"?,"contents"?}` | up to 20 paths in the home folder, newest first (read-only; hidden and build folders skipped; `contents` uses GNOME LocalSearch) |
| `hand_off` | `{"summary","url"?,"title"?,"findings"?:[{"text","url"?}]}` | **background tasks only**: ends the task. The app speaks the summary, shows a card (Show me / Report / Peek / Dismiss) and writes a report page to `~/Pictures/cclinux/reports/`. A missing `url` is filled in from the back desk's browser. Only http(s) links are kept |

Background agents (on the back desk) get `open_app` and `open` launching there, Chrome with a fresh
logged-out profile per task, no `draft_email`, plus `hand_off`. Their prompt adds
`prompt/templates/background.md`.

Run `cclinux --demo ask "draw a pie chart"` to see a tool end to end.

## Feedback the model receives
Each step lists what has already happened this turn, for example `clicked (0.52, 0.31)`,
`rejected: <parse error>`, `skipped by the user`, `not allowed: desktop input is disabled`, or
`unknown tool; available: …`. The focused window title is labelled *untrusted data*.

## Pacing (`control.pace`)
`responsive`, `standard` or `guided` set the delay before input and the settle time after it
(`core/src/action/pace.rs`). Use `guided` when you want to watch each step.

## Changing the protocol
Update `core/src/prompt/templates/*.md`, this file, `core/src/action/*` tests and
`core/src/session/live.rs` (the live tool schema) together.
