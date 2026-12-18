//! `generate_image` tool: a picture from a description, made by OpenAI or Gemini
//! and saved where the other tools save theirs.

use crate::http;
use async_trait::async_trait;
use base64::Engine;
use cc_core::config::ProviderKind;
use cc_core::traits::{Tool, ToolOutput};
use cc_core::{CoreError, Result};
use serde_json::{Value, json};
use std::path::PathBuf;

/// Longest description accepted.
pub const MAX_PROMPT_CHARS: usize = 2000;

/// The picture's proportions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Square,
    Wide,
    Tall,
}

impl Shape {
    fn parse(v: &Value) -> Self {
        match v
            .as_str()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "wide" | "landscape" => Self::Wide,
            "tall" | "portrait" => Self::Tall,
            _ => Self::Square,
        }
    }
}

/// Request body for OpenAI's `POST /images/generations`.
pub fn openai_body(model: &str, prompt: &str, shape: Shape) -> Value {
    let size = match shape {
        Shape::Square => "1024x1024",
        Shape::Wide => "1536x1024",
        Shape::Tall => "1024x1536",
    };
    json!({"model": model, "prompt": prompt, "size": size, "output_format": "png"})
}

/// Request body for Gemini's `generateContent` with an image model.
pub fn gemini_body(prompt: &str, shape: Shape) -> Value {
    let ratio = match shape {
        Shape::Square => "1:1",
        Shape::Wide => "16:9",
        Shape::Tall => "9:16",
    };
    json!({
        "contents": [{"parts": [{"text": prompt}]}],
        "generationConfig": {
            "responseModalities": ["TEXT", "IMAGE"],
            "imageConfig": {"aspectRatio": ratio},
        },
    })
}

/// The base64 picture and its file extension in an OpenAI reply.
pub fn openai_image(reply: &Value) -> Option<(&str, &'static str)> {
    let data = reply["data"][0]["b64_json"].as_str()?;
    Some((
        data,
        extension(reply["output_format"].as_str().unwrap_or("png")),
    ))
}

/// The base64 picture and its file extension in a Gemini reply.
pub fn gemini_image(reply: &Value) -> Option<(&str, &'static str)> {
    reply["candidates"][0]["content"]["parts"]
        .as_array()?
        .iter()
        .find_map(|part| {
            // The REST API answers in camelCase; snake_case is accepted too.
            let inline = [&part["inlineData"], &part["inline_data"]]
                .into_iter()
                .find(|v| v.is_object())?;
            let mime = inline["mimeType"]
                .as_str()
                .or_else(|| inline["mime_type"].as_str())
                .unwrap_or("image/png");
            Some((inline["data"].as_str()?, extension(mime)))
        })
}

fn extension(kind: &str) -> &'static str {
    match kind.rsplit('/').next().unwrap_or_default() {
        "jpeg" | "jpg" => "jpg",
        "webp" => "webp",
        _ => "png",
    }
}

/// A file name from the title, with the time so nothing is overwritten.
fn file_name(title: &str, ext: &str) -> String {
    let slug: String = title
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
        .chars()
        .take(40)
        .collect();
    let slug = if slug.is_empty() {
        "image".to_string()
    } else {
        slug
    };
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{slug}-{secs}.{ext}")
}

/// Makes pictures with one provider.
pub struct ImageTool {
    provider: ProviderKind,
    key: String,
    model: String,
    base: String,
    /// Where pictures are saved.
    dir: PathBuf,
}

impl ImageTool {
    /// `None` for a provider that cannot make pictures.
    pub fn new(
        provider: ProviderKind,
        key: String,
        model: String,
        base: Option<String>,
        dir: PathBuf,
    ) -> Option<Self> {
        let default = match provider {
            ProviderKind::OpenAi => crate::openai::DEFAULT_BASE,
            ProviderKind::Gemini => crate::gemini::DEFAULT_BASE,
            _ => return None,
        };
        Some(Self {
            provider,
            key,
            model,
            base: base
                .unwrap_or_else(|| default.into())
                .trim_end_matches('/')
                .to_string(),
            dir,
        })
    }

    async fn request(&self, prompt: &str, shape: Shape) -> Result<(Vec<u8>, &'static str)> {
        let (reply, found);
        let image = if self.provider == ProviderKind::Gemini {
            let url = format!("{}/models/{}:generateContent", self.base, self.model);
            let headers = [("x-goog-api-key", self.key.clone())];
            reply = http::post_json(&url, &headers, &gemini_body(prompt, shape)).await?;
            found = gemini_image(&reply);
            found
        } else {
            let url = format!("{}/images/generations", self.base);
            let headers = [("authorization", format!("Bearer {}", self.key))];
            let body = openai_body(&self.model, prompt, shape);
            reply = http::post_json(&url, &headers, &body).await?;
            found = openai_image(&reply);
            found
        };
        let (data, ext) =
            image.ok_or_else(|| CoreError::Model("the provider returned no picture".into()))?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(data.trim())
            .map_err(|e| CoreError::Model(format!("bad picture data: {e}")))?;
        Ok((bytes, ext))
    }
}

#[async_trait]
impl Tool for ImageTool {
    fn name(&self) -> &'static str {
        "generate_image"
    }
    fn usage(&self) -> &'static str {
        "make a picture from a description (an illustration, photo, logo, icon, wallpaper) and show it on screen. Only when the user asks for a picture; each one costs money. For numbers use chart, for boxes and arrows use diagram. args: {\"prompt\":string describing the picture in detail,\"title\":short name,\"shape\":\"square\"|\"wide\"|\"tall\"}"
    }
    async fn run(&self, args: Value) -> Result<ToolOutput> {
        let prompt = args["prompt"].as_str().unwrap_or_default().trim();
        if prompt.is_empty() {
            return Err(CoreError::InvalidAction(
                "generate_image needs a prompt".into(),
            ));
        }
        if prompt.chars().count() > MAX_PROMPT_CHARS {
            return Err(CoreError::InvalidAction(format!(
                "the prompt is longer than {MAX_PROMPT_CHARS} characters"
            )));
        }
        let title = args["title"].as_str().unwrap_or_default().trim();
        let (bytes, ext) = self.request(prompt, Shape::parse(&args["shape"])).await?;
        let io = |e: std::io::Error| CoreError::Tool {
            name: "generate_image".into(),
            message: format!("could not save the picture: {e}"),
        };
        tokio::fs::create_dir_all(&self.dir).await.map_err(io)?;
        let path = self.dir.join(file_name(
            if title.is_empty() { prompt } else { title },
            ext,
        ));
        tokio::fs::write(&path, bytes).await.map_err(io)?;
        Ok(ToolOutput {
            message: format!("Picture saved to {} and shown on screen", path.display()),
            files: vec![path],
            ..ToolOutput::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_carry_the_shape() {
        let b = openai_body("m", "a fox", Shape::Wide);
        assert_eq!(b["size"], "1536x1024");
        assert_eq!(b["model"], "m");
        let g = gemini_body("a fox", Shape::Tall);
        assert_eq!(g["generationConfig"]["imageConfig"]["aspectRatio"], "9:16");
        assert_eq!(g["contents"][0]["parts"][0]["text"], "a fox");
        assert_eq!(Shape::parse(&json!("Landscape")), Shape::Wide);
        assert_eq!(Shape::parse(&Value::Null), Shape::Square);
    }

    #[test]
    fn finds_the_picture_in_replies() {
        let o = json!({"data":[{"b64_json":"QUJD"}],"output_format":"webp"});
        assert_eq!(openai_image(&o), Some(("QUJD", "webp")));
        assert_eq!(openai_image(&json!({"data":[]})), None);
        let g = json!({"candidates":[{"content":{"parts":[
            {"text":"Here it is"},
            {"inlineData":{"mimeType":"image/jpeg","data":"QUJD"}}]}}]});
        assert_eq!(gemini_image(&g), Some(("QUJD", "jpg")));
        let snake = json!({"candidates":[{"content":{"parts":[
            {"inline_data":{"mime_type":"image/png","data":"QUJD"}}]}}]});
        assert_eq!(gemini_image(&snake), Some(("QUJD", "png")));
        assert_eq!(
            gemini_image(&json!({"candidates":[{"content":{"parts":[{"text":"no"}]}}]})),
            None
        );
    }

    #[test]
    fn names_files_after_the_title() {
        let n = file_name("Red Fox / snow!", "png");
        assert!(n.starts_with("red-fox-snow-") && n.ends_with(".png"), "{n}");
        assert!(file_name("", "jpg").starts_with("image-"));
    }
}
