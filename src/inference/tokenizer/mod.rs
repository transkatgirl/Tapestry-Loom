use anyhow::anyhow;
use eframe::egui::Ui;
use serde::{Deserialize, Serialize};
use tapestry_weave::LongId;

use crate::inference::{PromptSegment, shared::InferenceCache};

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq, Eq)]
pub enum TokenizerConfig {
    #[default]
    None,
    Tokenizers {},
}

impl TokenizerConfig {
    pub fn ui(&mut self, ui: &mut Ui) {
        // TODO
    }
    pub fn should_tokenize(&self) -> bool {
        match self {
            Self::None => false,
            Self::Tokenizers { .. } => true,
        }
    }
    pub fn tokenize(
        &self,
        prefix: Vec<PromptSegment>,
        suffix: Option<Vec<PromptSegment>>,
        model_identifier: LongId,
        cache: &InferenceCache,
    ) -> Result<Vec<u64>, anyhow::Error> {
        let Self::Tokenizers {} = self else {
            return Err(anyhow!("No tokenizer loaded"));
        };

        for segment in prefix {
            match segment.into_tokens(model_identifier) {
                Ok(tokens) => {}
                Err(bytes) => {}
            }
        }

        for segment in suffix {}

        // TODO

        todo!()
    }
}
