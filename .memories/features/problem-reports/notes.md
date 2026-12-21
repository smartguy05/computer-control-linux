# problem-reports: Notes

> cc-core `report/` (pure), `traits/issues.rs`, `config/report.rs`; cc-providers `github/`;
> cc-assistant `report/`, `session/`; crates/app `report` CLI and `key set github`.

Phase G, test-first (2026-12-21). The tests define the API; the implementer fills the `todo!()`s.

- **Detector** `cc_core::report::trouble` (`Detector`, `Rules::new(max_per_day)`, `Signal`,
  `Moment`, `Offer { reason, evidence }`). Every call takes `now: jiff::Timestamp` (fake clock in
  tests). Defaults: window 10 min, 2 of a kind / 3 of any kind, same request 3 times in 5 min,
  3 "didn't catch that" in a row, cool-down 6 h after a no, cap = `max_per_day` offers in a rolling
  24 h plus `Moment::reports_today` (the outbox's count). `offer()` returning `Some` clears that
  trouble. `Trouble::of(message)` classifies `AgentEvent::Error` text (`None` = Stop).
- **Retry order**: the session passes `Moment::retry_open` while the stronger-model offer waits;
  the retry's own turn is reported as `Signal::Retry(RetryEnd::…)`, not a `Turn`. A declined retry
  after ONE failure is not enough; `RetryEnd::Failed` offers at once; `Succeeded` clears.
- **Phrases** `report::phrases`: `is_report_request(text, helper)` only for (nearly) whole
  utterances; fillers allowed; extra words → ordinary request. `is_complaint`, `same_request`.
- **Report** `report::build`: `Facts` → `Report { title, body, labels }`; `Report::issue()`,
  `with_picture(Some(link)|None)`, `reporter_label`. Only the "(Couldn't finish: …)" head of a
  failure summary is used (its JSON has coordinates and typed text). A log line naming a hidden app
  is left out whole. `MAX_BODY` 60,000, `LOG_LINES` 100.
- **Delivery** `report::deliver(tracker, report, id, picture, now)`: attach first (failure never
  blocks the text), then `find_open([reporter label, auto-report])` → `duplicate` (7 days, same
  `[name] reason:` title prefix) → comment, else file.
- **Outbox** `report::outbox` (private JSON + picture files): `push/pending/done/record_sent/
  failed(id, why, now)/give_up_old/today/sent_today/queued_today`, `flush(outbox, tracker, now,
  Which)` gives up reports older than `MAX_AGE` (7 days) whose try after the week failed
  (`Queued::late`) and whose next try is due (`Flushed::given_up`; a clock jumping ahead never drops
  one at once), then tries `Which::All` (at start) or
  `Which::Due` (each `Queued::next`: +15 min when queued, hourly in its first day, then 6 h) and stops
  at the first retryable failure; `NotSetUp` drops and reports once. Tries are counted, never a
  reason to give up. `today` = sent in 24 h + queued in 24 h (older queued reports leave room).
- **Errors**: `CoreError::Tracker(SendFailure, String)`; `SendFailure::{Unreachable, Busy,
  NotSetUp, Rejected}`, `retry()`.
- **Crash marker** `report::marker::RunMarker::begin(path) -> (RunMarker, LastRun)`; only
  `LastRun::Crashed` (panic hook wrote `panicked`) is offered; `Unclean` is logged.
- **Assistant** `cc_assistant::report`: `wanted`, `setup_problem(cfg, has_token)`,
  `offer_question(helper, direct)`, `picture_question()`, `agree(hearing, q, rules, floor)` over
  `approve::converse` (true only for `Answered(Run)`), `sent_line`, `QUEUED_LINE`,
  `NOT_SET_UP_LINE`, voice-off card buttons `SEND_BUTTON`/`SKIP_BUTTON` on `UiEvent::HandOff`,
  `preview(cfg, about, what)` for the dry run. Seams on `Parts`: `about: About { version, log }`
  and `reports: Option<ReportHost { tracker, dir }>` (tests: `MockTracker`). Lines after a question
  are said through the same `Hearing`.
- **Secrets**: `Secrets::named(name)` defaults to `None`; `AppId::secret_var("github")` →
  `CCLINUX_GITHUB_TOKEN` / `CCWIN_GITHUB_TOKEN`.

## Implementation (2026-12-21)

- Session: `session/mod.rs::reporter` builds `report::Reporter` only when `report.enabled`, with a
  `Consent` that asks aloud when there is any voice (`Parts::hearing`, or `voice.mode = pipeline`
  through `VoiceHearing`), else a card (`UiEvent::HandOff`, ids from `report::CARD_BASE = 1 << 39`,
  answered by `UiCommand::Card` routed in `commands.rs` via `report::owns_card`) plus a notification
  when the overlay has no cards (dismissed = no; 5 minutes = no).
- `events.rs` feeds every event to `Reporter::on_event` after the retry offer is made, so
  `Moment::retry_open` (`retry::Offer::is_open`) holds the report back; `intercept.rs` calls
  `Reporter::intercept` after the retry offer's answer and before reminders; `Taken::Declined` calls
  `retry_declined`. A retried turn is recognised by `retry::RETRY_NOTE` in its prompt.
- Direct requests also respect the daily cap ("I've already told … today").
- Review fixes (2026-12-21): `Moment { asking, turn, reminder, retry_open, reports_today }`;
  `Elsewhere { reminder, retry_open, question }`; `Consent::{hold, ask -> Said}`; `exchange.rs`
  holds `run`; offers only with a sender and before any NotSetUp (`told`); `Remembered` in the
  outbox; `offer_question(helper, Reason)`.
- Real tracker: `cc_providers::github::GitHub` with `Secrets::named("github")`; outbox in
  `config::data_dir()/reports`; flushed 8 s after start and every 15 minutes.
- crates/app: marker `data_dir()/run-marker`, only with reports on (no behaviour change otherwise).

## Follow-up fixes (2026-12-21, plan owner's review)

- **Picture blur**: `Policy::strict()` (a guard; `is_hidden` ignores every allowance while one
  lives, `snapshot` still shows them) is held around the report's `desktop.screenshot()`. Both
  desktops (Linux shield, Windows `desktop-win/src/desktop/shots.rs`) call `Policy::is_hidden` at
  capture time, so no `Desktop` trait change was needed. `MockDesktop::shots()` records the apps
  blurred per screenshot. Side effect while the guard lives (one capture): input to an allowed
  sensitive app is refused too.
- **Paths** `report/paths.rs`: `without_paths` (in `scrub::clean`, so said, steps, failure text and
  log lines) and `open_target` (an `open` step's target, in `build::step_label`). Roots: `~`,
  `/home/<x>`, `/Users/<x>`, `/var/home/<x>`, `/root`, `C:\Users\<x>` → `~`; else `/`, `D:\`, `\\`.
  A path runs to a quote, `<>|?`, a line end or ": "; an apostrophe inside a word does not end it.
- **Log** `report/log.rs::shareable`, used by `facts.rs::log_tail` before the last 100 are taken
  (not by `build`, whose tests use short fake lines): WARN/ERROR (minus `WARN_WITH_CONTENT`) and
  `SAFE_INFO` prefixes / `SAFE_INFO_EXACT`; quoted text → `"…"`. A new INFO log line is left out of
  reports until it is added to the allowlist.
- **Phrases**: `DIRECT` (whole), `tell <p> [that] <whole complaint>` or `tell <p> about this`,
  `<whole complaint> [connectives] tell <p> [about it]` or `… report it`. `WHOLE_ONLY` complaints
  ("stuck", "nothing happened", "went wrong", "something's wrong") count only on their own;
  `is_complaint` = anywhere(COMPLAINTS) || `is_whole_complaint`. Overlaps ("gone wrong" + "wrong
  again") are covered by trying each removal (memoised, at most 12 words).
- **Clock changes**: counts use `outbox::within_day` (the 24 h before now, not ahead of it plus
  `SLACK` 5 min); `after_clock_change` (in `give_up_old`) puts queued times ahead of now back to now
  and a `next` further off than `SLOW` to now, and forgets sends ahead; the detector drops offers
  ahead and a `quiet_until` further off than one cool-down.
- **Queue lines**: at the cap, "already told" only when something was sent in 24 h, else
  `waiting_line(helper)` only when something queued in 24 h waits, else `no_room_line(helper)`;
  `GAVE_UP_NOTICE` (UiEvent::Notice, not spoken) when the flush gives one up.
- **Picture link**: `Report::with_picture(link, path)` writes `[Open the picture of the screen](…)`
  plus the path, with anything after `?`/`#` dropped; `GitHub::attach` uses `content.html_url` only
  when it is `https://github.com/<files repo>/blob/…` without a query, else `blob/HEAD/<path>`.
- Stop at the picture question was already handled by the previous run (`Said::Stopped` → `Err`);
  this run added the session tests (`tests/session_report_picture.rs`, mutation-checked). A no to
  sending at all is checked before `interpret_for` (in `converse_with`, only for questions with
  `refusal_stops`): "send nothing" holds the yes-verb "send" and reads as Unclear otherwise.
- **Failure text**: `build::failure_head` passes the head through `reason::shareable`: Parse →
  "the model's reply could not be read", InvalidAction → "the model gave an action that is not
  valid", Model → "the model declined" / "could not be reached" / "request failed (HTTP n)".
  Tool, desktop and config errors keep their (cleaned) words.
