//! Overlay calls for an agent's events.

use super::{Bridge, Call};
use cc_core::AgentEvent;
use cc_core::action::Shape;
use cc_core::workers::is_background;
use std::path::{Path, PathBuf};

/// The first picture among a tool's files.
fn picture(files: &[PathBuf]) -> Option<&Path> {
    files.iter().map(PathBuf::as_path).find(|f| {
        f.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            ["png", "jpg", "jpeg", "webp"].contains(&e.to_ascii_lowercase().as_str())
        })
    })
}

/// One shape as a `Highlight`, for overlays older than v4.
fn as_highlight(shape: &Shape) -> Call {
    let spot = |x: f64, y: f64, label: &Option<String>| {
        Call::Highlight(
            (x - 0.01).max(0.0),
            (y - 0.01).max(0.0),
            0.02,
            0.02,
            label.clone().unwrap_or_default(),
        )
    };
    match shape {
        // The head is what an arrow points at.
        Shape::Arrow {
            to_x, to_y, label, ..
        } => spot(*to_x, *to_y, label),
        Shape::Label { x, y, text } => spot(*x, *y, &Some(text.clone())),
        Shape::Box {
            x,
            y,
            width,
            height,
            label,
        } => Call::Highlight(*x, *y, *width, *height, label.clone().unwrap_or_default()),
        Shape::Point { x, y, label } => spot(*x, *y, label),
    }
}

impl Bridge {
    pub(super) fn agent(&mut self, e: &AgentEvent) -> Vec<Call> {
        if is_background(e.worker()) {
            return match e {
                AgentEvent::Error { message, .. } => {
                    vec![Call::Caption(
                        "notice",
                        format!("Background task: {message}"),
                    )]
                }
                _ => vec![],
            };
        }
        match e {
            AgentEvent::Carried { .. } | AgentEvent::Handed { .. } => vec![],
            AgentEvent::Started { worker, .. } => {
                self.showing.stopped.remove(worker);
                self.showing.running.insert(*worker);
                self.partial.clear();
                vec![Call::Clear, Call::State("thinking")]
            }
            AgentEvent::Status { text, .. } => vec![Call::Caption("status", text.clone())],
            AgentEvent::Planned { action, at, .. } if action.action.needs_input() => {
                let mut calls = vec![Call::State("acting")];
                if let Some(p) = at {
                    calls.push(Call::Pointer(p.x, p.y));
                }
                if let Some(m) = &action.message {
                    calls.push(Call::Caption("status", m.clone()));
                }
                calls
            }
            AgentEvent::Highlight { rect, message, .. } => vec![Call::Highlight(
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                message.clone(),
            )],
            AgentEvent::Skipped { .. } => vec![Call::Caption("status", "Skipped.".into())],
            // The pill keeps one reply and each caption replaces it, so a reply
            // still being written grows in place.
            AgentEvent::ReplyDelta { text, .. } => {
                self.partial.push_str(text);
                vec![Call::Caption("assistant", self.partial.clone())]
            }
            AgentEvent::ReplyAbandoned { .. } => {
                self.partial.clear();
                vec![Call::Caption("assistant", String::new())]
            }
            AgentEvent::Reply { text, .. } => {
                self.partial.clear();
                vec![Call::Caption("assistant", text.clone())]
            }
            AgentEvent::Error { message, .. } => vec![Call::Caption("notice", message.clone())],
            AgentEvent::Finished { worker } => {
                // A stopped one rests already, and so does what it showed.
                if self.showing.stopped.remove(worker) {
                    return vec![];
                }
                self.showing.running.remove(worker);
                let mut calls = vec![Call::State(self.rest())];
                if !self.busy() {
                    // Stopped or done: no card can still be waiting.
                    self.showing.drop_foreground_cards();
                    calls.push(Call::Dismiss(0));
                }
                calls
            }
            AgentEvent::Annotate { shapes, .. } => {
                if self.marks {
                    vec![Call::Annotate(
                        serde_json::to_string(shapes).unwrap_or_else(|_| "[]".into()),
                    )]
                } else {
                    shapes.iter().map(as_highlight).collect()
                }
            }
            AgentEvent::ToolOutput { message, files, .. } => {
                let mut calls = vec![Call::Caption("status", message.clone())];
                if let (true, Some(file)) = (self.marks, picture(files)) {
                    self.images += 1;
                    let title = file
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    calls.push(Call::Image(
                        self.images,
                        file.to_string_lossy().into_owned(),
                        title,
                    ));
                }
                calls
            }
            AgentEvent::Planned { .. }
            | AgentEvent::Executed { .. }
            | AgentEvent::Screen { .. } => {
                vec![]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::caps;
    use super::*;
    use crate::UiEvent;

    fn shapes() -> Vec<Shape> {
        serde_json::from_str(
            r#"[{"type":"arrow","x":0.2,"y":0.3,"to_x":0.4,"to_y":0.5,"label":"1"},
                {"type":"box","x":0.1,"y":0.5,"width":0.2,"height":0.1}]"#,
        )
        .unwrap()
    }

    #[test]
    fn annotations_go_out_whole_or_as_highlights() {
        let e = UiEvent::Agent(AgentEvent::Annotate {
            worker: 0,
            shapes: shapes(),
            message: "Two steps".into(),
        });
        match Bridge::new(caps(4)).map(&e).as_slice() {
            [Call::Annotate(json)] => {
                assert_eq!(serde_json::from_str::<Vec<Shape>>(json).unwrap(), shapes());
            }
            other => panic!("{other:?}"),
        }
        // An older overlay marks the arrow's head and draws the box.
        assert_eq!(
            Bridge::new(caps(3)).map(&e),
            vec![
                Call::Highlight(0.39, 0.49, 0.02, 0.02, "1".into()),
                Call::Highlight(0.1, 0.5, 0.2, 0.1, String::new()),
            ]
        );
    }

    #[test]
    fn pictures_from_tools_float() {
        let out = |worker, files: &[&str]| {
            UiEvent::Agent(AgentEvent::ToolOutput {
                worker,
                name: "chart".into(),
                message: "Saved".into(),
                files: files.iter().map(PathBuf::from).collect(),
                confirm: Default::default(),
            })
        };
        let mut b = Bridge::new(caps(4));
        assert_eq!(
            b.map(&out(0, &["/p/sales-1.svg", "/p/sales-1.PNG"])),
            vec![
                Call::Caption("status", "Saved".into()),
                Call::Image(1, "/p/sales-1.PNG".into(), "sales-1.PNG".into())
            ]
        );
        // Each picture gets its own id; other files show nothing.
        assert!(matches!(
            b.map(&out(0, &["/p/a.jpg"])).as_slice(),
            [_, Call::Image(2, ..)]
        ));
        assert_eq!(b.map(&out(0, &["/p/draft.eml"])).len(), 1);
        // Background tasks and older overlays show none.
        assert_eq!(
            b.map(&out(cc_core::workers::BACKGROUND_BASE, &["/p/a.png"])),
            vec![]
        );
        assert_eq!(Bridge::new(caps(3)).map(&out(0, &["/p/a.png"])).len(), 1);
    }

    fn delta(text: &str) -> AgentEvent {
        AgentEvent::ReplyDelta {
            worker: 0,
            text: text.into(),
        }
    }

    #[test]
    fn a_streamed_reply_grows_then_is_replaced_by_the_answer() {
        let mut b = Bridge::default();
        b.agent(&delta("It is "));
        assert_eq!(
            b.agent(&delta("sunny.")),
            vec![Call::Caption("assistant", "It is sunny.".into())]
        );
        assert_eq!(
            b.agent(&AgentEvent::ReplyAbandoned { worker: 0 }),
            vec![Call::Caption("assistant", String::new())]
        );
        assert_eq!(
            b.agent(&delta("Rain.")),
            vec![Call::Caption("assistant", "Rain.".into())]
        );
        b.agent(&AgentEvent::Reply {
            worker: 0,
            text: "Rain.".into(),
        });
        // The next reply starts from nothing.
        assert_eq!(
            b.agent(&delta("Next")),
            vec![Call::Caption("assistant", "Next".into())]
        );
    }
}
