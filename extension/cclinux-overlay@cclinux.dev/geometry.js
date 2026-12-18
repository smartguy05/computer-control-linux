// Where things go, in stage pixels. No shell imports, so `gjs -m` can test it
// (extension/tests/geometry.test.js).

/** Top left corner for a pill `w`×`h` anchored at (cx, y), kept on a stage `sw`×`sh`. */
export function placeAt(cx, y, w, h, sw, sh) {
    return [
        Math.round(Math.max(0, Math.min(cx - w / 2, sw - w))),
        Math.round(Math.max(0, Math.min(y, sh - h))),
    ];
}

/** Whether (x, y) is outside the box at (bx, by) of `bw`×`bh`. */
export function outside(x, y, bx, by, bw, bh) {
    return x < bx || y < by || x >= bx + bw || y >= by + bh;
}

/** Top left corner for a tip `tw`×`th` centred under the box at (bx, by) of
 * `bw`×`bh`, `gap` away; above it when there is no room below. Kept on the stage. */
export function tipAt(bx, by, bw, bh, tw, th, sw, sh, gap = 6) {
    const x = Math.max(0, Math.min(bx + (bw - tw) / 2, sw - tw));
    const below = by + bh + gap;
    const y = below + th <= sh ? below : Math.max(0, by - gap - th);
    return [Math.round(x), Math.round(y)];
}
