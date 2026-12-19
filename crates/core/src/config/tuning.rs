//! Speed settings for the chat model: how much it thinks (`effort`) and whether
//! to pay for faster processing (`priority`). Each provider maps them to its own
//! request fields (see `crates/providers/src/*/request.rs`).

use serde::{Deserialize, Serialize};

/// How much the model reasons before it answers. Lower is faster and cheaper,
/// and may misread hard screens more often.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    /// The provider's default (nothing is sent).
    #[default]
    #[serde(rename = "")]
    Default,
    None,
    Minimal,
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

/// The speed settings passed to a provider.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tuning {
    pub effort: Effort,
    /// Faster processing at a higher price, where the provider offers it.
    pub priority: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Deserialize)]
    struct T {
        effort: Effort,
    }

    #[test]
    fn reads_effort_from_toml() {
        let t: T = toml::from_str(r#"effort = """#).unwrap();
        assert_eq!(t.effort, Effort::Default);
        let t: T = toml::from_str(r#"effort = "low""#).unwrap();
        assert_eq!(t.effort, Effort::Low);
        let t: T = toml::from_str(r#"effort = "xhigh""#).unwrap();
        assert_eq!(t.effort, Effort::Xhigh);
        assert!(toml::from_str::<T>(r#"effort = "turbo""#).is_err());
    }
}
