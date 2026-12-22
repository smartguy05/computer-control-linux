//! The window: a search box and the Advanced switch at the top, the sections
//! down the side (the profile first, the keys last), Save and Revert at the
//! bottom, and a status line that says what happened.

use super::{SettingsHost, focus, pages, rows};
use crate::UiCommand;
use cc_core::privacy::PrivateWindow;
use cc_core::settings::apply::{self, Apply, LATER, LATER_STATUS, NOW};
use cc_core::settings::form::UNDO_ALL;
use cc_core::settings::{DeviceKind, Form};
use gtk::prelude::*;
use gtk4 as gtk;
use std::cell::RefCell;
use std::rc::Rc;

/// What the open window holds until it is destroyed.
struct Held {
    _private: Option<PrivateWindow>,
    _lock: Box<dyn std::any::Any>,
}

/// The window's state: the form and the widgets rebuilt from it.
pub(super) struct Ui {
    pub form: RefCell<Form>,
    pub host: Rc<SettingsHost>,
    pub window: gtk::ApplicationWindow,
    stack: gtk::Stack,
    status: gtk::Label,
    save: gtk::Button,
    revert: gtk::Button,
}

pub(super) fn build(
    app: &gtk::Application,
    host: Rc<SettingsHost>,
    lock: Box<dyn std::any::Any>,
) -> gtk::ApplicationWindow {
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Settings - Computer Control")
        .default_width(980)
        .default_height(760)
        .build();
    window.add_css_class("cclinux-settings");
    // The model never sees or touches it while it is open: this process's
    // policy knows at once, every process's through the lock.
    let guard: RefCell<Option<Held>> = RefCell::new(Some(Held {
        _private: host.privacy.as_ref().map(|p| p.private_window()),
        _lock: lock,
    }));
    window.connect_destroy(move |_| drop(guard.borrow_mut().take()));
    let form = match Form::load(&host.path, host.keys.as_ref()) {
        Ok(f) => f,
        Err(e) => {
            window.set_child(Some(&unreadable(&e.to_string())));
            return window;
        }
    };
    let stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::None)
        .hexpand(true)
        .vexpand(true)
        .build();
    let status = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .label("Change a setting, then press Save.")
        .build();
    status.add_css_class("settings-status");
    status.update_property(&[gtk::accessible::Property::Label("Status")]);
    let save = gtk::Button::with_mnemonic("_Save");
    save.add_css_class("suggested-action");
    let revert = gtk::Button::with_mnemonic(&format!("_{UNDO_ALL}"));
    let close = gtk::Button::with_mnemonic("_Close");
    let ui = Rc::new(Ui {
        form: RefCell::new(form),
        host,
        window: window.clone(),
        stack: stack.clone(),
        status: status.clone(),
        save: save.clone(),
        revert: revert.clone(),
    });
    let top = top_bar(&ui);
    let sidebar = gtk::StackSidebar::builder()
        .stack(&stack)
        .vexpand(true)
        .build();
    let middle = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    middle.append(&sidebar);
    middle.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    middle.append(&stack);
    let bottom = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    bottom.add_css_class("settings-bar");
    bottom.set_halign(gtk::Align::End);
    bottom.append(&revert);
    bottom.append(&close);
    bottom.append(&save);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.append(&top);
    body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    body.append(&middle);
    body.append(&status);
    body.append(&bottom);
    window.set_child(Some(&body));
    let u = ui.clone();
    save.connect_clicked(move |_| u.save());
    let u = ui.clone();
    revert.connect_clicked(move |_| {
        u.form.borrow_mut().revert();
        u.say("Every change was undone.");
        u.rebuild();
    });
    let w = window.clone();
    close.connect_clicked(move |_| w.close());
    let u = ui.clone();
    window.connect_close_request(move |_| u.close_request());
    shortcuts(&ui);
    ui.rebuild();
    load_devices(&ui);
    window
}

/// The search box and the Advanced switch.
fn top_bar(ui: &Rc<Ui>) -> gtk::Box {
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Find a setting")
        .hexpand(true)
        .build();
    search.update_property(&[gtk::accessible::Property::Label("Find a setting")]);
    let u = ui.clone();
    search.connect_search_changed(move |s| {
        u.form.borrow_mut().set_search(&s.text());
        u.rebuild();
    });
    let advanced = gtk::Switch::builder().valign(gtk::Align::Center).build();
    let label = gtk::Label::with_mnemonic("Show _advanced settings");
    label.set_mnemonic_widget(Some(&advanced));
    advanced.update_property(&[
        gtk::accessible::Property::Label("Show advanced settings"),
        gtk::accessible::Property::Description(
            "Also show the technical settings most people never need.",
        ),
    ]);
    let u = ui.clone();
    advanced.connect_active_notify(move |s| {
        u.form.borrow_mut().set_advanced(s.is_active());
        u.rebuild();
    });
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    bar.add_css_class("settings-bar");
    bar.append(&search);
    bar.append(&label);
    bar.append(&advanced);
    bar
}

/// Ctrl+S saves.
fn shortcuts(ui: &Rc<Ui>) {
    let controller = gtk::ShortcutController::new();
    let u = ui.clone();
    let action = gtk::CallbackAction::new(move |_, _| {
        u.save();
        gtk::glib::Propagation::Stop
    });
    if let Some(trigger) = gtk::ShortcutTrigger::parse_string("<Control>s") {
        controller.add_shortcut(gtk::Shortcut::new(Some(trigger), Some(action)));
    }
    ui.window.add_controller(controller);
}

/// The device lists, found off the main thread (it can take a moment).
fn load_devices(ui: &Rc<Ui>) {
    let devices = ui.host.devices.clone();
    let task = gtk::gio::spawn_blocking(move || {
        (
            devices(DeviceKind::Microphone),
            devices(DeviceKind::Speaker),
        )
    });
    let u = ui.clone();
    gtk::glib::spawn_future_local(async move {
        if let Ok((mics, speakers)) = task.await {
            {
                let mut form = u.form.borrow_mut();
                form.set_devices(DeviceKind::Microphone, mics);
                form.set_devices(DeviceKind::Speaker, speakers);
            }
            u.rebuild();
        }
    });
}

/// Shown instead of the settings when the file cannot be read.
fn unreadable(why: &str) -> gtk::Widget {
    let label = gtk::Label::builder()
        .wrap(true)
        .margin_top(24)
        .margin_start(24)
        .margin_end(24)
        .label(format!(
            "The settings cannot be shown: {why}.\n\nFix the file by hand (or remove it to start \
             again from the built-in settings), then open this window again."
        ))
        .build();
    label.upcast()
}

impl Ui {
    /// Build every page again from the form, keeping the page that was
    /// shown, the focus on the same setting and the page's scroll position.
    pub fn rebuild(self: &Rc<Self>) {
        let shown = self.stack.visible_child_name();
        let kept = focus::keep(&self.window, self.stack.visible_child());
        while let Some(child) = self.stack.first_child() {
            self.stack.remove(&child);
        }
        let sections = self.form.borrow().sections();
        let profile = pages::profile(self);
        self.stack
            .add_titled(&profile, Some("profile"), "Eyes-free profile");
        for s in &sections {
            let page = rows::page(self, s);
            self.stack
                .add_titled(&page, Some(s.section.table()), s.title);
        }
        let keys = pages::keys(self);
        self.stack.add_titled(&keys, Some("keys"), "Keys");
        if let Some(name) = shown
            && self.stack.child_by_name(&name).is_some()
        {
            self.stack.set_visible_child_name(&name);
        }
        focus::restore(kept, self.stack.visible_child());
        self.changed();
    }

    /// After any change: Save and Undo only when there is something to do.
    pub fn changed(&self) {
        let dirty = self.form.borrow().is_dirty();
        self.save.set_sensitive(dirty);
        self.revert.set_sensitive(dirty);
    }

    pub fn say(&self, text: &str) {
        self.status.set_label(text);
    }

    fn save(self: &Rc<Self>) {
        let outcome = {
            let mut form = self.form.borrow_mut();
            form.save(
                &self.host.path,
                self.host.keys.as_ref(),
                jiff::Timestamp::now(),
            )
        };
        let running = self.host.commands.is_some();
        let busy = self
            .host
            .activity
            .lock()
            .map(|a| a.busy())
            .unwrap_or_default();
        let decision = apply::decide(&outcome, running, busy);
        // Never restart into settings the assistant cannot start with.
        let needs = matches!(
            outcome,
            cc_core::settings::Outcome::Saved { restart: true, .. }
        );
        let start = if needs { (self.host.check)() } else { Ok(()) };
        let decision = apply::checked(&outcome, decision, start);
        self.say(&apply::status(&outcome, decision.clone(), running));
        self.rebuild();
        match decision {
            Apply::Restart => self.restart(),
            Apply::Ask(busy) => {
                let dialog = gtk::AlertDialog::builder()
                    .modal(true)
                    .message("Restart the assistant now?")
                    .detail(apply::question(busy))
                    .buttons([LATER, NOW])
                    .cancel_button(0)
                    .default_button(0)
                    .build();
                let u = self.clone();
                dialog.choose(
                    Some(&self.window),
                    None::<&gtk::gio::Cancellable>,
                    move |r| {
                        if r == Ok(1) {
                            u.say("Saved. Restarting the assistant now.");
                            u.restart();
                        } else {
                            u.say(LATER_STATUS);
                        }
                    },
                );
            }
            Apply::Nothing | Apply::Blocked(_) => {}
        }
    }

    fn restart(&self) {
        if let Some(c) = &self.host.commands {
            let _ = c.send(UiCommand::Restart);
        }
    }

    /// Closing with changes not saved asks first.
    fn close_request(self: &Rc<Self>) -> gtk::glib::Propagation {
        if !self.form.borrow().is_dirty() {
            return gtk::glib::Propagation::Proceed;
        }
        let dialog = gtk::AlertDialog::builder()
            .modal(true)
            .message("Close without saving?")
            .detail("Some changes are not saved yet.")
            .buttons(["Keep editing", "Close without saving"])
            .cancel_button(0)
            .default_button(0)
            .build();
        let w = self.window.clone();
        dialog.choose(
            Some(&self.window),
            None::<&gtk::gio::Cancellable>,
            move |r| {
                if r == Ok(1) {
                    w.destroy();
                }
            },
        );
        gtk::glib::Propagation::Stop
    }
}
