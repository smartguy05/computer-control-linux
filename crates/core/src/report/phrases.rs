//! What the user's own words mean for problem reports, matched locally (never
//! by a model): a direct request for a report ("report a problem", "tell
//! Anthony it's broken"), a complaint ("that didn't work") and two requests
//! that are the same one. When unsure, words are an ordinary request: "report
//! on the weather" and "tell Anthony I'll be late" go to the assistant as usual.

/// Whether `text` asks for a problem report. `helper` is `report.helper_name`
/// (may be empty); "my grandson" and "my helper" always work too.
pub fn is_report_request(text: &str, helper: &str) -> bool {
    let _ = (text, helper);
    todo!("problem reports: direct requests")
}

/// Whether `text` says something went wrong ("that didn't work", "it's broken").
pub fn is_complaint(text: &str) -> bool {
    let _ = text;
    todo!("problem reports: complaints")
}

/// Whether two requests are the same one, said again ("Open my email." and
/// "open my email please").
pub fn same_request(a: &str, b: &str) -> bool {
    let _ = (a, b);
    todo!("problem reports: repeated requests")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_requests_are_recognised() {
        for text in [
            "report a problem",
            "Report a problem.",
            "please report a problem",
            "I want to report a problem",
            "can you report a problem",
            "report a bug",
            "send a bug report",
            "Could you send a bug report?",
            "tell Anthony it's broken",
            "Tell Anthony something is wrong.",
            "tell anthony it's not working",
            "let Anthony know it's broken",
            "something is wrong, tell my grandson",
            "Something's wrong. Tell my grandson.",
            "tell my helper it's broken",
        ] {
            assert!(is_report_request(text, "Anthony"), "{text:?}");
        }
    }

    #[test]
    fn ordinary_requests_are_not_hijacked() {
        for text in [
            "report on the weather",
            "write a report about the problem with the economy",
            "send a report to my boss",
            "report a problem with my order to Amazon",
            "tell Anthony I'll be late",
            "tell Anthony happy birthday",
            "tell my grandson I love him",
            "email Anthony and tell him it's broken",
            "what's wrong with my printer",
            "find a bug spray",
            "is something wrong with the weather today",
            "",
        ] {
            assert!(!is_report_request(text, "Anthony"), "{text:?}");
        }
    }

    #[test]
    fn without_a_helper_name_only_the_general_words_work() {
        assert!(is_report_request("report a problem", ""));
        assert!(is_report_request("tell my grandson it's broken", ""));
        assert!(!is_report_request("tell Anthony it's broken", ""));
        assert!(
            !is_report_request("tell it's broken", ""),
            "an empty name matches nothing"
        );
        assert!(is_report_request("tell Sam it's broken", "Sam"));
    }

    #[test]
    fn complaints_are_recognised() {
        for text in [
            "that didn't work",
            "That did not work.",
            "it didn't work",
            "that's not right",
            "that's wrong",
            "it's broken",
            "you keep getting it wrong",
            "this isn't working",
            "it's not working",
        ] {
            assert!(is_complaint(text), "{text:?}");
        }
        for text in [
            "open my email",
            "make it work like before",
            "what's the right way to cook rice",
            "is the shop open",
            "",
        ] {
            assert!(!is_complaint(text), "{text:?}");
        }
    }

    #[test]
    fn the_same_request_said_again_matches() {
        assert!(same_request("open my email", "Open my email."));
        assert!(same_request("open my email", "open my email please"));
        assert!(same_request("Open my e-mail", "open my email"));
        assert!(same_request("can you open my email", "open my email again"));
        assert!(!same_request("open my email", "open my calendar"));
        assert!(!same_request("open my email", "close my email"));
        assert!(!same_request("", ""));
    }
}
