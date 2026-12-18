//! Last screenshot the model saw, with the current marks drawn on top.
//! (GNOME does not let apps draw over other windows, so without the overlay
//! extension guidance is shown here and by moving the real pointer.)

use cc_core::action::{Point, Rect, Shape};
use gtk::prelude::*;
use gtk4 as gtk;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub struct Preview {
    pub root: gtk::Overlay,
    picture: gtk::Picture,
    area: gtk::DrawingArea,
    shapes: Rc<RefCell<Vec<Shape>>>,
    size: Rc<Cell<(f64, f64)>>,
    /// The part of the desktop the screenshot shows. Marks are in desktop fractions.
    shown: Rc<Cell<Rect>>,
}

/// A desktop fraction as a fraction of the screenshot that shows `shown`.
pub fn in_view(shown: Rect, p: Point) -> Point {
    Point {
        x: (p.x - shown.x) / shown.width.max(f64::EPSILON),
        y: (p.y - shown.y) / shown.height.max(f64::EPSILON),
    }
}

/// The two barbs of an arrow head at `to`, for an arrow coming from `from` (pixels).
pub fn arrow_head(from: (f64, f64), to: (f64, f64), size: f64) -> [(f64, f64); 2] {
    let angle = (to.1 - from.1).atan2(to.0 - from.0);
    [0.45f64, -0.45].map(|spread| {
        let a = angle + std::f64::consts::PI + spread;
        (to.0 + size * a.cos(), to.1 + size * a.sin())
    })
}

fn text(cr: &gtk::cairo::Context, x: f64, y: f64, label: &str) {
    cr.set_font_size(12.0);
    let (w, h) = cr
        .text_extents(label)
        .map(|e| (e.width(), e.height()))
        .unwrap_or((0.0, 12.0));
    cr.set_source_rgba(0.1, 0.1, 0.12, 0.9);
    cr.rectangle(x, y, w + 8.0, h + 8.0);
    let _ = cr.fill();
    cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
    cr.move_to(x + 4.0, y + h + 4.0);
    let _ = cr.show_text(label);
}

fn draw(cr: &gtk::cairo::Context, shape: &Shape, px: &dyn Fn(f64, f64) -> (f64, f64)) {
    cr.set_source_rgba(1.0, 0.3, 0.2, 0.95);
    cr.set_line_width(3.0);
    match shape {
        Shape::Arrow {
            x,
            y,
            to_x,
            to_y,
            label,
        } => {
            let (from, to) = (px(*x, *y), px(*to_x, *to_y));
            cr.move_to(from.0, from.1);
            cr.line_to(to.0, to.1);
            for barb in arrow_head(from, to, 10.0) {
                cr.move_to(to.0, to.1);
                cr.line_to(barb.0, barb.1);
            }
            let _ = cr.stroke();
            if let Some(l) = label {
                text(cr, from.0, from.1, l);
            }
        }
        Shape::Label { x, y, text: t } => {
            let p = px(*x, *y);
            text(cr, p.0, p.1, t);
        }
        Shape::Box {
            x,
            y,
            width,
            height,
            label,
        } => {
            let (a, b) = (px(*x, *y), px(x + width, y + height));
            cr.rectangle(a.0, a.1, (b.0 - a.0).max(6.0), (b.1 - a.1).max(6.0));
            let _ = cr.stroke();
            if let Some(l) = label {
                text(cr, a.0, (a.1 - 22.0).max(0.0), l);
            }
        }
        Shape::Point { x, y, label } => {
            let p = px(*x, *y);
            cr.arc(p.0, p.1, 6.0, 0.0, std::f64::consts::TAU);
            let _ = cr.stroke();
            if let Some(l) = label {
                text(cr, p.0 + 10.0, p.1 - 10.0, l);
            }
        }
    }
}

impl Preview {
    pub fn new() -> Self {
        let picture = gtk::Picture::builder()
            .content_fit(gtk::ContentFit::Contain)
            .can_shrink(true)
            .height_request(150)
            .build();
        let area = gtk::DrawingArea::new();
        let shapes: Rc<RefCell<Vec<Shape>>> = Rc::default();
        let size = Rc::new(Cell::new((0.0, 0.0)));
        let shown = Rc::new(Cell::new(Rect::FULL));
        let (r, s, v) = (shapes.clone(), size.clone(), shown.clone());
        area.set_draw_func(move |_, cr, w, h| {
            let (iw, ih) = s.get();
            if iw <= 0.0 || ih <= 0.0 {
                return;
            }
            // Same letterboxing as ContentFit::Contain.
            let scale = (f64::from(w) / iw).min(f64::from(h) / ih);
            let (dw, dh) = (iw * scale, ih * scale);
            let (ox, oy) = ((f64::from(w) - dw) / 2.0, (f64::from(h) - dh) / 2.0);
            let shown = v.get();
            let px = move |x: f64, y: f64| {
                let p = in_view(shown, Point { x, y });
                (ox + p.x * dw, oy + p.y * dh)
            };
            for shape in r.borrow().iter() {
                draw(cr, shape, &px);
            }
        });
        let root = gtk::Overlay::new();
        root.set_child(Some(&picture));
        root.add_overlay(&area);
        root.set_visible(false);
        Self {
            root,
            picture,
            area,
            shapes,
            size,
            shown,
        }
    }

    pub fn set_image(&self, jpeg: &[u8], width: u32, height: u32, shown: Rect) {
        let bytes = gtk::glib::Bytes::from(jpeg);
        match gtk::gdk::Texture::from_bytes(&bytes) {
            Ok(texture) => {
                self.picture.set_paintable(Some(&texture));
                self.size.set((f64::from(width), f64::from(height)));
                self.shown.set(shown);
                self.shapes.borrow_mut().clear();
                self.root.set_visible(true);
                self.area.queue_draw();
            }
            Err(e) => tracing::debug!("preview: {e}"),
        }
    }

    pub fn highlight(&self, rect: Rect) {
        self.annotate(vec![Shape::Box {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
            label: None,
        }]);
    }

    /// Draw these marks (fractions of the whole desktop) over the screenshot.
    pub fn annotate(&self, shapes: Vec<Shape>) {
        *self.shapes.borrow_mut() = shapes;
        self.area.queue_draw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_fractions_map_back_onto_a_single_monitor() {
        // The screenshot shows the right half of the desktop.
        let shown = Rect {
            x: 0.5,
            y: 0.0,
            width: 0.5,
            height: 1.0,
        };
        let p = in_view(shown, Point { x: 0.75, y: 0.4 });
        assert_eq!((p.x, p.y), (0.5, 0.4));
        let same = in_view(Rect::FULL, Point { x: 0.3, y: 0.6 });
        assert_eq!((same.x, same.y), (0.3, 0.6));
    }

    #[test]
    fn arrow_heads_trail_behind_the_tip() {
        // Pointing right: both barbs are left of the tip, one above and one below.
        let [a, b] = arrow_head((0.0, 0.0), (100.0, 0.0), 10.0);
        assert!(a.0 < 100.0 && b.0 < 100.0);
        assert!(a.1 * b.1 < 0.0);
    }
}
