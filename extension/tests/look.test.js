// Run with: gjs -m extension/tests/look.test.js (scripts/dev-check.sh does).

import GLib from 'gi://GLib';
import {dotLook} from '../cclinux-overlay@cclinux.dev/look.js';

let failed = 0;
function same(name, got, want) {
    if (JSON.stringify(got) === JSON.stringify(want))
        return;
    failed += 1;
    printerr(`FAIL ${name}: got ${JSON.stringify(got)}, want ${JSON.stringify(want)}`);
}
function ok(name, cond, detail = '') {
    if (cond)
        return;
    failed += 1;
    printerr(`FAIL ${name} ${detail}`);
}

// Without background work the dot is the foreground's, as before.
same('armed', dotLook('armed', 0),
    {style: 'cclinux-armed', pulse: 'none', label: 'Listening for your wake word'});
same('idle', dotLook('idle', 0), {style: 'cclinux-idle', pulse: 'none', label: ''});
same('unknown is idle', dotLook('bogus', 0), dotLook('idle', 0));
same('thinking pulses', dotLook('thinking', 0).pulse, 'busy');

// Resting with a background task: its own look, a gentle breathe, said in words.
for (const rest of ['idle', 'armed']) {
    const look = dotLook(rest, 1);
    same(`${rest} + background style`, look.style, 'cclinux-background');
    same(`${rest} + background pulse`, look.pulse, 'breathe');
    ok(`${rest} + background label`, look.label.includes('background'), look.label);
}
ok('armed + background still says it listens',
    dotLook('armed', 2).label.includes('wake word'), dotLook('armed', 2).label);
// The foreground's own work and listening always win.
for (const busy of ['followup', 'listening', 'thinking', 'speaking', 'acting', 'live'])
    same(`${busy} wins`, dotLook(busy, 1), dotLook(busy, 0));

// The stylesheet has the look: its own colour (not speaking's green, not
// armed's grey) and a ring, so it is told apart without colour.
const [, bytes] = GLib.file_get_contents(
    GLib.build_filenamev([GLib.get_current_dir(), 'extension', 'cclinux-overlay@cclinux.dev', 'stylesheet.css']));
const css = new TextDecoder().decode(bytes);
function rule(cls) {
    const m = css.match(new RegExp(`\\.cclinux-dot\\.${cls}\\s*\\{([^}]*)\\}`));
    return m ? m[1] : '';
}
function colour(cls) {
    const m = rule(cls).match(/background-color:\s*([^;]+);/);
    return m ? m[1].trim() : null;
}
const bg = colour('cclinux-background');
ok('background colour', bg !== null, 'no .cclinux-dot.cclinux-background rule');
for (const other of ['cclinux-speaking', 'cclinux-armed', 'cclinux-idle', 'cclinux-followup'])
    ok(`background differs from ${other}`, bg !== colour(other), `${bg}`);
ok('background has a ring', /border/.test(rule('cclinux-background')), rule('cclinux-background'));

if (failed)
    imports.system.exit(1);
print('look: ok');
