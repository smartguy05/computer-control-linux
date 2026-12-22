//! The kinds of trouble and why a report is offered, in words: the short,
//! stable reason in an issue's title and the sentence in its body.

/// What kind of failure a turn ended in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Trouble {
    /// It used all its steps.
    StepLimit,
    /// The model failed or gave something unusable.
    Model,
    /// No connection to the model.
    Offline,
    /// A step was refused or blocked (a hidden app).
    Refused,
    /// A background task handed off as failed.
    HandOff,
    /// Anything else (desktop, tool, config).
    Other,
}

impl Trouble {
    /// The kind of failure in an `AgentEvent::Error` message; `None` when the
    /// user stopped the turn, or the screen could not be seen (the computer is
    /// locked, a permission prompt is up; `ScreenBlock::in_message`): not a fault.
    pub fn of(message: &str) -> Option<Self> {
        if crate::ScreenBlock::in_message(message).is_some() {
            return None;
        }
        let m = message.to_ascii_lowercase();
        if m.contains("stopped by user") {
            return None;
        }
        let offline = [
            "error sending request",
            "connect",
            "dns",
            "timed out",
            "timeout",
            "network",
            "offline",
        ];
        Some(if m.starts_with("reached the step limit") {
            Self::StepLimit
        } else if m.contains("is hidden by the user")
            || m.contains("refused")
            || m.contains("blocked")
        {
            Self::Refused
        } else if m.starts_with("model request failed") {
            if offline.iter().any(|w| m.contains(w)) {
                Self::Offline
            } else {
                Self::Model
            }
        } else if m.starts_with("could not read the model reply")
            || m.starts_with("invalid action from model")
        {
            Self::Model
        } else {
            Self::Other
        })
    }
}

/// What a report may show of a turn's error `message`. The errors that end
/// on the model's reply carry that reply, or its refusal, in their text
/// (`CoreError::Parse`, `InvalidAction`, `Model`): they become a fixed
/// phrase, with an HTTP status when there is one. Other errors keep their
/// words (the report still cleans them).
pub(super) fn shareable(message: &str) -> String {
    let m = message.trim().to_ascii_lowercase();
    if m.starts_with("could not read the model reply") {
        return "the model's reply could not be read".into();
    }
    if m.starts_with("invalid action from model") {
        return "the model gave an action that is not valid".into();
    }
    if !m.starts_with("model request failed") {
        return message.to_string();
    }
    if m.contains("the model declined") {
        return "the model declined".into();
    }
    if Trouble::of(message) == Some(Trouble::Offline) {
        return "the model could not be reached".into();
    }
    match http_status(&m) {
        Some(code) => format!("the model request failed (HTTP {code})"),
        None => "the model request failed".into(),
    }
}

/// The first HTTP error status (400 to 599) written in `m`.
fn http_status(m: &str) -> Option<u16> {
    m.split(|c: char| !c.is_ascii_digit())
        .filter(|w| w.len() == 3)
        .filter_map(|w| w.parse::<u16>().ok())
        .find(|n| (400..600).contains(n))
}

/// How a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Ok,
    Failed(Trouble),
    /// The user stopped it (Stop), or it could not run because the screen
    /// could not be seen: not a failure.
    Cancelled,
}

/// How the stronger-model retry offer ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryEnd {
    Declined,
    /// The retry ran and failed too.
    Failed,
    Succeeded,
}

/// Why a report is offered (or was asked for).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Several failures of different kinds.
    Failures,
    /// The same kind of failure more than once.
    SameFailure(Trouble),
    /// The stronger-model retry failed too.
    RetryFailed,
    /// The last run crashed.
    Crash,
    /// The user said it went wrong after a failure.
    Complaint,
    /// Speech was not understood several times in a row.
    NotUnderstood,
    /// The same request again and again.
    Repeated,
    /// The user asked for a report.
    Asked,
}

impl Reason {
    /// A few words for the issue title and duplicate matching ("keeps failing").
    /// Stable: duplicates are found by it.
    pub fn short(self) -> &'static str {
        match self {
            Self::Failures => "keeps failing",
            Self::SameFailure(Trouble::StepLimit) => "runs out of steps",
            Self::SameFailure(Trouble::Model) => "model errors",
            Self::SameFailure(Trouble::Offline) => "cannot reach the model",
            Self::SameFailure(Trouble::Refused) => "steps refused",
            Self::SameFailure(Trouble::HandOff) => "background tasks fail",
            Self::SameFailure(Trouble::Other) => "keeps failing the same way",
            Self::RetryFailed => "stronger model failed too",
            Self::Crash => "crashed",
            Self::Complaint => "user says it went wrong",
            Self::NotUnderstood => "speech not understood",
            Self::Repeated => "same request again and again",
            Self::Asked => "user asked for help",
        }
    }

    /// A sentence for the report body, in plain words.
    pub fn plain(self) -> String {
        match self {
            Self::Failures => "Several requests in a row failed, in different ways.".into(),
            Self::SameFailure(kind) => format!(
                "The same kind of failure happened more than once in a few minutes: {}.",
                kind.plain()
            ),
            Self::RetryFailed => {
                "A request failed, and the retry with the stronger model failed too.".into()
            }
            Self::Crash => "The app crashed (panicked) the last time it ran.".into(),
            Self::Complaint => "The user said it went wrong, right after a failure.".into(),
            Self::NotUnderstood => {
                "The user's speech was not understood several times in a row.".into()
            }
            Self::Repeated => {
                "The user asked for the same thing again and again within a few minutes.".into()
            }
            Self::Asked => "The user asked for a problem report.".into(),
        }
    }
}

impl Trouble {
    /// What this kind of failure is, in a few plain words.
    pub fn plain(self) -> &'static str {
        match self {
            Self::StepLimit => "it used all its steps without finishing",
            Self::Model => "the model failed or gave an unusable answer",
            Self::Offline => "the model could not be reached",
            Self::Refused => "a step was refused or blocked",
            Self::HandOff => "a background task failed",
            Self::Other => "something else went wrong (desktop, tool or settings)",
        }
    }
}
