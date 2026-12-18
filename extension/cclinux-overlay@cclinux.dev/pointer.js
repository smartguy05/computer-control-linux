// The pill and the pointer: dragging it (only while the button is held), and
// noticing a click somewhere else so that what is open on it can close.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';

import {outside} from './geometry.js';

/** The pointer must travel this far with the button down before the pill moves,
 * so a click on the caption still opens the text box. */
const DRAG_THRESHOLD = 6;
const BUTTONS = Clutter.ModifierType.BUTTON1_MASK | Clutter.ModifierType.BUTTON2_MASK |
    Clutter.ModifierType.BUTTON3_MASK;
/** How often the pointer is looked at while something is open. */
const WATCH_MS = 60;

/**
 * Drag `actor` by anything on it that has no click of its own (`fixed`: actors
 * whose insides never start a drag, besides buttons and text boxes).
 * `onMove(left, top)` gets where its top left corner should go, `onDone()` runs
 * after a real drag.
 */
export class Drag {
    constructor({actor, fixed = [], canStart = () => true, onMove, onDone}) {
        Object.assign(this, {_actor: actor, _fixed: fixed, _canStart: canStart, _onMove: onMove, _onDone: onDone});
        this._drag = null;
        this._grab = null;
        /** The last press ended as a drag, so its release is not a click. */
        this.dragged = false;
        actor.connect('button-press-event', (_a, event) => this._press(event));
        actor.connect('motion-event', (_a, event) => this._motion(event));
        // Captured, because a button or the caption keeps its release to itself:
        // the drag would otherwise go on with no button held.
        actor.connect('captured-event', (_a, event) => {
            if (event.type() === Clutter.EventType.BUTTON_RELEASE)
                this.end();
            return Clutter.EVENT_PROPAGATE;
        });
    }

    get active() {
        return !!this._drag;
    }

    _handle(event) {
        for (let a = global.stage.get_event_actor(event); a && a !== this._actor; a = a.get_parent()) {
            if (a instanceof St.Button || a instanceof St.Entry || this._fixed.includes(a))
                return false;
        }
        return true;
    }

    _press(event) {
        this.dragged = false;
        if (event.get_button() !== 1 || this._drag || !this._canStart() || !this._handle(event))
            return Clutter.EVENT_PROPAGATE;
        const [x, y] = event.get_coords();
        this._drag = {x, y, dx: x - this._actor.x, dy: y - this._actor.y};
        this._grab = global.stage.grab(this._actor);
        return Clutter.EVENT_PROPAGATE;
    }

    _motion(event) {
        if (!this._drag)
            return Clutter.EVENT_PROPAGATE;
        // The release was missed: never follow a pointer with no button held.
        if (!(event.get_state() & Clutter.ModifierType.BUTTON1_MASK)) {
            this.end();
            return Clutter.EVENT_PROPAGATE;
        }
        const [x, y] = event.get_coords();
        if (!this.dragged && Math.hypot(x - this._drag.x, y - this._drag.y) < DRAG_THRESHOLD)
            return Clutter.EVENT_PROPAGATE;
        this.dragged = true;
        this._onMove(x - this._drag.dx, y - this._drag.dy);
        return Clutter.EVENT_STOP;
    }

    end() {
        if (!this._drag)
            return;
        this._drag = null;
        this._grab?.dismiss();
        this._grab = null;
        if (this.dragged)
            this._onDone();
    }
}

/**
 * Calls `onOutside()` once when a mouse button goes down away from `actor`.
 * The shell is not told about clicks on windows, so the pointer is looked at
 * while this runs; the click itself still goes where it was aimed.
 */
export class OutsideClick {
    constructor(actor, onOutside) {
        this._actor = actor;
        this._onOutside = onOutside;
        this._id = 0;
    }

    start() {
        if (this._id)
            return;
        this._id = GLib.timeout_add(GLib.PRIORITY_DEFAULT, WATCH_MS, () => {
            const [x, y, mods] = global.get_pointer();
            if (!(mods & BUTTONS))
                return GLib.SOURCE_CONTINUE;
            const [bx, by] = this._actor.get_transformed_position();
            const [bw, bh] = this._actor.get_transformed_size();
            if (!outside(x, y, bx, by, bw, bh))
                return GLib.SOURCE_CONTINUE;
            this._id = 0;
            this._onOutside();
            return GLib.SOURCE_REMOVE;
        });
    }

    stop() {
        if (this._id)
            GLib.source_remove(this._id);
        this._id = 0;
    }
}
