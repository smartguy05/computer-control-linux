//! Bridge between the app and the GNOME Shell overlay extension.
//!
//! Every [`UiEvent`] goes through here. When the overlay is running it gets the
//! status, captions, highlights and review cards, and the GTK panel becomes an
//! optional history window. Without the extension everything goes to the panel.

use cc_core::AgentEvent;
use cc_core::session::Decision;
use cc_desktop::shell::overlay::{Overlay, OverlaySignal};
use cc_ui::{UiCommand, UiEvent, VoiceState};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::mpsc::UnboundedSender;

/// One overlay method call.
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    State(&'static str),
    Caption(&'static str, String),
    Highlight(f64, f64, f64, f64, String),
    Pointer(f64, f64),
    Clear,
    Review(u64, String, String, u32),
    Ask(u64, String, String),
    /// Remove review cards; 0 = all.
    Dismiss(u64),
    ShowEntry,
}

/// What the bridge remembers between events.
#[derive(Debug, Default)]
pub struct Bridge {
    voice: Option<VoiceState>,
    partial: String,
    busy: usize,
}

fn voice_name(v: VoiceState) -> &'static str {
    match v {
        VoiceState::Idle => "idle",
        VoiceState::Armed => "armed",
        VoiceState::Listening => "listening",
        VoiceState::Thinking => "thinking",
        VoiceState::Speaking => "speaking",
        VoiceState::Live => "live",
    }
}

impl Bridge {
    fn rest(&self) -> &'static str {
        if self.busy > 0 {
            "thinking"
        } else {
            self.voice.map_or("idle", voice_name)
        }
    }

    /// Overlay calls for one UI event (pure, for testing).
    pub fn map(&mut self, event: &UiEvent) -> Vec<Call> {
        match event {
            UiEvent::Voice(v) => {
                self.voice = Some(*v);
                // While an agent works, idle voice states should not hide that.
                let s = match v {
                    VoiceState::Idle | VoiceState::Armed if self.busy > 0 => "thinking",
                    _ => voice_name(*v),
                };
                vec![Call::State(s)]
            }
            UiEvent::UserSaid(t) => {
                self.partial.clear();
                vec![Call::Caption("user", t.clone())]
            }
            UiEvent::AssistantPartial(t) => {
                self.partial.push_str(t);
                vec![Call::Caption("assistant", self.partial.clone())]
            }
            UiEvent::Notice(t) => vec![Call::Caption("notice", t.clone())],
            UiEvent::Confirm { id, action, .. } => vec![Call::Ask(
                *id,
                action.label(),
                action.message.clone().unwrap_or_default(),
            )],
            UiEvent::Review {
                id,
                action,
                reason,
                seconds,
                ..
            } => vec![Call::Review(*id, action.label(), reason.clone(), *seconds)],
            UiEvent::Agent(e) => self.agent(e),
            UiEvent::Toggle | UiEvent::Show => vec![],
        }
    }

    fn agent(&mut self, e: &AgentEvent) -> Vec<Call> {
        match e {
            AgentEvent::Started { .. } => {
                self.busy += 1;
                self.partial.clear();
                vec![Call::Clear, Call::State("thinking")]
            }
            AgentEvent::Status { text, .. } => vec![Call::Caption("status", text.clone())],
            AgentEvent::Planned { action, .. } if action.action.needs_input() => {
                let mut calls = vec![Call::State("acting")];
                if let Some(p) = action.point() {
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
            AgentEvent::Reply { text, .. } => vec![Call::Caption("assistant", text.clone())],
            AgentEvent::Error { message, .. } => vec![Call::Caption("notice", message.clone())],
            AgentEvent::Finished { .. } => {
                self.busy = self.busy.saturating_sub(1);
                let mut calls = vec![Call::State(self.rest())];
                if self.busy == 0 {
                    // Stopped or done: no card can still be waiting.
                    calls.push(Call::Dismiss(0));
                }
                calls
            }
            AgentEvent::ToolOutput { message, .. } => {
                vec![Call::Caption("status", message.clone())]
            }
            AgentEvent::Planned { .. }
            | AgentEvent::Executed { .. }
            | AgentEvent::Screen { .. } => {
                vec![]
            }
        }
    }

    /// Whether the GTK panel should also get this event when the overlay is up.
    pub fn panel_wants(event: &UiEvent) -> bool {
        !matches!(event, UiEvent::Confirm { .. } | UiEvent::Review { .. })
    }
}

/// What a signal from the overlay means for the app.
pub fn command(signal: OverlaySignal) -> Option<UiCommand> {
    Some(match signal {
        OverlaySignal::Stop => UiCommand::StopAll,
        OverlaySignal::Talk => UiCommand::ToggleVoice,
        OverlaySignal::Text(t) if !t.trim().is_empty() => UiCommand::Submit(t),
        OverlaySignal::Text(_) => return None,
        OverlaySignal::OpenHistory => UiCommand::ShowPanel,
        OverlaySignal::Decided { id, decision } => UiCommand::Confirm {
            id,
            decision: match decision.as_str() {
                "run" => Decision::Run,
                "skip" => Decision::Skip,
                _ => Decision::Stop,
            },
        },
    })
}

async fn apply(o: &Overlay, call: Call) -> zbus::Result<()> {
    let p = &o.proxy;
    match call {
        Call::State(s) => p.set_state(s).await,
        Call::Caption(role, text) => p.caption(role, &text).await,
        Call::Highlight(x, y, w, h, label) => p.highlight(x, y, w, h, &label).await,
        Call::Pointer(x, y) => p.pointer(x, y).await,
        Call::Clear => p.clear_annotations().await,
        Call::Review(id, title, detail, secs) => p.review(id, &title, &detail, secs).await,
        Call::Ask(id, title, detail) => p.ask(id, &title, &detail).await,
        Call::Dismiss(id) => p.dismiss(id).await,
        Call::ShowEntry => p.show_entry().await,
    }
}

/// Set when the overlay is connected (the hotkey then skips showing the panel).
pub type Active = Arc<AtomicBool>;

/// Forward `events` to the overlay (if any) and the GTK panel; overlay signals
/// become commands.
pub async fn run(
    overlay: Option<Overlay>,
    active: Active,
    events: async_channel::Receiver<UiEvent>,
    panel: async_channel::Sender<UiEvent>,
    commands: UnboundedSender<UiCommand>,
) {
    if let Some(o) = &overlay {
        active.store(true, Ordering::SeqCst);
        match o.signals().await {
            Ok(mut rx) => {
                let commands = commands.clone();
                tokio::spawn(async move {
                    while let Some(s) = rx.recv().await {
                        if let Some(c) = command(s) {
                            let _ = commands.send(c);
                        }
                    }
                });
            }
            Err(e) => tracing::warn!("overlay signals: {e}"),
        }
    }
    let mut bridge = Bridge::default();
    while let Ok(event) = events.recv().await {
        let to_panel = match &overlay {
            Some(o) => {
                for call in bridge.map(&event) {
                    if let Err(e) = apply(o, call).await {
                        tracing::debug!("overlay call failed: {e}");
                    }
                }
                Bridge::panel_wants(&event)
            }
            None => true,
        };
        if to_panel && panel.send(event).await.is_err() {
            break;
        }
    }
    panel.close();
}

/// Ask the overlay to open its text box (hotkey with voice off).
pub async fn show_entry(o: &Overlay) {
    let _ = apply(o, Call::ShowEntry).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::Action;

    fn click(message: &str) -> Action {
        serde_json::from_str(&format!(
            r#"{{"action":"click","x":0.25,"y":0.5,"message":"{message}"}}"#
        ))
        .unwrap()
    }

    #[test]
    fn agent_turn_maps_to_state_pointer_and_caption() {
        let mut b = Bridge::default();
        let started = UiEvent::Agent(AgentEvent::Started {
            worker: 0,
            prompt: "x".into(),
        });
        assert_eq!(b.map(&started), vec![Call::Clear, Call::State("thinking")]);
        let planned = UiEvent::Agent(AgentEvent::Planned {
            worker: 0,
            action: click("Click Save"),
        });
        assert_eq!(
            b.map(&planned),
            vec![
                Call::State("acting"),
                Call::Pointer(0.25, 0.5),
                Call::Caption("status", "Click Save".into())
            ]
        );
        // Voice going idle mid-turn keeps showing work in progress.
        assert_eq!(
            b.map(&UiEvent::Voice(VoiceState::Armed)),
            vec![Call::State("thinking")]
        );
        let done = UiEvent::Agent(AgentEvent::Finished { worker: 0 });
        assert_eq!(b.map(&done), vec![Call::State("armed"), Call::Dismiss(0)]);
    }

    #[test]
    fn partial_transcripts_accumulate() {
        let mut b = Bridge::default();
        b.map(&UiEvent::AssistantPartial("Hel".into()));
        assert_eq!(
            b.map(&UiEvent::AssistantPartial("lo".into())),
            vec![Call::Caption("assistant", "Hello".into())]
        );
        b.map(&UiEvent::UserSaid("next".into()));
        assert_eq!(
            b.map(&UiEvent::AssistantPartial("A".into())),
            vec![Call::Caption("assistant", "A".into())]
        );
    }

    #[test]
    fn reviews_go_to_the_overlay_not_the_panel() {
        let mut b = Bridge::default();
        let review = UiEvent::Review {
            id: 7,
            worker: 0,
            action: click("Send"),
            reason: "Send the email".into(),
            seconds: 3,
        };
        assert_eq!(
            b.map(&review),
            vec![Call::Review(
                7,
                "Click at 25%, 50%".into(),
                "Send the email".into(),
                3
            )]
        );
        assert!(!Bridge::panel_wants(&review));
        assert!(Bridge::panel_wants(&UiEvent::Notice("hi".into())));
    }

    #[test]
    fn signals_become_commands() {
        assert_eq!(command(OverlaySignal::Stop), Some(UiCommand::StopAll));
        assert_eq!(
            command(OverlaySignal::Decided {
                id: 3,
                decision: "skip".into()
            }),
            Some(UiCommand::Confirm {
                id: 3,
                decision: Decision::Skip
            })
        );
        assert_eq!(command(OverlaySignal::Text("  ".into())), None);
        assert_eq!(
            command(OverlaySignal::Text("open files".into())),
            Some(UiCommand::Submit("open files".into()))
        );
    }
}
