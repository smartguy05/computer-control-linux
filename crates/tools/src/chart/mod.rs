//! Chart tool: bar, line and pie charts saved as SVG + PNG.

mod render;

pub use render::render_svg;

use crate::registry::file_stem;
use async_trait::async_trait;
use cc_core::traits::{Tool, ToolOutput};
use cc_core::{CoreError, Result};
use serde::Deserialize;
use std::path::PathBuf;

/// Chart kinds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Bar,
    Line,
    Pie,
}

/// One named series of values.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Series {
    #[serde(default)]
    pub name: String,
    pub values: Vec<f64>,
}

/// What the model sends.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ChartSpec {
    #[serde(default)]
    pub kind: Kind,
    #[serde(default)]
    pub title: String,
    pub labels: Vec<String>,
    /// Shorthand for a single series.
    #[serde(default)]
    pub values: Vec<f64>,
    #[serde(default)]
    pub series: Vec<Series>,
}

impl ChartSpec {
    /// Normalise `values` into `series` and check lengths.
    pub fn validated(mut self) -> std::result::Result<Self, String> {
        if self.series.is_empty() {
            if self.values.is_empty() {
                return Err("give values or series".into());
            }
            self.series.push(Series {
                name: String::new(),
                values: std::mem::take(&mut self.values),
            });
        }
        if self.labels.is_empty() || self.labels.len() > 60 {
            return Err("give 1 to 60 labels".into());
        }
        for s in &self.series {
            if s.values.len() != self.labels.len() {
                return Err(format!(
                    "series `{}` has {} values for {} labels",
                    s.name,
                    s.values.len(),
                    self.labels.len()
                ));
            }
            if s.values.iter().any(|v| !v.is_finite()) {
                return Err("values must be finite numbers".into());
            }
        }
        if self.kind == Kind::Pie && self.series[0].values.iter().any(|v| *v < 0.0) {
            return Err("pie values cannot be negative".into());
        }
        Ok(self)
    }
}

pub struct ChartTool {
    pub dir: PathBuf,
}

#[async_trait]
impl Tool for ChartTool {
    fn name(&self) -> &'static str {
        "chart"
    }
    fn usage(&self) -> &'static str {
        r#"draw a chart and save PNG+SVG. args: {"kind":"bar"|"line"|"pie","title":"…","labels":["Q1","Q2"],"values":[3,5]} or "series":[{"name":"2025","values":[…]}] for several. Read numbers from the screen or the user's selection; never invent data."#
    }
    async fn run(&self, args: serde_json::Value) -> Result<ToolOutput> {
        let spec: ChartSpec =
            serde_json::from_value(args).map_err(|e| CoreError::tool("chart", e.to_string()))?;
        let spec = spec.validated().map_err(|e| CoreError::tool("chart", e))?;
        let svg = render_svg(&spec);
        let stem = file_stem(if spec.title.is_empty() {
            "chart"
        } else {
            &spec.title
        });
        let files = crate::svg::save(&self.dir, &stem, &svg)?;
        Ok(ToolOutput {
            message: format!("Saved the chart to {}", files[0].display()),
            files,
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn validates_specs() {
        let ok: ChartSpec =
            serde_json::from_value(json!({"labels":["a","b"],"values":[1,2]})).unwrap();
        assert_eq!(ok.validated().unwrap().series.len(), 1);
        let bad: ChartSpec =
            serde_json::from_value(json!({"labels":["a"],"values":[1,2]})).unwrap();
        assert!(bad.validated().is_err());
        let neg: ChartSpec =
            serde_json::from_value(json!({"kind":"pie","labels":["a"],"values":[-1]})).unwrap();
        assert!(neg.validated().is_err());
    }

    #[tokio::test]
    async fn writes_files() {
        let dir = std::env::temp_dir().join(format!("cclinux-chart-{}", std::process::id()));
        let tool = ChartTool { dir: dir.clone() };
        let out = tool
            .run(json!({"kind":"line","title":"Sales","labels":["a","b","c"],
            "series":[{"name":"x","values":[1,3,2]},{"name":"y","values":[2,2,4]}]}))
            .await
            .unwrap();
        assert_eq!(out.files.len(), 2);
        assert!(out.files.iter().all(|f| f.exists()));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
