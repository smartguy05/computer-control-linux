//! Rough capability inference from model ids (airglide's `ProviderCatalog` idea,
//! simplified). Users can always override vision in config later.

use cc_core::config::ProviderKind;

/// Whether a model id is expected to accept images.
pub fn supports_vision(provider: ProviderKind, model: &str) -> bool {
    let m = model.to_ascii_lowercase();
    match provider {
        ProviderKind::Demo => true,
        // All current Claude chat models accept images.
        ProviderKind::Anthropic => m.starts_with("claude"),
        ProviderKind::Gemini => !m.contains("embedding"),
        ProviderKind::OpenAi => {
            let text_only = [
                "gpt-3.5",
                "o1-mini",
                "o3-mini",
                "embedding",
                "whisper",
                "tts",
            ];
            if text_only.iter().any(|t| m.contains(t)) {
                return false;
            }
            // Local servers: assume vision only for model names that say so.
            m.starts_with("gpt-4o")
                || m.starts_with("gpt-4.1")
                || m.starts_with("gpt-5")
                || m.starts_with("gpt-6")
                || m.starts_with("o3")
                || m.starts_with("o4")
                || [
                    "vision",
                    "-vl",
                    "llava",
                    "pixtral",
                    "gemma3",
                    "qwen2.5vl",
                    "qwen3-vl",
                    "minicpm-v",
                ]
                .iter()
                .any(|t| m.contains(t))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infers_vision() {
        assert!(supports_vision(
            ProviderKind::Anthropic,
            "claude-sonnet-5-5"
        ));
        assert!(supports_vision(ProviderKind::OpenAi, "gpt-6.3-astra"));
        assert!(supports_vision(ProviderKind::OpenAi, "qwen2.5vl:7b"));
        assert!(!supports_vision(ProviderKind::OpenAi, "llama3.1:8b"));
        assert!(!supports_vision(ProviderKind::OpenAi, "gpt-3.5-turbo"));
    }
}
