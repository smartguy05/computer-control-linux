//! "Juniper's desk": a live view of the back desk, with take-over.
//!
//! The app streams frames in; while the user has taken over, pointer, wheel and
//! keys from this window go back to the back desk and the background task waits.
//! Pure geometry ([`to_frame`]) is unit-tested; the rest is GTK.

use cc_core::action::Button;
use gtk::glib::translate::IntoGlib;
use gtk::prelude::*;
use gtk4 as gtk;
use std::cell::Cell;
use std::rc::Rc;

/// One frame for the view (packed RGB).
#[derive(Clone)]
pub struct PeekFrame {
    pub width: u32,
    pub height: u32,
    pub rgb: Vec<u8>,
}

/// Input from the window, in fractions of the back desk's screen.
#[derive(Debug, Clone, PartialEq)]
pub enum PeekInput {
    Motion {
        x: f64,
        y: f64,
    },
    Button {
        button: Button,
        pressed: bool,
    },
    /// Wheel steps, positive scrolls down.
    Scroll {
        steps: i32,
    },
    /// An X keysym (GDK keyvals are keysyms).
    Key {
        keysym: u32,
        pressed: bool,
    },
}

/// What the user did with the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeekControl {
    TakeOver,
    HandBack,
    Closed,
}

/// The channels between a peek window and the app.
#[derive(Clone)]
pub struct PeekLink {
    pub frames: async_channel::Receiver<PeekFrame>,
    pub input: async_channel::Sender<PeekInput>,
    pub control: async_channel::Sender<PeekControl>,
}

impl std::fmt::Debug for PeekLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PeekLink")
    }
}

/// Where a point in the widget falls on a frame drawn "contain" (letterboxed)
/// in it, as fractions of the frame; `None` in the letterbox.
pub fn to_frame(px: f64, py: f64, widget: (f64, f64), frame: (f64, f64)) -> Option<(f64, f64)> {
    let (ww, wh) = widget;
    let (fw, fh) = frame;
    if ww <= 0.0 || wh <= 0.0 || fw <= 0.0 || fh <= 0.0 {
        return None;
    }
    let scale = (ww / fw).min(wh / fh);
    let (dw, dh) = (fw * scale, fh * scale);
    let (ox, oy) = ((ww - dw) / 2.0, (wh - dh) / 2.0);
    let (x, y) = ((px - ox) / dw, (py - oy) / dh);
    ((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)).then_some((x, y))
}

fn button(n: u32) -> Option<Button> {
    Some(match n {
        1 => Button::Left,
        2 => Button::Middle,
        3 => Button::Right,
        _ => return None,
    })
}

/// Open the window on `app`.
pub fn open(app: &gtk::Application, link: PeekLink) {
    let picture = gtk::Picture::builder()
        .content_fit(gtk::ContentFit::Contain)
        .can_shrink(true)
        .hexpand(true)
        .vexpand(true)
        .focusable(true)
        .build();
    let status = gtk::Label::new(Some("Watching. Juniper is working; click to take over."));
    status.set_xalign(0.0);
    status.set_hexpand(true);
    let toggle = gtk::ToggleButton::with_label("Take over");
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    bar.set_margin_start(8);
    bar.set_margin_end(8);
    bar.set_margin_top(6);
    bar.set_margin_bottom(6);
    bar.append(&status);
    bar.append(&toggle);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.append(&bar);
    body.append(&picture);
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Juniper's desk")
        .default_width(960)
        .default_height(600)
        .child(&body)
        .build();

    let taken = Rc::new(Cell::new(false));
    let frame_size = Rc::new(Cell::new((0.0f64, 0.0f64)));

    {
        let (taken, status, control) = (taken.clone(), status.clone(), link.control.clone());
        toggle.connect_toggled(move |t| {
            let on = t.is_active();
            taken.set(on);
            t.set_label(if on { "Hand back" } else { "Take over" });
            status.set_label(if on {
                "You have the desk. Juniper waits until you hand it back."
            } else {
                "Watching. Juniper is working; click to take over."
            });
            let _ = control.try_send(if on {
                PeekControl::TakeOver
            } else {
                PeekControl::HandBack
            });
        });
    }

    let point = {
        let (picture, frame_size) = (picture.clone(), frame_size.clone());
        move |x: f64, y: f64| {
            let w = (f64::from(picture.width()), f64::from(picture.height()));
            to_frame(x, y, w, frame_size.get())
        }
    };

    let motion = gtk::EventControllerMotion::new();
    {
        let (taken, input, point) = (taken.clone(), link.input.clone(), point.clone());
        motion.connect_motion(move |_, x, y| {
            if taken.get()
                && let Some((fx, fy)) = point(x, y)
            {
                let _ = input.try_send(PeekInput::Motion { x: fx, y: fy });
            }
        });
    }
    picture.add_controller(motion);

    let click = gtk::GestureClick::builder().button(0).build();
    {
        let (taken, input, point, toggle) = (
            taken.clone(),
            link.input.clone(),
            point.clone(),
            toggle.clone(),
        );
        click.connect_pressed(move |g, _, x, y| {
            if !taken.get() {
                toggle.set_active(true);
            }
            if let (Some(b), Some((fx, fy))) = (button(g.current_button()), point(x, y)) {
                let _ = input.try_send(PeekInput::Motion { x: fx, y: fy });
                let _ = input.try_send(PeekInput::Button {
                    button: b,
                    pressed: true,
                });
            }
        });
    }
    {
        let (taken, input) = (taken.clone(), link.input.clone());
        click.connect_released(move |g, _, _, _| {
            if taken.get()
                && let Some(b) = button(g.current_button())
            {
                let _ = input.try_send(PeekInput::Button {
                    button: b,
                    pressed: false,
                });
            }
        });
    }
    picture.add_controller(click);

    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    {
        let (taken, input) = (taken.clone(), link.input.clone());
        scroll.connect_scroll(move |_, _, dy| {
            let steps = dy.round() as i32;
            if taken.get() && steps != 0 {
                let _ = input.try_send(PeekInput::Scroll { steps });
            }
            gtk::glib::Propagation::Stop
        });
    }
    picture.add_controller(scroll);

    let keys = gtk::EventControllerKey::new();
    {
        let (taken, input) = (taken.clone(), link.input.clone());
        keys.connect_key_pressed(move |_, key, _, _| {
            if !taken.get() {
                return gtk::glib::Propagation::Proceed;
            }
            let _ = input.try_send(PeekInput::Key {
                keysym: key.into_glib(),
                pressed: true,
            });
            gtk::glib::Propagation::Stop
        });
    }
    {
        let (taken, input) = (taken.clone(), link.input.clone());
        keys.connect_key_released(move |_, key, _, _| {
            if taken.get() {
                let _ = input.try_send(PeekInput::Key {
                    keysym: key.into_glib(),
                    pressed: false,
                });
            }
        });
    }
    window.add_controller(keys);

    {
        let control = link.control.clone();
        let frames = link.frames.clone();
        window.connect_close_request(move |_| {
            frames.close();
            let _ = control.try_send(PeekControl::Closed);
            gtk::glib::Propagation::Proceed
        });
    }

    let frames = link.frames.clone();
    gtk::glib::spawn_future_local(async move {
        while let Ok(f) = frames.recv().await {
            let bytes = gtk::glib::Bytes::from_owned(f.rgb);
            let texture = gtk::gdk::MemoryTexture::new(
                f.width as i32,
                f.height as i32,
                gtk::gdk::MemoryFormat::R8g8b8,
                &bytes,
                f.width as usize * 3,
            );
            frame_size.set((f64::from(f.width), f64::from(f.height)));
            picture.set_paintable(Some(&texture));
        }
    });
    window.present();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_through_the_letterbox() {
        // A 16:9 frame in a square widget: bars above and below.
        let w = (1000.0, 1000.0);
        let f = (1600.0, 900.0);
        assert_eq!(to_frame(500.0, 500.0, w, f), Some((0.5, 0.5)));
        assert_eq!(to_frame(0.0, 218.75, w, f), Some((0.0, 0.0)));
        assert_eq!(to_frame(500.0, 100.0, w, f), None, "in the top bar");
        assert_eq!(to_frame(1.0, 1.0, (0.0, 0.0), f), None);
    }
}
