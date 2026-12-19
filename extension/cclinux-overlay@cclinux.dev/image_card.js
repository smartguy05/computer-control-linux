// v4: a picture the assistant made (generated image, chart, diagram), floating over
// the windows. Drag it anywhere; it stays until closed.

import Clutter from 'gi://Clutter';
import GdkPixbuf from 'gi://GdkPixbuf';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {Drag} from './pointer.js';

/** Largest share of the monitor a picture may take. */
const MAX_SHARE = 0.4;
/** Open cards; the oldest is closed beyond this. */
export const MAX_IMAGES = 6;

/** Fit (w, h) inside (maxW, maxH) without enlarging. */
export function fit(w, h, maxW, maxH) {
    const s = Math.min(1, maxW / w, maxH / h);
    return [Math.max(1, Math.round(w * s)), Math.max(1, Math.round(h * s))];
}

export class ImageCard {
    /**
     * @param {object} opts
     * @param {string} opts.path   the image file
     * @param {string} opts.title
     * @param {number} opts.index  how many cards are already open (they cascade)
     * @param {Function} opts.onClose
     * @throws when the file is not a readable image
     */
    constructor({path, title, index, onClose}) {
        this._onClose = onClose;
        this._file = Gio.File.new_for_path(path);
        const [format, iw, ih] = GdkPixbuf.Pixbuf.get_file_info(path);
        if (!format || iw <= 0 || ih <= 0)
            throw new Error(`not an image: ${path}`);
        const m = Main.layoutManager.primaryMonitor;
        const [w, h] = fit(iw, ih, m.width * MAX_SHARE, m.height * MAX_SHARE);

        this.actor = new St.BoxLayout({
            vertical: true, style_class: 'cclinux-image-card', reactive: true, opacity: 0,
        });
        const bar = new St.BoxLayout({style_class: 'cclinux-image-bar'});
        const label = new St.Label({
            style_class: 'cclinux-image-title', text: title,
            x_expand: true, y_align: Clutter.ActorAlign.CENTER,
        });
        label.clutter_text.ellipsize = 3;   // end
        bar.add_child(label);
        for (const [text, run] of [
            ['Open', () => this._open()],
            ['Show in Files', () => this._reveal()],
            ['Close', () => this.close()],
        ]) {
            const b = new St.Button({label: text, style_class: 'cclinux-card-button', can_focus: true});
            b.connect('clicked', run);
            bar.add_child(b);
        }
        this.actor.add_child(bar);
        this.actor.add_child(new St.Widget({
            style: `background-image: url("${this._file.get_uri()}"); background-size: contain;`,
            width: w, height: h, x_align: Clutter.ActorAlign.CENTER,
        }));

        Main.layoutManager.addTopChrome(this.actor);
        const step = 28 * (index % MAX_IMAGES);
        this.actor.set_position(
            Math.round(m.x + m.width - w - 48 - step),
            Math.round(m.y + 72 + step));
        this.actor.ease({opacity: 255, duration: 220, mode: Clutter.AnimationMode.EASE_OUT_QUAD});

        // Dragged by the picture or the title; the buttons keep their own clicks.
        // (A drag started on any press used to grab the pointer and swallow the
        // buttons' releases: Open and Show in Files did nothing.)
        this._drag = new Drag({
            actor: this.actor,
            // Keep a corner of the card reachable.
            onMove: (left, top) => this.actor.set_position(
                Math.round(Math.max(40 - this.actor.width, Math.min(left, global.stage.width - 40))),
                Math.round(Math.max(0, Math.min(top, global.stage.height - 40)))),
            onDone: () => {},
        });
    }

    // ---- buttons ----

    _open() {
        try {
            Gio.AppInfo.launch_default_for_uri(this._file.get_uri(), global.create_app_launch_context(0, -1));
        } catch (e) {
            console.warn(`cclinux: could not open the image: ${e.message}`);
        }
    }

    _reveal() {
        Gio.DBus.session.call(
            'org.freedesktop.FileManager1', '/org/freedesktop/FileManager1',
            'org.freedesktop.FileManager1', 'ShowItems',
            new GLib.Variant('(ass)', [[this._file.get_uri()], '']),
            null, Gio.DBusCallFlags.NONE, -1, null, null);
    }

    close() {
        const done = this._onClose;
        this._onClose = null;
        done?.();
    }

    destroy() {
        this._drag.end();
        Main.layoutManager.removeChrome(this.actor);
        this.actor.destroy();
    }
}
