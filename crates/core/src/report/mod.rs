//! Problem reports, the pure half (SPEC: "notice trouble, offer by voice, file
//! an issue"). The user may be elderly with low vision and speak to the
//! assistant only: when things keep going wrong, the assistant offers to tell
//! their helper, and on a spoken yes files an issue the helper can fix from.
//!
//! - [`trouble`]: the detector (failed turns, the retry offer's end,
//!   complaints, repeats, speech not understood, a crash) → an [`Offer`].
//! - [`phrases`]: the user's own words, matched locally: "report a problem",
//!   "tell Anthony it's broken", "that didn't work".
//! - [`build`]: the redacted report (title, labels, Markdown body).
//! - [`duplicate`]: adding to an open issue instead of opening another.
//! - [`deliver`]: one report through an `IssueTracker`.
//! - [`outbox`]: the private queue for reports that could not be sent yet.
//! - [`log`]: which log lines may go in (no transcripts, no model output).
//! - [`marker`]: whether the last run crashed.
//!
//! The model can never cause, word, attach to or answer a report: nothing here
//! takes model output, and there is no tool for it. The voice half (asking,
//! the consent rules) is `cc_assistant::report`.

mod addresses;
pub mod build;
mod complaints;
pub mod deliver;
pub mod duplicate;
pub mod log;
pub mod marker;
pub mod outbox;
mod paths;
pub mod phrases;
mod reason;
mod scrub;
pub mod trouble;

#[cfg(test)]
mod build_tests;
#[cfg(test)]
mod trouble_tests;

pub use build::{
    AUTO_LABEL, Facts, LOG_LINES, MAX_BODY, Report, TurnFacts, build, flags, reporter_label,
};
pub use deliver::{Delivered, deliver, picture_path};
pub use duplicate::duplicate;
pub use marker::{LastRun, RunMarker};
pub use outbox::{Flushed, Kept, MAX_AGE, Outbox, Queued, Which, flush};
pub use phrases::{
    is_complaint, is_report_request, is_whole_complaint, refuses_sending, same_request,
};
pub use trouble::{
    Detector, Ended, Moment, Offer, Reason, Remembered, RetryEnd, Rules, Signal, Trouble,
};
