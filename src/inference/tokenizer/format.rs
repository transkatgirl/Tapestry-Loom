use std::{mem, ops::Range, slice};

use hf_chat_template::{TokenField, TokenizerConfig};
use serde_json::{Value, from_value};
use tapestry_weave::universal_weave::indexmap::IndexMap;
use tokenizers::{
    DecoderWrapper, Model, ModelWrapper, NormalizerWrapper, PostProcessorWrapper,
    PreTokenizerWrapper, Tokenizer as HFTokenizer, decoders::metaspace::PrependScheme,
    normalizers::Sequence,
};

// based on llama.cpp src/llama-vocab.cpp
const END_OF_TEXT: &[&str] = &[
    "<|endoftext|>",
    "<|end_of_text|>",
    "<｜end▁of▁sentence｜>",
    "<EOT>",
    "_<EOT>",
    "▁<EOT>",
    "[EOS]",
    "<eos>",
];

// based on llama.cpp src/llama-vocab.cpp
const END_OF_TURN: &[&str] = &[
    "<|eot_id|>",
    "<|eot|>",
    "<|eom_id|>",
    "<|im_end|>",
    "<|end|>", // chat message support is a non-feature, so poor chat message handling for gpt-oss & solar-open is fine
    "<|return|>",
    "<|call|>",
    "<|flush|>",
    "<|calls|>",
    "<end_of_turn>",
    "<end_of_utterance>",
    "[EOT]",
    "<turn|>",
    "<|tool_response>",
    "<|ifm|im_end|>",
    "[e~[",
];

// transformers v4 tokenizer classes which default to add_bos_token = true
const ADD_BOS_TOKENIZER_CLASSES: &[&str] = &[
    "LlamaTokenizer",
    "CodeLlamaTokenizer",
    "GemmaTokenizer",
    "CohereTokenizer",
];

// based on llama.cpp src/llama-vocab.cpp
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
    // StarCoder, StarCoder2, DeciCoder, Refact, CodeShell, Stable Code, Granite Code, NT-Java, CodeQwen1.5, Granite 3.3
    KnownFIMFormat {
        template: &[
            LookupPiece::Token("<fim_prefix>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<fim_suffix>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<fim_middle>"),
        ],
        stop: &[
            "<|endoftext|>",
            "<file_sep>",
            "<repo_name>",
            "<|end_of_text|>",
        ],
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
    // CrystalCoder
    /*KnownFIMFormat {
        template: &[
            LookupPiece::Bos,
            LookupPiece::Token("<|fim_prefix|>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<|fim_suffix|>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<|fim_middle|>"),
        ],
        stop: &["</s>", "<|reponame|>"],
        skip_suffix_leading_space: false,
        markers: &["</s>"],
    },*/
    // Qwen2.5-Coder, Granite 4.0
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
            "<|reponame|>",
            "<|end_of_text|>",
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
    // Ling-Coder-Lite (undocumented; PSM order inferred)
    KnownFIMFormat {
        template: &[
            LookupPiece::Token("<|fim_begin|>"),
            LookupPiece::Prefix,
            LookupPiece::Token("<|fim_hole|>"),
            LookupPiece::Suffix,
            LookupPiece::Token("<|fim_end|>"),
        ],
        stop: &[],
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

#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
enum LookupPiece {
    Bos,
    Eos,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FIMPiece {
    Bos,
    Eos,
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
    fn from_config(tokenizer: &HFTokenizer, dummy_prefix: &Option<String>) -> Option<Self> {
        KNOWN_FIM_FORMATS
            .iter()
            .find_map(|format| format.resolve(tokenizer, dummy_prefix))
    }
    pub fn format<'a>(
        &'a self,
        bos: &'a Option<u32>,
        eos: &'a Option<u32>,
        prefix: &'a [u32],
        suffix: &'a [u32],
    ) -> impl Iterator<Item = u32> + 'a {
        self.template
            .iter()
            .flat_map(|piece| match piece {
                FIMPiece::Bos => bos.as_slice(),
                FIMPiece::Eos => eos.as_slice(),
                FIMPiece::Token(token) => slice::from_ref(token),
                FIMPiece::Prefix => prefix,
                FIMPiece::Suffix => suffix,
            })
            .copied()
    }
}

impl KnownFIMFormat {
    fn resolve(&self, tokenizer: &HFTokenizer, dummy_prefix: &Option<String>) -> Option<FIMFormat> {
        for marker in self.markers {
            tokenizer.token_to_id(marker)?;
        }

        let mut template = Vec::with_capacity(self.template.len());
        let mut stop = Vec::with_capacity(self.stop.len() + self.template.len());

        for piece in self.template {
            match piece {
                LookupPiece::Bos => template.push(FIMPiece::Bos),
                LookupPiece::Eos => template.push(FIMPiece::Eos),
                LookupPiece::Token(token) => {
                    let token = tokenizer.token_to_id(token)?;

                    template.push(FIMPiece::Token(token));
                    stop.push(token);
                }
                LookupPiece::Prefix => template.push(FIMPiece::Prefix),
                LookupPiece::Suffix => template.push(FIMPiece::Suffix),
            }
        }

        let added_tokens = tokenizer.get_added_vocabulary().get_added_tokens_decoder();

        stop.extend(
            self.stop
                .iter()
                .filter_map(|token| tokenizer.token_to_id(token))
                .chain(FIM_AUX_STOP.iter().filter_map(|token| {
                    tokenizer
                        .token_to_id(token)
                        .filter(|id| added_tokens.contains_key(id))
                })),
        );

        stop.sort_unstable();
        stop.dedup();
        stop.shrink_to_fit();

        Some(FIMFormat {
            template,
            stop,
            skip_suffix_leading_space: self.skip_suffix_leading_space && dummy_prefix.is_some(),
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
    pub dummy_prefix: Option<String>,
    pub normalizer_prepends: bool,
    pub pre_tokenizer_prepends: bool,
    pub other_special: Vec<u32>,
    pub stop: Vec<u32>,
}

impl SpecialTokens {
    pub fn from_config(
        tokenizer: &HFTokenizer,
        continuation_tokenizer: &Option<HFTokenizer>,
        mut tokenizer_config: TokenizerConfig,
    ) -> Self {
        let token_to_id = |t: &TokenField| t.as_str().and_then(|t| tokenizer.token_to_id(t));

        let added_tokens = tokenizer.get_added_vocabulary().get_added_tokens_decoder();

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

        let dummy_prefix = continuation_tokenizer.as_ref().and_then(|continuation| {
            tokenizer
                .encode("x", false)
                .ok()?
                .get_tokens()
                .concat()
                .strip_suffix(&continuation.encode("x", false).ok()?.get_tokens().concat())
                .filter(|prefix| !prefix.is_empty())
                .map(str::to_string)
        });

        let bos = tokenizer_config.bos_token.as_ref().and_then(token_to_id);
        let eos = tokenizer_config.eos_token.as_ref().and_then(token_to_id);

        let mut stop: Vec<u32> = eos
            .into_iter()
            .chain(
                END_OF_TEXT
                    .iter()
                    .copied()
                    .chain(END_OF_TURN.iter().copied())
                    .filter_map(|token| tokenizer.token_to_id(token))
                    .filter(|id| added_tokens.contains_key(id)),
            )
            .collect();

        stop.sort_unstable();
        stop.dedup();

        Self {
            bos: bos.filter(|bos| {
                tokenizer_config
                    .extra
                    .remove("add_bos_token")
                    .and_then(|v| v.as_bool())
                    .unwrap_or_else(|| {
                        tokenizer_config
                            .extra
                            .get("tokenizer_class")
                            .and_then(Value::as_str)
                            .is_some_and(|class| {
                                ADD_BOS_TOKENIZER_CLASSES
                                    .contains(&class.strip_suffix("Fast").unwrap_or(class))
                            })
                            || tokenizer
                                .encode("x", true)
                                .is_ok_and(|encoding| encoding.get_ids().first() == Some(bos))
                    })
            }),
            eos,
            unk: tokenizer_config.unk_token.as_ref().and_then(token_to_id),
            pad: tokenizer_config.pad_token.as_ref().and_then(token_to_id),
            fim: FIMFormat::from_config(tokenizer, &dummy_prefix).map(|mut fim| {
                fim.stop.retain(|t| !stop.contains(t));

                fim
            }),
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
            dummy_prefix,
            normalizer_prepends: tokenizer
                .get_normalizer()
                .is_some_and(normalizer_always_prepends),
            pre_tokenizer_prepends: tokenizer
                .get_pre_tokenizer()
                .is_some_and(pre_tokenizer_always_prepends),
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
                            added_tokens
                                .into_iter()
                                .filter(|(_, v)| v.special)
                                .map(|(k, _)| *k),
                        ),
                );

                other_special.sort_unstable();
                other_special.dedup();

                other_special
            },
            stop,
        }
    }
    pub fn stop_tokens(&self, fim: bool) -> impl Iterator<Item = u32> {
        self.stop.iter().copied().chain(
            fim.then_some(self.fim.as_ref())
                .flatten()
                .into_iter()
                .flat_map(|format| format.stop.iter().copied()),
        )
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

        let decoder = tokenizer.get_decoder();

        let byte_fallback = match model {
            ModelWrapper::BPE(bpe) => bpe.byte_fallback,
            ModelWrapper::Unigram(unigram) => unigram.byte_fallback(),
            _ => false,
        } || decoder.is_some_and(|decoder| {
            decoder_contains(decoder, |decoder| {
                matches!(decoder, DecoderWrapper::ByteFallback(_))
            })
        });

        let byte_level = tokenizer
            .get_normalizer()
            .is_some_and(normalizer_is_byte_level)
            || tokenizer
                .get_pre_tokenizer()
                .is_some_and(pre_tokenizer_is_byte_level)
            || decoder.is_some_and(|decoder| {
                decoder_contains(decoder, |decoder| {
                    matches!(decoder, DecoderWrapper::ByteLevel(_))
                })
            });

        // fix for tokenizers <0.13.3
        let unspecified = !byte_fallback && !byte_level;

        (byte_fallback || unspecified)
            .then(|| lookup(&|byte| format!("<0x{byte:02X}>")))
            .flatten()
            .map(Self::SentencePiece)
            .or_else(|| {
                (byte_level || unspecified)
                    .then(|| lookup(&|byte| BYTE_LEVEL_CHARS[byte as usize].to_string()))
                    .flatten()
                    .map(Self::ByteLevel)
            })
    }
    pub fn encode(
        &self,
        tokenizer: &HFTokenizer,
        bytes: &[u8],
        offset: usize,
        prefix: Option<&str>,
        output: &mut Vec<(u32, Range<usize>)>,
    ) -> Result<(), anyhow::Error> {
        let model = tokenizer.get_model();
        let prefix = prefix.unwrap_or_default();

        match self {
            Self::ByteLevel(_) => {
                let mapped = String::from_iter(
                    prefix
                        .chars()
                        .chain(bytes.iter().map(|&byte| BYTE_LEVEL_CHARS[byte as usize])),
                );

                let mut position = offset;

                for token in model.tokenize(&mapped).map_err(anyhow::Error::from_boxed)? {
                    let len = mapped
                        [token.offsets.0.max(prefix.len())..token.offsets.1.max(prefix.len())]
                        .chars()
                        .count();

                    let range = if len == 0 {
                        offset..offset + 1
                    } else {
                        position..position + len
                    };
                    position += len;

                    output.push((token.id, range));
                }

                if position != offset + bytes.len() {
                    anyhow::bail!("The specified tokenizer cannot encode invalid UTF-8");
                }
            }
            Self::SentencePiece(ids) => {
                if !prefix.is_empty() {
                    output.extend(
                        model
                            .tokenize(prefix)
                            .map_err(anyhow::Error::from_boxed)?
                            .into_iter()
                            .map(|token| (token.id, offset..offset + 1)),
                    );
                }

                output.extend(
                    (offset..)
                        .zip(bytes.iter().copied())
                        .map(|(i, byte)| (ids[byte as usize], i..i + 1)),
                );
            }
        }

        Ok(())
    }
}

fn decoder_contains(decoder: &DecoderWrapper, predicate: fn(&DecoderWrapper) -> bool) -> bool {
    match decoder {
        DecoderWrapper::Sequence(sequence) => sequence
            .get_decoders()
            .iter()
            .any(|decoder| decoder_contains(decoder, predicate)),
        decoder => predicate(decoder),
    }
}

fn normalizer_is_byte_level(normalizer: &NormalizerWrapper) -> bool {
    match normalizer {
        NormalizerWrapper::ByteLevel(_) => true,
        NormalizerWrapper::Sequence(sequence) => {
            sequence.as_ref().iter().any(normalizer_is_byte_level)
        }
        _ => false,
    }
}

fn pre_tokenizer_is_byte_level(pre_tokenizer: &PreTokenizerWrapper) -> bool {
    match pre_tokenizer {
        PreTokenizerWrapper::ByteLevel(_) => true,
        PreTokenizerWrapper::Sequence(sequence) => {
            sequence.as_ref().iter().any(pre_tokenizer_is_byte_level)
        }
        _ => false,
    }
}

pub fn configure_tokenizer(tokenizer: &mut HFTokenizer) -> Result<(), anyhow::Error> {
    tokenizer
        .with_truncation(None)
        .map_err(anyhow::Error::from_boxed)?
        .with_padding(None);

    if let ModelWrapper::BPE(bpe) = tokenizer.get_model()
        && bpe.dropout.is_some_and(|dropout| dropout > 0.0)
    {
        let mut bpe = bpe.clone();
        bpe.dropout = None;

        tokenizer.with_model(bpe);
    }

    if let Some(mut post_processor) = tokenizer.get_post_processor().cloned()
        && disable_trim_offsets(&mut post_processor)
    {
        tokenizer.with_post_processor(Some(post_processor));
    }

    Ok(())
}

fn disable_trim_offsets(post_processor: &mut PostProcessorWrapper) -> bool {
    match post_processor {
        PostProcessorWrapper::ByteLevel(byte_level) => mem::take(&mut byte_level.trim_offsets),
        PostProcessorWrapper::Roberta(roberta) => mem::take(&mut roberta.trim_offsets),
        PostProcessorWrapper::Sequence(sequence) => sequence
            .as_mut()
            .iter_mut()
            .fold(false, |changed, post_processor| {
                disable_trim_offsets(post_processor) | changed
            }),
        _ => false,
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
    let added_vocabulary = tokenizer.get_added_vocabulary().clone();

    tokenizer
        .with_normalizer(normalizer)
        .map_err(anyhow::Error::from_boxed)?
        .with_pre_tokenizer(pre_tokenizer)
        .with_added_vocabulary(added_vocabulary);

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

fn normalizer_always_prepends(normalizer: &NormalizerWrapper) -> bool {
    match normalizer {
        NormalizerWrapper::Prepend(prepend) => matches!(prepend.prepend.as_str(), "▁" | " "),
        NormalizerWrapper::Sequence(sequence) => {
            sequence.as_ref().iter().any(normalizer_always_prepends)
        }
        _ => false,
    }
}

fn pre_tokenizer_always_prepends(pre_tokenizer: &PreTokenizerWrapper) -> bool {
    match pre_tokenizer {
        PreTokenizerWrapper::Metaspace(metaspace) => {
            metaspace.prepend_scheme == PrependScheme::Always
        }
        PreTokenizerWrapper::ByteLevel(byte_level) => byte_level.add_prefix_space,
        PreTokenizerWrapper::Sequence(sequence) => {
            sequence.as_ref().iter().any(pre_tokenizer_always_prepends)
        }
        _ => false,
    }
}
