// The clipboard, for the app's paste of long or multi-line text (v6). Only the
// shell can set the clipboard reliably on Wayland. What was on the clipboard is
// saved here and put back after the paste; none of it is sent to the app.

import GLib from 'gi://GLib';
import St from 'gi://St';

const CLIPBOARD = St.ClipboardType.CLIPBOARD;
/** Put the old content back by itself if the app never calls PasteEnd. */
const RESTORE_AFTER_MS = 5000;
/** Larger clipboard content (a huge image) is not saved, so not restored. */
const MAX_SAVED_BYTES = 64 * 1024 * 1024;
/** Mimetypes that describe the selection rather than hold content. */
const NOT_CONTENT = new Set(['TARGETS', 'MULTIPLE', 'SAVE_TARGETS', 'TIMESTAMP']);

function isText(mime) {
    return mime.startsWith('text/plain') || mime === 'UTF8_STRING' || mime === 'STRING' ||
        mime === 'TEXT';
}

export class PasteClipboard {
    constructor() {
        this._saved = null;
        this._timer = 0;
    }

    /** What is on the clipboard now: `{text}`, `{mime, bytes}` or null. */
    _read() {
        const clip = St.Clipboard.get_default();
        const mimes = (clip.get_mimetypes(CLIPBOARD) ?? []).filter(m => !NOT_CONTENT.has(m));
        if (mimes.length === 0)
            return Promise.resolve(null);
        if (mimes.some(isText)) {
            return new Promise(resolve =>
                clip.get_text(CLIPBOARD, (_c, text) => resolve(text === null ? null : {text})));
        }
        const mime = mimes[0];
        // Copy the data inside the callback: the GLib.Bytes handed to it is not
        // ours to keep, and restoring from it later made the shell allocate
        // without bound (2026-12-18, headless test).
        return new Promise(resolve =>
            clip.get_content(CLIPBOARD, mime, (_c, bytes) => {
                const data = bytes ? Uint8Array.from(bytes.toArray()) : null;
                resolve(data && data.length > 0 && data.length <= MAX_SAVED_BYTES
                    ? {mime, data} : null);
            }));
    }

    /** Save the clipboard, then put `text` on it. */
    async begin(text) {
        // A paste still waiting to be restored keeps the user's content, not ours.
        if (this._saved === null)
            this._saved = {content: await this._read()};
        St.Clipboard.get_default().set_text(CLIPBOARD, text);
        this._clearTimer();
        this._timer = GLib.timeout_add(GLib.PRIORITY_DEFAULT, RESTORE_AFTER_MS, () => {
            this._timer = 0;
            this.end();
            return GLib.SOURCE_REMOVE;
        });
    }

    /** Put back what `begin` saved. An empty clipboard is left with the text. */
    end() {
        this._clearTimer();
        const saved = this._saved;
        this._saved = null;
        const content = saved?.content;
        if (!content)
            return;
        const clip = St.Clipboard.get_default();
        if ('text' in content)
            clip.set_text(CLIPBOARD, content.text);
        else
            clip.set_content(CLIPBOARD, content.mime, new GLib.Bytes(content.data));
    }

    _clearTimer() {
        if (this._timer) {
            GLib.source_remove(this._timer);
            this._timer = 0;
        }
    }

    destroy() {
        this.end();
    }
}
