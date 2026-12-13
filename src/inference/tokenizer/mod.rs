use std::{fs, ops::Range, path::Path};

use anyhow::{Error, anyhow};
use eframe::egui::Ui;
use serde::{Deserialize, Serialize};
use tapestry_weave::LongId;
use tokenizers::Tokenizer as HFTokenizer;
use tokio::task;
use ulid::Ulid;

pub mod format;

use crate::inference::{
    PromptSegment,
    shared::InferenceCache,
    tokenizer::format::{SpecialTokens, continuation_tokenizer},
};

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq, Eq)]
pub enum TokenizerSettings {
    #[default]
    None,
    Tokenizers {
        send_bos: bool,
        allow_fim: bool,
        allow_mask: bool,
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
    ) -> Result<Vec<u32>, anyhow::Error> {
        let Self::Tokenizers {
            send_bos,
            allow_fim,
            allow_mask,
        } = self.clone()
        else {
            return Err(anyhow!("No tokenizer loaded"));
        };

        if suffix.is_some() && masks.is_some() {
            return Err(anyhow!("FIM cannot be combined with token masking"));
        }

        let tokenizer = cache.tokenizer(model).await?;

        if suffix.is_some() && (tokenizer.special_tokens.fim.is_none() || !allow_fim) {
            return Err(anyhow!("The specified tokenizer does not support FIM"));
        }

        if masks.is_some() && (tokenizer.special_tokens.mask.is_none() || !allow_mask) {
            return Err(anyhow!("The specified tokenizer does not support masking"));
        }

        let model = LongId::new(model.0).unwrap();

        task::spawn_blocking(move || {
            let tokenize = |segments: Vec<PromptSegment>,
                            masks: Vec<Range<usize>>,
                            prepend: bool| {
                let mut tokenized = Vec::new();
                let mut sum = Vec::new();

                let mut base = 0;
                let apply_mask = |token: u32, range: Range<usize>| {
                    if masks
                        .iter()
                        .any(|m| m.start < range.end && range.start < m.end)
                        && let Some(mask) = tokenizer.special_tokens.mask
                    {
                        mask
                    } else {
                        token
                    }
                };

                for segment in segments {
                    match segment.into_tokens(model) {
                        Ok(tokens) => {
                            if !sum.is_empty() {
                                tokenized.extend(
                                    tokenizer
                                        .encode(&sum, prepend && tokenized.is_empty())?
                                        .into_iter()
                                        .map(|(token, range)| {
                                            apply_mask(token, range.start + base..range.end + base)
                                        }),
                                );

                                base += sum.len();
                                sum.clear();
                            }

                            let len = tokens.last().map(|(_, range)| range.end).unwrap_or(0);

                            tokenized.extend(tokens.into_iter().map(|(token, range)| {
                                apply_mask(token, range.start + base..range.end + base)
                            }));

                            base += len;
                        }
                        Err(bytes) => {
                            sum.extend(bytes);
                        }
                    }
                }

                if !sum.is_empty() {
                    tokenized.extend(
                        tokenizer
                            .encode(&sum, prepend && tokenized.is_empty())?
                            .into_iter()
                            .map(|(token, range)| {
                                apply_mask(token, range.start + base..range.end + base)
                            }),
                    );
                }

                Ok::<_, Error>(tokenized)
            };

            let mut tokenized = Vec::new();

            let prefix = tokenize(prefix, masks.unwrap_or_default(), true)?;

            if let Some(suffix) = suffix
                && let Some(fim) = &tokenizer.special_tokens.fim
            {
                let suffix = tokenize(suffix, vec![], !fim.skip_suffix_leading_space)?;

                tokenized.extend(fim.format(&prefix, &suffix));
            } else {
                if let Some(bos) = tokenizer.special_tokens.bos
                    && send_bos
                {
                    tokenized.push(bos);
                }

                tokenized.extend(prefix);
            }

            Ok(tokenized)
        })
        .await?
    }
}

pub struct Tokenizer {
    tokenizer: HFTokenizer,
    continuation_tokenizer: Option<HFTokenizer>,
    special_tokens: SpecialTokens,
}

impl Tokenizer {
    pub fn load(root: &Path) -> Result<Self, anyhow::Error> {
        let mut tokenizer: HFTokenizer =
            serde_json::from_slice(&fs::read(root.join("tokenizer.json"))?)?;
        let tokenizer_config =
            serde_json::from_slice(&fs::read(root.join("tokenizer_config.json"))?)?;

        tokenizer
            .with_truncation(None)
            .map_err(Error::from_boxed)?
            .with_padding(None);

        Ok(Self {
            special_tokens: SpecialTokens::from_config(&tokenizer, tokenizer_config),
            continuation_tokenizer: continuation_tokenizer(&tokenizer)?,
            tokenizer,
        })
    }
    fn encode(
        &self,
        bytes: &[u8],
        prepend: bool,
    ) -> Result<Vec<(u32, Range<usize>)>, anyhow::Error> {
        let mut tokens = Vec::new();
        let mut position = 0;
        let mut invalid_start = 0;

        for chunk in bytes.utf8_chunks() {
            let valid = chunk.valid();

            if !valid.is_empty() {
                self.encode_invalid(bytes, invalid_start..position, &mut tokens)?;

                let encoding = if prepend && position == 0 {
                    &self.tokenizer
                } else {
                    self.continuation_tokenizer
                        .as_ref()
                        .unwrap_or(&self.tokenizer)
                }
                .encode(valid, false)
                .map_err(Error::from_boxed)?;

                tokens.extend(
                    encoding
                        .get_ids()
                        .iter()
                        .zip(encoding.get_offsets())
                        .map(|(&id, &(start, end))| (id, position + start..position + end)),
                );

                position += valid.len();
                invalid_start = position;
            }

            position += chunk.invalid().len();
        }

        self.encode_invalid(bytes, invalid_start..position, &mut tokens)?;

        Ok(tokens)
    }
    fn encode_invalid(
        &self,
        bytes: &[u8],
        range: Range<usize>,
        output: &mut Vec<(u32, Range<usize>)>,
    ) -> Result<(), anyhow::Error> {
        if range.is_empty() {
            return Ok(());
        }

        let offset = range.start;

        self.special_tokens
            .byte
            .as_ref()
            .ok_or_else(|| anyhow!("The specified tokenizer cannot encode invalid UTF-8"))?
            .encode(&self.tokenizer, &bytes[range], offset, output);

        Ok(())
    }
}
