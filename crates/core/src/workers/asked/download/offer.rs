//! Whether a question of ours offers a download, so that a plain yes asks for it.

use super::super::place::{denies, sentences};
use super::super::words;
use super::*;

/// The offer in our `question` (its last sentence), for `around` of his words:
/// a yes to "download it or only show it?", to a question about whether, how
/// or where to download, or to one a page asks, says nothing.
pub(in super::super) fn offers_download(question: &str, around: &[&str]) -> Option<Wish> {
    let question = unquoted(question);
    let all = sentences(&question);
    let clauses = all.last()?;
    let odd = |w: &String| w == "or" || denies(w) || is(REPORTING, w);
    if clauses.iter().flatten().any(odd) {
        return None;
    }
    let mut offers = clauses.iter().filter_map(|c| offered(c).map(|at| (c, at)));
    let (clause, at) = offers.next()?;
    if offers.next().is_some() {
        return None;
    }
    let around: Vec<String> = around
        .iter()
        .flat_map(|t| words(t))
        .chain(words(&question))
        .collect();
    (at..clause.len())
        .find(|i| {
            let before = match clause[*i].as_str() {
                "download" => before_the_noun(&clause[at..*i]),
                _ => &clause[at..*i],
            };
            fetches_at(clause, *i) && leads_to_it(before)
        })
        .map(|i| Wish::Yes {
            program: is_program(clause, i, &around),
        })
}

/// Where the words after "shall I" begin.
fn offered(clause: &[String]) -> Option<usize> {
    OFFERS
        .iter()
        .find_map(|o| find(clause, o).map(|at| at + o.split(' ').count()))
}

/// Whether the words between the offer and the verb leave the yes about the
/// download: none, "me to", or a first step that finds or opens something.
fn leads_to_it(between: &[String]) -> bool {
    let between: Vec<&str> = between
        .iter()
        .map(String::as_str)
        .filter(|w| !is(&["just", "also", "now", "please"], w))
        .collect();
    let between = match between.as_slice() {
        ["me", "to", rest @ ..] | ["to", rest @ ..] => rest,
        ["me", ..] => return false,
        rest => rest,
    };
    match between {
        [] | ["go", "ahead", "and"] | ["start" | "begin"] => true,
        [first, .., "and" | "then"] => {
            is(FIRST_STEPS, first) && !between.iter().any(|w| is(UNSURE, w))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offer_may_have_a_step_before_it() {
        let offers = |q| offers_download(q, &[]).is_some();
        assert!(offers("Shall I find the newest one and download it?"));
        assert!(offers("It is big: do you want me to download it?"));
        assert!(!offers("Shall I not download it?"));
        assert!(!offers("Should I read the download page?"));
        assert!(!offers("Shall I find out what it is and download it?"));
    }
}
