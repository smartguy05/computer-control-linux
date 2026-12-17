// The floating status pill: state dot, live caption, text box, mic and stop.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const STATES = ['idle', 'armed', 'listening', 'thinking', 'speaking', 'acting', 'live'];
const PULSING = new Set(['listening', 'thinking', 'acting', 'live']);
const LABELS = {
    armed: 'Listening for your wake word',
    listening: 'Listening…',
    thinking: 'Working…',
    speaking: '',
    acting: 'Working on your screen…',
    live: 'Live conversation',
};
/** Captions fade this long after the last update when nothing is happening. */
const CAPTION_MS = 9000;
/** Longer replies are cut; the full text is in the history window. */
const MAX_CAPTION = 260;

export class Pill {
    constructor({onStop, onTalk, onSubmit, onHistory, onBackground}) {
        this.state = 'idle';
        this._background = 0;
        this._callbacks = {onStop, onTalk, onSubmit, onHistory, onBackground};

        this.actor = new St.BoxLayout({
            style_class: 'cclinux-pill',
            vertical: true,
            reactive: true,
            visible: false,
        });
        const row = new St.BoxLayout({style_class: 'cclinux-pill-row'});
        this.actor.add_child(row);

        this._dot = new St.Widget({style_class: 'cclinux-dot', y_align: Clutter.ActorAlign.CENTER});
        row.add_child(this._dot);

        this._caption = new St.Label({
            style_class: 'cclinux-caption',
            y_align: Clutter.ActorAlign.CENTER,
            x_expand: true,
            reactive: true,
        });
        this._caption.clutter_text.line_wrap = true;
        this._caption.connect('button-release-event', () => {
            this.showEntry();
            return Clutter.EVENT_STOP;
        });
        row.add_child(this._caption);

        // "1 background task": a task on the hidden desk. Click to peek at it.
        this._chip = new St.Button({
            style_class: 'cclinux-chip',
            label: '',
            visible: false,
            can_focus: true,
            y_align: Clutter.ActorAlign.CENTER,
        });
        this._chip.connect('clicked', () => this._callbacks.onBackground());
        row.add_child(this._chip);

        this._mic = this._button('audio-input-microphone-symbolic', 'Talk', () => this._callbacks.onTalk());
        this._history = this._button('view-list-symbolic', 'History', () => this._callbacks.onHistory());
        this._stop = this._button('media-playback-stop-symbolic', 'Stop (Esc Esc)', () => this._callbacks.onStop());
        this._stop.add_style_class_name('cclinux-stop');
        row.add_child(this._mic);
        row.add_child(this._history);
        row.add_child(this._stop);

        this._entry = new St.Entry({
            style_class: 'cclinux-entry',
            hint_text: 'Ask or tell me what to do…',
            can_focus: true,
            visible: false,
        });
        this._entry.clutter_text.connect('activate', () => {
            const text = this._entry.get_text().trim();
            this.hideEntry();
            if (text)
                this._callbacks.onSubmit(text);
        });
        this._entry.clutter_text.connect('key-press-event', (_a, event) => {
            if (event.get_key_symbol() === Clutter.KEY_Escape) {
                this.hideEntry();
                return Clutter.EVENT_STOP;
            }
            return Clutter.EVENT_PROPAGATE;
        });
        this.actor.add_child(this._entry);

        /** Extra content (review cards) shown under the row. */
        this.cards = new St.BoxLayout({vertical: true, style_class: 'cclinux-cards'});
        this.actor.add_child(this.cards);

        Main.layoutManager.addTopChrome(this.actor);
        this._monitorsId = Main.layoutManager.connect('monitors-changed', () => this._place());
        this.actor.connect('notify::width', () => this._place());
        this._place();
    }

    _button(icon, tip, cb) {
        const b = new St.Button({
            style_class: 'cclinux-button',
            child: new St.Icon({icon_name: icon, icon_size: 16}),
            accessible_name: tip,
            can_focus: true,
            y_align: Clutter.ActorAlign.CENTER,
        });
        b.connect('clicked', cb);
        return b;
    }

    _place() {
        const m = Main.layoutManager.primaryMonitor;
        if (!m)
            return;
        const top = Main.panel?.visible ? Main.panel.height : 0;
        const [, natural] = this.actor.get_preferred_width(-1);
        const w = this.actor.width || natural;
        this.actor.set_position(Math.round(m.x + (m.width - w) / 2), m.y + top + 10);
    }

    setState(state) {
        if (!STATES.includes(state))
            state = 'idle';
        for (const s of STATES)
            this._dot.remove_style_class_name(`cclinux-${s}`);
        this._dot.add_style_class_name(`cclinux-${state}`);
        this.state = state;
        this._dot.remove_all_transitions();
        this._dot.opacity = 255;
        if (PULSING.has(state)) {
            this._dot.ease({
                opacity: 80,
                duration: 650,
                mode: Clutter.AnimationMode.EASE_IN_OUT_SINE,
                repeatCount: -1,
                autoReverse: true,
            });
        }
        if (!this._captionText || this._captionRole === 'state')
            this._setCaption('state', LABELS[state] ?? '');
        this._stop.visible = !['idle', 'armed'].includes(state);
        this._mic.visible = ['idle', 'armed'].includes(state);
        this._refresh();
    }

    caption(role, text) {
        this._setCaption(role, text);
        this._refresh();
    }

    _setCaption(role, text) {
        this._captionRole = role;
        this._captionText = text;
        const shown = text.length > MAX_CAPTION ? `${text.slice(0, MAX_CAPTION - 1)}…` : text;
        this._caption.text = role === 'user' && shown ? `“${shown}”` : shown;
        for (const r of ['user', 'assistant', 'status', 'notice', 'state'])
            this._caption.remove_style_class_name(`cclinux-caption-${r}`);
        this._caption.add_style_class_name(`cclinux-caption-${role}`);
        if (this._fadeId)
            GLib.source_remove(this._fadeId);
        this._fadeId = 0;
        if (text && role !== 'state') {
            this._fadeId = GLib.timeout_add(GLib.PRIORITY_DEFAULT, CAPTION_MS, () => {
                this._fadeId = 0;
                if (['idle', 'armed', 'speaking'].includes(this.state)) {
                    this._setCaption('state', LABELS[this.state] ?? '');
                    this._refresh();
                }
                return GLib.SOURCE_REMOVE;
            });
        }
    }

    _refresh() {
        const busy = !['idle'].includes(this.state);
        const show = busy || !!this._captionText || this._entry.visible ||
            this.cards.get_n_children() > 0 || this._background > 0;
        // Armed with nothing to say: shrink to a quiet dot.
        const compact = this.state === 'armed' && !this._entry.visible &&
            this.cards.get_n_children() === 0 && this._captionRole === 'state' &&
            this._background === 0;
        this._caption.visible = !compact && !!this._caption.text;
        if (compact)
            this.actor.add_style_class_name('cclinux-compact');
        else
            this.actor.remove_style_class_name('cclinux-compact');
        if (show && !this.actor.visible) {
            this.actor.opacity = 0;
            this.actor.show();
            this.actor.ease({opacity: 255, duration: 160, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        } else if (!show && this.actor.visible) {
            this.actor.ease({
                opacity: 0, duration: 200, mode: Clutter.AnimationMode.EASE_OUT_QUAD,
                onComplete: () => this.actor.hide(),
            });
        }
        this._place();
    }

    refresh() {
        this._refresh();
    }

    setBackground(count, text) {
        this._background = count;
        this._chip.label = text || (count === 1 ? '1 background task' : `${count} background tasks`);
        this._chip.visible = count > 0;
        this._refresh();
    }

    get entryVisible() {
        return this._entry.visible;
    }

    showEntry() {
        this._entry.show();
        this._entry.set_text('');
        this._refresh();
        if (!this._grab)
            this._grab = Main.pushModal(this.actor);
        this._entry.grab_key_focus();
    }

    hideEntry() {
        this._entry.hide();
        if (this._grab) {
            Main.popModal(this._grab);
            this._grab = null;
        }
        this._refresh();
    }

    destroy() {
        this.hideEntry();
        if (this._fadeId)
            GLib.source_remove(this._fadeId);
        Main.layoutManager.disconnect(this._monitorsId);
        Main.layoutManager.removeChrome(this.actor);
        this.actor.destroy();
    }
}
