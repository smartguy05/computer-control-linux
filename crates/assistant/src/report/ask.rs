//! What is asked and said for a report, and the yes that sends it.

use crate::approve::{Floor, Hearing, Question, Rules};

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
    let _ = (helper, direct);
    todo!("problem reports: the offer")
}

/// The second question: "Should I include a picture of the screen?"
pub fn picture_question() -> Question {
    todo!("problem reports: the picture question")
}

/// Said after the report was sent: "Okay, I've told Anthony."
pub fn sent_line(helper: &str) -> String {
    let _ = helper;
    todo!("problem reports: sent")
}

/// Ask `q` aloud and listen (`approve::converse`): true only for a clear yes.
pub async fn agree(hearing: &dyn Hearing, q: &Question, rules: &Rules, floor: &Floor) -> bool {
    let _ = (hearing, q, rules, floor);
    todo!("problem reports: consent")
}
