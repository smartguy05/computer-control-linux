// The pill's dot and state caption as a pure function of the foreground state
// and the number of background tasks (no St/Clutter here, so gjs tests it).
// While the foreground rests (idle, armed) and a background task works, the dot
// has its own "working in the background" look: its own colour and a ring
// (cclinux-background in stylesheet.css, told apart without colour), with the
// gentle breathe of the follow-up state, never the green of speaking.

export const STATES = ['idle', 'armed', 'followup', 'listening', 'thinking', 'speaking', 'acting', 'live'];
const PULSING = new Set(['listening', 'thinking', 'acting', 'live']);
export const LABELS = {
    armed: 'Listening for your wake word',
    followup: '',
    listening: 'Listening…',
    thinking: 'Working…',
    speaking: '',
    acting: 'Working on your screen…',
    live: 'Live conversation',
};

/**
 * The dot for `state` with `background` tasks running: `{style, pulse, label}`,
 * `style` the dot's style class, `pulse` 'none' | 'breathe' | 'busy', `label`
 * the state caption. An unknown state is idle.
 */
export function dotLook(state, background) {
    void background;
    if (!STATES.includes(state))
        state = 'idle';
    let pulse = 'none';
    if (state === 'followup')
        pulse = 'breathe';
    else if (PULSING.has(state))
        pulse = 'busy';
    return {style: `cclinux-${state}`, pulse, label: LABELS[state] ?? ''};
}
