// The overlay's own controls, for the window list the app checks input by: they
// are shell actors, not windows, so nothing else can say where they are. No
// shell imports, so `gjs -m` can test it (extension/tests/own.test.js).

/** The app's ID, as its panel's windows have it (`Policy::with_own_app`). */
export const APP = 'dev.cclinux.Assistant';
/** What an overlay entry is called in the list. */
export const NAME = 'Assistant overlay';

/**
 * The window-list entries for `parts`, top-most first: `{x, y, w, h, visible, focused}`
 * of everything the overlay draws that takes the pointer or the keyboard (the
 * pill with its chip, menu, transcript and text box, cards, image cards), in
 * stage pixels. Not the click-through marks.
 */
export function ownEntries(parts) {
    return parts
        .filter(p => p.visible && p.w > 0 && p.h > 0)
        .map(({x, y, w, h, focused}) => ({app: APP, name: NAME, x, y, w, h, focused}));
}
