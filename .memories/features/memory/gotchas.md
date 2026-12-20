# memory: Gotchas

> crates/core/src/memory, crates/embed, crates/assistant/src/memory, crates/tools/src/memory.

- Cosine scores of wanted and unrelated pairs overlap, so no threshold separates them. `FLOOR` only drops clear misses; the result limit does the rest (about 3 stray lines per unrelated request).
- bge's recommended query prefix made results worse. Rank fusion with word matches did too; a small word bonus works.
- Prompt caching needs the system prompt to be identical between requests: never put the time or matches in it.
- `jiff` 1.x renamed `Zoned` to `ZonedDateTime`.
- ONNX Runtime is downloaded at build time (`ort-download-binaries-rustls-tls`): the first build needs the network.
- **Unverified**: learning by voice in the daemon, live sessions, how-tos from a real task, and token caching with screenshots attached.
