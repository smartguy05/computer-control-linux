// Run with: gjs -m extension/tests/own.test.js (scripts/dev-check.sh does).
// The app refuses the model's input wherever these entries are.

import Gio from 'gi://Gio';

import {APP, NAME, ownEntries} from '../cclinux-overlay@cclinux.dev/own.js';

let failed = 0;
function check(name, run) {
    let why = null;
    try {
        why = run();
    } catch (e) {
        why = `${e}`;
    }
    if (why === null)
        return;
    failed += 1;
    printerr(`FAIL ${name}: ${why}`);
}
function same(name, get, want) {
    check(name, () => {
        const got = JSON.stringify(get());
        return got === JSON.stringify(want) ? null : `got ${got}, want ${JSON.stringify(want)}`;
    });
}

const at = (x, y, w, h, more = {}) => ({x, y, w, h, visible: true, focused: false, ...more});
const entry = (x, y, w, h, focused = false) => ({app: APP, name: NAME, x, y, w, h, focused});

same('a card over the pill', () => ownEntries([at(700, 80, 400, 160), at(100, 0, 200, 40)]),
    [entry(700, 80, 400, 160), entry(100, 0, 200, 40)]);
same('the open text box has the keyboard', () => ownEntries([at(1, 2, 3, 4, {focused: true})]),
    [entry(1, 2, 3, 4, true)]);
same('what is hidden or empty covers nothing',
    () => ownEntries([at(0, 0, 50, 50, {visible: false}), at(0, 0, 0, 50), at(0, 0, 50, 0)]), []);
same('nothing shown', () => ownEntries([]), []);

// The list the app asks for holds them, first (it is top-most first).
const dir = Gio.File.new_for_uri(import.meta.url).get_parent().get_parent();
const source = dir.resolve_relative_path('cclinux-overlay@cclinux.dev/extension.js');
const text = new TextDecoder().decode(source.load_contents(null)[1]);
check('the window list begins with them', () => {
    const body = /\n {4}windows\(\) \{([\s\S]*?)\n {4}\}/.exec(text)?.[1] ?? '';
    const [own, all] = [body.indexOf('ownEntries('), body.indexOf('listWindows(')];
    return own >= 0 && own < all ? null : `windows() is:${body}`;
});

if (failed)
    imports.system.exit(1);
print('own: ok');
