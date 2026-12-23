# scheduling: Completed

> crates/core/src/schedule, crates/tools/src/schedule, crates/assistant/src/schedule.

- 2026-12-17: tool, runner, cards, voice answers, CLI. Adding, listing and cancelling tried with the real model.
- 2026-12-22 (B3): `schedule` is for a time he named; a task for the next 5 minutes with no time in his words starts
  in the background now, or is refused. Short titles (`checked_title`, `Job::name`), one spoken sentence with the
  time (`Confirm::Say`), also for a cancel; a missed task is named, its card has the whole text.
