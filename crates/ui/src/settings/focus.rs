//! Keyboard focus and the scroll position across a rebuild of the pages
//! ("Back to default", the profile switch, the keys' buttons, the device
//! lists arriving): the control for the same setting gets the focus back,
//! with its cursor where it was, and the page stays where it was scrolled.
//!
//! Each control is named after what it is for ([`name`]); the names are what
//! survive a rebuild.

use gtk::prelude::*;
use gtk4 as gtk;

/// The name of a setting's control (`setting`), its "Back to default"
/// button (`reset`), a key's box (`key`) and buttons (`key-replace`,
/// `key-remove`), or the profile switch (`profile`).
pub(super) fn name(kind: &str, key: &str) -> String {
    format!("{kind}:{key}")
}

/// The names to look for after a rebuild, the same control first: a button
/// that is gone (Remove after the key was removed) leaves the focus on the
/// row's main control.
pub(super) fn fallbacks(name: &str) -> Vec<String> {
    let mut out = vec![name.to_string()];
    if let Some((kind, key)) = name.split_once(':') {
        match kind {
            "reset" => out.push(format!("setting:{key}")),
            "key-remove" | "key-replace" => {
                out.push(format!("key-replace:{key}"));
                out.push(format!("key:{key}"));
            }
            _ => {}
        }
    }
    out.dedup();
    out
}

/// What to put back after a rebuild.
pub(super) struct Kept {
    name: Option<String>,
    cursor: Option<i32>,
    scroll: Option<f64>,
}

/// One of ours: a name with a kind (`setting:…`).
fn ours(name: &str) -> bool {
    name.contains(':')
}

/// Note where the focus is in `window` and how far `page` is scrolled.
pub(super) fn keep(window: &gtk::ApplicationWindow, page: Option<gtk::Widget>) -> Kept {
    let focus = gtk::prelude::GtkWindowExt::focus(window);
    let cursor = focus.as_ref().and_then(cursor_of);
    let mut at = focus;
    let mut name = None;
    while let Some(w) = at {
        let n = w.widget_name();
        if ours(&n) {
            name = Some(n.to_string());
            break;
        }
        at = w.parent();
    }
    let scroll = page
        .and_then(|p| p.downcast::<gtk::ScrolledWindow>().ok())
        .map(|s| s.vadjustment().value());
    Kept {
        name,
        cursor,
        scroll,
    }
}

/// Where the cursor is in a text box or text view.
fn cursor_of(w: &gtk::Widget) -> Option<i32> {
    if let Some(e) = w.dynamic_cast_ref::<gtk::Editable>() {
        return Some(e.position());
    }
    w.dynamic_cast_ref::<gtk::TextView>()
        .map(|t| t.buffer().cursor_position())
}

/// The descendant of `root` named `name`.
fn find(root: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
    if root.widget_name() == name {
        return Some(root.clone());
    }
    let mut child = root.first_child();
    while let Some(c) = child {
        if let Some(found) = find(&c, name) {
            return Some(found);
        }
        child = c.next_sibling();
    }
    None
}

/// Put back what [`keep`] noted, on the rebuilt `page`.
pub(super) fn restore(kept: Kept, page: Option<gtk::Widget>) {
    let Some(page) = page else { return };
    if let Some(name) = &kept.name
        && let Some(w) = fallbacks(name).iter().find_map(|n| find(&page, n))
    {
        focus_on(&w, kept.cursor);
    }
    if let Some(value) = kept.scroll
        && let Ok(scrolled) = page.downcast::<gtk::ScrolledWindow>()
    {
        // Once the new page has its size: before, every value is clamped to 0.
        gtk::glib::idle_add_local_once(move || scrolled.vadjustment().set_value(value));
    }
}

/// Give `w` (or the first control inside it) the focus, the cursor at `cursor`.
fn focus_on(w: &gtk::Widget, cursor: Option<i32>) {
    if let Some(entry) = w.dynamic_cast_ref::<gtk::Entry>() {
        entry.grab_focus_without_selecting();
        if let Some(at) = cursor {
            entry.set_position(at);
        }
        return;
    }
    if !w.grab_focus() {
        w.child_focus(gtk::DirectionType::TabForward);
    }
    if let Some(at) = cursor
        && let Some(text) = find_text_view(w)
    {
        let buffer = text.buffer();
        buffer.place_cursor(&buffer.iter_at_offset(at));
    }
}

fn find_text_view(w: &gtk::Widget) -> Option<gtk::TextView> {
    if let Some(t) = w.dynamic_cast_ref::<gtk::TextView>() {
        return Some(t.clone());
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        if let Some(t) = find_text_view(&c) {
            return Some(t);
        }
        child = c.next_sibling();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gone_button_leaves_the_focus_on_its_rows_control() {
        assert_eq!(name("setting", "voice.wake"), "setting:voice.wake");
        assert_eq!(
            fallbacks("reset:voice.wake"),
            ["reset:voice.wake", "setting:voice.wake"]
        );
        assert_eq!(
            fallbacks("key-remove:openai"),
            ["key-remove:openai", "key-replace:openai", "key:openai"]
        );
        assert_eq!(
            fallbacks("key-replace:openai"),
            ["key-replace:openai", "key:openai"]
        );
        assert_eq!(fallbacks("setting:voice.wake"), ["setting:voice.wake"]);
        assert!(ours("profile:eyes_free") && !ours("GtkText"));
    }
}
