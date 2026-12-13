use std::{mem, ops::Range, slice};

use hf_chat_template::{TokenField, TokenizerConfig};
use serde_json::{Value, from_value};
use tapestry_weave::universal_weave::indexmap::IndexMap;
use tokenizers::{
    Model, NormalizerWrapper, PreTokenizerWrapper, Tokenizer as HFTokenizer,
    decoders::metaspace::PrependScheme, normalizers::Sequence,
};

#[derive(Debug, Clone, Copy)]
enum LookupPiece {
    Bos,
    //Eos,
    Token(&'static str),
    Prefix,
    Suffix,
}

#[derive(Debug, Clone, Copy)]
struct KnownFIMFormat {
    template: &'static [LookupPiece],
    stop: &'static [&'static str],
    skip_suffix_leading_space: bool,

    markers: &'static [&'static str],
}

const KNOWN_FIM_FORMATS: &[KnownFIMFormat] = &[
    // Mellum
    KnownFIMFormat {
        template: &[
            LookupPiece::Token("<fim_suffix>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<fim_prefix>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<fim_middle>"),
        ],
        stop: &[],
        skip_suffix_leading_space: false,
        markers: &["<filename>", "<assistant>", "<think>"],
    },
    // StarCoder, StarCoder2, CodeQwen1.5, Granite Code, Stable Code, Refact
    KnownFIMFormat {
        template: &[
            LookupPiece::Token("<fim_prefix>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<fim_suffix>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<fim_middle>"),
        ],
        stop: &["<|endoftext|>", "<file_sep>"],
        skip_suffix_leading_space: false,
        markers: &[],
    },
    // SantaCoder
    KnownFIMFormat {
        template: &[
            LookupPiece::Token("<fim-prefix>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<fim-suffix>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<fim-middle>"),
        ],
        stop: &["<|endoftext|>"],
        skip_suffix_leading_space: false,
        markers: &[],
    },
    // CodeGemma
    KnownFIMFormat {
        template: &[
            LookupPiece::Bos,
            LookupPiece::Token("<|fim_prefix|>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<|fim_suffix|>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<|fim_middle|>"),
        ],
        stop: &["<|file_separator|>"],
        skip_suffix_leading_space: false,
        markers: &["<|file_separator|>"],
    },
    // Qwen2.5-Coder
    KnownFIMFormat {
        template: &[
            LookupPiece::Token("<|fim_prefix|>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<|fim_suffix|>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<|fim_middle|>"),
        ],
        stop: &[
            "<|fim_pad|>",
            "<|repo_name|>",
            "<|file_sep|>",
            "<|endoftext|>",
            "<|im_end|>",
        ],
        skip_suffix_leading_space: false,
        markers: &[],
    },
    // DeepSeek-Coder, DeepSeek-Coder-V2-Lite, DeepSeek-V3
    KnownFIMFormat {
        template: &[
            LookupPiece::Bos,
            LookupPiece::Token("<｜fim▁begin｜>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<｜fim▁hole｜>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<｜fim▁end｜>"),
        ],
        stop: &["<｜end▁of▁sentence｜>"],
        skip_suffix_leading_space: false,
        markers: &[],
    },
    // Code Llama
    KnownFIMFormat {
        template: &[
            LookupPiece::Bos,
            LookupPiece::Token("▁<PRE>"),
            LookupPiece::Prefix,
            LookupPiece::Token("▁<SUF>"),
            LookupPiece::Suffix,
            LookupPiece::Token("▁<MID>"),
        ],
        stop: &["▁<EOT>"],
        skip_suffix_leading_space: true,
        markers: &[],
    },
    KnownFIMFormat {
        template: &[
            LookupPiece::Token("<PRE>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<SUF>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<MID>"),
        ],
        stop: &["<EOT>"],
        skip_suffix_leading_space: false,
        markers: &[],
    },
    // aiXcoder
    KnownFIMFormat {
        template: &[
            LookupPiece::Bos,
            LookupPiece::Token("▁<AIX-SPAN-PRE>"),
            LookupPiece::Token("▁<AIX-SPAN-POST>"),
            LookupPiece::Suffix,
            LookupPiece::Token("▁<AIX-SPAN-MIDDLE>"),
            LookupPiece::Prefix,
        ],
        stop: &[],
        skip_suffix_leading_space: true,
        markers: &[],
    },
    // Seed-Coder
    KnownFIMFormat {
        template: &[
            LookupPiece::Token("<[fim-suffix]>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<[fim-prefix]>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<[fim-middle]>"),
        ],
        stop: &[],
        skip_suffix_leading_space: false,
        markers: &[],
    },
    // Codestral
    KnownFIMFormat {
        template: &[
            LookupPiece::Bos,
            LookupPiece::Token("[SUFFIX]"),
            LookupPiece::Suffix,
            LookupPiece::Token("[PREFIX]"),
            LookupPiece::Prefix,
        ],
        stop: &["</s>"],
        skip_suffix_leading_space: true,
        markers: &[],
    },
    // InCoder
    KnownFIMFormat {
        template: &[
            LookupPiece::Token("<|endoftext|>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<|mask:0|>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<|mask:1|>"),
            LookupPiece::Token("<|mask:0|>"),
        ],
        stop: &["<|endofmask|>"],
        skip_suffix_leading_space: false,
        markers: &[],
    },
    // CodeGen2, CodeGen2.5
    KnownFIMFormat {
        template: &[
            LookupPiece::Prefix,
            LookupPiece::Token("<mask_1>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<|endoftext|>"),
            LookupPiece::Token("<sep>"),
            LookupPiece::Token("<mask_1>"),
        ],
        stop: &["<eom>"],
        skip_suffix_leading_space: false,
        markers: &[],
    },
    // GLM-4.5
    KnownFIMFormat {
        template: &[
            LookupPiece::Token("<|code_prefix|>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<|code_suffix|>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<|code_middle|>"),
        ],
        stop: &[],
        skip_suffix_leading_space: false,
        markers: &[],
    },
    // PLaMo-3
    KnownFIMFormat {
        template: &[
            LookupPiece::Bos,
            LookupPiece::Token("<|plamo:fim_prefix|>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<|plamo:fim_suffix|>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<|plamo:fim_middle|>"),
        ],
        stop: &["<|plamo:file_separator|>"],
        skip_suffix_leading_space: false,
        markers: &[],
    },
    // Falcon-H1-Tiny-Coder
    KnownFIMFormat {
        template: &[
            LookupPiece::Token("<|prefix|>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<|suffix|>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<|middle|>"),
        ],
        stop: &["<|end_of_text|>"],
        skip_suffix_leading_space: false,
        markers: &[],
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FIMPiece {
    Token(u32),
    Prefix,
    Suffix,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FIMFormat {
    pub template: Vec<FIMPiece>,
    pub stop: Vec<u32>,
    pub skip_suffix_leading_space: bool,
}

impl FIMFormat {
    fn from_config(tokenizer: &HFTokenizer, tokenizer_config: &TokenizerConfig) -> Option<Self> {
        let bos = tokenizer_config
            .bos_token
            .as_ref()
            .and_then(|t| t.as_str())
            .and_then(|t| tokenizer.token_to_id(t));

        let eos = tokenizer_config
            .eos_token
            .as_ref()
            .and_then(|t| t.as_str())
            .and_then(|t| tokenizer.token_to_id(t));

        KNOWN_FIM_FORMATS
            .iter()
            .find_map(|format| format.resolve(tokenizer, bos, eos))
    }
    pub fn format<'a>(
        &'a self,
        prefix: &'a [u32],
        suffix: &'a [u32],
    ) -> impl Iterator<Item = u32> + 'a {
        self.template
            .iter()
            .flat_map(|piece| match piece {
                FIMPiece::Token(token) => slice::from_ref(token),
                FIMPiece::Prefix => prefix,
                FIMPiece::Suffix => suffix,
            })
            .copied()
    }
}

// copied from llama.cpp's src/llama-vocab.cpp
const FIM_AUX_STOP: &[&str] = &[
    "<|fim_pad|>",
    "<fim-pad>",
    "<fim_pad>",
    "<PAD>",
    "[PAD]",
    "<|fim_repo|>",
    "<|repo_name|>",
    "<fim-repo>",
    "<REPO>",
    "<reponame>",
    "<|file_sep|>",
    "<|plamo:file_separator|>",
];

impl KnownFIMFormat {
    fn resolve(
        &self,
        tokenizer: &HFTokenizer,
        bos: Option<u32>,
        _eos: Option<u32>,
    ) -> Option<FIMFormat> {
        for marker in self.markers {
            tokenizer.token_to_id(marker)?;
        }

        let mut template = Vec::with_capacity(self.template.len());
        let mut stop = Vec::with_capacity(self.stop.len() + self.template.len());

        for piece in self.template {
            match piece {
                LookupPiece::Bos => template.extend(bos.map(FIMPiece::Token)),
                //LookupPiece::Eos => template.extend(eos.map(FIMPiece::Token)),
                LookupPiece::Token(token) => {
                    let token = tokenizer.token_to_id(token)?;

                    template.push(FIMPiece::Token(token));
                    stop.push(token);
                }
                LookupPiece::Prefix => template.push(FIMPiece::Prefix),
                LookupPiece::Suffix => template.push(FIMPiece::Suffix),
            }
        }

        stop.extend(
            self.stop
                .iter()
                .chain(FIM_AUX_STOP)
                .filter_map(|token| tokenizer.token_to_id(token)),
        );

        stop.sort_unstable();
        stop.dedup();
        stop.shrink_to_fit();

        Some(FIMFormat {
            template,
            stop,
            skip_suffix_leading_space: self.skip_suffix_leading_space
                && tokenizer
                    .encode("a", false)
                    .ok()
                    .and_then(|encoding| {
                        encoding
                            .get_tokens()
                            .first()
                            .map(|token| token.starts_with(['▁', 'Ġ']))
                    })
                    .unwrap_or(false),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecialTokens {
    pub bos: Option<u32>,
    pub eos: Option<u32>,
    pub unk: Option<u32>,
    pub pad: Option<u32>,
    pub cls: Option<u32>,
    pub sep: Option<u32>,
    pub mask: Option<u32>,
    pub fim: Option<FIMFormat>,
    pub byte: Option<ByteTokens>,
    pub other_special: Vec<u32>,
    pub other_stop: Vec<u32>,
}

impl SpecialTokens {
    pub fn from_config(tokenizer: &HFTokenizer, mut tokenizer_config: TokenizerConfig) -> Self {
        let token_to_id = |t: &TokenField| t.as_str().and_then(|t| tokenizer.token_to_id(t));
        let parse_extra = |v: Value| {
            if v.is_array() {
                from_value::<Vec<TokenField>>(v).ok().map(|a| {
                    a.into_iter()
                        .filter_map(|v| v.as_str().map(|v| v.to_string()))
                        .collect::<Vec<String>>()
                })
            } else {
                from_value::<IndexMap<String, TokenField>>(v)
                    .map(|i| {
                        i.into_values()
                            .filter_map(|v| v.as_str().map(|v| v.to_string()))
                            .collect()
                    })
                    .ok()
            }
        };

        Self {
            bos: tokenizer_config.bos_token.as_ref().and_then(token_to_id),
            eos: tokenizer_config.eos_token.as_ref().and_then(token_to_id),
            unk: tokenizer_config.unk_token.as_ref().and_then(token_to_id),
            pad: tokenizer_config.pad_token.as_ref().and_then(token_to_id),
            fim: FIMFormat::from_config(tokenizer, &tokenizer_config),
            byte: ByteTokens::from_tokenizer(tokenizer),
            cls: tokenizer_config
                .extra
                .remove("cls_token")
                .and_then(|v| from_value(v).ok())
                .as_ref()
                .and_then(token_to_id),
            sep: tokenizer_config
                .extra
                .remove("sep_token")
                .and_then(|v| from_value(v).ok())
                .as_ref()
                .and_then(token_to_id),
            mask: tokenizer_config
                .extra
                .remove("mask_token")
                .and_then(|v| from_value(v).ok())
                .as_ref()
                .and_then(token_to_id),
            other_special: {
                let mut other_special = Vec::from_iter(
                    tokenizer_config
                        .extra
                        .remove("extra_special_tokens")
                        .and_then(parse_extra)
                        .into_iter()
                        .flatten()
                        .chain(
                            tokenizer_config
                                .extra
                                .remove("additional_special_tokens")
                                .and_then(parse_extra)
                                .into_iter()
                                .flatten(),
                        )
                        .chain(
                            tokenizer_config
                                .extra
                                .into_iter()
                                .filter(|(k, _)| k.ends_with("_token"))
                                .filter_map(|(_, v)| {
                                    from_value::<TokenField>(v)
                                        .ok()
                                        .and_then(|v| v.as_str().map(|v| v.to_string()))
                                }),
                        )
                        .filter_map(|t| tokenizer.token_to_id(&t))
                        .chain(
                            tokenizer
                                .get_added_tokens_decoder()
                                .into_iter()
                                .filter(|(_, v)| v.special)
                                .map(|(k, _)| k),
                        ),
                );

                other_special.sort_unstable();
                other_special.dedup();

                other_special
            },
            other_stop: Vec::new(), // TODO
        }
    }
    pub fn stop_tokens(&self) -> impl Iterator<Item = u32> {
        self.eos
            .into_iter()
            .chain(self.fim.iter().flat_map(|f| f.stop.iter().copied()))
            .chain(self.other_stop.iter().copied())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ByteTokens {
    SentencePiece([u32; 256]),
    ByteLevel([u32; 256]),
}

const BYTE_LEVEL_CHARS: [char; 256] = [
    'Ā', 'ā', 'Ă', 'ă', 'Ą', 'ą', 'Ć', 'ć', 'Ĉ', 'ĉ', 'Ċ', 'ċ', 'Č', 'č', 'Ď', 'ď', 'Đ', 'đ', 'Ē',
    'ē', 'Ĕ', 'ĕ', 'Ė', 'ė', 'Ę', 'ę', 'Ě', 'ě', 'Ĝ', 'ĝ', 'Ğ', 'ğ', 'Ġ', '!', '"', '#', '$', '%',
    '&', '\'', '(', ')', '*', '+', ',', '-', '.', '/', '0', '1', '2', '3', '4', '5', '6', '7', '8',
    '9', ':', ';', '<', '=', '>', '?', '@', 'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'J', 'K',
    'L', 'M', 'N', 'O', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z', '[', '\\', ']', '^',
    '_', '`', 'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q',
    'r', 's', 't', 'u', 'v', 'w', 'x', 'y', 'z', '{', '|', '}', '~', 'ġ', 'Ģ', 'ģ', 'Ĥ', 'ĥ', 'Ħ',
    'ħ', 'Ĩ', 'ĩ', 'Ī', 'ī', 'Ĭ', 'ĭ', 'Į', 'į', 'İ', 'ı', 'Ĳ', 'ĳ', 'Ĵ', 'ĵ', 'Ķ', 'ķ', 'ĸ', 'Ĺ',
    'ĺ', 'Ļ', 'ļ', 'Ľ', 'ľ', 'Ŀ', 'ŀ', 'Ł', 'ł', '¡', '¢', '£', '¤', '¥', '¦', '§', '¨', '©', 'ª',
    '«', '¬', 'Ń', '®', '¯', '°', '±', '²', '³', '´', 'µ', '¶', '·', '¸', '¹', 'º', '»', '¼', '½',
    '¾', '¿', 'À', 'Á', 'Â', 'Ã', 'Ä', 'Å', 'Æ', 'Ç', 'È', 'É', 'Ê', 'Ë', 'Ì', 'Í', 'Î', 'Ï', 'Ð',
    'Ñ', 'Ò', 'Ó', 'Ô', 'Õ', 'Ö', '×', 'Ø', 'Ù', 'Ú', 'Û', 'Ü', 'Ý', 'Þ', 'ß', 'à', 'á', 'â', 'ã',
    'ä', 'å', 'æ', 'ç', 'è', 'é', 'ê', 'ë', 'ì', 'í', 'î', 'ï', 'ð', 'ñ', 'ò', 'ó', 'ô', 'õ', 'ö',
    '÷', 'ø', 'ù', 'ú', 'û', 'ü', 'ý', 'þ', 'ÿ',
];

impl ByteTokens {
    fn from_tokenizer(tokenizer: &HFTokenizer) -> Option<Self> {
        let model = tokenizer.get_model();

        let lookup = |name: &dyn Fn(u8) -> String| {
            let mut ids = [0; 256];

            for byte in 0..=255 {
                ids[byte as usize] = model.token_to_id(&name(byte))?;
            }

            Some(ids)
        };

        lookup(&|byte| format!("<0x{byte:02X}>"))
            .map(Self::SentencePiece)
            .or_else(|| {
                lookup(&|byte| BYTE_LEVEL_CHARS[byte as usize].to_string()).map(Self::ByteLevel)
            })
    }
    pub fn encode(
        &self,
        tokenizer: &HFTokenizer,
        bytes: &[u8],
        offset: usize,
        output: &mut Vec<(u32, Range<usize>)>,
    ) {
        if matches!(self, Self::ByteLevel(_)) && bytes.len() > 1 {
            let mapped: String = bytes
                .iter()
                .map(|byte| BYTE_LEVEL_CHARS[*byte as usize])
                .collect();

            if let Ok(tokens) = tokenizer.get_model().tokenize(&mapped) {
                let mut position = offset;

                output.extend(tokens.into_iter().map(|token| {
                    let len = mapped[token.offsets.0..token.offsets.1].chars().count();
                    let range = position..position + len;
                    position += len;

                    (token.id, range)
                }));

                assert_eq!(position, offset + bytes.len());

                return;
            }
        }

        let (Self::SentencePiece(ids) | Self::ByteLevel(ids)) = self;

        output.extend(
            bytes
                .iter()
                .enumerate()
                .map(|(i, byte)| (ids[*byte as usize], offset + i..offset + i + 1)),
        );
    }
}

pub fn continuation_tokenizer(
    tokenizer: &HFTokenizer,
) -> Result<Option<HFTokenizer>, anyhow::Error> {
    let mut changed = false;

    let normalizer = tokenizer
        .get_normalizer()
        .cloned()
        .and_then(|normalizer| strip_prepend_normalizer(normalizer, &mut changed));

    let mut pre_tokenizer = tokenizer.get_pre_tokenizer().cloned();

    changed |= pre_tokenizer
        .as_mut()
        .is_some_and(disable_prepend_pre_tokenizer);

    if !changed {
        return Ok(None);
    }

    let mut tokenizer = tokenizer.clone();

    tokenizer
        .with_normalizer(normalizer)
        .map_err(anyhow::Error::from_boxed)?
        .with_pre_tokenizer(pre_tokenizer);

    Ok(Some(tokenizer))
}

fn strip_prepend_normalizer(
    normalizer: NormalizerWrapper,
    changed: &mut bool,
) -> Option<NormalizerWrapper> {
    match normalizer {
        NormalizerWrapper::Prepend(prepend) if matches!(prepend.prepend.as_str(), "▁" | " ") => {
            *changed = true;
            None
        }
        NormalizerWrapper::Sequence(sequence) => Some(
            Sequence::new(
                sequence
                    .into_iter()
                    .filter_map(|normalizer| strip_prepend_normalizer(normalizer, changed))
                    .collect(),
            )
            .into(),
        ),
        normalizer => Some(normalizer),
    }
}

fn disable_prepend_pre_tokenizer(pre_tokenizer: &mut PreTokenizerWrapper) -> bool {
    match pre_tokenizer {
        PreTokenizerWrapper::Metaspace(metaspace) => {
            mem::replace(&mut metaspace.prepend_scheme, PrependScheme::Never)
                != PrependScheme::Never
        }
        PreTokenizerWrapper::ByteLevel(byte_level) => mem::take(&mut byte_level.add_prefix_space),
        PreTokenizerWrapper::Sequence(sequence) => sequence
            .as_mut()
            .iter_mut()
            .fold(false, |changed, pre_tokenizer| {
                disable_prepend_pre_tokenizer(pre_tokenizer) | changed
            }),
        _ => false,
    }
}
