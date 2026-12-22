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
