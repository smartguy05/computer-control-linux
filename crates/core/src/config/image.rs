//! Settings for picture generation (`[image]`).

use super::ProviderKind;
use serde::{Deserialize, Serialize};

/// Who makes pictures for the `generate_image` tool.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageProvider {
    /// The chat provider when it can make pictures and has a key, else whichever
    /// of OpenAI and Gemini has a key.
    #[default]
    Auto,
    OpenAi,
    Gemini,
    /// No `generate_image` tool.
    Off,
}

/// Picture generation. Each picture is a paid request to the provider.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ImageConfig {
    pub provider: ImageProvider,
    /// Empty means [`ProviderKind::default_image_model`].
    pub model: String,
}

impl ImageConfig {
    /// The provider to use, given the chat provider and which keys exist.
    /// `None` means there is no tool.
    pub fn pick(
        &self,
        chat: ProviderKind,
        openai_key: bool,
        gemini_key: bool,
    ) -> Option<ProviderKind> {
        let has = |p: ProviderKind| match p {
            ProviderKind::OpenAi => openai_key,
            ProviderKind::Gemini => gemini_key,
            _ => false,
        };
        let wanted = match self.provider {
            ImageProvider::Off => return None,
            ImageProvider::OpenAi => vec![ProviderKind::OpenAi],
            ImageProvider::Gemini => vec![ProviderKind::Gemini],
            ImageProvider::Auto => vec![chat, ProviderKind::OpenAi, ProviderKind::Gemini],
        };
        wanted.into_iter().find(|p| has(*p))
    }

    /// The model id for `provider`.
    pub fn model_id(&self, provider: ProviderKind) -> String {
        if self.model.is_empty() {
            provider
                .default_image_model()
                .unwrap_or_default()
                .to_string()
        } else {
            self.model.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_follow_the_chat_provider_then_any_key() {
        let auto = ImageConfig::default();
        use ProviderKind::{Anthropic, Gemini, OpenAi};
        assert_eq!(auto.pick(Gemini, true, true), Some(Gemini));
        assert_eq!(auto.pick(OpenAi, true, true), Some(OpenAi));
        assert_eq!(auto.pick(Anthropic, true, true), Some(OpenAi));
        assert_eq!(auto.pick(Anthropic, false, true), Some(Gemini));
        assert_eq!(auto.pick(Gemini, true, false), Some(OpenAi));
        assert_eq!(auto.pick(OpenAi, false, false), None);
        let fixed = ImageConfig {
            provider: ImageProvider::Gemini,
            model: "mine".into(),
        };
        assert_eq!(fixed.pick(OpenAi, true, true), Some(Gemini));
        assert_eq!(fixed.pick(OpenAi, true, false), None);
        assert_eq!(fixed.model_id(Gemini), "mine");
        assert_eq!(auto.model_id(OpenAi), OpenAi.default_image_model().unwrap());
        let off = ImageConfig {
            provider: ImageProvider::Off,
            ..ImageConfig::default()
        };
        assert_eq!(off.pick(OpenAi, true, true), None);
        // Written in the config file as lower-case words.
        let c: ImageConfig = toml::from_str("provider = \"openai\"").unwrap();
        assert_eq!(c.provider, ImageProvider::OpenAi);
    }
}
