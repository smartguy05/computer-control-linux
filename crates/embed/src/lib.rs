//! Local sentence embeddings: bge-small-en-v1.5 (quantized) through ONNX Runtime.
//! Runs on the CPU and never touches the network; `scripts/download-models.sh`
//! fetches the model files.

use cc_core::traits::Embedder;
use cc_core::{CoreError, Result};
use fastembed::{
    InitOptionsUserDefined, Pooling, QuantizationMode, TextEmbedding, TokenizerFiles,
    UserDefinedEmbeddingModel,
};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The model's folder name under the data folder's `models/`.
pub const MODEL: &str = "bge-small-en-v1.5";

/// Requests and memories are a sentence or two.
const MAX_TOKENS: usize = 256;

/// `~/.local/share/cclinux/models/bge-small-en-v1.5`
pub fn default_dir() -> Result<PathBuf> {
    Ok(cc_core::config::data_dir()?.join("models").join(MODEL))
}

/// The embedding model, loaded in memory.
pub struct LocalEmbedder {
    model: Mutex<TextEmbedding>,
}

fn err(e: impl std::fmt::Display) -> CoreError {
    CoreError::Model(format!("embeddings: {e}"))
}

impl LocalEmbedder {
    /// Load the model files from `dir`.
    pub fn load(dir: &Path) -> Result<Self> {
        let read = |name: &str| {
            std::fs::read(dir.join(name))
                .map_err(|e| err(format!("{}: {e}", dir.join(name).display())))
        };
        let model = UserDefinedEmbeddingModel::new(
            read("model_quantized.onnx")?,
            TokenizerFiles {
                tokenizer_file: read("tokenizer.json")?,
                config_file: read("config.json")?,
                special_tokens_map_file: read("special_tokens_map.json")?,
                tokenizer_config_file: read("tokenizer_config.json")?,
            },
        )
        .with_pooling(Pooling::Cls)
        .with_quantization(QuantizationMode::Dynamic);
        // Two threads are plenty for one sentence, and leave the CPU to the user.
        let options = InitOptionsUserDefined::new()
            .with_max_length(MAX_TOKENS)
            .with_intra_threads(2);
        let model = TextEmbedding::try_new_from_user_defined(model, options).map_err(err)?;
        Ok(Self {
            model: Mutex::new(model),
        })
    }
}

impl Embedder for LocalEmbedder {
    fn id(&self) -> &str {
        MODEL
    }

    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        // One at a time: dynamic quantization makes a vector depend slightly on its
        // batch, and stored vectors should not.
        let mut model = self.model.lock().map_err(err)?;
        texts
            .iter()
            .map(|t| {
                let mut v = model.embed([t], None).map_err(err)?;
                v.pop().ok_or_else(|| err("no vector returned"))
            })
            .collect()
    }
}
