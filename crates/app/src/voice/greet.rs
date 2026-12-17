//! The spoken hello at startup: a short, model-written line that names the wake
//! word, with hand-written lines as a fallback.

use super::gate;
use cc_core::action::extract_json_object;
use cc_core::traits::{ChatModel, StepRequest};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Moods picked at random so the greeting changes from day to day.
const MOODS: [&str; 8] = [
    "playful",
    "cozy",
    "upbeat",
    "dry and witty",
    "gently encouraging",
    "cheerfully nerdy",
    "calm and friendly",
    "a little silly",
];

/// The longest line accepted from the model.
const MAX_LEN: usize = 200;

fn part_of_day(hour: u32) -> &'static str {
    match hour {
        5..=11 => "morning",
        12..=16 => "afternoon",
        17..=21 => "evening",
        _ => "late night",
    }
}

/// "juniper" → "Juniper", "hey computer" → "Hey Computer".
pub fn name(phrase: &str) -> String {
    phrase
        .split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The request for one greeting.
pub fn request(phrase: Option<&str>, hour: u32, mood: &str) -> StepRequest {
    let how = match phrase {
        Some(p) => format!(
            "Your name is {name}, and it is also the wake word: tell the user to say \
             \"{name}\" whenever they need you. Use the name exactly as written.",
            name = name(p)
        ),
        None => {
            "Tell the user to press the Talk button (or the hotkey) when they need you.".to_string()
        }
    };
    let system = format!(
        "You are a desktop voice assistant that has just started up. Write the one line you \
         say out loud to let the user know you are ready. It is {day}; your mood is {mood}. \
         {how} One or two short sentences, under 20 words, warm and personable, no emoji, \
         nothing about the weather or the news. Reply with exactly one JSON object: \
         {{\"line\": \"...\"}}",
        day = part_of_day(hour),
    );
    let mut r = StepRequest::text(system, "Say hello.");
    r.max_tokens = 80;
    r
}

/// The line from the model's reply, if it is usable.
pub fn accept(reply: &str, phrase: Option<&str>) -> Option<String> {
    let json = extract_json_object(reply)?;
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let line = value.get("line")?.as_str()?.trim().to_string();
    if line.is_empty() || line.chars().count() > MAX_LEN {
        return None;
    }
    match phrase {
        Some(p) if !gate::heard_phrase(&line, p) => None,
        _ => Some(line),
    }
}

/// A hand-written greeting, used when the model is slow, offline or off-script.
pub fn fallback(seed: u64, phrase: Option<&str>, hour: u32) -> String {
    let Some(p) = phrase else {
        let lines = [
            "Hi! I'm up and ready. Press Talk whenever you need me.",
            "All set and listening for the Talk button. Holler when you need me!",
            "Ready when you are. Just press Talk.",
        ];
        return lines[(seed % lines.len() as u64) as usize].to_string();
    };
    let n = name(p);
    let lines = [
        format!("{n} here, ready to help. Just call my name when you need me!"),
        format!("Good {}! {n}'s up and listening. Say my name anytime.", {
            match part_of_day(hour) {
                "late night" => "evening",
                d => d,
            }
        }),
        format!("Hi, it's {n}! I'm all set. Just say \"{n}\" when you need a hand."),
        format!("{n}, reporting for duty. Call my name and I'll come running."),
        format!("Ready and waiting! Say \"{n}\" whenever you want me."),
    ];
    lines[(seed % lines.len() as u64) as usize].clone()
}

fn seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or_default()
}

/// The local hour (0–23), from `date`; noon if that fails.
async fn local_hour() -> u32 {
    tokio::process::Command::new("date")
        .arg("+%H")
        .output()
        .await
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(12)
}

/// A greeting from the model, or a hand-written one if it does not answer in time.
pub async fn line(model: &dyn ChatModel, phrase: Option<&str>, timeout: Duration) -> String {
    let (hour, seed) = (local_hour().await, seed());
    let mood = MOODS[(seed % MOODS.len() as u64) as usize];
    let req = request(phrase, hour, mood);
    match tokio::time::timeout(timeout, model.complete(&req)).await {
        Ok(Ok(reply)) => accept(&reply, phrase).unwrap_or_else(|| {
            tracing::info!("greeting: model line not usable ({reply:?}); using a stock one");
            fallback(seed, phrase, hour)
        }),
        Ok(Err(e)) => {
            tracing::info!("greeting: model failed ({e}); using a stock one");
            fallback(seed, phrase, hour)
        }
        Err(_) => {
            tracing::info!("greeting: model too slow; using a stock one");
            fallback(seed, phrase, hour)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_core::testing::MockModel;

    #[test]
    fn names_are_capitalised() {
        assert_eq!(name("juniper"), "Juniper");
        assert_eq!(name("hey computer"), "Hey Computer");
    }

    #[test]
    fn request_names_the_wake_word_or_the_talk_button() {
        let r = request(Some("juniper"), 8, "cozy");
        assert!(r.system.contains("\"Juniper\""));
        assert!(r.system.contains("morning"));
        assert!(r.system.contains("cozy"));
        let r = request(None, 23, "upbeat");
        assert!(r.system.contains("Talk button"));
        assert!(r.system.contains("late night"));
    }

    #[test]
    fn accepts_only_short_lines_with_the_name() {
        let ok = r#"{"line": "Juniper's awake! Call my name when you need me."}"#;
        assert_eq!(
            accept(ok, Some("juniper")).as_deref(),
            Some("Juniper's awake! Call my name when you need me.")
        );
        assert_eq!(accept(r#"{"line": "Hello there!"}"#, Some("juniper")), None);
        assert_eq!(accept(r#"{"line": "  "}"#, Some("juniper")), None);
        let long = format!(r#"{{"line": "Juniper {}"}}"#, "la ".repeat(100));
        assert_eq!(accept(&long, Some("juniper")), None);
        assert_eq!(accept("no json", Some("juniper")), None);
        assert!(accept(r#"{"line": "Ready, press Talk!"}"#, None).is_some());
    }

    #[test]
    fn fallbacks_always_name_the_wake_word() {
        for seed in 0..10 {
            for hour in [3, 9, 14, 19] {
                let l = fallback(seed, Some("juniper"), hour);
                assert!(gate::heard_phrase(&l, "juniper"), "{l}");
                assert!(fallback(seed, None, hour).contains("Talk"));
            }
        }
    }

    #[tokio::test]
    async fn uses_the_model_line_or_falls_back() {
        let t = Duration::from_secs(1);
        let m = MockModel::new([r#"{"line": "Juniper is here and caffeinated. Say my name!"}"#]);
        assert_eq!(
            line(&m, Some("juniper"), t).await,
            "Juniper is here and caffeinated. Say my name!"
        );
        let m = MockModel::new(Vec::<String>::new());
        assert!(gate::heard_phrase(
            &line(&m, Some("juniper"), t).await,
            "juniper"
        ));
    }
}
