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
  failed/today`, `flush` stops at the first retryable failure; `NotSetUp` drops and reports once.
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
