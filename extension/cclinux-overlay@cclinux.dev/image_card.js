// v4: a picture the assistant made (generated image, chart, diagram), floating over
// the windows. Drag it anywhere; it stays until closed.

import Clutter from 'gi://Clutter';
import GdkPixbuf from 'gi://GdkPixbuf';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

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

        this.actor.connect('button-press-event', (_a, event) => this._press(event));
        this.actor.connect('motion-event', (_a, event) => this._motion(event));
        this.actor.connect('button-release-event', () => this._release());
    }

    // ---- dragging ----

    _press(event) {
        if (event.get_button() !== 1 || this._grab)
            return Clutter.EVENT_PROPAGATE;
        const [x, y] = event.get_coords();
        this._offset = [x - this.actor.x, y - this.actor.y];
        this._grab = global.stage.grab(this.actor);
        return Clutter.EVENT_STOP;
    }

    _motion(event) {
        if (!this._grab)
            return Clutter.EVENT_PROPAGATE;
        const [x, y] = event.get_coords();
        // Keep a corner of the card reachable.
        this.actor.set_position(
            Math.round(Math.max(40 - this.actor.width, Math.min(x - this._offset[0], global.stage.width - 40))),
            Math.round(Math.max(0, Math.min(y - this._offset[1], global.stage.height - 40))));
        return Clutter.EVENT_STOP;
    }

    _release() {
        if (!this._grab)
            return Clutter.EVENT_PROPAGATE;
        this._grab.dismiss();
        this._grab = null;
        return Clutter.EVENT_STOP;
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
        this._grab?.dismiss();
        this._grab = null;
        Main.layoutManager.removeChrome(this.actor);
        this.actor.destroy();
    }
}
