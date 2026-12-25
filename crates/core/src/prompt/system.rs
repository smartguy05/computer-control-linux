//! The system prompt: format rules, allowed actions and tool list.

const DESKTOP: &str = include_str!("templates/desktop.md");
const CONTROL: &str = include_str!("templates/control.md");
const GUIDE: &str = include_str!("templates/guide.md");
const CONVERSATION: &str = include_str!("templates/conversation.md");
const TOOLS: &str = include_str!("templates/tools.md");
const STYLE: &str = include_str!("templates/style.md");
/// Where a request is done, for the assistant that may choose.
const PLACE: &str = include_str!("templates/place.md");
const BACKGROUND: &str = include_str!("templates/background.md");
/// Who tells him that a download or copy is done, where the app hears of it.
const WATCHED: &str = include_str!("templates/watched.md");
/// The rule [`WATCHED`] takes the place of.
const WAIT_FIRST: &str = " Wait until the download has finished before you hand off.";
/// The rules for a user who listens instead of looks (also in the live voice's
/// instructions).
pub(crate) const LISTENER: &str = include_str!("templates/listener.md");
/// The scam and password protections every prompt that sees the desktop
/// states, under every profile (also in the live voice's instructions).
pub(crate) const PROTECT: &str = include_str!("templates/protect.md");
/// The assistant's own pill, cards and panel are the user's (also in the live
/// voice's instructions), wherever it may click.
pub(crate) const OWN_CONTROLS: &str = include_str!("templates/own_controls.md");
/// The one rule for a step whose user message says the screen cannot be seen
/// right now (the computer is locked, a permission prompt is up): in every
/// desktop prompt and the live voice's instructions.
pub(crate) const SCREEN_UNSEEN_RULE: &str = include_str!("templates/unseen.md");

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
    /// A background task on the back desk (a hidden desktop of its own).
    pub background: bool,
    /// The assistant he talks to may choose the back desk by context
    /// (`AgentSettings::by_context`): the rule for where a request is done.
    pub by_context: bool,
    /// The app hears by itself when a download or copy is done and tells him
    /// (the `wait_for` tool is there): no waiting for one, no looking at its
    /// progress.
    pub watched: bool,
    pub tools: Vec<ToolDoc>,
    /// The user listens instead of looking (`AgentSettings::listener`): describe
    /// the screen for someone who cannot see it, and state the protections more
    /// firmly. Depends only on the config, never on the request (caching).
    pub listener: bool,
    /// What is remembered about the user. Comes last: everything before it never
    /// changes, so providers can cache it.
    pub memory: String,
}

impl SystemPrompt {
    /// Render the prompt.
    pub fn render(&self) -> String {
        let mut out = String::new();
        if self.screen {
            out.push_str(DESKTOP);
            out.push_str(PROTECT);
            out.push_str(SCREEN_UNSEEN_RULE);
            out.push('\n');
            out.push_str(if self.control { CONTROL } else { GUIDE });
            if self.control {
                out.push_str(OWN_CONTROLS);
            }
            if self.background {
                out.push('\n');
                if self.watched {
                    out.push_str(&BACKGROUND.replace(WAIT_FIRST, ""));
                } else {
                    out.push_str(BACKGROUND);
                }
            } else if self.by_context && self.control {
                out.push('\n');
                out.push_str(PLACE);
            }
            if self.watched && self.control {
                out.push('\n');
                out.push_str(WATCHED);
            }
            if self.listener {
                out.push('\n');
                out.push_str(LISTENER);
            }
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
        if !self.memory.is_empty() {
            out.push('\n');
            out.push_str(&self.memory);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_tasks_get_their_own_rules() {
        let text = SystemPrompt {
            screen: true,
            control: true,
            background: true,
            tools: vec![],
            ..SystemPrompt::default()
        }
        .render();
        assert!(text.contains("BACKGROUND TASK"));
        assert!(text.contains("hand_off"));
        assert!(text.contains("logged out"));
        // B2: everyday work goes through the browser, a terminal is a last
        // resort, the result's file is handed over, and nothing is said.
        assert!(text.contains("download"), "how to download");
        assert!(text.contains("last resort"), "the terminal");
        assert!(text.contains("\"file\""), "the file in the hand-off");
        assert!(text.contains("never read aloud"), "no say");
        let fg = SystemPrompt {
            screen: true,
            control: true,
            background: false,
            tools: vec![],
            ..SystemPrompt::default()
        }
        .render();
        assert!(!fg.contains("BACKGROUND TASK"));
    }

    #[test]
    fn speaking_rules_are_in_every_desktop_prompt() {
        let full = SystemPrompt {
            screen: true,
            control: true,
            background: false,
            tools: vec![],
            ..SystemPrompt::default()
        }
        .render();
        // Unseen work is announced; multi-step tasks get a summary and a wrap-up.
        assert!(full.contains("\"say\""));
        assert!(full.contains("Checking tomorrow's weather"));
        assert!(full.contains("first-person summary"));
        assert!(full.contains("wrap-up"));
        // Point and highlight say where, in words.
        assert!(full.contains("which monitor"));
        let guide = SystemPrompt {
            screen: true,
            control: false,
            background: false,
            tools: vec![],
            ..SystemPrompt::default()
        }
        .render();
        assert!(guide.contains("which monitor"));
        let bg = SystemPrompt {
            screen: true,
            control: true,
            background: true,
            tools: vec![],
            ..SystemPrompt::default()
        }
        .render();
        // B2: a background step's `say` is no longer read as its question
        // (this asserted the old example question before).
        assert!(!bg.contains("Want me to send it?"));
        assert!(bg.contains("never read aloud"));
    }

    #[test]
    fn confirmations_and_questions_are_short_in_every_prompt() {
        // B3: "it read all that", and three sentences where "Do you mean
        // FreeBSD?" would do.
        for (screen, background) in [(false, false), (true, false), (true, true)] {
            let text = SystemPrompt {
                screen,
                control: screen,
                background,
                ..SystemPrompt::default()
            }
            .render();
            assert!(text.contains("at most about fifteen words"), "{text}");
            assert!(text.contains("the shortest question that settles it"));
            // Real answers are not muzzled.
            assert!(text.contains("may be as long as it needs"));
        }
        let live = crate::session::live::live_instructions(true, &[], "now", "", false);
        assert!(live.contains("at most about fifteen words"), "{live}");
        assert!(live.contains("the shortest question that settles it"));
    }

    #[test]
    fn a_review_step_asks_a_yes_no_question() {
        let control = SystemPrompt {
            screen: true,
            control: true,
            ..SystemPrompt::default()
        }
        .render();
        // The one new rule (SPEC §4.5): on "review":true, "say" is a yes/no
        // question naming what will happen, because it may be asked aloud.
        assert!(control.contains("yes/no question"), "{control}");
        assert!(control.contains("Should I send the email to Sarah?"));
        let guide = SystemPrompt {
            screen: true,
            control: false,
            ..SystemPrompt::default()
        }
        .render();
        assert!(!guide.contains("yes/no question"));
        // The contract is documented with it.
        let actions = include_str!("../../../../docs/ACTIONS.md");
        assert!(actions.contains("yes/no question"));
    }

    #[test]
    fn every_desktop_prompt_says_what_to_do_when_the_screen_cannot_be_seen() {
        // One general rule (C8): the note itself goes in the user message, so
        // the system prompt stays the same for every request.
        for (control, listener) in [(true, false), (false, false), (true, true)] {
            let text = SystemPrompt {
                screen: true,
                control,
                listener,
                ..SystemPrompt::default()
            }
            .render();
            assert_eq!(
                text.matches(SCREEN_UNSEEN_RULE).count(),
                1,
                "control {control}, listener {listener}: {text}"
            );
        }
        let rule = SCREEN_UNSEEN_RULE.to_lowercase();
        assert!(rule.contains("the screen cannot be seen"), "{rule}");
        assert!(rule.contains("never guess what is on the screen"), "{rule}");
        assert!(rule.contains("click, scroll or type"), "{rule}");
        assert!(rule.contains("what the user needs to do"), "{rule}");
        // A prompt without the screen never gets the note: no rule there.
        let chat = SystemPrompt::default().render();
        assert!(!chat.contains(SCREEN_UNSEEN_RULE));
    }

    #[test]
    fn memory_comes_last() {
        let mut p = SystemPrompt::default();
        let without = p.render();
        p.memory = "Prefers tea".into();
        assert!(p.render().starts_with(&without));
        assert!(p.render().ends_with("Prefers tea"));
    }

    #[test]
    fn sections_follow_options() {
        let text = SystemPrompt {
            screen: false,
            control: true,
            background: false,
            tools: vec![],
            ..SystemPrompt::default()
        }
        .render();
        assert!(text.contains("cannot see the screen"));
        assert!(!text.contains("\"click\""));

        let guide = SystemPrompt {
            screen: true,
            control: false,
            background: false,
            tools: vec![],
            ..SystemPrompt::default()
        }
        .render();
        assert!(guide.contains("cannot send input"));

        let full = SystemPrompt {
            screen: true,
            control: true,
            background: false,
            tools: vec![ToolDoc {
                name: "calc".into(),
                usage: "math".into(),
            }],
            ..SystemPrompt::default()
        }
        .render();
        assert!(full.contains("\"click\""));
        assert!(full.contains("\"message\":\"\""));
        assert!(full.contains("never answered by typing into the browser"));
        assert!(full.contains("Do not open a new tab"));
        assert!(full.contains("- calc: math"));
    }
}
