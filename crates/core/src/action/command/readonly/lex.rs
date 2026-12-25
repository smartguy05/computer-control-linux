//! A typed line cut into simple commands, refusing (`None`) everything that
//! is not plain: unlike [`super::super::split`], which finds as many commands
//! as it can to warn about them, this one only accepts what it understands
//! completely. Accepted: words (quoted or not, with `*` and `?`, a leading
//! `~`), `;`, `&&`, `||`, `|`, `( … )` and output thrown away
//! (`2>/dev/null`, `>/dev/null`, `2>&1`). Not accepted, so the line asks:
//! control and invisible characters, new lines, look-alike punctuation, `$`,
//! backticks, backslashes (but before a space), `{}`, `[]`, `!`, `#`, `^`, `&`, `<`,
//! output to any file, and a line that is not finished.

/// How deep parentheses may nest.
const MAX_DEPTH: usize = 3;

/// One word as the program gets it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Word {
    pub text: String,
    /// Some of it was in quotes or escaped.
    pub quoted: bool,
    /// It holds a `*` or `?` the shell replaces by file names.
    pub glob: bool,
    /// It starts with one: a file's name may then be read as an option.
    pub leading_glob: bool,
    /// It starts with a `~` the shell replaces by his home folder.
    pub home: bool,
}

/// One simple command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Command {
    pub words: Vec<Word>,
    /// Its input comes from the command before it.
    pub piped_in: bool,
}

/// Commands joined by `|`.
pub(super) type Pipeline = Vec<Command>;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Word(Word),
    /// `;`, `&&` or `||`.
    Then,
    Pipe,
    Open,
    Close,
}

/// Every pipeline of `line`, in order, or `None` when any of it is not plain.
pub(super) fn pipelines(line: &str) -> Option<Vec<Pipeline>> {
    let tokens = tokens(line)?;
    let mut at = 0;
    let mut out = Vec::new();
    list(&tokens, &mut at, 0, &mut out)?;
    (at == tokens.len()).then_some(out)
}

/// Characters allowed anywhere: printable ASCII, and letters and digits of
/// other scripts (a folder named "Téléchargements"), never their punctuation.
fn allowed(c: char) -> bool {
    matches!(c, ' '..='~') || (!c.is_ascii() && c.is_alphanumeric())
}

/// Characters that stand for themselves outside quotes.
fn literal(c: char) -> bool {
    c.is_alphanumeric() || "_-./,:+=@%".contains(c)
}

fn is_boundary(c: Option<&char>) -> bool {
    c.is_none_or(|c| matches!(c, ' ' | ';' | '|' | ')' | '&'))
}

fn tokens(line: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = line.chars().collect();
    if !chars.iter().copied().all(allowed) {
        return None;
    }
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let next = chars.get(i + 1).copied();
        let (token, taken) = match c {
            ' ' => {
                i += 1;
                continue;
            }
            '&' if next == Some('&') => (Token::Then, 2),
            '|' if next == Some('|') => (Token::Then, 2),
            '|' if next != Some('&') => (Token::Pipe, 1),
            ';' if next != Some(';') => (Token::Then, 1),
            '(' => (Token::Open, 1),
            ')' => (Token::Close, 1),
            _ => {
                if let Some(taken) = thrown_away(&chars[i..]) {
                    i += taken;
                    continue;
                }
                let (word, taken) = word(&chars[i..])?;
                (Token::Word(word), taken)
            }
        };
        out.push(token);
        i += taken;
    }
    Some(out)
}

/// The length of `>/dev/null`, `1>/dev/null`, `2>/dev/null` or `2>&1`.
fn thrown_away(chars: &[char]) -> Option<usize> {
    [
        ">/dev/null",
        "1>/dev/null",
        "2>/dev/null",
        "2> /dev/null",
        "> /dev/null",
        "2>&1",
    ]
    .iter()
    .find_map(|r| {
        let n = r.len();
        let same = chars.len() >= n && r.chars().eq(chars[..n].iter().copied());
        (same && is_boundary(chars.get(n))).then_some(n)
    })
}

/// The word at the start of `chars` and its length.
fn word(chars: &[char]) -> Option<(Word, usize)> {
    let mut w = Word::default();
    let mut i = 0;
    while !is_boundary(chars.get(i)) {
        let c = chars[i];
        match c {
            '\'' | '"' => {
                w.quoted = true;
                let len = chars[i + 1..].iter().position(|q| *q == c)?;
                let inside = &chars[i + 1..i + 1 + len];
                if c == '"' && inside.iter().any(|q| "$`\\!".contains(*q)) {
                    return None;
                }
                w.text.extend(inside);
                i += len + 1;
            }
            '\\' if chars.get(i + 1) == Some(&' ') => {
                w.quoted = true;
                w.text.push(' ');
                i += 1;
            }
            '~' if i == 0 && (chars.get(1) == Some(&'/') || is_boundary(chars.get(1))) => {
                w.home = true;
                w.text.push('~');
            }
            '*' | '?' => {
                w.glob = true;
                w.leading_glob |= w.text.is_empty();
                w.text.push(c);
            }
            // zsh reads a leading `=` as a program's path.
            '=' if i == 0 => return None,
            c if literal(c) => w.text.push(c),
            _ => return None,
        }
        i += 1;
    }
    (i > 0).then_some((w, i))
}

/// `pipeline (then pipeline)*`, up to the end or a closing parenthesis.
fn list(tokens: &[Token], at: &mut usize, depth: usize, out: &mut Vec<Pipeline>) -> Option<()> {
    if depth > MAX_DEPTH {
        return None;
    }
    loop {
        if tokens.get(*at) == Some(&Token::Open) {
            *at += 1;
            list(tokens, at, depth + 1, out)?;
            if tokens.get(*at) != Some(&Token::Close) {
                return None;
            }
            *at += 1;
        } else {
            out.push(pipeline(tokens, at)?);
        }
        match tokens.get(*at) {
            None => return (depth == 0).then_some(()),
            Some(Token::Close) => return (depth > 0).then_some(()),
            Some(Token::Then) => *at += 1,
            Some(_) => return None,
        }
    }
}

fn pipeline(tokens: &[Token], at: &mut usize) -> Option<Pipeline> {
    let mut out = Vec::new();
    loop {
        let mut words = Vec::new();
        while let Some(Token::Word(w)) = tokens.get(*at) {
            words.push(w.clone());
            *at += 1;
        }
        if words.is_empty() {
            return None;
        }
        out.push(Command {
            words,
            piped_in: !out.is_empty(),
        });
        if tokens.get(*at) != Some(&Token::Pipe) {
            return Some(out);
        }
        *at += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Option<Vec<Vec<Vec<String>>>> {
        let text = |c: Command| c.words.into_iter().map(|w| w.text).collect();
        Some(
            pipelines(line)?
                .into_iter()
                .map(|p| p.into_iter().map(text).collect())
                .collect(),
        )
    }

    #[test]
    fn plain_lines_are_cut_as_the_shell_does() {
        assert_eq!(
            words("(cd a && ls 'b c' 2>/dev/null); x d\\ e | y \"f g\"h").unwrap(),
            [
                vec![vec!["cd", "a"]],
                vec![vec!["ls", "b c"]],
                vec![vec!["x", "d e"], vec!["y", "f gh"]]
            ]
        );
    }

    #[test]
    fn a_quoted_tilde_or_star_is_not_expanded() {
        let w = |l: &str| pipelines(l).unwrap()[0][0].words[0].clone();
        assert!(w("~/x").home && !w("'~/x'").home);
        assert!(w("*.iso").leading_glob && !w("'*.iso'").glob);
        assert!(w("a*").glob && !w("a*").leading_glob);
    }

    #[test]
    fn anything_not_understood_is_refused() {
        for l in [
            "",
            " ",
            "a;",
            ";a",
            "a &",
            "a |",
            "| a",
            "a;;b",
            "(a",
            "a)",
            "()",
            "(a) b",
            "(a) | b",
            "((((a))))",
            "a > b",
            "a >> b",
            "a >/dev/nullx",
            "a < b",
            "$a",
            "a 'b",
            "a\\",
            "~bob",
            "a|&b",
            "=ls",
            "{a,b}",
            "a\tb",
            "a>/dev/null",
        ] {
            assert_eq!(pipelines(l), None, "{l:?}");
        }
    }
}
