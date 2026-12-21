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
