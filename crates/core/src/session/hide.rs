//! Apps the user has hidden from the model: asking the user (never the model)
//! whether one may be shown, and telling the model what it cannot see.

use super::turn::{Agent, Turn};
use crate::privacy::{HiddenApp, named_in};
use std::time::Instant;

/// What the model is told when a step lands on a hidden app.
pub(super) fn blocked(app: &str) -> String {
    format!(
        "blocked: {app} is hidden by the user; you cannot see or use it. Work elsewhere, or \
         finish and tell the user they can show it to you from the shield button on the pill."
    )
}

/// The hidden apps on screen as a line for the model, or `None` when there are none.
pub(super) fn hidden_line(apps: &[HiddenApp]) -> Option<String> {
    if apps.is_empty() {
        return None;
    }
    let names: Vec<&str> = apps.iter().map(|a| a.name.as_str()).collect();
    Some(format!(
        "Hidden by the user (blurred in the screenshot, off limits): {}.",
        names.join(", ")
    ))
}

impl Agent {
    /// The hidden apps on screen now.
    pub(super) async fn hidden(&self) -> Vec<HiddenApp> {
        match &self.desktop {
            Some(d) if self.uses_screen() && self.privacy.is_some() => d.hidden().await,
            _ => Vec::new(),
        }
    }

    /// Ask the user whether the hidden app called `name` may be shown, at most once
    /// per turn. A yes lasts for this request, or for the usual time where there is
    /// no single request (live voice). Never asked once the turn was stopped, and
    /// a Stop while he is asked is a no.
    pub(super) async fn reveal(&self, turn: &mut Turn<'_>, name: &str) -> bool {
        let Some(policy) = &self.privacy else {
            return false;
        };
        if turn.asked.iter().any(|a| a == name) {
            return false;
        }
        turn.asked.push(name.to_string());
        let ids: Vec<String> = self
            .hidden()
            .await
            .into_iter()
            .filter(|a| a.name == name)
            .map(|a| a.app)
            .collect();
        if ids.is_empty() || turn.cancel.is_cancelled() {
            return false;
        }
        turn.status(&format!("{name} is hidden. Waiting for you to allow it…"));
        let asking = Instant::now();
        let shown = turn
            .unless_stopped(self.confirmer.reveal(turn.worker, name))
            .await
            .unwrap_or(false);
        turn.waits.review += asking.elapsed();
        if !shown {
            return false;
        }
        for id in &ids {
            if turn.whole_request {
                policy.allow_request(turn.worker, id);
            } else {
                policy.allow_default(id, Instant::now());
            }
        }
        true
    }

    /// The request names a hidden app that is on screen ("reply in Signal"): ask
    /// before the first screenshot rather than after a blocked step.
    pub(super) async fn reveal_named(&self, turn: &mut Turn<'_>) {
        let names: Vec<String> = self.hidden().await.into_iter().map(|a| a.name).collect();
        for name in named_in(turn.request, &names) {
            self.reveal(turn, &name).await;
        }
    }
}
