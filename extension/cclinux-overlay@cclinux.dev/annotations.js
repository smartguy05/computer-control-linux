// Highlights and the agent's cursor halo, drawn over every window. The layer never
// takes input, so clicks go straight through to the apps underneath.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const HIGHLIGHT_MS = 12000;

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
        let tag = null;
        if (label) {
            tag = new St.Label({style_class: 'cclinux-tag', text: label, opacity: 0});
            this.layer.add_child(tag);
            const [, th] = tag.get_preferred_height(-1);
            const above = py - pad - th - 6;
            tag.set_position(px - pad, above > 0 ? above : py + ph + pad + 6);
            tag.ease({opacity: 255, duration: 260, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        }
        this._later(HIGHLIGHT_MS, () => {
            for (const a of [box, tag]) {
                a?.ease({opacity: 0, duration: 400, onComplete: () => a.destroy()});
            }
        });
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
