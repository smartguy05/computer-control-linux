// Highlights and the agent's cursor halo, drawn over every window. The layer never
// takes input, so clicks go straight through to the apps underneath.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const HIGHLIGHT_MS = 12000;
// Marks from Annotate explain several things, so they stay until the next request
// (the app clears them then), or this long.
const ANNOTATE_MS = 60000;
const ARROW = [0.663, 0.439, 1.0];   // #a970ff, like highlights
const ARROW_WIDTH = 4;
const ARROW_HEAD = 16;

/** Barbs of an arrow head at (tx, ty) for an arrow coming from (fx, fy). */
export function arrowHead(fx, fy, tx, ty, size = ARROW_HEAD) {
    const angle = Math.atan2(ty - fy, tx - fx);
    return [0.45, -0.45].map(spread => {
        const a = angle + Math.PI + spread;
        return [tx + size * Math.cos(a), ty + size * Math.sin(a)];
    });
}

export class Annotations {
    constructor() {
        // Not added as "chrome": chrome is part of the input region, and this layer
        // covers the whole screen. Non-reactive actors are skipped when picking, so
        // clicks fall through to the windows underneath.
        this.layer = new St.Widget({reactive: false, x: 0, y: 0});
        Main.layoutManager.uiGroup.add_child(this.layer);
        this._sizeId = global.stage.connect('notify::size', () => this._fit());
        this._fit();
        this._timers = new Set();
    }

    _fit() {
        this.layer.set_size(global.stage.width, global.stage.height);
    }

    /** Fractions of the whole desktop → stage pixels. */
    _px(x, y) {
        return [Math.round(x * global.stage.width), Math.round(y * global.stage.height)];
    }

    _later(ms, fn) {
        const id = GLib.timeout_add(GLib.PRIORITY_DEFAULT, ms, () => {
            this._timers.delete(id);
            fn();
            return GLib.SOURCE_REMOVE;
        });
        this._timers.add(id);
    }

    highlight(x, y, w, h, label) {
        this._box(x, y, w, h, label, HIGHLIGHT_MS);
    }

    /** Fade `actors` out after `ms`. */
    _expire(actors, ms) {
        this._later(ms, () => {
            for (const a of actors)
                a?.ease({opacity: 0, duration: 400, onComplete: () => a.destroy()});
        });
    }

    /** A text tag with its top left corner at stage pixel (px, py), kept on screen. */
    _tag(text, px, py, place = null) {
        const tag = new St.Label({style_class: 'cclinux-tag', text, opacity: 0});
        this.layer.add_child(tag);
        const [, w] = tag.get_preferred_width(-1);
        const [, h] = tag.get_preferred_height(-1);
        if (place)
            [px, py] = place(w, h);
        tag.set_position(
            Math.round(Math.max(4, Math.min(px, global.stage.width - w - 4))),
            Math.round(Math.max(4, Math.min(py, global.stage.height - h - 4))));
        tag.ease({opacity: 255, duration: 260, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        return tag;
    }

    _box(x, y, w, h, label, ms) {
        const [px, py] = this._px(x, y);
        const [pw, ph] = this._px(w, h);
        const pad = 6;
        const box = new St.Widget({
            style_class: 'cclinux-highlight',
            x: px - pad, y: py - pad,
            width: Math.max(pw, 12) + pad * 2,
            height: Math.max(ph, 12) + pad * 2,
            opacity: 0,
        });
        this.layer.add_child(box);
        box.set_pivot_point(0.5, 0.5);
        box.scale_x = box.scale_y = 1.15;
        box.ease({opacity: 255, scale_x: 1, scale_y: 1, duration: 260, mode: Clutter.AnimationMode.EASE_OUT_BACK});
        const tag = label ? this._tag(label, 0, 0, (_w, th) => {
            const above = py - pad - th - 6;
            return [px - pad, above > 0 ? above : py + ph + pad + 6];
        }) : null;
        this._expire([box, tag], ms);
    }

    /** An arrow from (x, y) to its head at (tx, ty); the label sits behind the tail. */
    _arrow(x, y, tx, ty, label, ms) {
        const [fx, fy] = this._px(x, y);
        const [hx, hy] = this._px(tx, ty);
        const pad = ARROW_HEAD + ARROW_WIDTH;
        const [ox, oy] = [Math.min(fx, hx) - pad, Math.min(fy, hy) - pad];
        const area = new St.DrawingArea({
            x: ox, y: oy,
            width: Math.abs(hx - fx) + pad * 2,
            height: Math.abs(hy - fy) + pad * 2,
            opacity: 0,
        });
        area.connect('repaint', () => {
            const cr = area.get_context();
            const [ax, ay, bx, by] = [fx - ox, fy - oy, hx - ox, hy - oy];
            const path = () => {
                cr.moveTo(ax, ay);
                cr.lineTo(bx, by);
                for (const [qx, qy] of arrowHead(ax, ay, bx, by)) {
                    cr.moveTo(bx, by);
                    cr.lineTo(qx, qy);
                }
            };
            cr.setLineCap(1);   // round
            // A dark edge keeps the arrow readable on light and dark windows.
            cr.setSourceRGBA(0, 0, 0, 0.55);
            cr.setLineWidth(ARROW_WIDTH + 3);
            path();
            cr.stroke();
            cr.setSourceRGBA(...ARROW, 1);
            cr.setLineWidth(ARROW_WIDTH);
            path();
            cr.stroke();
            cr.$dispose();
        });
        this.layer.add_child(area);
        area.ease({opacity: 255, duration: 260, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        let tag = null;
        if (label) {
            const len = Math.hypot(hx - fx, hy - fy) || 1;
            const [ux, uy] = [(hx - fx) / len, (hy - fy) / len];
            // Centred on a spot just behind the tail, away from the head.
            tag = this._tag(label, 0, 0, (w, h) => [
                fx - w / 2 - ux * (w / 2 + 8),
                fy - h / 2 - uy * (h / 2 + 8),
            ]);
        }
        this._expire([area, tag], ms);
    }

    /** v4: several marks at once. `shapes` is the list from an `annotate` action,
     * in fractions of the whole desktop. Unknown kinds are skipped. */
    annotate(shapes) {
        for (const s of shapes) {
            switch (s?.type) {
            case 'arrow':
                this._arrow(s.x, s.y, s.to_x, s.to_y, s.label ?? '', ANNOTATE_MS);
                break;
            case 'label':
                this._expire([this._tag(s.text ?? '', ...this._px(s.x, s.y))], ANNOTATE_MS);
                break;
            case 'box':
                this._box(s.x, s.y, s.width, s.height, s.label ?? '', ANNOTATE_MS);
                break;
            case 'point': {
                const [px, py] = this._px(s.x, s.y);
                const dot = new St.Widget({
                    style_class: 'cclinux-mark-dot',
                    x: px - 9, y: py - 9, width: 18, height: 18,
                });
                this.layer.add_child(dot);
                const tag = s.label ? this._tag(s.label, px + 14, py - 12) : null;
                this._expire([dot, tag], ANNOTATE_MS);
                break;
            }
            }
        }
    }

    /** Two expanding rings where the agent is about to act. */
    pointer(x, y) {
        const [px, py] = this._px(x, y);
        const size = 44;
        for (const delay of [0, 220]) {
            const ring = new St.Widget({
                style_class: 'cclinux-ring',
                x: px - size / 2, y: py - size / 2, width: size, height: size,
                opacity: 0,
            });
            ring.set_pivot_point(0.5, 0.5);
            ring.scale_x = ring.scale_y = 0.3;
            this.layer.add_child(ring);
            ring.ease({
                delay, opacity: 255, scale_x: 0.6, scale_y: 0.6, duration: 120,
                mode: Clutter.AnimationMode.EASE_OUT_QUAD,
                onComplete: () => ring.ease({
                    opacity: 0, scale_x: 1.4, scale_y: 1.4, duration: 650,
                    mode: Clutter.AnimationMode.EASE_OUT_QUAD,
                    onComplete: () => ring.destroy(),
                }),
            });
        }
        const dot = new St.Widget({
            style_class: 'cclinux-agent-dot',
            x: px - 7, y: py - 7, width: 14, height: 14,
        });
        this.layer.add_child(dot);
        this._later(1600, () => dot.ease({opacity: 0, duration: 300, onComplete: () => dot.destroy()}));
    }

    clear() {
        // Their fade-out timers would otherwise fire for marks that are gone.
        for (const id of this._timers)
            GLib.source_remove(id);
        this._timers.clear();
        this.layer.destroy_all_children();
    }

    destroy() {
        for (const id of this._timers)
            GLib.source_remove(id);
        this._timers.clear();
        global.stage.disconnect(this._sizeId);
        this.layer.destroy();
    }
}
