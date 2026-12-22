//! `doctor`'s speech-to-text lines: local whisper (as always), or under
//! `voice.stt = "openai"` the cloud with whisper as the offline fallback.
//! The verdict is the shared `cc_assistant::voice::stt::health`.

use super::Report;
use cc_assistant::voice::stt::{Health, health};
use cc_core::config::SttEngine;

/// One line of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Line {
    Ok(&'static str, String),
    /// Works, but something is missing: shown, not counted as a problem.
    Note(&'static str, String),
    /// A problem, with its fix.
    Problem(&'static str, String),
}

/// What the machine has.
pub(super) struct Found<'a> {
    pub bin: &'a str,
    pub bin_ok: bool,
    pub model: String,
    pub model_ok: bool,
    pub key: bool,
}

const FIX_BIN: &str = "scripts/install.sh builds whisper-cli, or set voice.whisper_bin";
const FIX_MODEL: &str = "scripts/download-models.sh";
const FIX_KEY: &str = "cclinux key set openai";

/// The lines for `stt` and what was found.
pub(super) fn lines(stt: SttEngine, f: &Found) -> Vec<Line> {
    let whisper = |problem: bool| {
        let bin = match (f.bin_ok, problem) {
            (true, _) => Line::Ok("whisper.cpp", f.bin.to_string()),
            (false, true) => Line::Problem("whisper.cpp", FIX_BIN.into()),
            (false, false) => Line::Note("whisper.cpp not found", FIX_BIN.into()),
        };
        let model = match (f.model_ok, problem) {
            (true, _) => Line::Ok("whisper model", f.model.clone()),
            (false, true) => Line::Problem("whisper model", FIX_MODEL.into()),
            (false, false) => Line::Note("whisper model not found", FIX_MODEL.into()),
        };
        vec![bin, model]
    };
    let verdict = health(stt, f.bin_ok && f.model_ok, f.key);
    if stt == SttEngine::Whisper {
        return whisper(verdict == Health::Fail);
    }
    let mut out = Vec::new();
    if f.key {
        out.push(Line::Ok(
            "speech to text",
            "openai (spoken requests are sent to OpenAI; local whisper as fallback)".into(),
        ));
    } else {
        let what = "speech to text: voice.stt = \"openai\" has no key, local whisper is used";
        out.push(match verdict {
            Health::Fail => Line::Problem(what, FIX_KEY.into()),
            _ => Line::Note(what, FIX_KEY.into()),
        });
    }
    let local = whisper(verdict == Health::Fail);
    if f.key && verdict == Health::Warn {
        out.push(Line::Note(
            "no local whisper: no offline fallback and no wake word double check",
            format!("{FIX_BIN}; {FIX_MODEL}"),
        ));
        out.extend(local.into_iter().filter(|l| matches!(l, Line::Ok(..))));
    } else {
        out.extend(local);
    }
    out
}

/// Print `lines` into the report.
pub(super) fn report(r: &mut Report, lines: Vec<Line>) {
    for line in lines {
        match line {
            Line::Ok(what, detail) => r.ok(what, &detail),
            Line::Note(what, fix) => r.note(what, &fix),
            Line::Problem(what, fix) => r.warn(what, &fix),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(bin_ok: bool, model_ok: bool, key: bool) -> Found<'static> {
        Found {
            bin: "whisper-cli",
            bin_ok,
            model: "/m.bin".into(),
            model_ok,
            key,
        }
    }

    fn problems(lines: &[Line]) -> usize {
        lines
            .iter()
            .filter(|l| matches!(l, Line::Problem(..)))
            .count()
    }

    #[test]
    fn local_whisper_reads_as_before() {
        let all = lines(SttEngine::Whisper, &found(true, true, false));
        assert_eq!(
            all,
            [
                Line::Ok("whisper.cpp", "whisper-cli".into()),
                Line::Ok("whisper model", "/m.bin".into()),
            ]
        );
        let missing = lines(SttEngine::Whisper, &found(false, false, true));
        assert_eq!(problems(&missing), 2, "a key does not help: {missing:?}");
    }

    #[test]
    fn the_cloud_without_whisper_is_a_note_not_a_failure() {
        let all = lines(SttEngine::OpenAi, &found(false, true, true));
        assert_eq!(problems(&all), 0, "{all:?}");
        assert!(all.iter().any(|l| matches!(l, Line::Note(..))), "{all:?}");
        assert!(
            matches!(&all[0], Line::Ok(_, d) if d.contains("sent to OpenAI")),
            "says plainly where speech goes: {all:?}"
        );
    }

    #[test]
    fn the_cloud_without_a_key_notes_whisper_is_used() {
        let all = lines(SttEngine::OpenAi, &found(true, true, false));
        assert_eq!(problems(&all), 0, "{all:?}");
        assert!(matches!(&all[0], Line::Note(..)), "{all:?}");
    }

    #[test]
    fn neither_is_a_failure() {
        let all = lines(SttEngine::OpenAi, &found(false, false, false));
        assert!(problems(&all) >= 2, "{all:?}");
    }

    #[test]
    fn the_cloud_with_everything_is_clean() {
        let all = lines(SttEngine::OpenAi, &found(true, true, true));
        assert!(all.iter().all(|l| matches!(l, Line::Ok(..))), "{all:?}");
    }
}
