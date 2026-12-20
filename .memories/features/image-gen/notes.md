# image-gen: Notes

> providers/src/image.rs, core/src/config/image.rs, assistant/src/wiring.rs (image_tool), extension image_card.js

- `generate_image {prompt,title?,shape?}` → `ImageTool` (OpenAI `/images/generations` or Gemini `generateContent`), saves into the tools' output dir.
- `ImageConfig::pick(chat, openai_key, gemini_key)`: `auto` = chat provider, then OpenAI, then Gemini. Foreground agents only; not registered for the demo model.
- Display is not specific to this tool: the bridge sends `ShowImage(id, path, title)` (overlay v4) for any foreground `ToolOutput` with a png/jpg/webp file, so charts and diagrams float too. Cards stay until closed (at most 6; the oldest goes).
- Model ids are in `core/src/config/model.rs::default_image_model`, checked 2026-12-17.
