# 5. Memories come only from the user's words

Date: 2026-12-17. Status: accepted.

**Context.** The assistant should learn lasting facts without being told each time. The usual design gives the
main model a "save memory" tool. Ours reads screenshots and web pages, so text on a page could plant a memory
that then steers every later request.

**Decision.** The main model cannot save. After a turn, a separate text-only call sees what the user said and
decides what to keep. It never sees screenshots, page text or replies. A local check (embeddings) skips the call for
most turns. Memories are searched with a small local embedding model and plain cosine similarity, without a
vector database.

**Consequences.** Saving works the same for voice, text and live sessions, and costs the main loop nothing.
"Remember what's on my screen" does not work; the user has to say it. How-tos are the exception: they come from
the assistant's own steps, whose descriptions the main model wrote, so they are shown as hints only. ONNX Runtime
adds about 28 MB to the binary.
