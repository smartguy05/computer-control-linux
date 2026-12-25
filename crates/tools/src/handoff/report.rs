//! The report page a background task leaves behind: one self-contained HTML file
//! with the request, summary, findings with links and the last screenshot.
//! Everything from the model or the web is escaped.

use super::HandOff;
use base64::Engine;
use std::path::{Path, PathBuf};

/// Escape text for HTML element content and attribute values.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

fn link(url: &str, text: &str) -> String {
    format!(
        r#"<a href="{}" rel="noreferrer">{}</a>"#,
        escape(url),
        escape(text)
    )
}

const STYLE: &str = "body{font:16px/1.5 system-ui,sans-serif;max-width:46rem;margin:2.5rem auto;padding:0 1.25rem;color:#1d1d1f;background:#fafafa}\
h1{font-size:1.5rem;margin:0 0 .25rem}.meta{color:#6e6e73;font-size:.9rem;margin:0 0 1.5rem}\
.summary{font-size:1.15rem;margin:0 0 1.5rem}ul{padding-left:1.2rem}li{margin:.4rem 0}\
a{color:#0a58ca}img{max-width:100%;border:1px solid #ddd;border-radius:8px;margin-top:1rem}\
.open{display:inline-block;margin:0 0 1.5rem;padding:.5rem .9rem;border-radius:8px;background:#0a58ca;color:#fff;text-decoration:none}\
@media(prefers-color-scheme:dark){body{background:#1c1c1e;color:#f2f2f7}.meta{color:#98989d}a{color:#6ea8fe}img{border-color:#3a3a3c}}";

/// The report as HTML (pure, for tests).
pub fn render(request: &str, h: &HandOff, seconds: u64) -> String {
    let mut body = String::new();
    body.push_str(&format!("<h1>{}</h1>\n", escape(&h.title)));
    body.push_str(&format!(
        "<p class=\"meta\">You asked: “{}” · took {}</p>\n",
        escape(request),
        took(seconds)
    ));
    body.push_str(&format!(
        "<p class=\"summary\">{}</p>\n",
        escape(&h.summary)
    ));
    if let Some(u) = &h.url {
        body.push_str(&format!(
            r#"<a class="open" href="{}" rel="noreferrer">Open the page</a>"#,
            escape(u)
        ));
        body.push('\n');
    }
    if !h.findings.is_empty() {
        body.push_str("<h2>Findings</h2>\n<ul>\n");
        for f in &h.findings {
            let item = match &f.url {
                Some(u) => format!("{} ({})", escape(&f.text), link(u, &host(u))),
                None => escape(&f.text),
            };
            body.push_str(&format!("<li>{item}</li>\n"));
        }
        body.push_str("</ul>\n");
    }
    if let Some(jpeg) = &h.screenshot {
        let b64 = base64::engine::general_purpose::STANDARD.encode(jpeg);
        body.push_str(&format!(
            "<h2>Where it ended</h2>\n<img alt=\"The background desktop when the task finished\" src=\"data:image/jpeg;base64,{b64}\">\n"
        ));
    }
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; style-src 'unsafe-inline'\">\
<title>{}</title><style>{STYLE}</style></head>\n<body>\n{body}</body></html>\n",
        escape(&h.title)
    )
}

fn took(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds} s"),
        _ => format!("{} min {} s", seconds / 60, seconds % 60),
    }
}

/// The link's host, for a short label.
fn host(url: &str) -> String {
    url.split("://")
        .nth(1)
        .and_then(|r| r.split('/').next())
        .unwrap_or(url)
        .trim_start_matches("www.")
        .to_string()
}

/// Write the report under `dir/reports/` and return its path.
pub fn write(dir: &Path, request: &str, h: &HandOff, seconds: u64) -> std::io::Result<PathBuf> {
    let reports = dir.join("reports");
    std::fs::create_dir_all(&reports)?;
    let path = reports.join(format!("{}.html", crate::registry::file_stem(&h.title)));
    std::fs::write(&path, render(request, h, seconds))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::super::Finding;
    use super::*;

    fn sample() -> HandOff {
        HandOff {
            summary: "Found <b>3</b> flights; the cheapest is $212.".into(),
            title: "Flights to Denver".into(),
            url: Some("https://example.com/f?a=1&b=\"2\"".into()),
            file: None,
            findings: vec![
                Finding {
                    text: "United 6:05 am".into(),
                    url: Some("https://www.united.com/x".into()),
                },
                Finding {
                    text: "<script>alert(1)</script>".into(),
                    url: None,
                },
            ],
            screenshot: Some(vec![0xff, 0xd8, 0xff]),
        }
    }

    #[test]
    fn escapes_everything_from_the_model() {
        let html = render("find <flights>", &sample(), 75);
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("Found &lt;b&gt;3&lt;/b&gt;"));
        assert!(html.contains("find &lt;flights&gt;"));
        assert!(html.contains(r#"href="https://example.com/f?a=1&amp;b=&quot;2&quot;""#));
        assert!(html.contains("1 min 15 s"));
    }

    #[test]
    fn links_findings_and_embeds_the_screenshot() {
        let html = render("x", &sample(), 5);
        assert!(
            html.contains(
                "(<a href=\"https://www.united.com/x\" rel=\"noreferrer\">united.com</a>)"
            )
        );
        assert!(html.contains("src=\"data:image/jpeg;base64,/9j/\""));
        assert!(html.contains("Content-Security-Policy"));
        assert!(html.contains("Open the page"));
    }

    #[test]
    fn writes_into_reports() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(dir.path(), "x", &sample(), 1).unwrap();
        assert!(path.starts_with(dir.path().join("reports")));
        assert!(path.to_string_lossy().ends_with(".html"));
        assert!(
            std::fs::read_to_string(path)
                .unwrap()
                .contains("Flights to Denver")
        );
    }
}
