# problem-reports: Todos

> Open work for phase G (2026-12-21, after the green implementation).

- [ ] Try on a real desktop by voice: the offer after two failures, "report a problem", the picture
      question, the outbox after unplugging the network (never against the real GitHub API in tests;
      a manual try needs the helper's own private repo and token).
- [ ] cclinux has no log file (stderr only), so reports say "no log file is known". If a log file is
      added (or for ccwin), pass it in `About::log`.
- [ ] `report --dry-run` and `setup_problem` do not check that the repositories are private (the
      dry run never reads the token or calls GitHub); the check happens before the first real send.
- [ ] Between a submit and its turn's `Started` event the reporter does not yet know a turn is
      coming (the flush loop or "didn't catch that" could offer in that gap; tiny window).
