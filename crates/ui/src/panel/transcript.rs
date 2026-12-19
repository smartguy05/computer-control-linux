//! Scrolling list of messages.

use gtk::prelude::*;
use gtk4 as gtk;
use std::cell::RefCell;

/// Message styles.
#[derive(Debug, Clone, Copy)]
pub enum Kind {
    User,
    Assistant,
    Step,
    Error,
}

pub struct Transcript {
    pub root: gtk::ScrolledWindow,
    list: gtk::ListBox,
    partial: RefCell<Option<gtk::Label>>,
}

impl Transcript {
    pub fn new() -> Self {
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("transcript");
        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&list)
            .build();
        Self {
            root,
            list,
            partial: RefCell::new(None),
        }
    }

    fn label(kind: Kind, text: &str) -> gtk::Label {
        let label = gtk::Label::builder()
            .label(text)
            .wrap(true)
            .xalign(0.0)
            .selectable(true)
            .build();
        label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
        label.add_css_class("bubble");
        label.add_css_class(match kind {
            Kind::User => "user",
            Kind::Assistant => "assistant",
            Kind::Step => "step",
            Kind::Error => "error",
        });
        if matches!(kind, Kind::User) {
            label.set_halign(gtk::Align::End);
        }
        label
    }

    pub fn add(&self, kind: Kind, text: &str) {
        if matches!(kind, Kind::Assistant) {
            // A final answer replaces the streaming partial.
            if let Some(p) = self.partial.borrow_mut().take() {
                p.set_label(text);
                return;
            }
        }
        self.list.append(&Self::label(kind, text));
        self.scroll_to_end();
        // Keep memory bounded.
        while self.list.row_at_index(200).is_some() {
            if let Some(first) = self.list.row_at_index(0) {
                self.list.remove(&first);
            }
        }
    }

    /// Append streaming assistant text (live voice, or a reply still being written).
    pub fn append_partial(&self, delta: &str) {
        let mut partial = self.partial.borrow_mut();
        match partial.as_ref() {
            Some(l) => l.set_label(&format!("{}{delta}", l.label())),
            None => {
                let l = Self::label(Kind::Assistant, delta);
                self.list.append(&l);
                *partial = Some(l);
            }
        }
        drop(partial);
        self.scroll_to_end();
    }

    /// End the current partial so the next one starts a new bubble.
    pub fn finish_partial(&self) {
        self.partial.borrow_mut().take();
    }

    /// Remove the current partial (a streamed reply that was not the answer).
    pub fn discard_partial(&self) {
        if let Some(label) = self.partial.borrow_mut().take()
            && let Some(row) = label.parent()
        {
            self.list.remove(&row);
        }
    }

    fn scroll_to_end(&self) {
        let adj = self.root.vadjustment();
        gtk::glib::idle_add_local_once(move || adj.set_value(adj.upper()));
    }
}
