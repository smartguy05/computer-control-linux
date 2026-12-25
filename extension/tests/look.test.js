// Run with: gjs -m extension/tests/look.test.js (scripts/dev-check.sh does).

import GLib from 'gi://GLib';
import {dotLook, needsAnswer} from '../cclinux-overlay@cclinux.dev/look.js';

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

// Resting with a background task: its own look, a gentle breathe, and the work
// in words, counted as the panel's status line says it
// (cc-assistant's overlay::background_status).
for (const rest of ['idle', 'armed']) {
    for (const [count, label] of [
        [1, 'Working on 1 task in the background'],
        [2, 'Working on 2 tasks in the background'],
        [12, 'Working on 12 tasks in the background'],
    ]) {
        same(`${rest} + ${count} in the background`, dotLook(rest, count),
            {style: 'cclinux-background', pulse: 'breathe', label});
    }
    // The owner, 2026-12-23: no "Listening for your wake word" while it works.
    ok(`${rest} + background names the work, not the wake word`,
        !/wake word|listening/i.test(dotLook(rest, 1).label), dotLook(rest, 1).label);
}
// One waits for his answer: the caption says so, as the panel does, and never
// that it is being worked on. Known from the chip's words (background_words).
for (const [count, words] of [[1, '1 background task needs you'], [2, '2 background tasks: one needs you']]) {
    ok(`"${words}" waits`, needsAnswer(words));
    for (const rest of ['idle', 'armed']) {
        same(`${rest}, ${words}`, dotLook(rest, count, needsAnswer(words)),
            {style: 'cclinux-background', pulse: 'breathe', label: 'A background task needs your answer'});
    }
    same('his own turn still wins', dotLook('listening', count, true), dotLook('listening', 0));
}
for (const words of ['1 background task', '2 background tasks', '', undefined])
    ok(`"${words}" does not wait`, !needsAnswer(words));
same('none left, none waits', dotLook('armed', 0, true), dotLook('armed', 0));
// Once the last task ends, the wake word is back.
same('armed after the work', dotLook('armed', 0).label, 'Listening for your wake word');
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
