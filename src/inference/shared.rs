use std::{num::NonZeroUsize, ops::Range, path::PathBuf, sync::Arc};

use anyhow::anyhow;
use lru::LruCache;
use parking_lot::Mutex;
use reqwest::Response;
use tapestry_weave::{
    InnerNodeContent,
    nanorand::{Rng, WyRand},
};
use tokio::{sync::Mutex as AsyncMutex, task};
use ulid::Ulid;

use super::{PromptSegment, attachments::attachment_root, tokenizer::Tokenizer};

const EMBEDDING_CACHE_MAX_SIZE: NonZeroUsize = NonZeroUsize::new(512).unwrap();
const TOKENIZER_CACHE_MAX_SIZE: NonZeroUsize = NonZeroUsize::new(8).unwrap();

type EmbeddingCache = LruCache<Vec<u8>, Vec<f32>>;
type TokenizerCache = LruCache<Ulid, Arc<Tokenizer>>;

#[derive(Clone)]
pub struct InferenceCache {
    storage_dir: PathBuf,
    rng: Arc<Mutex<WyRand>>,
    embeddings: Arc<Mutex<EmbeddingCache>>,
    tokenizers: Arc<AsyncMutex<TokenizerCache>>,
}

impl InferenceCache {
    pub fn new(storage_dir: PathBuf) -> Self {
        Self {
            storage_dir,
            rng: Arc::new(Mutex::new(WyRand::new())),
            embeddings: Arc::new(Mutex::new(LruCache::new(EMBEDDING_CACHE_MAX_SIZE))),
            tokenizers: Arc::new(AsyncMutex::new(LruCache::new(TOKENIZER_CACHE_MAX_SIZE))),
        }
    }
    pub fn clear_embeddings(&mut self) {
        self.embeddings = Arc::new(Mutex::new(LruCache::new(EMBEDDING_CACHE_MAX_SIZE)));
    }
    pub fn new_seed(&self) -> u32 {
        self.rng.lock().generate()
    }
    pub async fn embed(
        &self,
        bytes: Vec<u8>,
        embed: impl AsyncFnOnce(&[u8]) -> Result<Vec<f32>, anyhow::Error>,
    ) -> Result<Vec<f32>, anyhow::Error> {
        if let Some(embedding) = self.embeddings.lock().get(&bytes) {
            return Ok(embedding.clone());
        }

        let embedding = embed(&bytes).await?;

        self.embeddings.lock().push(bytes, embedding.clone());

        Ok(embedding)
    }
    // TODO: eliminate use of blocking_lock on main thread
    pub fn drop_tokenizer(&self, model: &Ulid) {
        self.tokenizers.blocking_lock().retain(|k, _| k != model);
    }
    pub fn retain_tokenizers(&self, mut keep: impl FnMut(&Ulid) -> bool) {
        self.tokenizers.blocking_lock().retain(|k, _| keep(k));
    }
    pub async fn tokenizer(
        &self,
        model: Ulid,
        parse_special: bool,
    ) -> Result<Arc<Tokenizer>, anyhow::Error> {
        let mut tokenizers = self.tokenizers.lock().await;

        if let Some(tokenizer) = tokenizers.get(&model)
            && tokenizer.parse_special() == parse_special
        {
            return Ok(tokenizer.clone());
        }

        let path = attachment_root(self.storage_dir.clone(), &model);

        let tokenizer =
            task::spawn_blocking(move || Tokenizer::load(&path, parse_special).map(Arc::new))
                .await??;

        tokenizers.push(model, tokenizer.clone());

        Ok(tokenizer)
    }
}

#[derive(Debug, Clone)]
pub struct EndpointRequest {
    pub prefix: Vec<PromptSegment>,
    pub suffix: Option<Vec<PromptSegment>>,
    pub masks: Option<Vec<Range<usize>>>,
    pub parameters: Vec<(String, String)>,
    pub model_identifier: Ulid,
}

#[derive(Debug)]
pub struct EndpointResponse {
    pub root: bool,
    pub content: InnerNodeContent,
    pub metadata: Vec<(String, String)>,
    pub seed: Option<u64>,
    pub system_fingerprint: Option<String>,
    pub finish_reason: Option<String>,
}

pub fn segment_bytes(segments: impl IntoIterator<Item = PromptSegment>) -> Vec<u8> {
    segments
        .into_iter()
        .flat_map(|segment| segment.into_bytes())
        .collect()
}

pub fn segment_text(segments: impl IntoIterator<Item = PromptSegment>) -> String {
    String::from_utf8_lossy_owned(segment_bytes(segments))
}

pub async fn error_for_status(response: Response) -> Result<Response, anyhow::Error> {
    let status = response.status();

    if status.is_success() {
        Ok(response)
    } else {
        Err(anyhow!(
            "HTTP {}: {}",
            status.as_u16(),
            response.text().await?
        ))
    }
}
