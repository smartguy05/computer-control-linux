//! A line added to the user message of every later request ("shorter
//! answers", `voice::adjust`), never to the system prompt, which stays the
//! same for every request so providers can cache it.

use async_trait::async_trait;
use cc_core::traits::{ContextParts, TurnContext};
use std::sync::{Arc, Mutex};

/// The note, shared by every agent of the session. Clones share one value.
#[derive(Clone, Default)]
pub struct RequestNote(Arc<Mutex<Option<String>>>);

impl RequestNote {
    /// Set (or clear) the note for the requests that follow.
    pub fn set(&self, note: Option<&str>) {
        *self.0.lock().unwrap() = note.map(str::to_string);
    }

    pub fn get(&self) -> Option<String> {
        self.0.lock().unwrap().clone()
    }
}

/// What is remembered (if anything), plus the note.
pub(crate) struct Noted {
    pub inner: Option<Arc<dyn TurnContext>>,
    pub note: RequestNote,
}

#[async_trait]
impl TurnContext for Noted {
    async fn render(&self, request: &str) -> ContextParts {
        let mut parts = match &self.inner {
            Some(inner) => inner.render(request).await,
            None => ContextParts::default(),
        };
        if let Some(note) = self.note.get() {
            parts.matches.push_str(&note);
            parts.matches.push('\n');
        }
        parts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Core;
    #[async_trait]
    impl TurnContext for Core {
        async fn render(&self, _: &str) -> ContextParts {
            ContextParts {
                core: "Prefers tea".into(),
                matches: "- likes Earl Grey\n".into(),
            }
        }
    }

    #[tokio::test]
    async fn the_note_goes_with_the_request_and_never_the_core() {
        let note = RequestNote::default();
        let ctx = Noted {
            inner: Some(Arc::new(Core)),
            note: note.clone(),
        };
        let before = ctx.render("hi").await;
        assert_eq!(before.matches, "- likes Earl Grey\n");
        note.set(Some("(Short answers.)"));
        let after = ctx.render("hi").await;
        assert_eq!(
            after.core, before.core,
            "the system prompt part is unchanged"
        );
        assert_eq!(after.matches, "- likes Earl Grey\n(Short answers.)\n");
        let bare = Noted { inner: None, note };
        assert_eq!(bare.render("hi").await.matches, "(Short answers.)\n");
    }
}
