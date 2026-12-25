//! Text entry, mic and stop buttons.

use crate::{StopSource, UiCommand, VoiceState};
use gtk::prelude::*;
use gtk4 as gtk;
use tokio::sync::mpsc::UnboundedSender;

pub struct InputBar {
    pub root: gtk::Box,
    pub entry: gtk::Entry,
    mic: gtk::Button,
}

impl InputBar {
    pub fn new(commands: UnboundedSender<UiCommand>) -> Self {
        let entry = gtk::Entry::builder()
            .hexpand(true)
            .placeholder_text("Ask or tell me what to do…")
            .build();
        let mic = gtk::Button::from_icon_name("audio-input-microphone-symbolic");
        mic.set_tooltip_text(Some("Talk"));
        mic.add_css_class("mic");
        let stop = gtk::Button::from_icon_name("process-stop-symbolic");
        stop.set_tooltip_text(Some("Stop everything"));
        let settings = gtk::Button::from_icon_name("emblem-system-symbolic");
        settings.set_tooltip_text(Some("Settings"));
        settings.update_property(&[gtk::accessible::Property::Label("Settings")]);
        let root = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        root.set_margin_start(8);
        root.set_margin_end(8);
        root.set_margin_bottom(8);
        root.append(&entry);
        root.append(&mic);
        root.append(&stop);
        root.append(&settings);

        let c = commands.clone();
        entry.connect_activate(move |e| {
            let text = e.text().trim().to_string();
            if !text.is_empty() {
                let _ = c.send(UiCommand::Submit(text));
                e.set_text("");
            }
        });
        let c = commands.clone();
        // The user's own click (the model's input is refused on the panel).
        settings.connect_clicked(move |_| {
            let _ = c.send(UiCommand::Settings);
        });
        let c = commands.clone();
        mic.connect_clicked(move |_| {
            let _ = c.send(UiCommand::ToggleVoice);
        });
        stop.connect_clicked(move |_| {
            let _ = commands.send(UiCommand::StopFrom(StopSource::Button));
        });
        Self { root, entry, mic }
    }

    pub fn set_voice(&self, state: VoiceState) {
        self.mic.remove_css_class("listening");
        self.mic.remove_css_class("live");
        let (icon, tip) = match state {
            VoiceState::Idle => ("audio-input-microphone-symbolic", "Talk"),
            VoiceState::Armed => (
                "audio-input-microphone-symbolic",
                "Say your wake word (or click to talk)",
            ),
            VoiceState::FollowUp => (
                "audio-input-microphone-symbolic",
                "Still listening for a follow-up (no wake word needed)",
            ),
            VoiceState::Listening => {
                self.mic.add_css_class("listening");
                ("media-record-symbolic", "Listening…")
            }
            VoiceState::Thinking => ("content-loading-symbolic", "Thinking…"),
            VoiceState::Speaking => ("audio-speakers-symbolic", "Speaking (click to interrupt)"),
            VoiceState::Live => {
                self.mic.add_css_class("live");
                ("call-start-symbolic", "Live conversation (click to end)")
            }
        };
        self.mic.set_icon_name(icon);
        self.mic.set_tooltip_text(Some(tip));
    }
}
