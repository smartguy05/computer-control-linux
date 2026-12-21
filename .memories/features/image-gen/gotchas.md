# image-gen: Gotchas

> providers/src/image.rs, core/src/config/image.rs, assistant/src/wiring.rs (image_tool), extension image_card.js

- An open picture card is part of later screenshots, so the model sees it.
- The HTTP client times out after 90 s; a slow, high-detail image model may need longer.
- Gemini may answer with JPEG: the extension comes from `mimeType`.
- **Unverified**: Gemini's reply shape was only summarised by the docs fetch; the parser accepts `inlineData` and `inline_data`.
