//! Matching a user's (often spoken) words to an installed app. Pure and shared:
//! every [`crate::traits::AppLauncher`] lists its apps as
//! [`AppEntry`]s (from `.desktop` files on Linux, shortcuts on Windows) and
//! the same rules pick one, so "calculator" means the same app everywhere.

use crate::traits::AppEntry;

/// Best match for `query`: the exact name, then the generic name or the end of
/// the id (without `.desktop` or `.lnk`), then a name prefix, then a part of the
/// name or generic name, then a keyword. Case does not matter. `None` for an
/// empty query or no match. Ties go to the last entry, as before.
pub fn find_best<'a>(entries: &'a [AppEntry], query: &str) -> Option<&'a AppEntry> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return None;
    }
    entries
        .iter()
        .map(|e| (score(e, &q), e))
        .filter(|(s, _)| *s > 0)
        .max_by_key(|(s, _)| *s)
        .map(|(_, e)| e)
}

/// How well `e` matches the lower-case, trimmed query `q` (0: not at all).
fn score(e: &AppEntry, q: &str) -> u8 {
    let name = e.name.to_lowercase();
    let generic = e.generic_name.as_deref().unwrap_or("").to_lowercase();
    if name == q {
        5
    } else if generic == q || id_stem(&e.id).ends_with(q) {
        4
    } else if name.starts_with(q) {
        3
    } else if name.contains(q) || generic.contains(q) {
        2
    } else if e.keywords.iter().any(|k| k == q) {
        1
    } else {
        0
    }
}

/// The id in lower case without its `.desktop` (Linux) or `.lnk` (Windows
/// shortcut) ending.
fn id_stem(id: &str) -> String {
    let id = id.to_lowercase();
    let id = id.trim_end_matches(".desktop");
    id.strip_suffix(".lnk").unwrap_or(id).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, name: &str, generic: Option<&str>, keywords: &[&str]) -> AppEntry {
        AppEntry {
            id: id.into(),
            path: format!("/a/{id}").into(),
            name: name.into(),
            generic_name: generic.map(Into::into),
            keywords: keywords.iter().map(|k| k.to_string()).collect(),
        }
    }

    fn apps() -> Vec<AppEntry> {
        vec![
            app(
                "org.gnome.Calculator.desktop",
                "Calculator",
                Some("Calculator"),
                &["math", "arithmetic"],
            ),
            app(
                "firefox.desktop",
                "Firefox Web Browser",
                Some("Web Browser"),
                &[],
            ),
        ]
    }

    #[test]
    fn finds_by_name_id_generic_name_and_keyword() {
        let all = apps();
        let id = |q: &str| find_best(&all, q).map(|e| e.id.clone());
        assert_eq!(id("calculator").unwrap(), "org.gnome.Calculator.desktop");
        assert_eq!(id("Calculator").unwrap(), "org.gnome.Calculator.desktop");
        assert_eq!(id("firefox").unwrap(), "firefox.desktop");
        assert_eq!(id("web browser").unwrap(), "firefox.desktop");
        assert_eq!(id("math").unwrap(), "org.gnome.Calculator.desktop");
        assert_eq!(id("  calculator "), id("calculator"));
    }

    #[test]
    fn nothing_for_no_match_or_empty_words() {
        let all = apps();
        assert!(find_best(&all, "gimp").is_none());
        assert!(find_best(&all, "  ").is_none());
        assert!(find_best(&[], "calculator").is_none());
    }

    #[test]
    fn the_exact_name_beats_a_prefix_and_a_prefix_beats_a_part() {
        let all = vec![
            app("a.desktop", "Text Editor Pro", None, &[]),
            app("b.desktop", "Text Editor", None, &[]),
            app("c.desktop", "My Text Editor", None, &[]),
        ];
        assert_eq!(find_best(&all, "text editor").unwrap().id, "b.desktop");
        let all = vec![
            app("c.desktop", "My Text Editor", None, &[]),
            app("a.desktop", "Text Editor Pro", None, &[]),
        ];
        assert_eq!(find_best(&all, "text editor").unwrap().id, "a.desktop");
    }

    #[test]
    fn a_keyword_only_matches_whole() {
        let all = apps();
        assert!(find_best(&all, "arith").is_none());
        assert_eq!(find_best(&all, "arithmetic").unwrap().name, "Calculator");
    }

    /// Windows lists apps by their Start menu shortcuts: the shortcut's name
    /// counts like a `.desktop` id does.
    #[test]
    fn shortcut_ids_match_without_their_extension() {
        let all = vec![app("Visual Studio Code.lnk", "Code", None, &[])];
        assert_eq!(
            find_best(&all, "visual studio code").unwrap().id,
            "Visual Studio Code.lnk"
        );
    }
}
