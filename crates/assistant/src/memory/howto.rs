//! Notes on how a longer task was done, so the next time takes fewer steps.

use super::{Learner, Turned};
use cc_core::action::extract_json_object;
use cc_core::memory::{Entry, Kind, NewEntry};
use cc_core::traits::StepRequest;
use serde::Deserialize;
use std::time::Duration;

/// Shorter tasks are not worth a note (or the model call).
const MIN_STEPS: usize = 4;
const MAX_STEPS: usize = 40;

const SYSTEM: &str = "A desktop assistant just finished a task for its user. From the steps it took, \
write a short note that would let it do the same kind of task faster next time: the route that worked, \
without detours, in at most 3 short sentences. Name apps, menus and shortcuts; leave out names, \
numbers and text that only mattered this once, and never include screen coordinates. Reply with exactly \
one JSON object: {\"name\":\"what the note is for, e.g. Export a PDF from LibreOffice\",\"steps\":\"…\",\
\"replaces\":null}. Set replaces to the id of a stored note on the same task. If the task is unlikely to \
come up again or the route is obvious, reply {\"name\":\"\",\"steps\":\"\"}.";

#[derive(Deserialize)]
struct Note {
    name: String,
    steps: String,
    #[serde(default)]
    replaces: Option<u32>,
}

fn request(turn: &Turned, stored: &[Entry]) -> StepRequest {
    let mut user = format!("Request: {:?}\nSteps:\n", turn.request);
    for (i, s) in turn.steps.iter().take(MAX_STEPS).enumerate() {
        user.push_str(&format!("{}. {s}\n", i + 1));
    }
    if !stored.is_empty() {
        user.push_str("Stored notes:\n");
        for e in stored {
            user.push_str(&format!("{}. {}\n", e.id, e.line()));
        }
    }
    let mut r = StepRequest::text(SYSTEM, user);
    r.max_tokens = 300;
    r
}

impl Learner {
    /// Keep a note on `turn` if it was a longer task that worked. Quiet: the user
    /// sees it in `<app> memory list`.
    pub async fn note(&self, turn: &Turned) {
        if !turn.ok || !turn.foreground || turn.steps.len() < MIN_STEPS {
            return;
        }
        let _busy = self.busy.lock().await;
        let stored = {
            let (memory, text) = (self.memory.clone(), turn.request.clone());
            tokio::task::spawn_blocking(move || {
                let mut found = memory.search(&text, 10);
                found.retain(|e| e.kind == Kind::Howto);
                found.truncate(3);
                found
            })
            .await
            .unwrap_or_default()
        };
        let req = request(turn, &stored);
        let reply =
            match tokio::time::timeout(Duration::from_secs(20), self.model.complete(&req)).await {
                Ok(Ok(r)) => r,
                _ => return,
            };
        let Some(note) =
            extract_json_object(&reply).and_then(|j| serde_json::from_str::<Note>(j).ok())
        else {
            return;
        };
        if note.name.trim().is_empty() || note.steps.trim().is_empty() {
            return;
        }
        let new = NewEntry {
            kind: Kind::Howto,
            name: note.name,
            text: note.steps,
            replaces: note
                .replaces
                .filter(|id| stored.iter().any(|e| e.id == *id)),
        };
        let memory = self.memory.clone();
        match tokio::task::spawn_blocking(move || memory.save(new)).await {
            // Its name is in his words: only at DEBUG.
            Ok(Ok(e)) => {
                tracing::info!("memory: noted how to do something");
                tracing::debug!("memory: noted how to {:?}", e.name);
            }
            Ok(Err(e)) => tracing::info!("memory: no note kept: {e}"),
            Err(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::memory::Memory;
    use cc_core::testing::MockModel;
    use std::sync::Arc;

    fn turn(steps: usize) -> Turned {
        Turned {
            request: "export this as a pdf".into(),
            steps: (0..steps).map(|i| format!("click menu {i}")).collect(),
            ok: true,
            foreground: true,
            ..Turned::default()
        }
    }

    #[tokio::test]
    async fn notes_longer_tasks_once() {
        let dir = tempfile::tempdir().unwrap();
        let memory = Arc::new(Memory::open(dir.path(), &Default::default()));
        let reply = r#"{"name":"Export a PDF","steps":"File, Export As, PDF."}"#;
        let model = Arc::new(MockModel::new([reply, reply, r#"{"name":"","steps":""}"#]));
        let l = Learner::new(memory.clone(), model.clone());
        l.note(&turn(2)).await;
        l.note(&Turned {
            ok: false,
            ..turn(6)
        })
        .await;
        assert_eq!(model.calls(), 0);
        l.note(&turn(6)).await;
        l.note(&turn(6)).await;
        let entries = memory.entries();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kind, Kind::Howto);
        assert!(entries[0].line().contains("may be out of date"));
        l.note(&turn(6)).await;
        assert_eq!(memory.entries().len(), 1);
    }
}
