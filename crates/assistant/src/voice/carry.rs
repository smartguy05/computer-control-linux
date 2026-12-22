//! The voice's side of carrying on after a cut-off (`carry_on.rs` decides):
//! a command that started a foreground turn opens the window, the turn's
//! events close it, and speech in it is recorded, heard and either joined to
//! the earlier words in place of the turn (`Coordinator::restart_foreground`)
//! or, when the turn did something meanwhile, taken the usual way (a steering
//! note to the running turn). No wake word and no "was that said to me?"
//! check: he started again within seconds, before anything was said or done.

use super::Voice;
use cc_core::AgentEvent;
use cc_core::workers::Coordinator;
use tokio::sync::mpsc::UnboundedReceiver;

impl Voice {
    /// One of the agents' events: the foreground turn acting, answering or
    /// ending closes the carry-on window ([`super::carry_on::closes`]).
    pub(crate) fn on_turn_event(&self, event: &AgentEvent) {
        let _ = event;
        todo!("P2: close the carry-on window")
    }

    /// Whether speech starting now would carry on the last command.
    pub(super) fn carry_on_open(&self) -> bool {
        todo!("P2: whether the carry-on window is open")
    }

    /// He started talking again just after his command was sent (`prefix`:
    /// the audio since speech began). Records and hears the rest; noise does
    /// nothing (the window goes on); otherwise the joined words replace the
    /// turn when the window held, else the new words are submitted as usual.
    pub(super) async fn carry_on(
        &self,
        rx: &mut UnboundedReceiver<Vec<i16>>,
        prefix: Vec<i16>,
        coordinator: &Coordinator,
    ) {
        let _ = (rx, prefix, coordinator);
        todo!("P2: carry on after a cut-off")
    }
}

#[cfg(test)]
#[path = "carry_tests.rs"]
mod tests;
