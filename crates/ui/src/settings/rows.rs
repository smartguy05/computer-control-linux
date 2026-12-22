//! One row per setting: its name, the control, where the value comes from,
//! the help, the safety note, a problem when there is one, and "Back to
//! default". Every control carries its accessible name and description.

use super::focus;
use super::window::Ui;
use cc_core::settings::{EntryView, Input, Kind, SectionView, Value};
use gtk::prelude::*;
use gtk4 as gtk;
use std::rc::Rc;

/// A section's page.
pub(super) fn page(ui: &Rc<Ui>, section: &SectionView) -> gtk::Widget {
    let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let title = gtk::Label::builder()
        .label(section.title)
        .xalign(0.0)
        .margin_start(18)
        .margin_top(12)
        .build();
    title.add_css_class("title-2");
    list.append(&title);
    for view in &section.entries {
        list.append(&row(ui, view));
    }
    scrolled(&list)
}

pub(super) fn scrolled(child: &impl IsA<gtk::Widget>) -> gtk::Widget {
    gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(child)
        .vexpand(true)
        .build()
        .upcast()
}

/// The labels a row updates after each edit.
#[derive(Clone)]
struct Marks {
    state: gtk::Label,
    problem: gtk::Label,
    reset: gtk::Button,
}

impl Marks {
    fn show(&self, view: &EntryView) {
        self.state.set_label(view.state());
        match &view.problem {
            Some(p) => {
                self.problem.set_label(p);
                self.problem.set_visible(true);
            }
            None => self.problem.set_visible(false),
        }
        self.reset.set_sensitive(view.can_reset());
    }
}

pub(super) fn wrapped(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .build();
    label.add_css_class(class);
    label
}

fn row(ui: &Rc<Ui>, view: &EntryView) -> gtk::Widget {
    let key = view.entry.key;
    let marks = Marks {
        state: wrapped("", "setting-state"),
        problem: wrapped("", "setting-problem"),
        reset: gtk::Button::with_label("Back to default"),
    };
    marks.show(view);
    let control = control(ui, view, &marks);
    // The names keep the focus on this setting across a rebuild.
    control.set_widget_name(&focus::name("setting", key));
    marks.reset.set_widget_name(&focus::name("reset", key));
    control.update_property(&[
        gtk::accessible::Property::Label(&view.accessible_name),
        gtk::accessible::Property::Description(&view.description),
    ]);
    let label = wrapped(view.entry.label, "setting-label");
    label.set_mnemonic_widget(Some(&control));
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    label.set_hexpand(true);
    head.append(&label);
    head.append(&marks.reset);
    marks
        .reset
        .update_property(&[gtk::accessible::Property::Label(&format!(
            "{}: back to default",
            view.entry.label
        ))]);
    let u = ui.clone();
    marks.reset.connect_clicked(move |_| {
        u.form.borrow_mut().to_default(key);
        u.rebuild();
    });
    let row = gtk::Box::new(gtk::Orientation::Vertical, 6);
    row.add_css_class("setting");
    row.append(&head);
    row.append(&control);
    row.append(&marks.state);
    row.append(&wrapped(view.entry.help, "setting-help"));
    if let Some(note) = view.entry.safety {
        row.append(&wrapped(&format!("Careful: {note}"), "setting-safety"));
    }
    row.append(&marks.problem);
    row.upcast()
}

/// Tell the form, then show the row's new state.
fn edited(ui: &Rc<Ui>, key: &'static str, marks: &Marks, input: Input) {
    ui.form.borrow_mut().edit(key, input);
    if let Some(view) = ui.form.borrow().entry(key) {
        marks.show(&view);
    }
    ui.changed();
}

/// The control for the entry's kind, its value set before it is connected.
fn control(ui: &Rc<Ui>, view: &EntryView, marks: &Marks) -> gtk::Widget {
    let key = view.entry.key;
    let (u, m) = (ui.clone(), marks.clone());
    match view.entry.kind {
        Kind::Switch => {
            let s = gtk::Switch::builder()
                .active(view.value == Value::Bool(true))
                .halign(gtk::Align::Start)
                .build();
            s.connect_active_notify(move |s| edited(&u, key, &m, Input::Switch(s.is_active())));
            s.upcast()
        }
        Kind::Choice(_) | Kind::Device(_) => {
            let labels: Vec<&str> = view.choices.iter().map(|c| c.label.as_str()).collect();
            let d = gtk::DropDown::from_strings(&labels);
            d.set_halign(gtk::Align::Start);
            if let Some(i) = view.choices.iter().position(|c| c.selected) {
                d.set_selected(i as u32);
            }
            d.connect_selected_notify(move |d| {
                edited(&u, key, &m, Input::Choice(d.selected() as usize))
            });
            d.upcast()
        }
        Kind::Whole { min, max, step, .. } => {
            let s = spin(min as f64, max as f64, step as f64, 0, &view.value);
            s.connect_value_changed(move |s| {
                edited(&u, key, &m, Input::Text(format!("{}", s.value() as i64)))
            });
            s.upcast()
        }
        Kind::Decimal { min, max, step, .. } => {
            let digits = if step < 0.1 { 2 } else { 1 };
            let s = spin(min, max, step, digits, &view.value);
            s.connect_value_changed(move |s| {
                let text = format!("{:.*}", digits as usize, s.value());
                edited(&u, key, &m, Input::Text(text))
            });
            s.upcast()
        }
        Kind::List => {
            let text = gtk::TextView::builder()
                .wrap_mode(gtk::WrapMode::WordChar)
                .top_margin(6)
                .bottom_margin(6)
                .left_margin(6)
                .right_margin(6)
                .build();
            text.buffer().set_text(&view.text);
            text.buffer().connect_changed(move |b| {
                let all = b.text(&b.start_iter(), &b.end_iter(), false).to_string();
                edited(&u, key, &m, Input::Text(all))
            });
            let frame = gtk::Frame::builder()
                .child(&text)
                .height_request(110)
                .build();
            // The text view is what a screen reader lands on.
            text.update_property(&[gtk::accessible::Property::Label(view.entry.label)]);
            frame.upcast()
        }
        Kind::Text | Kind::Chord | Kind::Path => {
            let e = gtk::Entry::builder()
                .text(view.text.as_str())
                .hexpand(true)
                .build();
            if view.entry.kind == Kind::Chord {
                e.set_placeholder_text(Some(
                    "<Super><Alt>space, Scroll_Lock or F13; blank for none",
                ));
            }
            e.connect_changed(move |e| edited(&u, key, &m, Input::Text(e.text().to_string())));
            e.upcast()
        }
    }
}

fn spin(min: f64, max: f64, step: f64, digits: u32, value: &Value) -> gtk::SpinButton {
    let s = gtk::SpinButton::with_range(min, max, step);
    s.set_digits(digits);
    s.set_halign(gtk::Align::Start);
    let now = match value {
        Value::Whole(n) => *n as f64,
        Value::Decimal(n) => *n,
        _ => min,
    };
    s.set_value(now);
    s
}
