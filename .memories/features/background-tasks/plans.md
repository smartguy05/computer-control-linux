# Background tasks: plans

- More than one task at a time (one back desk each, or workspaces).
- A VM backend behind the same `Desktop` trait, for stronger isolation (the user chose the hidden desktop for now).
- Let the user sign Juniper's browser into sites once (a persistent agent profile), if they ever want it.
- Hand off a live window instead of a URL (e.g. move a document to the main desk via a saved file).

## A small download tool (B2 finding, written up instead of built)
The owner's "download the latest Fedora ISO in the background" became a terminal session with several
Enter approvals. This phase steered the prompt (`templates/background.md`: the browser downloads, a
terminal is a last resort, `hand_off` names the `file`) and made commands plain; a dedicated tool would
take the shell out of everyday downloads altogether:
- `download` in cc-tools (background tool set only): `{"url": "https://…"}` → the user's downloads folder.
- One approval before it starts that names the file, the site's host and the size when the server gives
  it (a HEAD request first; `Content-Length`, `Content-Disposition` filename, sanitised: no path parts).
- Refuses non-https, private and loopback addresses (resolve first, check every address), and a redirect
  to another site unless that is approved again; never runs or opens what it downloaded; never
  overwrites (a numbered name instead); writes `name.part` and renames when complete.
- Progress and the result as numbers (bytes, seconds) in `ToolOutput`; the file goes into the hand-off
  (`HandOff::file`) so "Show the file" works without guessing.
- Respect the risk code: a program or installer file (`risk::names_a_program`) is still downloaded only
  after the approval says so ("It is a program."), and is never started.
- Needs an HTTP client in cc-tools (reqwest is already in cc-providers) and a fake server in tests
  (wiremock). Not built in B2: doing redirects, address checks and the approval well is a phase of its own.

## Told when a download or copy is really done (2026-12-24; built)
The owner: "the goal is to get better notifications when done". In his run the end line was "The FreeBSD 15.2 ISO is downloading in
Chrome, with about a minute remaining." at 09:14:49; the file was whole at 09:15:07 and nothing was said.

**Why the download code of the hub said nothing.** After "Actually do that here instead of the background" the click was a FOREGROUND
turn. `Hub::on_event` returns for any worker that is no background task, `Hub::end_line` is asked only for a background `Reply`, and
without a back desk there is no hub. What it does for a background task: a step that `downloads_something` allows a file as the result;
at the hand-off `partial_since` lists `~/Downloads` once; a partial file there is looked at every 2 s until it is gone or 30 minutes
old. It says "still going" in between, a cancelled download counts as finished until no file is found, a copy or a file under its final name
(wget) is not seen, "Show the … download progress" counts as a download step, and a link named only by its file does not.

**Design** (each part has its tests)
- `cc_core::traits::FolderWatcher` (`traits/folders.rs`): events of names, sizes and times; ends when dropped. Linux:
  `cc_desktop::folders::Folders` on inotify (`tests/folders.rs`, real files). ccwin: `ReadDirectoryChangesW`, the same contract.
- `cc_core::transfer`: `starts(&Action)` (which step, which folder; `Action::saves_to` when the code cannot tell) and `Tracker` (events and
  a clock in, one `Ended` out). Tables: `tests/transfer_{downloads,copies,steps}.rs`.
- `cc_assistant::transfers`: `TransferHost` (`Parts::with_transfers`, called by the binary), `words` (spoken line, notification).
  Session tests: `session_transfers{,_background}.rs`.
- `cc_tools::wait::WaitFor` (`wait_for`), offered only with a watcher; its presence turns on the prompt's rule (`SystemPrompt::watched`).
- Config: `background.tell_when_done` (on), `background.stall_minutes` (5).

**Decisions**
- Watch from the step's `Planned` event, not `Executed`: the browser may be quicker. `Tracker::new` takes the step's time and the files there.
- The files decide, never the model's word. The sentences about the download are dropped for the fixed line; the rest, and one that asks him
  something, are said at once (since the review; `Rules::soon` and `Rules::appear` for a step that started nothing).
- One end per task, also for two downloads; a stopped one is not hidden by a finished one, unless a later step tried again.
- The notification is always shown at the real end, with the overlay's cards too; without cards it is the only one.
- A plain Stop ends the wait also for the back desk; the browser keeps its download until the back desk is let go.
- Programs: nothing is watched by pid. The launcher starts apps through `gio`, whose pid is not the app's, and what the back desk
  starts itself are apps and a browser that do not finish.
- The hub's poll, `STILL_GOING`, `POLL`, `STALLED` and `downloads_something` go: one mechanism.
