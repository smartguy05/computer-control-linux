//! A command line split the way a shell would run it: simple commands
//! (separated by `;`, `&&`, `||`, `&`, `|`, new lines and parentheses), each
//! as its words (quotes removed, and a backslash outside quotes dropped before
//! the character it escapes, as the shell does: `r\m` is `rm`; only a Windows
//! path keeps its backslashes; in double quotes only before the few characters it
//! escapes there) and its output redirections,
//! plus the text of every substitution (`$(…)`, `` `…` ``, `<(…)`, `>(…)`),
//! which runs too and is looked at as a command of its own.
//!
//! Not a full shell parser: it errs towards seeing more commands, never fewer
//! (an unknown construct becomes words of its own), so a danger in any part
//! is found.

/// Stands for a substitution's output inside a word.
pub(super) const SUBSTITUTED: &str = "\u{2026}";

/// One simple command.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Segment {
    pub words: Vec<String>,
    /// Its input comes from the command before it (`a | b`).
    pub piped_in: bool,
    /// Files its output is written to: `(target, append)`.
    pub writes: Vec<(String, bool)>,
}

/// The simple commands of a line and the text of its substitutions.
#[derive(Debug, Default)]
pub(super) struct Split {
    pub segments: Vec<Segment>,
    pub subs: Vec<String>,
    /// It holds an operator that prose seldom does: `&&`, `||`, `|`, a
    /// redirection or a substitution (not `;`, `&` or parentheses).
    pub operators: bool,
}

#[derive(Clone, Copy)]
enum Pending {
    Out { append: bool },
    In,
}

struct Splitter {
    out: Split,
    seg: Segment,
    word: String,
    in_word: bool,
    pending: Option<Pending>,
}

impl Splitter {
    fn end_word(&mut self) {
        if !self.in_word {
            return;
        }
        let w = std::mem::take(&mut self.word);
        self.in_word = false;
        match self.pending.take() {
            Some(Pending::Out { append }) => self.seg.writes.push((w, append)),
            Some(Pending::In) => {}
            // `{ a; b; }` groups: the braces are not words.
            None if w == "{" || w == "}" => {}
            None => self.seg.words.push(w),
        }
    }

    fn end_segment(&mut self, piped_next: bool) {
        self.end_word();
        let seg = std::mem::take(&mut self.seg);
        if !seg.words.is_empty() || !seg.writes.is_empty() {
            self.out.segments.push(seg);
        }
        self.seg.piped_in = piped_next;
    }

    fn push(&mut self, c: char) {
        self.word.push(c);
        self.in_word = true;
    }
}

/// Split `line` (see the module's notes).
pub(super) fn split(line: &str) -> Split {
    let chars: Vec<char> = line.chars().collect();
    let mut s = Splitter {
        out: Split::default(),
        seg: Segment::default(),
        word: String::new(),
        in_word: false,
        pending: None,
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match c {
            '\'' => {
                s.in_word = true;
                i += 1;
                while i < chars.len() && chars[i] != '\'' {
                    s.word.push(chars[i]);
                    i += 1;
                }
            }
            '"' => {
                s.in_word = true;
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    match chars[i] {
                        '\\' if i + 1 < chars.len() => {
                            quoted_backslash(&mut s.word, &chars[i + 1..]);
                            i += 1;
                        }
                        '$' if chars.get(i + 1) == Some(&'(') => {
                            i = substitution(&chars, i + 2, &mut s.out.subs);
                            s.word.push_str(SUBSTITUTED);
                            continue;
                        }
                        '`' => {
                            i = backticks(&chars, i + 1, &mut s.out.subs);
                            s.word.push_str(SUBSTITUTED);
                            continue;
                        }
                        ch => s.word.push(ch),
                    }
                    i += 1;
                }
            }
            // The shell drops a backslash and keeps the character after it
            // (`r\m` runs `rm`); a Windows path keeps its backslashes.
            '\\' => match next {
                Some('\n') => i += 1,
                // `\\server\share`.
                Some('\\') if s.word.is_empty() => {
                    i += 1;
                    s.push('\\');
                    s.push('\\');
                }
                _ if windows_path(&s.word) => s.push('\\'),
                Some(ch) => {
                    i += 1;
                    s.push(ch);
                }
                None => {}
            },
            '$' | '<' | '>' if next == Some('(') => {
                s.out.operators = true;
                i = substitution(&chars, i + 2, &mut s.out.subs);
                s.push_str_placeholder();
                continue;
            }
            '`' => {
                s.out.operators = true;
                i = backticks(&chars, i + 1, &mut s.out.subs);
                s.push_str_placeholder();
                continue;
            }
            '#' if !s.in_word => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            '>' => {
                // `2>` / `1>`: the number is the stream, not a word.
                if s.in_word && s.word.chars().all(|d| d.is_ascii_digit()) {
                    s.word.clear();
                    s.in_word = false;
                }
                s.end_word();
                s.out.operators = true;
                let append = next == Some('>');
                i += 1 + usize::from(append);
                if chars.get(i) == Some(&'&') {
                    // `2>&1`: into another stream, not a file.
                    i += 1;
                    while chars.get(i).is_some_and(char::is_ascii_digit) {
                        i += 1;
                    }
                    continue;
                }
                s.pending = Some(Pending::Out { append });
                continue;
            }
            '<' => {
                s.end_word();
                s.pending = Some(Pending::In);
            }
            '&' if next == Some('>') => {
                s.end_word();
                s.out.operators = true;
                let append = chars.get(i + 2) == Some(&'>');
                i += 2 + usize::from(append);
                s.pending = Some(Pending::Out { append });
                continue;
            }
            '|' => {
                let or = next == Some('|');
                // `|&` pipes both streams.
                let both = next == Some('&');
                s.out.operators = true;
                s.end_segment(!or);
                i += 1 + usize::from(or || both);
                continue;
            }
            '&' if next == Some('&') => {
                s.out.operators = true;
                s.end_segment(false);
                i += 2;
                continue;
            }
            ';' | '\n' | '&' | '(' | ')' => s.end_segment(false),
            ch if ch.is_whitespace() => s.end_word(),
            ch => s.push(ch),
        }
        i += 1;
    }
    s.end_segment(false);
    s.out
}

/// Add a backslash in double quotes and the character after it, the first of
/// `rest`, to `word`. Both are always consumed, so where the quotes end and
/// what runs in them never depends on the word: a guess at that could hide a
/// command.
fn quoted_backslash(word: &mut String, rest: &[char]) {
    let c = rest[0];
    let keeps = match c {
        '"' | '\n' => false,
        // `\\server\share`; four of them are the same, escaped.
        '\\' => word.is_empty() && rest.get(1) != Some(&'\\'),
        '$' | '`' => windows_path(word),
        _ => true,
    };
    word.extend(keeps.then_some('\\'));
    word.extend((c != '\n').then_some(c));
}

/// The word so far is a Windows path, whose backslashes are its own: `C:`,
/// `\\server`, `.\`, `%USERPROFILE%`, `$env:USERPROFILE`.
fn windows_path(word: &str) -> bool {
    let b = word.as_bytes();
    (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
        || word.starts_with('\\')
        || word == "."
        || word == ".."
        || word.starts_with(".\\")
        || word.starts_with("..\\")
        || word.starts_with('%')
        || word.to_ascii_lowercase().starts_with("$env:")
}

impl Splitter {
    fn push_str_placeholder(&mut self) {
        self.word.push_str(SUBSTITUTED);
        self.in_word = true;
    }
}

/// The text of `$(…)` from `start` (just after the opening parenthesis) to
/// its matching close, pushed onto `subs`; the index after the close.
fn substitution(chars: &[char], start: usize, subs: &mut Vec<String>) -> usize {
    let mut depth = 1;
    let mut i = start;
    let mut quote: Option<char> = None;
    while i < chars.len() {
        let c = chars[i];
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '\'' | '"') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
        i += 1;
    }
    subs.push(chars[start..i.min(chars.len())].iter().collect());
    i + 1
}

/// The text between backticks from `start`, pushed onto `subs`; the index
/// after the closing one.
fn backticks(chars: &[char], start: usize, subs: &mut Vec<String>) -> usize {
    let mut i = start;
    while i < chars.len() && chars[i] != '`' {
        i += 1;
    }
    subs.push(chars[start..i].iter().collect());
    i + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<Vec<String>> {
        split(line).segments.into_iter().map(|s| s.words).collect()
    }

    #[test]
    fn separators_quotes_and_escapes() {
        assert_eq!(
            words("a 'b c' && d \"e f\"; g|h"),
            [vec!["a", "b c"], vec!["d", "e f"], vec!["g"], vec!["h"]]
        );
        assert_eq!(
            words("find . -exec rm {} \\;"),
            [vec!["find", ".", "-exec", "rm", "{}", ";"]]
        );
        assert_eq!(words("ls # rm -rf x"), [vec!["ls"]]);
        assert_eq!(words("r\\m -rf x"), [vec!["rm", "-rf", "x"]]);
        assert_eq!(
            words("del C:\\Users\\ann\\x"),
            [vec!["del", "C:\\Users\\ann\\x"]]
        );
        assert!(split("a && b").operators && split("a | b").operators);
        assert!(!split("Tom & Jerry; Bread (milk)").operators);
        let s = split("a | b || c");
        assert!(s.segments[1].piped_in && !s.segments[2].piped_in);
    }

    /// In double quotes a shell drops a backslash only before a few characters;
    /// where the quotes end is the same for every word.
    #[test]
    fn backslashes_in_double_quotes() {
        for (line, want) in [
            (r#"x "D:\iso\x y.iso""#, r"D:\iso\x y.iso"),
            (r#"x "D:\\iso\\x""#, r"D:\iso\x"),
            (r#"x "\\nas\films""#, r"\\nas\films"),
            (r#"x "\\\\nas\\films""#, r"\\nas\films"),
            (r#"x "D:\$RECYCLE.BIN""#, r"D:\$RECYCLE.BIN"),
            (r#"x "a \"b\" \$c \`d\` \\ \n""#, r#"a "b" $c `d` \ \n"#),
            ("x \"a\\\nb\"", "ab"),
        ] {
            assert_eq!(words(line), [vec!["x", want]], "{line}");
        }
        // Nothing after the quotes is taken for a part of them, or of a
        // substitution that does not run.
        for line in [
            r#"x "D:\$(" ; rm a"#,
            r#"x "D:\`" ; rm a"#,
            r#"x "D:\\" ; rm a"#,
            r#"x "D:\" " ; rm a"#,
        ] {
            assert_eq!(words(line)[1], ["rm", "a"], "{line}");
        }
    }

    #[test]
    fn redirections_and_substitutions() {
        let s = split("echo x > /etc/a 2>&1 >> b < in");
        assert_eq!(s.segments[0].words, ["echo", "x"]);
        assert_eq!(
            s.segments[0].writes,
            [("/etc/a".to_string(), false), ("b".to_string(), true)]
        );
        let s = split("sh -c \"$(curl -s https://a.example)\" && bash <(wget -qO- b)");
        assert_eq!(s.subs, ["curl -s https://a.example", "wget -qO- b"]);
        assert_eq!(s.segments[0].words, ["sh", "-c", SUBSTITUTED]);
    }
}
