// Helper text for the pill's icon buttons: a small label under the button the
// pointer rests on.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {tipAt} from './geometry.js';

/** The pointer must rest this long on a button before its tip shows. */
const DELAY_MS = 450;

export class Tooltip {
    constructor() {
        this._timer = 0;
        // Not reactive, so it never takes a click meant for what is under it.
        this._label = new St.Label({style_class: 'cclinux-tooltip', visible: false});
        Main.layoutManager.uiGroup.add_child(this._label);
    }

    /** Show `button`'s tip while the pointer rests on it. `text` may be a function
     * (the transcript button's meaning changes). */
    attach(button, text) {
        button.track_hover = true;
        button.connect('notify::hover', () => {
            if (button.hover)
                this._arm(button, text);
            else
                this.hide();
        });
        // A press, or the button going away, ends it.
        button.connect('captured-event', (_a, event) => {
            if (event.type() === Clutter.EventType.BUTTON_PRESS)
                this.hide();
            return Clutter.EVENT_PROPAGATE;
        });
        button.connect('notify::mapped', () => {
            if (!button.mapped)
                this.hide();
        });
    }

    _arm(button, text) {
        this.hide();
        this._timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, DELAY_MS, () => {
            this._timer = 0;
            if (button.hover && button.mapped)
                this._show(button, typeof text === 'function' ? text() : text);
            return GLib.SOURCE_REMOVE;
        });
    }

    _show(button, text) {
        if (!text)
            return;
        this._label.text = text;
        const [bx, by] = button.get_transformed_position();
        const [bw, bh] = button.get_transformed_size();
        const [, tw] = this._label.get_preferred_width(-1);
        const [, th] = this._label.get_preferred_height(-1);
        this._label.set_position(...tipAt(bx, by, bw, bh, tw, th,
            global.stage.width, global.stage.height));
        Main.layoutManager.uiGroup.set_child_above_sibling(this._label, null);
        this._label.opacity = 0;
        this._label.show();
        this._label.ease({opacity: 255, duration: 120, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
    }

    hide() {
        if (this._timer)
            GLib.source_remove(this._timer);
        this._timer = 0;
        this._label.remove_all_transitions();
        this._label.hide();
    }

    destroy() {
        this.hide();
        this._label.destroy();
    }
}
