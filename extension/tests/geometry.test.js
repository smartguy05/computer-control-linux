// Run with: gjs -m extension/tests/geometry.test.js (scripts/dev-check.sh does).

import {outside, placeAt, tipAt} from '../cclinux-overlay@cclinux.dev/geometry.js';

let failed = 0;
function same(name, got, want) {
    if (JSON.stringify(got) === JSON.stringify(want))
        return;
    failed += 1;
    printerr(`FAIL ${name}: got ${JSON.stringify(got)}, want ${JSON.stringify(want)}`);
}

// The pill is anchored by the middle of its top edge and stays on the stage.
same('placeAt centred', placeAt(500, 40, 200, 30, 1920, 1080), [400, 40]);
same('placeAt left edge', placeAt(10, -5, 200, 30, 1920, 1080), [0, 0]);
same('placeAt bottom right', placeAt(1900, 1075, 200, 30, 1920, 1080), [1720, 1050]);

// A click on the pill is not a click somewhere else; its far edges are outside.
same('inside', outside(150, 20, 100, 10, 200, 30), false);
same('top left corner is inside', outside(100, 10, 100, 10, 200, 30), false);
same('left of it', outside(99, 20, 100, 10, 200, 30), true);
same('right edge', outside(300, 20, 100, 10, 200, 30), true);
same('below it', outside(150, 40, 100, 10, 200, 30), true);
same('above it', outside(150, 9, 100, 10, 200, 30), true);

// A tip sits centred under its button, above it at the bottom of the screen,
// and never off the stage.
same('tip below', tipAt(100, 10, 30, 30, 80, 20, 1920, 1080), [75, 46]);
same('tip above', tipAt(100, 1050, 30, 30, 80, 20, 1920, 1080), [75, 1024]);
same('tip at the left edge', tipAt(0, 10, 30, 30, 80, 20, 1920, 1080), [0, 46]);
same('tip at the right edge', tipAt(1900, 10, 20, 30, 80, 20, 1920, 1080), [1840, 46]);

if (failed)
    imports.system.exit(1);
print('geometry: ok');
