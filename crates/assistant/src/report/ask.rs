//! What is asked and said for a report, and the yes that sends it.

use crate::approve::{Floor, Hearing, Question, Rules, Spoken, converse};
use cc_core::Action;
use cc_core::action::risk::Risk;
use cc_core::report::Reason;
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

/// Said after a no to the picture question: the note still goes.
pub const PICTURE_DECLINED_LINE: &str = "Okay, just the note then.";

/// The question that offers a report, worded for `reason` ([`Reason::Asked`]:
/// the user asked for it). Short, kind, never blaming the user, and no "he"
/// or "she" for the helper.
pub fn offer_question(helper: &str, reason: Reason) -> Question {
    let ask = format!("Should I let {helper} know so it can be fixed?");
    let text = match reason {
        Reason::Asked => format!("Should I let {helper} know that something isn't working?"),
        Reason::Crash => format!("I had a problem the last time I was running. {ask}"),
        Reason::Complaint => format!("Sorry that didn't go right. {ask}"),
        // Asking again is ordinary: it may just not be doing what he wants.
        Reason::Repeated => format!("Is that not working the way you want? {ask}"),
        Reason::NotUnderstood => format!("I'm having trouble understanding. {ask}"),
        Reason::Failures | Reason::SameFailure(_) | Reason::RetryFailed => {
            format!("That's gone wrong a few times. {ask}")
        }
    };
    Question {
        text,
        explicit: None,
        explain: format!(
            "If you say yes, I'll send {helper} a short note with what you asked me in the last \
             few minutes and what went wrong, so it can be fixed. Card numbers and ID numbers \
             are taken out. Nothing is sent if you say no."
        ),
        risk: Risk::Normal,
        verbs: verbs(),
        refusal_stops: false,
        command: None,
    }
}

/// The second question: "Should I include a picture of the screen?"
pub fn picture_question() -> Question {
    Question {
        text: "Should I include a picture of the screen?".into(),
        explicit: None,
        explain: "If you say yes, I'll take one picture of the screen now and send it with the \
                  note. Apps you have hidden are blurred in it. If you say no, only the note goes; \
                  if you say stop, nothing is sent."
            .into(),
        risk: Risk::Normal,
        verbs: verbs(),
        // "No, don't send anything" takes back the whole report.
        refusal_stops: true,
        command: None,
    }
}

/// Said when he asks for a report while the reports of the last day, none
/// of them delivered yet, already fill the daily cap.
pub fn waiting_line(helper: &str) -> String {
    format!(
        "I already have notes for {helper} waiting to be sent. I'll send them when I can reach \
         the internet."
    )
}

/// Said when he asks for a report while there is no room for one today and
/// nothing was sent or waits to be sent (`report.max_per_day` is 0, say).
pub fn no_room_line(helper: &str) -> String {
    format!("I can't send {helper} a note today, so I'll leave it for now.")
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
