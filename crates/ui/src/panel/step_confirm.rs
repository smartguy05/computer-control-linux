//! "Allow this step?" bar shown before input actions run. Its words are the
//! overlay card's (`cc_assistant::confirm::review_text`): what approving does,
//! the content at stake and, for a background task, where; a background
//! step's request also has Peek (the chip's live view of the hidden desk),
//! and only then says so.

use crate::{ConfirmId, UiCommand};
use cc_assistant::confirm::{Peek, review_text};
use cc_core::action::about::About;
use cc_core::session::Decision;
use cc_core::workers::is_background;
use gtk::prelude::*;
use gtk4 as gtk;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use tokio::sync::mpsc::UnboundedSender;

/// One request on the bar: its words, and whether it has Peek.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    text: String,
    peek: bool,
}

pub struct ConfirmBar {
    pub root: gtk::Revealer,
    label: gtk::Label,
    /// Shown only for a background step's request.
    peek: gtk::Button,
    queue: Rc<RefCell<VecDeque<(ConfirmId, Entry)>>>,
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
        let peek = gtk::Button::with_label("Peek");
        peek.set_tooltip_text(Some("See the hidden screen the background task works on"));
        peek.set_visible(false);
        let stop = gtk::Button::with_label("Stop");
        stop.add_css_class("destructive-action");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.add_css_class("confirm");
        row.append(&label);
        row.append(&run);
        row.append(&skip);
        row.append(&peek);
        row.append(&stop);
        let root = gtk::Revealer::builder()
            .child(&row)
            .reveal_child(false)
            .build();
        {
            let commands = commands.clone();
            // The chip's own command: opens the live view (`crate::peek`).
            peek.connect_clicked(move |_| {
                let _ = commands.send(UiCommand::PeekBackground);
            });
        }
        let bar = Rc::new(Self {
            root,
            label,
            peek,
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

    /// Queue a confirm request (`confirm = "every"`); shows it if nothing
    /// else is pending.
    pub fn ask(&self, id: ConfirmId, worker: usize, about: &About) {
        self.queue
            .borrow_mut()
            .push_back((id, ask_entry(worker, about)));
        self.refresh();
    }

    /// Queue a review: it runs by itself after `seconds` unless answered first.
    /// `seconds == 0` waits for an answer (background tasks).
    pub fn review(
        self: &Rc<Self>,
        id: ConfirmId,
        worker: usize,
        about: &About,
        reason: &str,
        seconds: u32,
    ) {
        self.queue
            .borrow_mut()
            .push_back((id, review_entry(worker, about, reason, seconds)));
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
            Some((_, entry)) => {
                self.label.set_label(&entry.text);
                self.peek.set_visible(entry.peek);
                self.root.set_reveal_child(true);
            }
            None => {
                self.peek.set_visible(false);
                self.root.set_reveal_child(false);
            }
        }
    }
}

/// "[assistant 2] " for a numbered foreground helper; nothing for the main
/// assistant or a background task (its card says so itself).
fn who(worker: usize) -> String {
    if worker == 0 || is_background(worker) {
        String::new()
    } else {
        format!("[assistant {worker}] ")
    }
}

/// The card's words for `worker`'s step; a background step's have Peek.
fn words(worker: usize, about: &About, reason: &str) -> (String, bool) {
    let peek = is_background(worker);
    let offered = if peek {
        Peek::Offered
    } else {
        Peek::NotOffered
    };
    let card = review_text(worker, about, reason, offered);
    let detail = if card.detail.is_empty() {
        String::new()
    } else {
        format!("\n{}", card.detail)
    };
    (format!("{}{}{detail}", who(worker), card.title), peek)
}

/// A confirm request's entry: what it is for, then the buttons to answer.
fn ask_entry(worker: usize, about: &About) -> Entry {
    let (text, peek) = words(worker, about, "");
    let how = if peek {
        "Run, Skip or Stop (Peek shows the hidden screen)."
    } else {
        "Run, Skip or Stop."
    };
    Entry {
        text: format!("{text}\nAllow it? {how}"),
        peek,
    }
}

/// A review's entry: what it is for, why it was held, how it is answered.
fn review_entry(worker: usize, about: &About, reason: &str, seconds: u32) -> Entry {
    let (text, peek) = words(worker, about, reason);
    let when = if seconds == 0 {
        "Needs your approval: Run, Skip or Stop.".to_string()
    } else {
        format!("Runs in {seconds} s unless you Skip or Stop.")
    };
    Entry {
        text: format!("{text}\n{when}"),
        peek,
    }
}

/// Remove `id` from `queue`; whether it was there.
fn withdraw<T>(queue: &mut VecDeque<(ConfirmId, T)>, id: ConfirmId) -> bool {
    let before = queue.len();
    queue.retain(|(i, _)| *i != id);
    queue.len() != before
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_assistant::confirm::PEEK_HINT;
    use cc_core::Action;
    use cc_core::action::about::{Place, about};
    use cc_core::workers::BACKGROUND_BASE;

    fn enter_after_command() -> About {
        let typed = Action {
            action: cc_core::ActionKind::Type,
            text: Some("rm -rf ~/old".into()),
            message: Some("Type the command".into()),
            ..Action::default()
        };
        let enter = Action {
            action: cc_core::ActionKind::Key,
            text: Some("return".into()),
            ..Action::default()
        };
        about(&enter, Some(&typed), Some(Place::App("Terminal".into())))
    }

    /// The bar's Peek and its hint go together: a background step's request
    /// has both, a foreground one neither.
    #[test]
    fn a_background_request_has_peek_and_says_so() {
        let ab = enter_after_command();
        for entry in [
            review_entry(BACKGROUND_BASE, &ab, "held", 0),
            ask_entry(BACKGROUND_BASE, &ab),
        ] {
            assert!(entry.peek, "{entry:?}");
            assert!(entry.text.contains(PEEK_HINT), "{entry:?}");
            assert!(entry.text.contains("rm -rf ~/old"), "{entry:?}");
            assert!(entry.text.contains("in Terminal"), "{entry:?}");
        }
        let fg = About {
            place: None,
            ..ab.clone()
        };
        for entry in [review_entry(0, &fg, "held", 3), ask_entry(0, &fg)] {
            assert!(!entry.peek, "{entry:?}");
            assert!(!entry.text.contains(PEEK_HINT), "{entry:?}");
            assert!(entry.text.contains("rm -rf ~/old"), "{entry:?}");
        }
        assert!(ask_entry(2, &fg).text.starts_with("[assistant 2] "));
    }

    #[test]
    fn a_withdrawn_request_leaves_the_queue_and_the_next_one_shows() {
        let mut queue: VecDeque<(ConfirmId, &str)> =
            [(1, "Allow: click Send?"), (2, "Allow: click Next?")].into();
        assert!(withdraw(&mut queue, 1));
        assert_eq!(queue.front().map(|(i, _)| *i), Some(2));
        assert!(!withdraw(&mut queue, 1), "already gone");
        assert!(!withdraw(&mut queue, 7), "never there");
        assert!(withdraw(&mut queue, 2));
        assert!(queue.is_empty());
    }
}
