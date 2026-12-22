//! "Allow this step?" bar shown before input actions run.

use crate::{ConfirmId, UiCommand};
use cc_core::Action;
use cc_core::session::Decision;
use gtk::prelude::*;
use gtk4 as gtk;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use tokio::sync::mpsc::UnboundedSender;

pub struct ConfirmBar {
    pub root: gtk::Revealer,
    label: gtk::Label,
    queue: Rc<RefCell<VecDeque<(ConfirmId, String)>>>,
    commands: UnboundedSender<UiCommand>,
}

impl ConfirmBar {
    pub fn new(commands: UnboundedSender<UiCommand>) -> Rc<Self> {
        let label = gtk::Label::builder()
            .wrap(true)
            .xalign(0.0)
            .hexpand(true)
            .build();
        let run = gtk::Button::with_label("Run");
        run.add_css_class("suggested-action");
        let skip = gtk::Button::with_label("Skip");
        let stop = gtk::Button::with_label("Stop");
        stop.add_css_class("destructive-action");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.add_css_class("confirm");
        row.append(&label);
        row.append(&run);
        row.append(&skip);
        row.append(&stop);
        let root = gtk::Revealer::builder()
            .child(&row)
            .reveal_child(false)
            .build();
        let bar = Rc::new(Self {
            root,
            label,
            queue: Rc::new(RefCell::new(VecDeque::new())),
            commands: commands.clone(),
        });
        for (button, decision) in [
            (run, Decision::Run),
            (skip, Decision::Skip),
            (stop, Decision::Stop),
        ] {
            let (bar, commands) = (bar.clone(), commands.clone());
            button.connect_clicked(move |_| bar.answer(&commands, decision));
        }
        bar
    }

    /// Queue a request; shows it if nothing else is pending.
    pub fn ask(&self, id: ConfirmId, worker: usize, action: &Action) {
        let who = if worker == 0 {
            String::new()
        } else {
            format!("[assistant {worker}] ")
        };
        self.queue
            .borrow_mut()
            .push_back((id, format!("{who}Allow: {}?", action.label())));
        self.refresh();
    }

    /// Queue a review: it runs by itself after `seconds` unless answered first.
    /// `seconds == 0` waits for an answer (background tasks). Its words are
    /// the overlay card's (`cc_assistant::confirm::review_text`): what
    /// approving does, the content at stake and, for a background task, where
    /// and that Peek shows the hidden screen.
    pub fn review(
        self: &Rc<Self>,
        id: ConfirmId,
        worker: usize,
        about: &cc_core::action::about::About,
        reason: &str,
        seconds: u32,
    ) {
        let card = cc_assistant::confirm::review_text(worker, about, reason);
        let who = if worker == 0 || cc_core::workers::is_background(worker) {
            String::new()
        } else {
            format!("[assistant {worker}] ")
        };
        let when = if seconds == 0 {
            "Needs your approval: Run, Skip or Stop.".to_string()
        } else {
            format!("Runs in {seconds} s unless you Skip or Stop.")
        };
        let detail = if card.detail.is_empty() {
            String::new()
        } else {
            format!("\n{}", card.detail)
        };
        self.queue
            .borrow_mut()
            .push_back((id, format!("{who}{}{detail}\n{when}", card.title)));
        self.refresh();
        if seconds == 0 {
            return;
        }
        let bar = self.clone();
        gtk::glib::timeout_add_seconds_local_once(seconds, move || {
            let front = bar.queue.borrow().front().map(|(i, _)| *i);
            // If another request is in front, this one waits to be answered by hand.
            if front == Some(id) {
                let commands = bar.commands.clone();
                bar.answer(&commands, Decision::Run);
            }
        });
    }

    /// Answer the front request (keyboard shortcuts call this too).
    pub fn answer(&self, commands: &UnboundedSender<UiCommand>, decision: Decision) {
        let front = self.queue.borrow_mut().pop_front();
        if let Some((id, _)) = front {
            let _ = commands.send(UiCommand::Confirm { id, decision });
            if decision == Decision::Stop {
                // Stop cancels everything, so drop the rest.
                for (id, _) in self.queue.borrow_mut().drain(..) {
                    let _ = commands.send(UiCommand::Confirm {
                        id,
                        decision: Decision::Stop,
                    });
                }
            }
        }
        self.refresh();
    }

    /// The request `id` was answered another way (a spoken answer): take it
    /// off the bar, so the next one shows.
    pub fn dismiss(&self, id: ConfirmId) {
        if withdraw(&mut self.queue.borrow_mut(), id) {
            self.refresh();
        }
    }

    pub fn pending(&self) -> bool {
        !self.queue.borrow().is_empty()
    }

    fn refresh(&self) {
        match self.queue.borrow().front() {
            Some((_, text)) => {
                self.label.set_label(text);
                self.root.set_reveal_child(true);
            }
            None => self.root.set_reveal_child(false),
        }
    }
}

/// Remove `id` from `queue`; whether it was there.
fn withdraw(queue: &mut VecDeque<(ConfirmId, String)>, id: ConfirmId) -> bool {
    let before = queue.len();
    queue.retain(|(i, _)| *i != id);
    queue.len() != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_withdrawn_request_leaves_the_queue_and_the_next_one_shows() {
        let mut queue: VecDeque<(ConfirmId, String)> = [
            (1, "Allow: click Send?".into()),
            (2, "Allow: click Next?".into()),
        ]
        .into();
        assert!(withdraw(&mut queue, 1));
        assert_eq!(queue.front().map(|(i, _)| *i), Some(2));
        assert!(!withdraw(&mut queue, 1), "already gone");
        assert!(!withdraw(&mut queue, 7), "never there");
        assert!(withdraw(&mut queue, 2));
        assert!(queue.is_empty());
    }
}
