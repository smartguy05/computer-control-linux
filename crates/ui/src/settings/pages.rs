//! The eyes-free profile's page and the keys' page.

use super::focus;
use super::rows::{scrolled, wrapped};
use super::window::Ui;
use cc_core::config::Profile;
use cc_core::settings::{Secret, Value};
use gtk::prelude::*;
use gtk4 as gtk;
use std::rc::Rc;

fn page_box(title: &str) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 8);
    page.set_margin_start(18);
    page.set_margin_end(18);
    page.set_margin_top(12);
    let title = gtk::Label::builder().label(title).xalign(0.0).build();
    title.add_css_class("title-2");
    page.append(&title);
    page
}

/// The profile switch, what the profile is for, and what it supplies now.
pub(super) fn profile(ui: &Rc<Ui>) -> gtk::Widget {
    let view = ui.form.borrow().profile();
    let page = page_box("Eyes-free profile");
    let on = gtk::Switch::builder()
        .active(view.profile == Some(Profile::EyesFree))
        .halign(gtk::Align::Start)
        .build();
    on.set_widget_name(&focus::name("profile", "eyes_free"));
    let label = gtk::Label::with_mnemonic("_Use the eyes-free profile");
    label.add_css_class("setting-label");
    label.set_xalign(0.0);
    label.set_mnemonic_widget(Some(&on));
    on.update_property(&[
        gtk::accessible::Property::Label("Use the eyes-free profile"),
        gtk::accessible::Property::Description(view.help),
    ]);
    let u = ui.clone();
    on.connect_active_notify(move |s| {
        let p = s.is_active().then_some(Profile::EyesFree);
        u.form.borrow_mut().set_profile(p);
        u.rebuild();
    });
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.append(&label);
    row.append(&on);
    page.append(&row);
    page.append(&wrapped(view.help, "setting-help"));
    if view.dirty {
        page.append(&wrapped("Changed, not saved yet", "setting-state"));
    }
    if !view.supplies.is_empty() {
        page.append(&wrapped(
            "The profile gives these settings now (any you change yourself win):",
            "setting-label",
        ));
        for (entry, value) in &view.supplies {
            let shown = match value {
                Value::Bool(true) => "on".to_string(),
                Value::Bool(false) => "off".to_string(),
                other => ui
                    .form
                    .borrow()
                    .entry(entry.key)
                    .and_then(|v| v.choices.into_iter().find(|c| c.selected))
                    .map(|c| c.label)
                    .unwrap_or_else(|| other.text()),
            };
            page.append(&wrapped(
                &format!("{}: {shown}", entry.label),
                "setting-help",
            ));
        }
    }
    scrolled(&page)
}

/// Each key: stored or not, a box for a new one, and Remove. Never a value.
pub(super) fn keys(ui: &Rc<Ui>) -> gtk::Widget {
    let page = page_box("Keys");
    page.append(&wrapped(
        "Keys let the assistant use a service. They are kept in your keyring, never in the \
         settings file, and never shown here.",
        "setting-help",
    ));
    for key in ui.form.borrow().keys() {
        let row = gtk::Box::new(gtk::Orientation::Vertical, 6);
        row.add_css_class("setting");
        row.append(&wrapped(key.label, "setting-label"));
        row.append(&wrapped(&key.status(), "setting-state"));
        let help = cc_core::settings::key_name(key.name)
            .map(|k| k.help)
            .unwrap_or("");
        row.append(&wrapped(help, "setting-help"));
        let entry = gtk::PasswordEntry::builder()
            .show_peek_icon(true)
            .hexpand(true)
            .placeholder_text("Paste a new key here")
            .build();
        entry.set_widget_name(&focus::name("key", key.name));
        entry.update_property(&[gtk::accessible::Property::Label(&format!(
            "New {}",
            key.label
        ))]);
        let replace = gtk::Button::with_label(if key.stored { "Replace" } else { "Add" });
        replace.set_widget_name(&focus::name("key-replace", key.name));
        let (u, e, name) = (ui.clone(), entry.clone(), key.name);
        replace.connect_clicked(move |_| {
            let value = Secret::new(e.text().to_string());
            e.set_text("");
            u.form.borrow_mut().replace_key(name, value);
            u.say("The key is kept when you save.");
            u.rebuild();
        });
        let controls = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        controls.append(&entry);
        controls.append(&replace);
        if key.stored {
            let remove = gtk::Button::with_label("Remove");
            remove.set_widget_name(&focus::name("key-remove", key.name));
            remove.update_property(&[gtk::accessible::Property::Label(&format!(
                "Remove the {}",
                key.label
            ))]);
            let (u, name) = (ui.clone(), key.name);
            remove.connect_clicked(move |_| {
                u.form.borrow_mut().remove_key(name);
                u.rebuild();
            });
            controls.append(&remove);
        }
        row.append(&controls);
        page.append(&row);
    }
    scrolled(&page)
}
