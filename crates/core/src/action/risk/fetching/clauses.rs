//! The clauses of a step's wording, split finer than
//! [`super::super::context::clauses`] so that a second step is never missed.

use super::lists::{IMAGE_ENDS, SITE_ENDS, is};

/// A clause's words, and whether it could be the rest of a list (after a comma,
/// "and", "/"), not a new sentence.
#[derive(Debug, Default)]
pub(in super::super) struct Clause {
    pub words: Vec<String>,
    pub in_list: bool,
}

/// The clauses of lowercase wording: every mark between words ends one, but not the dots in "15.2" and
/// "download.freebsd.org".
pub(in super::super) fn clauses(w: &str) -> Vec<Clause> {
    let mut all = vec![Clause::default()];
    for line in w.lines() {
        end(&mut all, false);
        for token in line.split_whitespace() {
            add_token(&mut all, token);
        }
    }
    all.retain(|c| !c.words.is_empty());
    all
}

/// Starts a new clause, unless the last one is still empty: then only a list
/// it would have carried on is ended.
fn end(all: &mut Vec<Clause>, in_list: bool) {
    match all.last_mut() {
        Some(last) if last.words.is_empty() => last.in_list &= in_list,
        _ => all.push(Clause {
            words: Vec::new(),
            in_list,
        }),
    }
}

fn push(all: &mut Vec<Clause>, word: &mut String) {
    let word = std::mem::take(word);
    if word.is_empty() {
        return;
    }
    if is(&["and", "or", "then", "but"], &word) {
        end(all, true);
    } else if let Some(last) = all.last_mut() {
        last.words.push(word);
    }
}

fn add_token(all: &mut Vec<Clause>, token: &str) {
    let core = token.trim_matches(|c: char| !c.is_alphanumeric());
    let dotted = core
        .rsplit_once('.')
        .is_some_and(|(_, e)| is(SITE_ENDS, e) || is(IMAGE_ENDS, e));
    let address = core.contains("://");
    let chars: Vec<char> = token.chars().collect();
    let mut word = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let before = i.checked_sub(1).map(|b| chars[b]);
        let after = chars.get(i + 1).copied();
        let inside = |f: fn(char) -> bool| before.is_some_and(f) && after.is_some_and(f);
        match c {
            c if c.is_alphanumeric() => word.push(c),
            '\'' | '’' if inside(char::is_alphanumeric) => word.push('\''),
            '.' if inside(|c| c.is_ascii_digit()) => word.push(c),
            _ => {
                push(all, &mut word);
                let joins = inside(char::is_alphanumeric) && (c == '-' || dotted && c == '.')
                    || address && after.is_some()
                    || matches!(c, '"' | '\'' | '“' | '”' | '‘' | '’' | '*' | '`');
                if !joins {
                    // A dot inside a word may be a file's name; what follows
                    // is judged like the rest of a list.
                    end(all, !matches!(c, '.' | ';' | '!' | '?') || after.is_some());
                }
            }
        }
    }
    push(all, &mut word);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(w: &str) -> Vec<String> {
        clauses(w).iter().map(|c| c.words.join(" ")).collect()
    }

    #[test]
    fn marks_end_a_clause_but_versions_and_sites_do_not() {
        assert_eq!(split("find 15.2. then go"), ["find 15.2", "go"]);
        assert_eq!(
            split("from download.freebsd.org."),
            ["from download freebsd org"]
        );
        assert_eq!(split("from https://a.org/x/"), ["from https a org x"]);
        assert_eq!(split("the installer.run it"), ["the installer", "run it"]);
        assert_eq!(split("a/b (c) - d: e & f"), ["a", "b", "c", "d", "e", "f"]);
        assert_eq!(split("i’ll get \"64-bit\""), ["i'll get 64 bit"]);
        assert!(split(" , .\n").is_empty());
    }
}
