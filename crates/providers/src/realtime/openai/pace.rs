//! `voice.speech_rate` for the OpenAI realtime voice. It has no rate
//! parameter, so the rate becomes words in its delivery instructions, in
//! proportion: a little slower, slower, much slower (and the same for faster).
//! It is guidance, not a measured rate: the voice follows it only roughly.

/// The sentence added to the voice's instructions for `rate` (clamped to
/// 0.5..2.0): empty at normal speed (0.95..1.05), so nothing changes then.
pub fn pace(rate: f32) -> String {
    let rate = cc_core::traits::rate::clamp(rate);
    let words = match rate {
        r if r < 0.65 => "Speak much more slowly than usual, with clear pauses.",
        r if r < 0.8 => "Speak more slowly than usual.",
        r if r < 0.95 => "Speak a little more slowly than usual.",
        r if r <= 1.05 => "",
        r if r <= 1.25 => "Speak a little faster than usual.",
        r if r <= 1.6 => "Speak faster than usual.",
        _ => "Speak much faster than usual.",
    };
    words.to_string()
}

/// `style` with the pace for `rate` added, as the voice is told it.
pub fn paced_style(style: &str, rate: f32) -> String {
    let (style, pace) = (style.trim(), pace(rate));
    match (style.is_empty(), pace.is_empty()) {
        (_, true) => style.to_string(),
        (true, false) => pace,
        (false, false) => format!("{}. {pace}", style.trim_end_matches('.')),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_speed_adds_nothing() {
        assert_eq!(pace(1.0), "");
        assert_eq!(pace(1.02), "");
        assert_eq!(paced_style("warm", 1.0), "warm");
        assert_eq!(paced_style("", 1.0), "");
    }

    #[test]
    fn a_slower_rate_asks_for_slower_speech_in_proportion() {
        let little = pace(0.9);
        let much = pace(0.5);
        assert!(little.contains("slow"), "{little}");
        assert!(much.contains("slow"), "{much}");
        assert_ne!(little, much, "0.5 is slower than 0.9");
        assert!(!little.contains("fast"));
    }

    #[test]
    fn a_faster_rate_asks_for_faster_speech() {
        let p = pace(1.5);
        assert!(p.contains("fast") || p.contains("quick"), "{p}");
        assert!(!p.contains("slow"));
        assert_eq!(pace(9.0), pace(2.0), "clamped");
    }

    #[test]
    fn the_style_is_kept_and_the_pace_follows_it() {
        let s = paced_style("calm, clear, unhurried", 0.9);
        assert!(s.starts_with("calm, clear, unhurried"), "{s}");
        assert!(s.contains(&pace(0.9)));
        assert_eq!(paced_style("", 0.9), pace(0.9));
    }
}
