// Hidden ("sensitive") apps: the window list the app blurs by, and the pill's menu
// for marking apps and showing one for a while.

import Clutter from 'gi://Clutter';
import Shell from 'gi://Shell';
import St from 'gi://St';

/** A window's app as `[id, name]`. Apps without a desktop file get their WM class. */
function appOf(tracker, win) {
    const app = tracker.get_window_app(win);
    let id = app?.get_id() ?? '';
    if (!id || id.startsWith('window:'))
        id = win.get_gtk_application_id() || win.get_wm_class() || '';
    return [id, app?.get_name() ?? win.get_wm_class() ?? ''];
}

/**
 * Every window shown on the active workspace, top-most first (menus and popups
 * too), in logical desktop pixels: `{app, name, x, y, w, h, focused}`.
 */
export function listWindows() {
    const tracker = Shell.WindowTracker.get_default();
    const workspace = global.workspace_manager.get_active_workspace();
    const focus = global.display.focus_window;
    const out = [];
    const actors = global.get_window_actors();
    for (let i = actors.length - 1; i >= 0; i--) {
        const win = actors[i].meta_window;
        if (!win || !actors[i].visible || !win.showing_on_its_workspace())
            continue;
        if (!win.is_on_all_workspaces() && !win.located_on_workspace(workspace))
            continue;
        const r = win.get_frame_rect();
        if (r.width <= 0 || r.height <= 0)
            continue;
        const [app, name] = appOf(tracker, win);
        out.push({app, name, x: r.x, y: r.y, w: r.width, h: r.height, focused: win === focus});
    }
    return out;
}

/** Running apps as `{app, name}`, by name. */
function runningApps() {
    return Shell.AppSystem.get_default().get_running()
        .map(a => ({app: a.get_id(), name: a.get_name()}))
        .filter(a => a.app && !a.app.startsWith('window:'))
        .sort((a, b) => a.name.localeCompare(b.name));
}

/** IDs are compared the way the app does: lower case, without `.desktop`. */
export function normalize(id) {
    return id.trim().toLowerCase().replace(/\.desktop$/, '');
}

function clock(seconds) {
    const m = Math.floor(seconds / 60);
    const s = seconds % 60;
    return `${m}:${s < 10 ? '0' : ''}${s}`;
}

/** Choices for showing a hidden app: label and seconds (0 = until hidden again). */
const ALLOW = [['5 min', 300], ['30 min', 1800], ['Until I hide it', 0]];

/**
 * The menu under the pill's shield button: the running apps and the sensitive
 * ones, each with "hide from the assistant" and, when hidden, ways to show it.
 * `onChange(app, action, seconds)` with action mark | unmark | allow | hide.
 */
export class PrivacyMenu {
    constructor({onChange}) {
        this._onChange = onChange;
        this._apps = [];
        this.actor = new St.BoxLayout({
            style_class: 'cclinux-privacy', vertical: true, visible: false,
        });
    }

    /** Whether any hidden app is shown to the assistant right now. */
    get anyAllowed() {
        return this._apps.some(a => a.allowed);
    }

    /** `apps`: `[{app, name, locked, allowed, seconds}]`, the sensitive apps. */
    setApps(apps) {
        this._apps = apps;
        if (this.actor.visible)
            this._rebuild();
    }

    toggle() {
        this.actor.visible = !this.actor.visible;
        if (this.actor.visible)
            this._rebuild();
    }

    hide() {
        this.actor.visible = false;
    }

    _button(label, style, cb) {
        const b = new St.Button({
            label, style_class: style, can_focus: true, reactive: true,
            y_align: Clutter.ActorAlign.CENTER,
        });
        b.connect('clicked', cb);
        return b;
    }

    _rebuild() {
        this.actor.destroy_all_children();
        this.actor.add_child(new St.Label({
            style_class: 'cclinux-privacy-title', text: 'Hidden from the assistant',
        }));
        const sensitive = new Map(this._apps.map(a => [normalize(a.app), a]));
        const rows = runningApps().map(a => ({...a, state: sensitive.get(normalize(a.app))}));
        const running = new Set(rows.map(r => normalize(r.app)));
        for (const a of this._apps) {
            if (!running.has(normalize(a.app)))
                rows.push({app: a.app, name: a.name || a.app, state: a});
        }
        if (rows.length === 0) {
            this.actor.add_child(new St.Label({
                style_class: 'cclinux-privacy-note', text: 'No apps are open.',
            }));
        }
        for (const row of rows)
            this._addRow(row);
    }

    _addRow({app, name, state}) {
        const line = new St.BoxLayout({style_class: 'cclinux-privacy-row'});
        line.add_child(new St.Label({
            text: name, x_expand: true, y_align: Clutter.ActorAlign.CENTER,
            style_class: state ? 'cclinux-privacy-name-hidden' : 'cclinux-privacy-name',
        }));
        if (!state) {
            line.add_child(this._button('Hide', 'cclinux-privacy-btn',
                () => this._onChange(app, 'mark', 0)));
            this.actor.add_child(line);
            return;
        }
        if (state.allowed) {
            const left = state.seconds > 0 ? `Shown ${clock(state.seconds)}` : 'Shown';
            line.add_child(new St.Label({
                text: left, style_class: 'cclinux-privacy-shown',
                y_align: Clutter.ActorAlign.CENTER,
            }));
            line.add_child(this._button('Hide again', 'cclinux-privacy-btn',
                () => this._onChange(app, 'hide', 0)));
        } else {
            for (const [label, seconds] of ALLOW) {
                line.add_child(this._button(label, 'cclinux-privacy-btn',
                    () => this._onChange(app, 'allow', seconds)));
            }
        }
        if (state.locked) {
            line.add_child(new St.Label({
                text: 'config', style_class: 'cclinux-privacy-note',
                y_align: Clutter.ActorAlign.CENTER,
            }));
        } else {
            line.add_child(this._button('Unhide', 'cclinux-privacy-btn',
                () => this._onChange(app, 'unmark', 0)));
        }
        this.actor.add_child(line);
    }

    destroy() {
        this.actor.destroy();
    }
}
