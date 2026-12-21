# problem-reports: Completed

> Done items, dated.

- 2026-12-21: red tests and API stubs for phase G (detector, phrases, builder, duplicates,
  outbox, delivery, crash marker, GitHub backend over wiremock, consent over `ScriptedHearing`,
  session tests, dry-run CLI). Consent path mutation-checked against a scratch implementation.
- 2026-12-21: phase G implemented green. cc-core `report/` (detector, phrases, build + scrub,
  duplicate, deliver, outbox, marker, reason), cc-providers `github/`, cc-assistant `report/`
  (Reporter, consent, send, facts, preview) wired into `session/` (events, intercept, commands),
  `Voice::on_not_caught`, `Reminders::is_delivering`; crates/app `cli/` split (keys, stores,
  report), `key set github`, `KeyStore::named`, run marker + panic hook (only with reports on).
  Docs: REPORTS.md (new), PRIVACY.md, ARCHITECTURE.md, CLAUDE.md, READMEs, config example.
  Consent mutations tried, all caught: card treats any button as yes; a dismissed notification as
  yes; `agree` accepts Stop/Unheard; the first answer ignored; the picture answer ignored; the
  model's reply text fed to `Reporter::intercept`; the complaint not intercepted; Stop counted as
  a failure; the cool-down off; the daily cap off by one.
- 2026-12-21: cc-core, cc-providers and cc-assistant tests green on the Windows VM (C:\src\reports,
  own CARGO_TARGET_DIR, over ssh, no desktop session, no audio).
- 2026-12-21: review fixes. Report questions hold `Floor::turn` (now shared with `VoiceConfirmer`)
  and end on the Stop key (spoken and card); the question is shown as a notice and an unheard one
  becomes a card. No offer while a foreground turn runs (`Moment::turn`, from Started/Finished),
  a background step waits (`UiConfirmer::background_waiting`), a hand-off is fresh
  (`Hub::handoff_waiting`), reporting is not set up, or after a NotSetUp in the session.
  `Reporter::intercept` swallows only a direct request or a whole complaint (`is_whole_complaint`)
  that starts an offer; other text runs. An offer that sent nothing stays counted
  (`Detector::not_sent`). Cool-down and offers persist (`Remembered` in `outbox.json`). Offer
  wording by `Reason`, "so it can be fixed", no "Nothing private"; "Okay, just the note then."
  after no to the picture. GitHub: repos must be `private: true` (checked once each), a 403 with
  `retry-after` or a rate-limit message is Busy. Hidden Windows names (`.lnk`, `.exe`, AUMID).
  Mutations tried, all caught by `tests/session_report_guard.rs` / `session_report.rs`: turn check
  off; background-question check off; offers without a sender; Stop race removed (voice and card);
  every text swallowed again; `told` check removed; direct-request cap off; `declined` →
  `reported`; notice removed; unheard → no instead of card; picture no says WONT_DO; detector not
  recalled from the outbox. Not caught by a session test: `Consent::hold` returning no turn (the
  turn contract is tested at the floor/`VoiceConfirmer` level in `approve_voice.rs`).
- 2026-12-21: plan owner's follow-up fixes: report pictures blur every sensitive app
  (`Policy::strict`); file paths and addresses cut down (`report/paths.rs`); only shareable log
  lines (`report/log.rs`); Stop at the picture question tested end to end; more natural phrases by
  shape; outbox gives up by age (7 days), backs off, counts only the last day's queued reports and
  says "waiting" rather than "told"; picture as a plain link with its path.
- 2026-12-21: second follow-up (review of the first): a no to sending at all at the picture
  question ("no, don't send anything", `report::refuses_sending`, `Question::refusal_stops`) ends
  the whole report; errors quoting the model (Parse, InvalidAction, Model refusals) become a fixed
  phrase in failure text (`reason::shareable`) and log lines (`log::without_model_words`); more path
  shapes (`\\?\`, `\Users`, `%VAR%`, `$HOME`, `Documents/…`) and addresses without a scheme
  (`report/addresses.rs`); an opened address keeps only scheme and host; bare "Frozen"/"stuck"/
  "failed" and "not right now" are no complaint (`report/complaints.rs`, `NEEDS_SUBJECT`); more
  complaints and requests ("it froze", "report this to <helper>", "send <helper> a report");
  outbox and detector robust to clock changes (`within_day`, `after_clock_change`, `Queued::late`);
  `no_room_line` when the cap is full with nothing sent or waiting (`max_per_day = 0`).
