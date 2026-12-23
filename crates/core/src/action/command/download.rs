//! Downloads (`wget`, `curl`, `Invoke-WebRequest`): from which site, saved
//! where.

use super::paths;
use super::programs::check_outside;
use super::split::SUBSTITUTED;
use super::{Ctx, Found, Warning};
use crate::action::about::{Place, UNUSUAL_SITE};

/// `wget`, `curl` and their kin: from which site, saved where.
pub(super) fn found(args: &[String], ctx: &Ctx) -> Found {
    // Options whose value is the next word.
    const OUT: &[&str] = &[
        "-O",
        "-o",
        "--output",
        "--output-document",
        "-OutFile",
        "-outfile",
        "-Destination",
    ];
    const DIR: &[&str] = &["-P", "--directory-prefix", "-d", "--dir"];
    const VALUED: &[&str] = &[
        "-A",
        "-H",
        "-u",
        "-e",
        "-X",
        "-d",
        "--data",
        "--header",
        "--user-agent",
        "-U",
        "-T",
        "--tries",
        "-w",
    ];
    let mut url = None;
    let mut out: Option<String> = None;
    let mut dir: Option<String> = None;
    let mut i = 0;
    while let Some(a) = args.get(i) {
        let (flag, value) = match a.split_once('=') {
            Some((f, v)) if f.starts_with('-') => (f, Some(v.to_string())),
            _ => (a.as_str(), None),
        };
        // `-qO-`, `-qO file`: short flags run together.
        let short_out = flag.starts_with('-')
            && !flag.starts_with("--")
            && flag.ends_with('O')
            && flag.len() > 2;
        if OUT.contains(&flag) || DIR.contains(&flag) || short_out {
            let v = value.or_else(|| {
                i += 1;
                args.get(i).cloned()
            });
            if DIR.contains(&flag) {
                dir = v;
            } else {
                out = v;
            }
        } else if VALUED.contains(&flag) && value.is_none() {
            i += 1;
        } else if !a.starts_with('-') && url.is_none() {
            url = Some(a.clone());
        }
        i += 1;
    }
    let host = url.as_deref().and_then(site);
    let mut f = Found::known(match &host {
        Some(h) => format!("download a file from {h}"),
        None => "download something".to_string(),
    });
    warn_unusual(host.as_deref(), &mut f);
    f.downloads = true;
    let saved = out.as_deref().filter(|o| *o != "-");
    if let Some(target) = saved.or(dir.as_deref()) {
        check_outside(&[target], ctx, &mut f);
        if paths::is_disk(target) {
            f.warnings.insert(Warning::ErasesDisk);
        }
    }
    let name = saved
        .map(|o| paths::name(o, ctx.home))
        .or_else(|| url.as_deref().and_then(file_of_url))
        .unwrap_or_else(|| "a file".into());
    let from = host.map(|h| format!(" from {h}")).unwrap_or_default();
    let into = saved
        .and_then(|o| paths::into_folder(o, ctx.home))
        .or_else(|| {
            dir.as_deref()
                .map(|d| format!("into {}", folder_words(d, ctx)))
        })
        .map(|w| format!(" {w}"))
        .unwrap_or_default();
    if let Some(s) = &mut f.said {
        s.detail = format!("download {name}{from}{into}");
    }
    f
}

fn folder_words(dir: &str, ctx: &Ctx) -> String {
    match paths::name(dir, ctx.home).as_str() {
        "your home folder" => "your home folder".into(),
        n => format!("the {n} folder"),
    }
}

/// A site said as [`UNUSUAL_SITE`] is warned of: it may only look like the
/// site he knows.
pub(super) fn warn_unusual(host: Option<&str>, f: &mut Found) {
    if host == Some(UNUSUAL_SITE) {
        f.warnings.insert(Warning::UnusualSite);
    }
}

/// The site of a link, with or without its `https://` ("x.example"), or
/// [`UNUSUAL_SITE`].
pub(super) fn site(url: &str) -> Option<String> {
    let u = url.trim();
    let u = if u.contains("://") {
        u.to_string()
    } else {
        format!("https://{u}")
    };
    match Place::site_of(&u)? {
        Place::Site(h) if h.contains('.') || h == UNUSUAL_SITE => Some(h),
        _ => None,
    }
}

/// The file a link names ("Fedora-41.iso" of `https://a/b/Fedora-41.iso?x=1`).
fn file_of_url(url: &str) -> Option<String> {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let path = rest.split(['?', '#']).next()?;
    let (_, last) = path.rsplit_once('/')?;
    let last = crate::uri::percent_decode(last);
    (last.contains('.') && last.chars().any(char::is_alphanumeric) && !last.contains(SUBSTITUTED))
        .then(|| paths::name(&last, None))
}
