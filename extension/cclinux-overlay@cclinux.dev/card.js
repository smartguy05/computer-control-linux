// Review cards: "about to send — runs in 3 s" with Cancel / Run now, plain
// Allow? cards for confirm = "every", and (v3) cards with the app's own buttons:
// background approvals and hand-offs, which stay until answered.

import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';

/** Keys styled as the main action / as a stop. */
const PRIMARY = new Set(['run', 'approve', 'show']);
const DANGER = new Set(['stop', 'cancel']);

/** "key=Label" → [label, key, class]; a bare "key" is its own label. */
export function parseButtons(buttons) {
    return buttons.map(b => {
        const i = b.indexOf('=');
        const [key, label] = i < 0 ? [b, b] : [b.slice(0, i), b.slice(i + 1)];
        const cls = PRIMARY.has(key) ? 'cclinux-primary' : DANGER.has(key) ? 'cclinux-danger' : '';
        return [label, key, cls];
    });
}

export class Card {
    /**
     * @param {object} opts
     * @param {number} opts.id
     * @param {string} opts.title   what the step does ("Click at 40%, 60%")
     * @param {string} opts.detail  why it is paused ("Send the email")
     * @param {number} opts.seconds countdown before it runs; 0 = wait for an answer
     * @param {Function} opts.onDecide (decision: 'run'|'skip'|'stop' or a button key) => void
     * @param {string[]} [opts.buttons] "key=Label" entries; replaces the default
     *   buttons, and makes the card sticky (kept when other work finishes)
     */
    constructor({id, title, detail, seconds, onDecide, buttons = null}) {
        this.id = id;
        this.sticky = !!buttons;
        this._onDecide = onDecide;
        this._done = false;
        this.actor = new St.BoxLayout({vertical: true, style_class: 'cclinux-card'});

        const heading = new St.Label({
            style_class: 'cclinux-card-title',
            text: detail || title,
        });
        heading.clutter_text.line_wrap = true;
        this.actor.add_child(heading);
        if (detail && title) {
            this.actor.add_child(new St.Label({style_class: 'cclinux-card-detail', text: title}));
        }

        if (seconds > 0) {
            const track = new St.Widget({style_class: 'cclinux-progress', x_expand: true});
            this._fill = new St.Widget({style_class: 'cclinux-progress-fill'});
            track.add_child(this._fill);
            this.actor.add_child(track);
            track.connect('notify::width', () => {
                if (!this._started) {
                    this._started = true;
                    this._fill.width = track.width;
                    this._fill.ease({
                        width: 0, duration: seconds * 1000,
                        mode: Clutter.AnimationMode.LINEAR,
                    });
                }
            });
            this._timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, seconds * 1000, () => {
                this._timer = 0;
                this.decide('run');
                return GLib.SOURCE_REMOVE;
            });
        }

        const row = new St.BoxLayout({style_class: 'cclinux-card-buttons'});
        const defaults = seconds > 0
            ? [['Cancel', 'skip', ''], ['Stop', 'stop', 'cclinux-danger'], ['Run now', 'run', 'cclinux-primary']]
            : [['Skip', 'skip', ''], ['Stop', 'stop', 'cclinux-danger'], ['Allow', 'run', 'cclinux-primary']];
        const list = buttons ? parseButtons(buttons) : defaults;
        if (buttons)
            this.actor.add_style_class_name('cclinux-card-info');
        for (const [label, decision, cls] of list) {
            const b = new St.Button({label, style_class: `cclinux-card-button ${cls}`, can_focus: true});
            b.connect('clicked', () => this.decide(decision));
            row.add_child(b);
        }
        this.actor.add_child(row);
    }

    decide(decision) {
        if (this._done)
            return;
        // Peeking at the back desk keeps the card: the answer is still to come.
        if (decision === 'peek') {
            this._onDecide(decision);
            return;
        }
        this._done = true;
        this._clearTimer();
        this._onDecide(decision);
    }

    _clearTimer() {
        if (this._timer) {
            GLib.source_remove(this._timer);
            this._timer = 0;
        }
    }

    destroy() {
        this._done = true;
        this._clearTimer();
        this.actor.destroy();
    }
}
