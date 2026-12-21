# problem-reports: Todos

> Open work for phase G after the red tests (2026-12-21).

- [ ] Fill every `todo!("problem reports: …")` in cc-core, cc-providers and cc-assistant.
- [ ] Session wiring: detector fed from `session/events.rs` (turns, hand-offs, retry ends), the
      interceptor (direct requests, complaints), the not-caught cue and the run marker; the reporter
      built only when `report.enabled`; flush the outbox at start and periodically.
- [ ] crates/app: `report [--dry-run] "<what happened>"` (cli.rs is at 395 lines: split first),
      `key set github` (keyring + `CCLINUX_GITHUB_TOKEN`), `KeyStore::named`, panic hook → marker,
      `Parts::about` (version, log path).
- [ ] Docs: PRIVACY.md, new REPORTS.md, ARCHITECTURE.md, CLAUDE.md (safety defaults list:
      `report.enabled=false`), crate READMEs, packaging/config.example.toml (`[report]`; the
      example-config test is red until then).
- [ ] Windows VM: cc-core, cc-assistant, cc-providers tests.
