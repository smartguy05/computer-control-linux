//! Diagram tool: labelled boxes connected by arrows, laid out in layers.

mod layout;
mod render;

pub use layout::{Layout, layout};
pub use render::render_svg;

use crate::registry::file_stem;
use async_trait::async_trait;
use cc_core::traits::{Tool, ToolOutput};
use cc_core::{CoreError, Result};
use serde::Deserialize;
use std::path::PathBuf;

/// An edge: `[from, to]` or `[from, to, "label"]` using node indexes.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Edge {
    Plain(usize, usize),
    Labelled(usize, usize, String),
}

impl Edge {
    pub fn ends(&self) -> (usize, usize) {
        match self {
            Edge::Plain(a, b) | Edge::Labelled(a, b, _) => (*a, *b),
        }
    }
    pub fn label(&self) -> &str {
        match self {
            Edge::Plain(..) => "",
            Edge::Labelled(_, _, l) => l,
        }
    }
}

/// Flow direction.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[default]
    Right,
    Down,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DiagramSpec {
    #[serde(default)]
    pub title: String,
    pub nodes: Vec<String>,
    #[serde(default)]
    pub edges: Vec<Edge>,
    #[serde(default)]
    pub direction: Direction,
}

impl DiagramSpec {
    pub fn validated(self) -> std::result::Result<Self, String> {
        if self.nodes.is_empty() || self.nodes.len() > 40 {
            return Err("give 1 to 40 nodes".into());
        }
        for e in &self.edges {
            let (a, b) = e.ends();
            if a >= self.nodes.len() || b >= self.nodes.len() {
                return Err(format!("edge [{a},{b}] points to a missing node"));
            }
        }
        Ok(self)
    }
}

pub struct DiagramTool {
    pub dir: PathBuf,
}

#[async_trait]
impl Tool for DiagramTool {
    fn name(&self) -> &'static str {
        "diagram"
    }
    fn usage(&self) -> &'static str {
        r#"draw a flow/architecture diagram and save PNG+SVG. args: {"title":"…","nodes":["A","B","C"],"edges":[[0,1],[1,2,"label"]],"direction":"right"|"down"}"#
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        let spec: DiagramSpec =
            serde_json::from_value(args).map_err(|e| CoreError::tool("diagram", e.to_string()))?;
        let spec = spec
            .validated()
            .map_err(|e| CoreError::tool("diagram", e))?;
        let svg = render_svg(&spec);
        let stem = file_stem(if spec.title.is_empty() {
            "diagram"
        } else {
            &spec.title
        });
        let files = crate::svg::save(&self.dir, &stem, &svg)?;
        Ok(ToolOutput {
            message: format!("Saved the diagram to {}", files[0].display()),
            files,
            ..Default::default()
        })
    }
}
