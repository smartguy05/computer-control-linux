//! `[voice]`: the microphone, speech to text, the reply voice and the sounds.

use super::{choice, decimal, entry, path, switch, text, whole, word};
use crate::settings::schema::{Choice, DeviceKind, Entry, Kind, Literal, Unit};

const MODE: &[Choice] = &[
    word("off", "Off: type only"),
    word("pipeline", "Talk and listen (works with every service)"),
    word("live", "Live conversation (OpenAI or Google)"),
];

const STT: &[Choice] = &[
    word("whisper", "On this computer (private, uses more power)"),
    word("openai", "By OpenAI (lighter, needs its key)"),
];

const TTS: &[Choice] = &[
    word("piper", "On this computer (free, private)"),
    word("openai", "By OpenAI (more natural, needs its key)"),
];

const LIVE: &[Choice] = &[word("openai", "OpenAI"), word("gemini", "Google Gemini")];

const TURN_CHECK: &[Choice] = &[
    Choice {
        value: Literal::Bool(false),
        label: "Off: a pause ends what you say",
    },
    Choice {
        value: Literal::Bool(true),
        label: "On (needs an OpenAI key)",
    },
    word("if_key", "On when an OpenAI key is stored"),
];

pub(super) const ENTRIES: &[Entry] = &[
    choice(
        "voice.mode",
        "How you talk to it",
        "Talk and listen, a live conversation, or typing only.",
        MODE,
    )
    .safety("A live conversation sends what you say to OpenAI or Google as you speak."),
    switch(
        "voice.wake",
        "Listen for the wake word",
        "Start a request by saying the wake word instead of clicking Talk.",
    ),
    entry(
        "voice.input_device",
        "Microphone",
        "Which microphone it listens with; the system default when none is chosen.",
        Kind::Device(DeviceKind::Microphone),
    ),
    entry(
        "voice.output_device",
        "Speaker",
        "Which speaker or headphones it talks through.",
        Kind::Device(DeviceKind::Speaker),
    ),
    whole(
        "voice.silence_ms",
        "Pause that ends what you say",
        "How long you can stop talking before it takes the request as finished.",
        (300, 5000, 100),
        Unit::Milliseconds,
    ),
    whole(
        "voice.long_pause_ms",
        "Longer pause to think",
        "After a few seconds of talking, a pause up to this long still lets you go on.",
        (500, 10000, 100),
        Unit::Milliseconds,
    ),
    choice(
        "voice.turn_check",
        "Check if you sound finished",
        "When you pause, ask whether you sound finished, and keep listening if not.",
        TURN_CHECK,
    )
    .safety("The words heard so far are sent to OpenAI at each pause."),
    whole(
        "voice.thinking_pause_ms",
        "Extra wait when you sound unfinished",
        "How much longer it waits for you after a pause that sounds unfinished.",
        (0, 15000, 500),
        Unit::Milliseconds,
    )
    .advanced(),
    switch(
        "voice.adapt_pauses",
        "Learn how long you pause",
        "Wait a little longer before sending a request if you often pause mid-sentence; only the lengths of your pauses are kept.",
    ),
    whole(
        "voice.carry_on_ms",
        "Keep talking after being cut off",
        "If you go on talking this soon after a request was sent, your words are joined to it and it starts again; 0 turns this off.",
        (0, 10000, 500),
        Unit::Milliseconds,
    ),
    decimal(
        "voice.turn_send_at",
        "How sure before sending at once",
        "How sure it must be that you have finished to send a request with no extra wait: 1 is certain.",
        (0.5, 1.0, 0.05),
    )
    .advanced(),
    decimal(
        "voice.turn_wait_below",
        "How unsure before the long wait",
        "Below this it waits the full extra time for you; in between it waits about a second.",
        (0.0, 1.0, 0.05),
    )
    .advanced(),
    switch(
        "voice.speak_replies",
        "Say answers out loud",
        "Read every answer aloud as well as showing it.",
    ),
    decimal(
        "voice.speech_rate",
        "Speed of the voice",
        "How fast answers are spoken: 1 is normal, lower is slower.",
        (0.5, 2.0, 0.1),
    ),
    choice(
        "voice.stt",
        "Who turns your speech into words",
        "Done on this computer, or by OpenAI.",
        STT,
    )
    .safety("With OpenAI, what you say is sent to OpenAI to be written down."),
    choice(
        "voice.tts",
        "Who speaks the answers",
        "A voice on this computer, or OpenAI's more natural voice.",
        TTS,
    )
    .safety("With OpenAI, the text of each answer is sent to OpenAI to be spoken."),
    switch(
        "voice.greet",
        "Say hello at start",
        "Say a short hello, naming the wake word, when the assistant starts.",
    ),
    switch(
        "voice.narrate",
        "Say what happens out of sight",
        "Tell you aloud about work you cannot see, such as a web search.",
    ),
    switch(
        "voice.narrate_steps",
        "Announce each step",
        "Say each step briefly before it is done, such as \"Clicking Reply\".",
    ),
    switch(
        "voice.describe_for_listening",
        "Describe the screen for listening",
        "Describe what is on the screen as for someone who cannot see it.",
    ),
    switch(
        "voice.spoken_adjustments",
        "Understand \"slower\" and \"louder\"",
        "Change the voice at once when you say \"talk slower\", \"louder\" or \"say that again\".",
    ),
    switch(
        "voice.cues",
        "Play sounds",
        "Soft sounds when it starts listening and when it did not catch you.",
    ),
    switch(
        "voice.state_cues",
        "Sounds for what it is doing",
        "Also sounds for heard, working and failed, and a spoken note during a long wait.",
    ),
    decimal(
        "voice.cue_volume",
        "Loudness of the sounds",
        "0 is silent, 1 is normal, 2 is twice as loud.",
        (0.0, 2.0, 0.1),
    ),
    whole(
        "voice.idle_reminder_minutes",
        "Remind of the wake word after",
        "After this many quiet minutes it says the wake word again; 0 never does.",
        (0, 240, 5),
        Unit::Minutes,
    ),
    whole(
        "voice.follow_up_ms",
        "Time to go on without the wake word",
        "After an answer it keeps listening this long for a follow-up.",
        (0, 120000, 1000),
        Unit::Milliseconds,
    ),
    whole(
        "voice.max_command_secs",
        "Longest request you can speak",
        "A safety stop for one spoken request, pauses included.",
        (10, 600, 10),
        Unit::Seconds,
    )
    .advanced(),
    switch(
        "voice.stream_replies",
        "Start speaking early",
        "Start saying an answer while the rest is still being written.",
    )
    .advanced(),
    decimal(
        "voice.wake_threshold",
        "Wake word sensitivity",
        "Raise it if it starts by itself, lower it if it misses you.",
        (0.05, 0.95, 0.05),
    )
    .advanced(),
    switch(
        "voice.wake_verify",
        "Double-check the wake word",
        "Check each wake word once more, to ignore words that only sound like it.",
    )
    .advanced(),
    whole(
        "voice.follow_up_check_ms",
        "Time to check a follow-up",
        "How long the check \"was that said to me?\" may take.",
        (500, 10000, 500),
        Unit::Milliseconds,
    )
    .advanced(),
    text(
        "voice.stt_model",
        "Speech to words model",
        "The OpenAI model that writes down what you say; blank for the usual one.",
    )
    .advanced(),
    text(
        "voice.tts_voice",
        "OpenAI voice",
        "Which OpenAI voice speaks the answers; blank for the usual one.",
    )
    .advanced(),
    text(
        "voice.tts_style",
        "How the OpenAI voice sounds",
        "A few words, such as \"calm, clear, unhurried\".",
    )
    .advanced(),
    choice(
        "voice.live_provider",
        "Service for live conversation",
        "Which company runs a live conversation.",
        LIVE,
    )
    .advanced(),
    text(
        "voice.live_model",
        "Live conversation model",
        "Blank for the service's usual one.",
    )
    .advanced(),
    text(
        "voice.live_voice",
        "Live conversation voice",
        "Blank for the service's usual one.",
    )
    .advanced(),
    path(
        "voice.whisper_bin",
        "Speech to words program",
        "The whisper program on this computer.",
    ),
    path(
        "voice.whisper_model",
        "Speech to words model file",
        "The whisper model file on this computer.",
    ),
    path(
        "voice.piper_bin",
        "Voice program",
        "The piper program on this computer.",
    ),
    path(
        "voice.piper_voice",
        "Voice file",
        "The piper voice file on this computer.",
    ),
];
