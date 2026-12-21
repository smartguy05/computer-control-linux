# memory: Notes

> crates/core/src/memory, crates/embed, crates/assistant/src/memory, crates/tools/src/memory.

- Design: docs/MEMORY.md and ADR 5.
- User decisions (2026-12-17): auto-save and say so; usage from the assistant plus GNOME recents; routines, how-tos and favourite tools; search by meaning (local), no vector DB; keep API cost low.
- Measured 2026-12-17 (Ryzen 9 3900X): model load 250 ms, 5 ms per request, +80 MB RAM. 40/41 test requests find the right memory in the top 5. The learning check catches 10/10 statements with 5/53 false alarms. The test phrases were written by the developer and the thresholds tuned on them, so real use will be somewhat worse.
- Measured with the real model: 1160 of about 1200 input tokens come from OpenAI's cache, on Chat Completions, without any request change.

## Confirmations name the memory (2026-12-17)
- "I'll remember that." came after the reply, so the user could not tell what "that" was. The learning call
  now also returns `say` (second person), spoken as "I'll remember that you prefer metric units."; without a
  usable `say` the stored line is read out. Forgetting names the entry too.
