// The pill's dot and state caption as a pure function of the foreground state
// and the number of background tasks (no St/Clutter here, so gjs tests it).
// While the foreground rests (idle, armed) and a background task works, the dot
// has its own "working in the background" look: its own colour and a ring
// (cclinux-background in stylesheet.css, told apart without colour), with the
// gentle breathe of the follow-up state, never the green of speaking.

export const STATES = ['idle', 'armed', 'followup', 'listening', 'thinking', 'speaking', 'acting', 'live'];
const PULSING = new Set(['listening', 'thinking', 'acting', 'live']);
/** Resting states that give the dot over to background work. Follow-up keeps
 * its own look: it is listening for his answer, which matters more. */
const BACKGROUND_SHOWS = new Set(['idle', 'armed']);
/** Every style class the dot may carry. */
export const DOT_STYLES = [...STATES.map(s => `cclinux-${s}`), 'cclinux-background'];
export const LABELS = {
    armed: 'Listening for your wake word',
    followup: '',
    listening: 'Listening…',
    thinking: 'Working…',
    speaking: '',
    acting: 'Working on your screen…',
    live: 'Live conversation',
};

/** Whether the chip's words say a background task waits for his answer
 * (cc-assistant's overlay::background_words: "1 background task needs you").
 * SetBackground carries nothing else that tells. */
export function needsAnswer(words) {
    return /\bneeds you$/.test(words ?? '');
}

/**
 * The dot for `state` with `background` tasks running, one of them stopped
 * until he answers when `waiting`: `{style, pulse, label}`,
 * `style` the dot's style class, `pulse` 'none' | 'breathe' | 'busy', `label`
 * the state caption. An unknown state is idle.
 */
export function dotLook(state, background, waiting = false) {
    if (!STATES.includes(state))
        state = 'idle';
    if (background > 0 && BACKGROUND_SHOWS.has(state)) {
        // The panel's words (cc-assistant's overlay::background_status), without
        // the wake word: the work is what he wants to know, talking still works.
        const tasks = background === 1 ? '1 task' : `${background} tasks`;
        const label = waiting
            ? 'A background task needs your answer'
            : `Working on ${tasks} in the background`;
        return {style: 'cclinux-background', pulse: 'breathe', label};
    }
    let pulse = 'none';
    if (state === 'followup')
        pulse = 'breathe';
    else if (PULSING.has(state))
        pulse = 'busy';
    return {style: `cclinux-${state}`, pulse, label: LABELS[state] ?? ''};
}
