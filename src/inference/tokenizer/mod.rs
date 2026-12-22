use std::{fs, ops::Range, path::Path};

use anyhow::{Error, anyhow};
use eframe::egui::Ui;
use serde::{Deserialize, Serialize};
use tapestry_weave::LongId;
use tokenizers::{Encoding, Tokenizer as HFTokenizer};
use tokio::task;
use ulid::Ulid;

pub mod format;

// TODO: Update to tokenizers 1.0
// Currently stuck on missing offsets API (See https://huggingface.co/docs/tokenizers/main/en/roadmap)

use crate::inference::{
    PromptSegment,
    shared::InferenceCache,
    tokenizer::format::{Continuation, SpecialTokens, configure_tokenizer},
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

        if masks
            .as_ref()
            .is_some_and(|masks| masks.iter().any(Range::is_empty))
        {
            return Err(anyhow!("Token masks cannot be empty"));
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
                let mut last = None;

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

                for segment in segments
                    .into_iter()
                    .map(|segment| segment.into_tokens(model))
                    .chain([Ok(Vec::new())])
                {
                    match segment {
                        Ok(tokens) => {
                            if !sum.is_empty() {
                                let prepend = last.map_or(prepend, |t| {
                                    tokenizer
                                        .continuation
                                        .as_ref()
                                        .is_some_and(|c| c.prepends_after(t))
                                });

                                tokenized.extend(tokenizer.encode(&sum, prepend)?.into_iter().map(
                                    |(token, range)| {
                                        apply_mask(token, range.start + base..range.end + base)
                                    },
                                ));

                                base += sum.len();
                                sum.clear();
                            }

                            let len = tokens.last().map(|(_, range)| range.end).unwrap_or(0);

                            if let Some((token, _)) = tokens.last() {
                                last = Some(*token);
                            }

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
                let suffix = tokenize(
                    suffix,
                    vec![],
                    !(fim.skip_suffix_leading_space
                        && tokenizer
                            .continuation
                            .as_ref()
                            .is_some_and(|c| c.dummy_prefix.is_some())),
                )?;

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
    continuation: Option<Continuation>,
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

        Ok(Self {
            special_tokens: SpecialTokens::from_config(&tokenizer, tokenizer_config),
            continuation: Continuation::new(&tokenizer)?,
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
                tokens.extend(self.encode_valid(valid, position, prepend)?);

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
    fn encode_valid(
        &self,
        text: &str,
        offset: usize,
        prepend: bool,
    ) -> Result<Vec<(u32, Range<usize>)>, anyhow::Error> {
        let collect = |encoding: tokenizers::Result<Encoding>| {
            encoding
                .map(|encoding| {
                    encoding
                        .get_ids()
                        .iter()
                        .copied()
                        .zip(encoding.get_offsets().iter().copied())
                        .map(|(id, (start, end))| (id, offset + start..offset + end))
                        .collect()
                })
                .map_err(Error::from_boxed)
        };

        let Some(continuation) = self
            .continuation
            .as_ref()
            .filter(|_| !(prepend && offset == 0))
        else {
            return collect(self.tokenizer.encode(text, false));
        };

        let mut tokens = collect(continuation.tokenizer.encode(text, false))?;

        if let Some(index) = tokens
            .iter()
            .position(|(id, _)| continuation.normalizer_prepends_after(*id))
        {
            let mut full = collect(self.tokenizer.encode(text, false))?;

            if let Some(full_index) = full.iter().position(|token| *token == tokens[index]) {
                tokens.splice(index.., full.drain(full_index..));
            }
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

        let prefix = self.continuation.as_ref().and_then(|continuation| {
            continuation.dummy_prefix.as_deref().filter(|_| {
                output.last().map_or(prepend && offset == 0, |(token, _)| {
                    continuation.prepends_after(*token)
                })
            })
        });

        self.special_tokens
            .byte
            .as_ref()
            .ok_or_else(|| anyhow!("The specified tokenizer cannot encode invalid UTF-8"))?
            .encode(&self.tokenizer, &bytes[range], offset, prefix, output)
    }
}
