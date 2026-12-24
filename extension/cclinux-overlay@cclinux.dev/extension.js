// cclinux overlay: draws the assistant's UI over the desktop (a normal Wayland app
// cannot). Talks to the cclinux app over D-Bus; does nothing when it is not running.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

import {Annotations} from './annotations.js';
import {Card} from './card.js';
import {PasteClipboard} from './clipboard.js';
import {OverlayService} from './dbus.js';
import {ImageCard, MAX_IMAGES} from './image_card.js';
import {ownEntries} from './own.js';
import {Pill} from './pill.js';
import {listWindows} from './privacy.js';

/** Two Escape presses within this window stop the agent. */
const DOUBLE_ESC_MS = 600;
/** Agent states during which Escape is captured for the double-press stop. */
const BUSY = new Set(['thinking', 'acting']);
/** Longest FocusNext window the app may ask for. */
const MAX_FOCUS_MS = 15000;
/** The running app owns this bus name (`crates/desktop/src/shell/presence.rs`). */
const APP_NAME = 'dev.cclinux.Assistant';

export default class CclinuxOverlay extends Extension {
    enable() {
        this._cards = new Map();
        this._images = new Map();
        this._clipboard = new PasteClipboard();
        this._annotations = new Annotations();
        this._pill = new Pill({
            onStop: () => this._service.emit('Stop'),
            onTalk: () => this._service.emit('Talk'),
            onSubmit: text => this._service.emit('TextSubmitted', '(s)', [text]),
            onHistory: () => this._service.emit('OpenHistory'),
            onBackground: () => this._service.emit('BackgroundClicked'),
            onPrivacy: (app, action, seconds) =>
                this._service.emit('PrivacyChanged', '(ssu)', [app, action, seconds]),
        });
        this._service = new OverlayService(this);
        this._escAction = 0;
        this._lastEsc = 0;
        this._accelId = global.display.connect('accelerator-activated', (_d, action) => {
            if (action === this._escAction)
                this._onEscape();
        });
        // An app the user asked for that is already running asks for attention
        // instead of showing its window (GNOME's "… is ready" banner). Within a
        // FocusNext window, bring such windows straight to the front.
        this._focusUntil = 0;
        this._attentionIds = ['window-demands-attention', 'window-marked-urgent'].map(sig =>
            global.display.connect(sig, (_d, win) => this._onAttention(win)));
        // When the app goes, however it ended, clear everything it put up.
        this._appWatch = Gio.bus_watch_name(Gio.BusType.SESSION, APP_NAME,
            Gio.BusNameWatcherFlags.NONE, null, () => this._onAppGone());
    }

    _onAppGone() {
        this._releaseEscape();
        for (const card of this._cards.values())
            card.destroy();
        this._cards.clear();
        for (const image of this._images.values())
            image.destroy();
        this._images.clear();
        this._annotations.clear();
        this._pill.reset();
    }

    disable() {
        Gio.bus_unwatch_name(this._appWatch);
        this._appWatch = 0;
        this._releaseEscape();
        global.display.disconnect(this._accelId);
        for (const id of this._attentionIds)
            global.display.disconnect(id);
        for (const card of this._cards.values())
            card.destroy();
        this._cards.clear();
        for (const image of this._images.values())
            image.destroy();
        this._images.clear();
        this._service.destroy();
        this._pill.destroy();
        this._annotations.destroy();
        this._clipboard.destroy();
        this._service = this._pill = this._annotations = this._clipboard = null;
    }

    // ---- Esc Esc to stop (only while the agent is working) ----

    _grabEscape() {
        if (this._escAction)
            return;
        const action = global.display.grab_accelerator('Escape', Meta.KeyBindingFlags.NONE);
        if (action === Meta.KeyBindingAction.NONE)
            return;
        this._escAction = action;
        Main.wm.allowKeybinding(Meta.external_binding_name_for_action(action), Shell.ActionMode.ALL);
    }

    _releaseEscape() {
        if (!this._escAction)
            return;
        global.display.ungrab_accelerator(this._escAction);
        Main.wm.allowKeybinding(Meta.external_binding_name_for_action(this._escAction), Shell.ActionMode.NONE);
        this._escAction = 0;
    }

    _onEscape() {
        // The text box is open: Esc closes it rather than counting towards a stop.
        if (this._pill.entryVisible) {
            this._pill.hideEntry();
            return;
        }
        if (this._pill.privacyVisible) {
            this._pill.hidePrivacy();
            return;
        }
        if (this._pill.transcriptExpanded) {
            this._pill.collapseTranscript();
            return;
        }
        const now = GLib.get_monotonic_time() / 1000;
        if (now - this._lastEsc < DOUBLE_ESC_MS) {
            this._lastEsc = 0;
            this._service.emit('Stop');
        } else {
            this._lastEsc = now;
            this._pill.caption('status', 'Press Esc again to stop');
        }
    }

    // ---- D-Bus methods (called by dbus.js) ----

    setState(state) {
        this._pill.setState(state);
        if (BUSY.has(state))
            this._grabEscape();
        else
            this._releaseEscape();
    }

    caption(role, text) {
        this._pill.caption(role, text);
    }

    highlight(x, y, w, h, label) {
        this._annotations.highlight(x, y, w, h, label);
    }

    pointer(x, y) {
        this._annotations.pointer(x, y);
    }

    clearAnnotations() {
        this._annotations.clear();
    }

    /** v4: several marks at once; `json` is a list of shapes. */
    annotate(json) {
        let shapes;
        try {
            shapes = JSON.parse(json);
        } catch (e) {
            console.warn(`cclinux: bad shapes: ${e.message}`);
            return;
        }
        if (Array.isArray(shapes))
            this._annotations.annotate(shapes);
    }

    /** v4: a floating picture, kept until the user closes it. */
    showImage(id, path, title) {
        this._closeImage(id);
        while (this._images.size >= MAX_IMAGES)
            this._closeImage(this._images.keys().next().value);
        try {
            this._images.set(id, new ImageCard({
                path, title, index: this._images.size,
                onClose: () => this._closeImage(id),
            }));
        } catch (e) {
            console.warn(`cclinux: ${e.message}`);
        }
    }

    _closeImage(id) {
        this._images.get(id)?.destroy();
        this._images.delete(id);
    }

    review(id, title, detail, seconds) {
        this._addCard(id, title, detail, Math.max(1, seconds));
    }

    /** v3: a card with the app's own buttons ("key=Label"). Answered with
     * CardResult(id, key); it stays until answered or dismissed by id. */
    card(id, title, detail, buttons) {
        this.dismiss(id);
        const card = new Card({
            id, title, detail, seconds: 0, buttons,
            onDecide: key => {
                this._service.emit('CardResult', '(ts)', [id, key]);
                if (key !== 'peek')
                    this.dismiss(id);
            },
        });
        this._cards.set(id, card);
        this._pill.cards.add_child(card.actor);
        this._pill.refresh();
    }

    /** v3: the background-task chip on the pill; count 0 hides it. */
    setBackground(count, text) {
        this._pill.setBackground(count, text);
    }

    ask(id, title, detail) {
        this._addCard(id, title, detail, 0);
    }

    /** Remove a card; id 0 removes all but the sticky ones (foreground work
     * stopped or finished; background cards wait for their answer). */
    dismiss(id) {
        const ids = id === 0
            ? [...this._cards.entries()].filter(([, c]) => !c.sticky).map(([i]) => i)
            : [id];
        for (const i of ids) {
            this._cards.get(i)?.destroy();
            this._cards.delete(i);
        }
        this._pill.refresh();
    }

    showEntry() {
        this._pill.showEntry();
    }

    /** Redraw all monitors so screen-cast streams deliver a frame (the app's
     * silent screenshots need one from every monitor). */
    repaint() {
        global.stage.queue_redraw();
    }

    /** v5: the windows on screen, top-most first, as JSON. The app blurs the ones
     * the user has hidden before a screenshot goes to the model, and refuses the
     * model's input on its own: the pill and the cards come first (own.js). */
    windows() {
        const focus = global.stage.key_focus;
        const parts = [...this._images.values(), this._pill].map(({actor}) => {
            const [x, y] = actor.get_transformed_position();
            const [w, h] = actor.get_transformed_size();
            return {x, y, w, h, visible: actor.visible, focused: !!focus && actor.contains(focus)};
        });
        return JSON.stringify([...ownEntries(parts), ...listWindows()]);
    }

    /** v6: save the clipboard and put `text` on it; the app then presses the paste key. */
    pasteBegin(text) {
        return this._clipboard.begin(text);
    }

    /** v6: put back what `pasteBegin` saved. */
    pasteEnd() {
        this._clipboard.end();
    }

    /** v5: the sensitive apps and what is allowed now, for the pill's menu. */
    setPrivacy(json) {
        let apps;
        try {
            apps = JSON.parse(json);
        } catch (e) {
            console.warn(`cclinux: bad privacy list: ${e.message}`);
            return;
        }
        if (Array.isArray(apps))
            this._pill.setPrivacy(apps);
    }

    /** Bring a running app's window to the front. False if it has no window yet,
     * so the caller launches it normally. */
    activateApp(id) {
        const app = Shell.AppSystem.get_default().lookup_app(id);
        if (!app || app.get_n_windows() === 0)
            return false;
        app.activate();
        return true;
    }

    /** For `ms`, raise windows that ask for attention (the app just opened one). */
    focusNext(ms) {
        const now = GLib.get_monotonic_time() / 1000;
        this._focusUntil = now + Math.min(ms, MAX_FOCUS_MS);
    }

    _onAttention(win) {
        if (!win || GLib.get_monotonic_time() / 1000 > this._focusUntil)
            return;
        Main.activateWindow(win);
    }

    _addCard(id, title, detail, seconds) {
        this.dismiss(id);
        const card = new Card({
            id, title, detail, seconds,
            onDecide: decision => {
                this._service.emit('Decided', '(ts)', [id, decision]);
                this.dismiss(id);
            },
        });
        this._cards.set(id, card);
        this._pill.cards.add_child(card.actor);
        this._pill.refresh();
    }
}
