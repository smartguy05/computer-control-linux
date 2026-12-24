//! Whether his words ask to end a background task, for the tool that ends one
//! (`cc_tools::background_tasks`): the model may not on its own.

use super::Asked;

impl Asked {
    /// He asked, in this turn's own words or by a plain yes to our offer, to
    /// stop or cancel the background task whose request is `task`, or no longer
    /// wants it in the background, and did not take that back since. Never for a question, a
    /// refusal, somebody else's words, or words about something else ("stop the
    /// music"). Only the assistant he talks to may ask.
    pub fn asks_to_stop(&self, task: &str) -> bool {
        todo!("whether {:?} asks to stop {task:?}", self.worker)
    }
}
