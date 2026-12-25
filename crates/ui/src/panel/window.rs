//! Application window and the event loop that feeds it.

use super::input::InputBar;
use super::preview::Preview;
use super::step_confirm::ConfirmBar;
use super::transcript::{Kind, Transcript};
use crate::settings::SettingsHost;
use crate::{UiCommand, UiEvent, VoiceState};
use cc_core::AgentEvent;
use cc_core::workers::is_background;
use gtk::prelude::*;
use gtk4 as gtk;
use std::cell::Cell;
use std::rc::Rc;
use tokio::sync::mpsc::UnboundedSender;

/// Must match `packaging/cclinux.desktop` so portals can identify the app.
pub const APP_ID: &str = "dev.cclinux.Assistant";

struct Panel {
    window: gtk::ApplicationWindow,
    settings: Rc<SettingsHost>,
    transcript: Transcript,
    status: gtk::Label,
    input: InputBar,
    confirm: Rc<ConfirmBar>,
    preview: Preview,
    /// Background tasks counted, and whether one waits for an answer.
    background: Cell<(usize, bool)>,
    /// He stopped, and no request has begun since: what the stopped turns still
    /// say about themselves is not shown.
    stopped: Cell<bool>,
}

impl Panel {
    /// The status line says what background work is going on
    /// (`background_status`); cleared when there is none, unless it says
    /// something else by then.
    fn show_background(&self, count: usize, waiting: bool) {
        let before = self.background.replace((count, waiting));
        // Just after a Stop it says so too.
        let stopped = cc_assistant::overlay::stopped_status(before.0, before.1);
        if self.stopped.get() && self.status.label() == stopped {
            let line = cc_assistant::overlay::stopped_status(count, waiting);
            return self.status.set_label(&line);
        }
        let was = cc_assistant::overlay::background_status(before.0, before.1);
        match cc_assistant::overlay::background_status(count, waiting) {
            Some(line) => self.status.set_label(&line),
            None if was.as_deref() == Some(self.status.label().as_str()) => {
                self.status.set_label("")
            }
            None => {}
        }
    }

    fn handle(&self, event: UiEvent) {
        match event {
            UiEvent::Agent(e) => self.agent(e),
            UiEvent::Confirm {
                id, worker, about, ..
            } => {
                self.confirm.ask(id, worker, &about);
                self.window.present();
            }
            UiEvent::Review {
                id,
                worker,
                reason,
                seconds,
                about,
                ..
            } => {
                self.confirm.review(id, worker, &about, &reason, seconds);
                self.window.present();
            }
            UiEvent::Voice(v) => {
                self.input.set_voice(v);
                if v == VoiceState::Listening {
                    self.status.set_label("Listening…");
                }
            }
            UiEvent::UserSaid(t) => self.transcript.add(Kind::User, &t),
            UiEvent::AssistantPartial(t) => self.transcript.append_partial(&t),
            UiEvent::Toggle => {
                if self.window.is_visible() && self.window.is_active() {
                    self.window.set_visible(false);
                } else {
                    self.window.present();
                    self.input.entry.grab_focus();
                }
            }
            UiEvent::Show => {
                self.window.present();
                self.input.entry.grab_focus();
            }
            // "Stopped." after a Stop's status line would hide what goes on in
            // the background.
            UiEvent::Notice(t)
                if self.stopped.get() && !t.is_empty() && self.status.label().starts_with(&t) => {}
            UiEvent::Notice(t) => self.status.set_label(&t),
            UiEvent::Stopped(v) => {
                self.stopped.set(true);
                self.input.set_voice(v);
                let (count, waiting) = self.background.get();
                let line = cc_assistant::overlay::stopped_status(count, waiting);
                self.status.set_label(&line);
            }
            UiEvent::HandOff { title, summary, .. } => self
                .transcript
                .add(Kind::Assistant, &format!("[background] {title}: {summary}")),
            // Answered another way (a spoken answer): take the card off the bar.
            UiEvent::DismissCard(id) => self.confirm.dismiss(id),
            UiEvent::Privacy(_) => {}
            // Only after the user's own command (tray, panel button, `cclinux settings`).
            UiEvent::Settings => {
                if let Some(app) = self.window.application()
                    && !crate::settings::open(&app, self.settings.clone())
                {
                    self.status.set_label(crate::settings::ALREADY_OPEN);
                }
            }
            UiEvent::Background(n) => {
                let (_, waiting) = self.background.get();
                self.show_background(n, waiting);
            }
            UiEvent::BackgroundWaiting(waiting) => {
                let (n, _) = self.background.get();
                self.show_background(n, waiting);
            }
            UiEvent::Peek(link) => {
                if let Some(app) = self.window.application() {
                    crate::peek::open(&app, link);
                }
            }
        }
    }

    fn agent(&self, e: AgentEvent) {
        let tag = |w: usize| {
            if w == 0 {
                String::new()
            } else {
                format!("[{w}] ")
            }
        };
        match e {
            AgentEvent::Started { worker, prompt } => {
                if !is_background(worker) {
                    self.stopped.set(false);
                }
                if worker != 0 {
                    self.transcript
                        .add(Kind::Step, &format!("{}started: {prompt}", tag(worker)));
                }
            }
            AgentEvent::Screen {
                jpeg,
                width,
                height,
                shown,
                ..
            } => self.preview.set_image(&jpeg, width, height, shown),
            AgentEvent::Status { worker, .. } if self.stopped.get() && !is_background(worker) => {}
            AgentEvent::Status { worker, text } => {
                self.status.set_label(&format!("{}{text}", tag(worker)))
            }
            AgentEvent::Carried { .. } | AgentEvent::Handed { .. } | AgentEvent::Planned { .. } => {
            }
            AgentEvent::Executed { worker, action } => self
                .transcript
                .add(Kind::Step, &format!("{}✓ {}", tag(worker), action.label())),
            AgentEvent::Skipped { worker, action } => self.transcript.add(
                Kind::Step,
                &format!("{}skipped {}", tag(worker), action.label()),
            ),
            AgentEvent::Highlight { rect, .. } => self.preview.highlight(rect),
            AgentEvent::Annotate { shapes, .. } => self.preview.annotate(shapes),
            AgentEvent::ToolOutput {
                worker, message, ..
            } => self
                .transcript
                .add(Kind::Step, &format!("{}{message}", tag(worker))),
            // A reply still being written grows in place; `Reply` then replaces it.
            AgentEvent::ReplyDelta { text, .. } => self.transcript.append_partial(&text),
            AgentEvent::ReplyAbandoned { .. } => self.transcript.discard_partial(),
            AgentEvent::Reply { worker, text } => {
                if !text.is_empty() {
                    self.transcript
                        .add(Kind::Assistant, &format!("{}{text}", tag(worker)));
                }
            }
            AgentEvent::Error { worker, message } => self
                .transcript
                .add(Kind::Error, &format!("{}{message}", tag(worker))),
            AgentEvent::Finished { .. } => {
                self.transcript.finish_partial();
                // Never a background task's words wiped with the request's.
                if !self.stopped.get() {
                    let (count, waiting) = self.background.get();
                    let line = cc_assistant::overlay::background_status(count, waiting);
                    self.status.set_label(line.as_deref().unwrap_or(""));
                }
            }
        }
    }
}

fn build(
    app: &gtk::Application,
    commands: UnboundedSender<UiCommand>,
    settings: Rc<SettingsHost>,
) -> Rc<Panel> {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(include_str!("../style.css"));
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    let transcript = Transcript::new();
    let status = gtk::Label::builder()
        .xalign(0.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    status.add_css_class("status");
    let input = InputBar::new(commands.clone());
    let confirm = ConfirmBar::new(commands.clone());
    let preview = Preview::new();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 4);
    body.append(&preview.root);
    body.append(&transcript.root);
    body.append(&status);
    body.append(&confirm.root);
    body.append(&input.root);
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Computer Control")
        .default_width(420)
        .default_height(560)
        .hide_on_close(true)
        .child(&body)
        .build();
    window.add_css_class("cclinux");
    // Enter = Run, Escape = Skip while a confirmation is showing.
    let keys = gtk::EventControllerKey::new();
    let (bar, cmds) = (confirm.clone(), commands);
    keys.connect_key_pressed(move |_, key, _, _| {
        use cc_core::session::Decision;
        if !bar.pending() {
            return gtk::glib::Propagation::Proceed;
        }
        match key {
            gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter => bar.answer(&cmds, Decision::Run),
            gtk::gdk::Key::Escape => bar.answer(&cmds, Decision::Skip),
            _ => return gtk::glib::Propagation::Proceed,
        }
        gtk::glib::Propagation::Stop
    });
    window.add_controller(keys);
    Rc::new(Panel {
        window,
        settings,
        transcript,
        status,
        input,
        confirm,
        preview,
        background: Cell::new((0, false)),
        stopped: Cell::new(false),
    })
}

/// Run the GTK main loop on the current (main) thread until Quit. `settings`
/// is what the settings window needs (opened on `UiEvent::Settings`).
pub fn run(
    events: async_channel::Receiver<UiEvent>,
    commands: UnboundedSender<UiCommand>,
    show: bool,
    settings: SettingsHost,
) -> gtk::glib::ExitCode {
    let settings = Rc::new(settings);
    let app = gtk::Application::builder()
        .application_id(APP_ID)
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(move |app| {
        // Keep running with the window hidden (tray / hotkey bring it back).
        std::mem::forget(app.hold());
        let panel = build(app, commands.clone(), settings.clone());
        if show {
            panel.window.present();
        }
        let events = events.clone();
        let app = app.clone();
        gtk::glib::spawn_future_local(async move {
            while let Ok(event) = events.recv().await {
                panel.handle(event);
            }
            app.quit();
        });
    });
    app.run_with_args::<&str>(&[])
}
