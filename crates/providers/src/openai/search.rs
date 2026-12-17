//! `web_search` tool: answers a lookup (weather, news, scores, prices, facts) with
//! OpenAI's hosted web search, so the assistant need not drive a browser for it.

use crate::http;
use async_trait::async_trait;
use cc_core::traits::{Tool, ToolOutput};
use cc_core::{CoreError, Result};
use serde_json::{Value, json};

/// Sources listed after the answer, at most.
const MAX_SOURCES: usize = 3;

pub struct WebSearch {
    key: String,
    model: String,
    base: String,
}

impl WebSearch {
    pub fn new(key: String, model: String, base: Option<String>) -> Self {
        Self {
            key,
            model,
            base: base
                .unwrap_or_else(|| super::DEFAULT_BASE.into())
                .trim_end_matches('/')
                .to_string(),
        }
    }
}

/// Remove inline markdown citations: "x ([site](url))." becomes "x.", and a bare
/// "[site](url)" becomes "site". Sources are listed separately.
pub fn strip_links(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        let Some(mid) = rest[open..].find("](").map(|i| open + i) else {
            break;
        };
        let Some(close) = rest[mid..].find(')').map(|i| mid + i) else {
            break;
        };
        let label = &rest[open + 1..mid];
        let mut before = &rest[..open];
        let mut after = &rest[close + 1..];
        // "(" + link + ")" is a citation: drop it with its parentheses.
        let cited = before.ends_with('(') && after.starts_with(')');
        if cited {
            before = before[..before.len() - 1].trim_end();
            after = &after[1..];
        }
        out.push_str(before);
        if !cited {
            out.push_str(label);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The answer text and its cited sources from a Responses API reply.
pub fn answer(reply: &Value) -> Option<(String, Vec<(String, String)>)> {
    let mut text = String::new();
    let mut sources: Vec<(String, String)> = Vec::new();
    for item in reply["output"].as_array()? {
        if item["type"] != "message" {
            continue;
        }
        for part in item["content"].as_array().into_iter().flatten() {
            if part["type"] != "output_text" {
                continue;
            }
            text.push_str(part["text"].as_str().unwrap_or_default());
            for a in part["annotations"].as_array().into_iter().flatten() {
                if a["type"] == "url_citation"
                    && let Some(url) = a["url"].as_str()
                    && !sources.iter().any(|(_, u)| u == url)
                {
                    let title = a["title"].as_str().unwrap_or(url).to_string();
                    sources.push((title, url.to_string()));
                }
            }
        }
    }
    let text = strip_links(text.trim()).trim().to_string();
    (!text.is_empty()).then_some((text, sources))
}

#[async_trait]
impl Tool for WebSearch {
    fn name(&self) -> &'static str {
        "web_search"
    }
    fn usage(&self) -> &'static str {
        "look something up on the web (weather, news, scores, prices, opening hours, facts) and get a short answer with sources. Use this instead of opening a browser for questions; when the user says show me / open / pull up, open it on screen instead. args: {\"query\":string}"
    }
    async fn run(&self, args: Value) -> Result<ToolOutput> {
        let query = args["query"].as_str().unwrap_or_default().trim();
        if query.is_empty() {
            return Err(CoreError::InvalidAction("web_search needs a query".into()));
        }
        let body = json!({
            "model": self.model,
            "tools": [{"type": "web_search"}],
            "instructions": "Answer in two or three short, plain sentences suitable for reading aloud. No markdown, no URLs in the text.",
            "input": query,
        });
        let headers = [("authorization", format!("Bearer {}", self.key))];
        let reply = http::post_json(&format!("{}/responses", self.base), &headers, &body).await?;
        let (text, sources) = answer(&reply)
            .ok_or_else(|| CoreError::Model("web search returned no answer".into()))?;
        let mut message = text;
        if !sources.is_empty() {
            let list: Vec<String> = sources
                .iter()
                .take(MAX_SOURCES)
                .map(|(t, u)| format!("{t} <{u}>"))
                .collect();
            message.push_str(&format!("\n(sources: {})", list.join("; ")));
        }
        Ok(ToolOutput {
            message,
            ..ToolOutput::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_markdown_citations() {
        assert_eq!(
            strip_links("Snow likely. ([wunderground.com](https://w.example/x?a=1))"),
            "Snow likely."
        );
        assert_eq!(
            strip_links("See [NWS](https://nws.example) for more."),
            "See NWS for more."
        );
        assert_eq!(strip_links("No links here [1]."), "No links here [1].");
    }

    #[test]
    fn extracts_answer_and_unique_sources() {
        let reply = json!({"output":[
            {"type":"web_search_call","status":"completed"},
            {"type":"message","content":[{"type":"output_text","text":"It is 41°F and cloudy in Chicago.",
              "annotations":[
                {"type":"url_citation","url":"https://weather.example/chi","title":"Chicago weather"},
                {"type":"url_citation","url":"https://weather.example/chi","title":"dup"}]}]}]});
        let (text, sources) = answer(&reply).unwrap();
        assert_eq!(text, "It is 41°F and cloudy in Chicago.");
        assert_eq!(
            sources,
            vec![(
                "Chicago weather".to_string(),
                "https://weather.example/chi".to_string()
            )]
        );
        assert!(answer(&json!({"output":[]})).is_none());
    }
}
