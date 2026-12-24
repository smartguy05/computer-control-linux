//! Words the app acts on by itself ("stop that", "do that here", a yes to its
//! question): whole as they are, so the voice waits for no turn check, thinking
//! pause or follow-up check before they are sent (the owner's report,
//! 2026-12-24: 1 to 4 s more, then the model).

use super::Voice;
use std::sync::Arc;

impl Voice {
    /// Ask `f` whether what was just heard, without the wake word, is such a
    /// phrase now. It must do nothing: the words are sent like any others.
    pub fn recognise_controls(&self, _f: Arc<dyn Fn(&str) -> bool + Send + Sync>) {
        todo!("ask it in `hear` and `follow_up`")
    }
}
