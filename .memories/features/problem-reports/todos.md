# problem-reports: Todos

> Open work for phase G (2026-12-21, after the green implementation).

- [ ] Windows VM: run cc-core, cc-assistant, cc-providers tests there (not done in the implement step).
- [ ] Try on a real desktop by voice: the offer after two failures, "report a problem", the picture
      question, the outbox after unplugging the network (never against the real GitHub API in tests;
      a manual try needs the helper's own private repo and token).
- [ ] cclinux has no log file (stderr only), so reports say "no log file is known". If a log file is
      added (or for ccwin), pass it in `About::log`.
- [ ] With a voice that cannot play or hear (no speaker or mic), `agree` is Unheard = no and no card
      is shown: a report can then only be asked for with the voice off. Consider falling back to the card.
- [ ] The reporter's spoken questions do not take the `VoiceConfirmer`'s turn lock; they rely on
      `Moment::asking` and the floor. An approval that starts while a report question is being asked
      could overlap (rare: offers come after a turn has ended).
