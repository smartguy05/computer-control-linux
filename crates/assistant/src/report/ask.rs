//! What is asked and said for a report, and the yes that sends it.

use crate::approve::{Floor, Hearing, Question, Rules, Spoken, converse};
use cc_core::Action;
use cc_core::action::risk::Risk;
use cc_core::session::{Decision, step_verbs};

/// The voice-off card's buttons (`key=Label`).
pub const SEND_BUTTON: &str = "send=Send";
pub const SKIP_BUTTON: &str = "skip=Don't send";

/// Said when the report could not be sent now and waits in the outbox.
pub const QUEUED_LINE: &str = "I couldn't reach the internet, so I'll send it later.";

/// Said (once) when the tracker refuses the token or repository, or reports
/// are on but not set up.
pub const NOT_SET_UP_LINE: &str =
    "I can't send problem reports yet: they aren't set up on this computer.";

/// The question that offers a report. `direct`: the user asked for it.
/// Short, kind, never blaming the user.
pub fn offer_question(helper: &str, direct: bool) -> Question {
    let text = if direct {
        format!("Should I let {helper} know that something isn't working?")
    } else {
        format!("That's gone wrong a few times. Should I let {helper} know so he can fix it?")
    };
    Question {
        text,
        explicit: None,
        explain: format!(
            "If you say yes, I'll send {helper} a short note about what you asked me and what \
             went wrong, so it can be fixed. Nothing private goes in it, and nothing is sent if \
             you say no."
        ),
        risk: Risk::Normal,
        verbs: verbs(),
    }
}

/// The second question: "Should I include a picture of the screen?"
pub fn picture_question() -> Question {
    Question {
        text: "Should I include a picture of the screen?".into(),
        explicit: None,
        explain: "If you say yes, I'll take one picture of the screen now and send it with the \
                  note. Apps you have hidden are blurred in it. If you say no, only the note goes."
            .into(),
        risk: Risk::Normal,
        verbs: verbs(),
    }
}

/// Said after the report was sent: "Okay, I've told Anthony."
pub fn sent_line(helper: &str) -> String {
    format!("Okay, I've told {helper}.")
}

/// Ask `q` aloud and listen (`approve::converse`): true only for a clear yes.
pub async fn agree(hearing: &dyn Hearing, q: &Question, rules: &Rules, floor: &Floor) -> bool {
    matches!(
        converse(hearing, q, rules, floor).await,
        Spoken::Answered(Decision::Run)
    )
}

/// The neutral yes-words ("continue", "confirm"), plus "send" and "tell":
/// "yes, send it" is a yes.
fn verbs() -> Vec<&'static str> {
    let mut v = step_verbs(&Action::default(), None);
    v.extend(["send", "tell", "include"]);
    v
}
