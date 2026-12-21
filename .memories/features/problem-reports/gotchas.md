# problem-reports: Gotchas

> Traps found while writing the tests.

- `interpret_for` treats "maybe" as a no-word (Skip), not Unclear: use other words to test retries.
- `jiff` 1.x names the zoned type `ZonedDateTime` (not `Zoned`); `Timestamp::to_zoned_datetime`.
- Tests that only assert "nothing happened" pass against the stubs; each such session test also
  proves the reporter is live afterwards (a real request files an issue), so it is red until wired.
- Nothing here is tried against the real GitHub API (never, not even by hand in tests).
- A dropped wiremock `MockServer` goes back to wiremock's pool and keeps listening (404s): to test
  "no connection", bind a `std::net::TcpListener` on port 0, note the port and drop it.
- reqwest 0.13 here is built without the `query` feature: query strings are built by hand
  (`github/request.rs::encode`; labels joined with a raw comma).
- The Contents API answers 422 ("sha wasn't supplied") when the picture path already exists (a
  queued report sent again): treated as stored, and the link is built (`blob/HEAD/<path>`).
- Only the "(Couldn't finish: …)" head of a failure goes in a report; in the session it is rebuilt
  from the turn's `AgentEvent::Error` message (the agent's history summary is not exposed).
- A background task that ended in an error is treated as a failed hand-off (the user is told it
  failed); background turns otherwise never count.
- `cclinux report --dry-run` must not read the keyring (the CLI test runs with temp XDG folders but
  the real session bus), so it checks the setup with `has_token = true`.
- The coordinator clears its running flag only after `run_turn` returns, i.e. after `Finished` was
  sent: the reporter tracks running foreground turns from the events itself (`follow.rs`), or the
  offer after a turn's end would see the turn still running.
- `ScriptedHearing::held` keeps `listen` waiting: use it to test the Stop key during a question.
- After a turn that leaves an offer due, the next submit is held back by the floor while the offer
  is asked: a test that sends two requests after a failure must wait for the offer or use two sessions.
- A fine-grained token always has Metadata read, so `GET /repos/{o}/{n}` (the privacy check) works
  with only Issues/Contents granted; wiremock tests mount it (`server()` in `tests/github.rs`).
- The reporter's outbox flush first runs 8 s after start (`START_DELAY`): a session test that needs
  it (the give-up notice) waits that long; `PATIENCE` is 10 s.
- `common/mod.rs` is at the 400-line limit: put new report test seams in `tests/common/report.rs`
  (`seed` for the outbox, `screen` for a hidden app on a `MockDesktop`).
- `report::log::shareable` drops every INFO line not on its allowlist: when adding an INFO log line
  that carries no user content and helps the helper, add its prefix to `SAFE_INFO`.
- `github_setup.rs::kind_of` flaked (about 1 run in 3: one call Unreachable) with pooled
  `MockServer::start()` servers and the shared `http::client()`; a server of its own
  (`MockServer::builder().start()`) fixed it (20 of 20 runs). Use that where many servers are
  started one after another in one test.
- The spoken "no" line is said inside the exchange, which still holds the floor's `asking` for a
  moment after (it then keeps the cool-down in the outbox). A test that submits right after hearing
  the line can lose the request to "held back" (seen on Windows, slower file writes): wait for
  `Outbox::remembered().quiet_until` first.
- `paths.rs` must not cut ordinary words: relative paths need a known folder first, two
  separators in the first word, a dotted first part, or a file extension ("and/or", "12/25",
  "TCP/IP", "HTTP/1.1" stay); an address without a scheme needs `www.` or a TLD in
  `addresses::TLDS` followed by `/` or `?` (else it is cut as a path). Keep `ordinary_words_are_left_alone`
  green when adding shapes.
- Seeded outbox reports over a week old (`common/report.rs::seed`) get a failed late try, or the
  give-up notice would wait another 6 hours.
