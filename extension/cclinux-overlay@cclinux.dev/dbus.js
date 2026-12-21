// D-Bus service the cclinux app talks to (see crates/desktop/src/shell/overlay.rs).

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';

// Contract: while the app runs it owns `dev.cclinux.Assistant`; when that name
// goes, the extension clears the pill, cards, images and drawings (extension.js).
export const BUS_NAME = 'dev.cclinux.Overlay';
export const OBJECT_PATH = '/dev/cclinux/Overlay';
export const VERSION = 6;

const XML = `
<node>
  <interface name="dev.cclinux.Overlay1">
    <property name="Version" type="u" access="read"/>
    <method name="SetState"><arg type="s" name="state" direction="in"/></method>
    <method name="Caption">
      <arg type="s" name="role" direction="in"/><arg type="s" name="text" direction="in"/>
    </method>
    <method name="Highlight">
      <arg type="d" name="x" direction="in"/><arg type="d" name="y" direction="in"/>
      <arg type="d" name="w" direction="in"/><arg type="d" name="h" direction="in"/>
      <arg type="s" name="label" direction="in"/>
    </method>
    <method name="Pointer">
      <arg type="d" name="x" direction="in"/><arg type="d" name="y" direction="in"/>
    </method>
    <method name="ClearAnnotations"/>
    <method name="Review">
      <arg type="t" name="id" direction="in"/><arg type="s" name="title" direction="in"/>
      <arg type="s" name="detail" direction="in"/><arg type="u" name="seconds" direction="in"/>
    </method>
    <method name="Ask">
      <arg type="t" name="id" direction="in"/><arg type="s" name="title" direction="in"/>
      <arg type="s" name="detail" direction="in"/>
    </method>
    <method name="Dismiss"><arg type="t" name="id" direction="in"/></method>
    <method name="ShowEntry"/>
    <method name="Repaint"/>
    <method name="ActivateApp">
      <arg type="s" name="desktop_id" direction="in"/><arg type="b" name="raised" direction="out"/>
    </method>
    <method name="FocusNext"><arg type="u" name="ms" direction="in"/></method>
    <method name="Card">
      <arg type="t" name="id" direction="in"/><arg type="s" name="title" direction="in"/>
      <arg type="s" name="detail" direction="in"/><arg type="as" name="buttons" direction="in"/>
    </method>
    <method name="SetBackground">
      <arg type="u" name="count" direction="in"/><arg type="s" name="text" direction="in"/>
    </method>
    <method name="Annotate"><arg type="s" name="shapes_json" direction="in"/></method>
    <method name="ShowImage">
      <arg type="t" name="id" direction="in"/><arg type="s" name="path" direction="in"/>
      <arg type="s" name="title" direction="in"/>
    </method>
    <method name="Windows"><arg type="s" name="windows_json" direction="out"/></method>
    <method name="SetPrivacy"><arg type="s" name="apps_json" direction="in"/></method>
    <method name="PasteBegin"><arg type="s" name="text" direction="in"/></method>
    <method name="PasteEnd"/>
    <signal name="Stop"/>
    <signal name="Talk"/>
    <signal name="Decided"><arg type="t" name="id"/><arg type="s" name="decision"/></signal>
    <signal name="TextSubmitted"><arg type="s" name="text"/></signal>
    <signal name="OpenHistory"/>
    <signal name="CardResult"><arg type="t" name="id"/><arg type="s" name="button"/></signal>
    <signal name="BackgroundClicked"/>
    <signal name="PrivacyChanged">
      <arg type="s" name="app"/><arg type="s" name="action"/><arg type="u" name="seconds"/>
    </signal>
  </interface>
</node>`;

/** Exports `handler` (an object with the method names above) on the session bus. */
export class OverlayService {
    constructor(handler) {
        this._handler = handler;
        this._impl = Gio.DBusExportedObject.wrapJSObject(XML, this);
        this._impl.export(Gio.DBus.session, OBJECT_PATH);
        this._nameId = Gio.bus_own_name_on_connection(
            Gio.DBus.session, BUS_NAME, Gio.BusNameOwnerFlags.REPLACE, null, null);
    }

    get Version() { return VERSION; }
    SetState(s) { this._handler.setState(s); }
    Caption(role, text) { this._handler.caption(role, text); }
    Highlight(x, y, w, h, label) { this._handler.highlight(x, y, w, h, label); }
    Pointer(x, y) { this._handler.pointer(x, y); }
    ClearAnnotations() { this._handler.clearAnnotations(); }
    Review(id, title, detail, seconds) { this._handler.review(id, title, detail, seconds); }
    Ask(id, title, detail) { this._handler.ask(id, title, detail); }
    Dismiss(id) { this._handler.dismiss(id); }
    ShowEntry() { this._handler.showEntry(); }
    Repaint() { this._handler.repaint(); }
    ActivateApp(id) { return this._handler.activateApp(id); }
    FocusNext(ms) { this._handler.focusNext(ms); }
    Card(id, title, detail, buttons) { this._handler.card(id, title, detail, buttons); }
    SetBackground(count, text) { this._handler.setBackground(count, text); }
    Annotate(shapes) { this._handler.annotate(shapes); }
    ShowImage(id, path, title) { this._handler.showImage(id, path, title); }
    Windows() { return this._handler.windows(); }
    SetPrivacy(apps) { this._handler.setPrivacy(apps); }
    // Answered once the clipboard holds the text, so the app's paste key finds it.
    PasteBeginAsync([text], invocation) {
        this._handler.pasteBegin(text).then(
            () => invocation.return_value(null),
            e => invocation.return_dbus_error('dev.cclinux.Overlay1.Error', `${e}`));
    }
    PasteEnd() { this._handler.pasteEnd(); }

    emit(name, signature = null, args = null) {
        const params = signature ? new GLib.Variant(signature, args) : null;
        this._impl.emit_signal(name, params);
    }

    destroy() {
        if (this._nameId) {
            Gio.bus_unown_name(this._nameId);
            this._nameId = 0;
        }
        this._impl?.unexport();
        this._impl = null;
    }
}
