# problem-reports: Gotchas

> Traps found while writing the tests.

- `interpret_for` treats "maybe" as a no-word (Skip), not Unclear: use other words to test retries.
- `jiff` 1.x names the zoned type `ZonedDateTime` (not `Zoned`); `Timestamp::to_zoned_datetime`.
- Tests that only assert "nothing happened" pass against the stubs; each such session test also
  proves the reporter is live afterwards (a real request files an issue), so it is red until wired.
- Nothing here is tried against the real GitHub API (never, not even by hand in tests).
