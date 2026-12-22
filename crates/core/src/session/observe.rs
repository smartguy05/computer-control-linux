//! The observation at the start of every step (the screenshot and the focused
//! window), and what a step does when the screen cannot be seen right now (the
//! computer is locked, a permission prompt is up; [`ScreenBlock`]).
//!
//! Before C8 a blocked screenshot failed the whole turn, even "what time is
//! it". Now the step goes on without a picture and the user message carries
//! [`ScreenBlock::note`]. A step that needs the screen (input, pointing at
//! something, `look`, a tool that puts something on it such as `open_app`) is
//! refused and the refusal fed back once; the second such refusal ends the
//! turn with [`CoreError::ScreenUnavailable`], and so does running out of steps
//! while the screen cannot be seen, so the user hears what to do ("Unlock it
//! and ask me again.") and not "I couldn't finish that". A tool or input the
//! desktop itself refuses that way counts the same.
//!
//! No approval is asked for a step that is known not to run: known from this
//! step's capture, or, without one (`screen_context` off, live voice), from
//! [`Desktop::screen_block`](crate::traits::Desktop::screen_block), asked
//! before the step is planned. A desktop that does not answer it only refuses
//! the step itself, after any approval. Ordinary capture errors and hidden
//! apps are unchanged.

use super::Agent;
use super::turn::Turn;
use crate::action::{Action, ActionKind};
use crate::error::{CoreError, Result};
use crate::event::AgentEvent;
use crate::screen_block::ScreenBlock;
use crate::traits::ImagePart;

/// Steps that need the screen and were refused while it could not be seen,
/// after which the turn ends.
const UNSEEN_TRIES: usize = 2;

/// The outcome the model gets for a step refused because the screen cannot
/// be seen.
pub(super) fn unseen_outcome(reason: ScreenBlock) -> String {
    format!(
        "refused: the screen cannot be seen right now because {}. Do not try to point, click, \
         scroll or type. Answer without the screen, or tell the user what they need to do.",
        reason.plain()
    )
}

/// Whether `kind` needs to see or use the screen: input, showing the user a
/// place on it, and looking again (the next capture would be blocked too).
fn needs_screen(kind: ActionKind) -> bool {
    kind.needs_input()
        || matches!(
            kind,
            ActionKind::Point | ActionKind::Highlight | ActionKind::Annotate | ActionKind::Look
        )
}

impl Agent {
    /// This step's screenshot, or `None` without the screen. A capture the
    /// desktop says cannot be taken right now ([`ScreenBlock::of_error`]) is
    /// `None` too, and sets `turn.blocked`; any other capture error fails.
    pub(super) async fn capture(&self, turn: &mut Turn<'_>) -> Result<Option<ImagePart>> {
        turn.blocked = None;
        if !self.uses_screen() {
            return Ok(None);
        }
        let Some(desktop) = &self.desktop else {
            return Ok(None);
        };
        turn.status("Looking at the screen…");
        let shot = match desktop.screenshot_of(turn.view).await {
            Ok(shot) => shot,
            Err(e) => match e.screen_block() {
                Some(reason) => {
                    // The desktop's own words go to the log only.
                    tracing::info!("no screenshot this step: {reason} ({e:?})");
                    turn.blocked = Some(reason);
                    return Ok(None);
                }
                None => return Err(e),
            },
        };
        turn.emit(AgentEvent::Screen {
            worker: turn.worker,
            jpeg: shot.jpeg.clone().into(),
            width: shot.width,
            height: shot.height,
            shown: desktop.shown().await,
        });
        Ok(Some(ImagePart {
            jpeg: shot.jpeg,
            width: shot.width,
            height: shot.height,
        }))
    }

    /// The focused app and window title, when the screen is used and seen.
    pub(super) async fn focused(&self, turn: &Turn<'_>) -> Option<String> {
        if !self.uses_screen() || turn.blocked.is_some() {
            return None;
        }
        let app = self.desktop.as_ref()?.focused_app().await?;
        Some(match app.window_title {
            Some(title) => format!("{} — {title}", app.name),
            None => app.name,
        })
    }

    /// Whether `action` needs the screen: [`needs_screen`], or a tool that
    /// puts something on it ([`Tool::needs_screen`](crate::traits::Tool::needs_screen)).
    pub(super) fn step_needs_screen(&self, action: &Action) -> bool {
        needs_screen(action.action)
            || (action.action == ActionKind::Tool
                && action
                    .name
                    .as_deref()
                    .and_then(|name| self.tools.get(name))
                    .is_some_and(|tool| tool.needs_screen()))
    }

    /// Before `action` is planned: when it needs the screen and this step's
    /// capture did not already say the screen cannot be seen, ask the desktop
    /// ([`Desktop::screen_block`](crate::traits::Desktop::screen_block)), so a
    /// step that cannot run is refused before any approval. Whether it is
    /// refused (`turn.blocked` is set and it needs the screen).
    pub(super) async fn unseen_now(&self, turn: &mut Turn<'_>, action: &Action) -> bool {
        if !self.step_needs_screen(action) {
            return false;
        }
        if turn.blocked.is_none()
            && let Some(desktop) = &self.desktop
        {
            turn.blocked = desktop.screen_block().await;
        }
        turn.blocked.is_some()
    }

    /// Refuse `action` when the screen cannot be seen this step and it needs
    /// the screen: `Ok(true)` when it was refused and recorded, an error when
    /// that was the last try.
    pub(super) fn refuse_unseen(&self, turn: &mut Turn<'_>, action: &Action) -> Result<bool> {
        match turn.blocked {
            Some(reason) if self.step_needs_screen(action) => {
                unseen(
                    turn,
                    action.clone(),
                    reason,
                    "the screen could not be captured",
                )?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

/// How a turn that ran out of steps ends: with the block when the screen
/// could not be seen on its last step (so the user hears what to do), the step
/// limit otherwise.
pub(super) fn out_of_steps(turn: &Turn<'_>, max_steps: usize) -> CoreError {
    match turn.blocked {
        Some(reason) => CoreError::screen_unavailable(reason, "ran out of steps"),
        None => CoreError::StepLimit(max_steps),
    }
}

/// Record `action` as refused because the screen cannot be seen for `reason`
/// (`detail`: the desktop's words, for the log), or end the turn when it has
/// been tried [`UNSEEN_TRIES`] times.
pub(super) fn unseen(
    turn: &mut Turn<'_>,
    action: Action,
    reason: ScreenBlock,
    detail: &str,
) -> Result<()> {
    turn.unseen += 1;
    // The label can quote typed text: only the kind at INFO.
    tracing::info!("refused a {:?} step while {reason}", action.action);
    tracing::debug!("refused {} while {reason}", action.label());
    if turn.unseen >= UNSEEN_TRIES {
        return Err(CoreError::screen_unavailable(reason, detail));
    }
    turn.record(action, unseen_outcome(reason));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_refusal_names_the_reason_and_what_not_to_do() {
        let text = unseen_outcome(ScreenBlock::Locked);
        assert!(text.starts_with("refused: "), "{text}");
        assert!(text.contains("the computer is locked"), "{text}");
        assert!(text.contains("what they need to do"), "{text}");
    }

    #[test]
    fn only_steps_on_the_screen_need_it() {
        for kind in [
            ActionKind::Click,
            ActionKind::Scroll,
            ActionKind::Type,
            ActionKind::Key,
            ActionKind::Point,
            ActionKind::Highlight,
            ActionKind::Annotate,
            ActionKind::Look,
        ] {
            assert!(needs_screen(kind), "{kind:?}");
        }
        for kind in [ActionKind::Done, ActionKind::Tool] {
            assert!(!needs_screen(kind), "{kind:?}");
        }
    }
}
