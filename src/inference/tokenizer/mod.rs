use std::{fs, ops::Range, path::Path};

use anyhow::anyhow;
use eframe::egui::Ui;
use serde::{Deserialize, Serialize};
use tapestry_weave::LongId;
use tokenizers::Tokenizer as HFTokenizer;
use tokio::task;
use ulid::Ulid;

pub mod format;

use crate::inference::{PromptSegment, shared::InferenceCache, tokenizer::format::SpecialTokens};

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq, Eq)]
pub enum TokenizerSettings {
    #[default]
    None,
    Tokenizers {
        send_special_tokens: bool,
        override_special: Option<SpecialTokens>,
    },
}

impl TokenizerSettings {
    pub fn ui(&mut self, ui: &mut Ui) {
        // TODO
    }
    pub fn should_tokenize(&self) -> bool {
        match self {
            Self::None => false,
            Self::Tokenizers { .. } => true,
        }
    }
    pub async fn tokenize(
        &self,
        prefix: Vec<PromptSegment>,
        suffix: Option<Vec<PromptSegment>>,
        masks: Option<Vec<Range<usize>>>,
        model: Ulid,
        cache: &InferenceCache,
    ) -> Result<Vec<u64>, anyhow::Error> {
        let Self::Tokenizers {
            send_special_tokens,
            override_special,
        } = self.clone()
        else {
            return Err(anyhow!("No tokenizer loaded"));
        };

        let tokenizer = cache.tokenizer(model).await?;

        let model = LongId::new(model.0).unwrap();

        task::spawn_blocking(move || {
            let mut tokenized = Vec::new();
            let mut sum = String::new();

            for segment in prefix {
                match segment.into_tokens(model) {
                    Ok(tokens) => {
                        if !sum.is_empty() {
                            // TODO
                        }

                        tokenized.extend(tokens);
                    }
                    Err(bytes) => {}
                }
            }

            if !sum.is_empty() {
                // TODO
            }

            for segment in suffix {}

            // TODO

            Ok(tokenized)
        })
        .await?
    }
}

pub struct Tokenizer {
    tokenizer: HFTokenizer,
    special_tokens: SpecialTokens,
}

impl Tokenizer {
    pub fn load(root: &Path) -> Result<Self, anyhow::Error> {
        let tokenizer = serde_json::from_slice(&fs::read(root.join("tokenizer.json"))?)?;
        let tokenizer_config =
            serde_json::from_slice(&fs::read(root.join("tokenizer_config.json"))?)?;

        Ok(Self {
            special_tokens: SpecialTokens::from_config(&tokenizer, tokenizer_config),
            tokenizer,
        })
    }
}
