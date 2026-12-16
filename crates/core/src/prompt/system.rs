//! The system prompt: format rules, allowed actions and tool list.

const DESKTOP: &str = include_str!("templates/desktop.md");
const CONTROL: &str = include_str!("templates/control.md");
const GUIDE: &str = include_str!("templates/guide.md");
const CONVERSATION: &str = include_str!("templates/conversation.md");
const TOOLS: &str = include_str!("templates/tools.md");
const STYLE: &str = include_str!("templates/style.md");

/// Documentation for one tool, as shown to the model.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolDoc {
    pub name: String,
    pub usage: String,
}

/// Options that decide which sections the system prompt contains.
#[derive(Debug, Clone, Default)]
pub struct SystemPrompt {
    /// A screenshot is attached.
    pub screen: bool,
    /// Input actions are allowed.
    pub control: bool,
    pub tools: Vec<ToolDoc>,
}

impl SystemPrompt {
    /// Render the prompt.
    pub fn render(&self) -> String {
        let mut out = String::new();
        if self.screen {
            out.push_str(DESKTOP);
            out.push('\n');
            out.push_str(if self.control { CONTROL } else { GUIDE });
        } else {
            out.push_str(CONVERSATION);
        }
        if !self.tools.is_empty() {
            out.push('\n');
            out.push_str(TOOLS);
            for tool in &self.tools {
                out.push_str(&format!("- {}: {}\n", tool.name, tool.usage));
            }
        }
        out.push('\n');
        out.push_str(STYLE);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_follow_options() {
        let text = SystemPrompt {
            screen: false,
            control: true,
            tools: vec![],
        }
        .render();
        assert!(text.contains("cannot see the screen"));
        assert!(!text.contains("\"click\""));

        let guide = SystemPrompt {
            screen: true,
            control: false,
            tools: vec![],
        }
        .render();
        assert!(guide.contains("cannot send input"));

        let full = SystemPrompt {
            screen: true,
            control: true,
            tools: vec![ToolDoc {
                name: "calc".into(),
                usage: "math".into(),
            }],
        }
        .render();
        assert!(full.contains("\"click\""));
        assert!(full.contains("say nothing"));
        assert!(full.contains("never answered by typing into the browser"));
        assert!(full.contains("Do not open a new tab"));
        assert!(full.contains("- calc: math"));
    }
}
