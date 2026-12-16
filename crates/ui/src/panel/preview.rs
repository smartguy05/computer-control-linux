//! Last screenshot the model saw, with the current highlight drawn on top.
//! (GNOME does not let apps draw over other windows, so guidance is shown here
//! and by moving the real pointer.)

use cc_core::action::Rect;
use gtk::prelude::*;
use gtk4 as gtk;
use std::cell::Cell;
use std::rc::Rc;

pub struct Preview {
    pub root: gtk::Overlay,
    picture: gtk::Picture,
    area: gtk::DrawingArea,
    rect: Rc<Cell<Option<Rect>>>,
    size: Rc<Cell<(f64, f64)>>,
}

impl Preview {
    pub fn new() -> Self {
        let picture = gtk::Picture::builder()
            .content_fit(gtk::ContentFit::Contain)
            .can_shrink(true)
            .height_request(150)
            .build();
        let area = gtk::DrawingArea::new();
        let rect: Rc<Cell<Option<Rect>>> = Rc::new(Cell::new(None));
        let size = Rc::new(Cell::new((0.0, 0.0)));
        let (r, s) = (rect.clone(), size.clone());
        area.set_draw_func(move |_, cr, w, h| {
            let (Some(rect), (iw, ih)) = (r.get(), s.get()) else {
                return;
            };
            if iw <= 0.0 || ih <= 0.0 {
                return;
            }
            // Same letterboxing as ContentFit::Contain.
            let scale = (f64::from(w) / iw).min(f64::from(h) / ih);
            let (dw, dh) = (iw * scale, ih * scale);
            let (ox, oy) = ((f64::from(w) - dw) / 2.0, (f64::from(h) - dh) / 2.0);
            cr.set_source_rgba(1.0, 0.3, 0.2, 0.95);
            cr.set_line_width(3.0);
            cr.rectangle(
                ox + rect.x * dw,
                oy + rect.y * dh,
                (rect.width * dw).max(6.0),
                (rect.height * dh).max(6.0),
            );
            let _ = cr.stroke();
        });
        let root = gtk::Overlay::new();
        root.set_child(Some(&picture));
        root.add_overlay(&area);
        root.set_visible(false);
        Self {
            root,
            picture,
            area,
            rect,
            size,
        }
    }

    pub fn set_image(&self, jpeg: &[u8], width: u32, height: u32) {
        let bytes = gtk::glib::Bytes::from(jpeg);
        match gtk::gdk::Texture::from_bytes(&bytes) {
            Ok(texture) => {
                self.picture.set_paintable(Some(&texture));
                self.size.set((f64::from(width), f64::from(height)));
                self.rect.set(None);
                self.root.set_visible(true);
                self.area.queue_draw();
            }
            Err(e) => tracing::debug!("preview: {e}"),
        }
    }

    pub fn highlight(&self, rect: Rect) {
        self.rect.set(Some(rect));
        self.area.queue_draw();
    }
}
