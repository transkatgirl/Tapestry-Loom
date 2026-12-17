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
    tokenizer::format::{SpecialTokens, configure_tokenizer, continuation_tokenizer},
};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(default)]
pub struct TokenizerSettings {
    pub send_bos: bool,
    pub allow_fim: bool,
    pub allow_mask: bool,
    pub parse_special: bool,
}

impl Default for TokenizerSettings {
    fn default() -> Self {
        Self {
            send_bos: true,
            allow_fim: true,
            allow_mask: true,
            parse_special: true,
        }
    }
}

impl TokenizerSettings {
    pub fn ui(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.send_bos, "Apply BOS")
            .on_hover_text("Controls whether or not BOS tokens are applied. Disable this if your inference backend always adds a BOS token to requests.");

        ui.checkbox(&mut self.allow_fim, "Allow FIM")
            .on_hover_text("Enable or disable FIM. Some tokenizer configurations can cause FIM to be mistakenly enabled for models which don't support it.");

        /*ui.checkbox(&mut self.allow_mask, "Allow token masking")
        .on_hover_text("Enable or disable token masking. Some tokenizer configurations can cause token masking to be mistakenly enabled for models which don't support it.");*/

        ui.checkbox(&mut self.parse_special, "Parse special tokens")
            .on_hover_text("Controls whether or not special tokens written as text (such as <|endoftext|>) are converted into their token IDs.");
    }
    pub async fn tokenize(
        &self,
        prefix: Vec<PromptSegment>,
        suffix: Option<Vec<PromptSegment>>,
        masks: Option<Vec<Range<usize>>>,
        model: Ulid,
        cache: &InferenceCache,
    ) -> Result<TokenizerOutput, anyhow::Error> {
        if suffix.is_some() && masks.is_some() {
            return Err(anyhow!("FIM cannot be combined with token masking"));
        }

        let tokenizer = cache.tokenizer(model, self.parse_special).await?;

        if suffix.is_some() && (tokenizer.special_tokens.fim.is_none() || !self.allow_fim) {
            return Err(anyhow!("The specified tokenizer does not support FIM"));
        }

        if masks.is_some() && (tokenizer.special_tokens.mask.is_none() || !self.allow_mask) {
            return Err(anyhow!("The specified tokenizer does not support masking"));
        }

        let model = LongId::new(model.0).unwrap();

        let send_bos = self.send_bos;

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
            let stop_tokens = tokenizer
                .special_tokens
                .stop_tokens(suffix.is_some())
                .collect();

            let prefix = tokenize(prefix, masks.unwrap_or_default(), true)?;

            if let Some(suffix) = suffix
                && let Some(fim) = &tokenizer.special_tokens.fim
            {
                let suffix = tokenize(suffix, vec![], !fim.skip_suffix_leading_space)?;

                tokenized.extend(fim.format(
                    &send_bos.then_some(tokenizer.special_tokens.bos).flatten(),
                    &tokenizer.special_tokens.eos,
                    &prefix,
                    &suffix,
                ));
            } else {
                if let Some(bos) = tokenizer.special_tokens.bos
                    && send_bos
                {
                    tokenized.push(bos);
                }

                tokenized.extend(prefix);
            }

            Ok(TokenizerOutput {
                tokenized,
                stop_tokens,
            })
        })
        .await?
    }
}

pub struct TokenizerOutput {
    pub tokenized: Vec<u32>,
    pub stop_tokens: Vec<u32>,
}

pub struct Tokenizer {
    tokenizer: HFTokenizer,
    continuation_tokenizer: Option<HFTokenizer>,
    special_tokens: SpecialTokens,
}

impl Tokenizer {
    pub fn load(root: &Path, parse_special: bool) -> Result<Self, anyhow::Error> {
        let mut tokenizer: HFTokenizer =
            serde_json::from_slice(&fs::read(root.join("tokenizer.json"))?)?;
        let tokenizer_config =
            serde_json::from_slice(&fs::read(root.join("tokenizer_config.json"))?)?;

        configure_tokenizer(&mut tokenizer)?;

        tokenizer.set_encode_special_tokens(!parse_special);

        let continuation_tokenizer = continuation_tokenizer(&tokenizer)?;

        Ok(Self {
            special_tokens: SpecialTokens::from_config(
                &tokenizer,
                &continuation_tokenizer,
                tokenizer_config,
            ),
            continuation_tokenizer,
            tokenizer,
        })
    }
    pub fn parse_special(&self) -> bool {
        !self.tokenizer.get_encode_special_tokens()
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
                self.encode_invalid(bytes, invalid_start..position, prepend, &mut tokens)?;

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

        self.encode_invalid(bytes, invalid_start..position, prepend, &mut tokens)?;

        let mut covered = 0;

        for (_, range) in &mut tokens {
            range.start = range.start.min(covered);
            covered = covered.max(range.end);
        }

        if let Some((_, range)) = tokens.last_mut() {
            range.end = range.end.max(bytes.len());
        }

        Ok(tokens)
    }
    fn encode_invalid(
        &self,
        bytes: &[u8],
        range: Range<usize>,
        prepend: bool,
        output: &mut Vec<(u32, Range<usize>)>,
    ) -> Result<(), anyhow::Error> {
        if range.is_empty() {
            return Ok(());
        }

        let offset = range.start;

        let prefix = self
            .special_tokens
            .dummy_prefix
            .as_deref()
            .filter(|_| prepend && offset == 0);

        self.special_tokens
            .byte
            .as_ref()
            .ok_or_else(|| anyhow!("The specified tokenizer cannot encode invalid UTF-8"))?
            .encode(&self.tokenizer, &bytes[range], offset, prefix, output)
    }
}
