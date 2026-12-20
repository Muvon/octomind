// Copyright 2026 Muvon Un Limited
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Embedding infrastructure — internal model, no user config.
//!
//! Wraps octolib's HuggingFace provider (candle backend, gated behind octolib's
//! `huggingface` feature) with a process-global model singleton and an in-memory
//! cache. Used by capability discovery and tool gating to score natural-language
//! intent against tool/capability descriptions.
//!
//! The model identity is an implementation detail. Users do not configure it
//! and cannot change it: `muvon/octomind-embed`, a granite-embedding-30m
//! fine-tune (30M params, 384-dim, CPU-only). Weights are downloaded on first
//! use to the HuggingFace cache directory and reused across runs.
//!
//! No behavior change in this commit — this is the substrate. Capability
//! discovery and tool gating wire it up in subsequent commits.

mod shared;

use anyhow::{Context, Result};
use octolib::{EmbeddingProvider, EmbeddingProviderType, InputType, Tokenizer};
use shared::{Elected, Role};
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::io::{BufReader, BufWriter, Read, Write};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use tokio::sync::Mutex as TokioMutex;

/// Hardcoded internal embedding model.
///
/// `muvon/octomind-embed` is `ibm-granite/granite-embedding-30m-english`
/// (6-layer RoBERTa, 384-dim, CLS-pooled) fine-tuned on the octomind-tap
/// catalog (see `octomind-tap/model/`): capability trigger phrases with
/// paraphrase + hard-negative augmentation, and task briefs paired with the
/// title and description of the agent that should take them. Granite was
/// picked by the 2026-09 base bake-off on the raw trigger corpus (each model
/// at its own best operating point): gate accuracy 0.846 zero-shot vs 0.690
/// for the previous BGE-small fine-tune, at half the layers.
///
/// The model is prefix-free: embed both sides bare (`InputType::None`).
/// Its native cap is 512 tokens; we keep the 256-token chunking below.
///
/// Loaded via octolib's ONNX provider, which pulls `onnx/model_quantized.onnx`
/// from `https://huggingface.co/muvon/octomind-embed`, honours the CLS
/// pooling declared in `1_Pooling/config.json`, and runs it through ONNX
/// Runtime. That graph stores its weight matrices as int8 (30 MB against
/// 121 MB) and restores them to fp32 when it loads, so the arithmetic is
/// fp32: a text gets the same vector alone or in a batch, and the same score
/// on ARM and x86. The graph published before 2026-11 quantized activations
/// per batch and did neither, which made thresholds calibrated on one CPU
/// misfire on another. The candle `HuggingFace` backend always mean-pools,
/// so switching `EMBED_BACKEND` back to it degrades this model's routing.
///
/// Thresholds are model-specific: `capability::AUTO_ACTIVATE_*`,
/// `skill::SEMANTIC_*` and `tap_route::ROUTE_*` were calibrated against this
/// graph and must be re-calibrated whenever new weights are published under
/// this name.
const MODEL_NAME: &str = "muvon/octomind-embed";

/// The commit of `MODEL_NAME` on HuggingFace that this build loads: the one
/// its thresholds were calibrated against. octolib serves a repo already in
/// its cache without asking the server whether it changed, so with no pin an
/// existing install keeps its old weights under new thresholds, and an older
/// build on a fresh machine gets new weights under old thresholds. New
/// weights, this commit and the recalibrated thresholds change together. The
/// full 40-character SHA, in the `@<revision>` form of octolib's ONNX model
/// string.
pub(crate) const MODEL_REVISION: &str = "109d5de02f48d5399213eb79b42b4755ea433572";

/// Which octolib provider loads `MODEL_NAME`.
///
/// `Onnx` reads the repo's `onnx/` export (int8 preferred, fp32 fallback) and
/// honours its `1_Pooling/config.json`. `HuggingFace` reads `model.safetensors`
/// through candle and always mean-pools. Both produce 384-dim vectors for this
/// model; they are NOT bit-identical, which is why `disk_cache_path` keys on
/// the backend.
const EMBED_BACKEND: EmbeddingProviderType = EmbeddingProviderType::Onnx;

/// Short tag for the active backend, used in cache file names.
const fn backend_tag() -> &'static str {
	match EMBED_BACKEND {
		EmbeddingProviderType::Onnx => "onnx",
		_ => "hf",
	}
}

/// Embedding dimension. BGE-small is 384.
pub const EMBED_DIM: usize = 384;

/// BGE-small's input window in tokens — its sentence-transformers training cap.
/// The model-exact budget: the backend errors past the 512-position ceiling and
/// quality degrades past the 256 trained window. Enforced precisely via the
/// model's own tokenizer (`chunk_to_token_limit`). A model fact, not config:
/// the model is fixed, so its cap is too.
pub const EMBED_MAX_INPUT_TOKENS: usize = 256;

/// The loaded model plus the two facts about it octolib reports at load time:
/// which weights are in memory (for cache invalidation) and how they tokenize
/// (for exact chunking). Captured once in `model()` so sync callers never
/// touch the filesystem or guess hf_hub's layout.
struct Model {
	provider: Box<dyn EmbeddingProvider>,
	revision: String,
	tokenizer: Arc<Tokenizer>,
}

static MODEL: OnceLock<Model> = OnceLock::new();
// Serialize provider init across all callers — `#[tokio::test]` creates
// a separate runtime per test, and `tokio::sync::OnceCell` does not
// reliably gate concurrent init across runtimes (multiple tests can race
// the same hf_hub cache file, corrupting the partial download and yielding
// "Could not find model weights" for late-comers). std `OnceLock` is
// process-global, and the tokio `Mutex` lets the slow async init run
// inside `.await`. After init, callers take only the lock-free fast path.
static INIT_LOCK: TokioMutex<()> = TokioMutex::const_new(());
/// This process's membership in the machine-wide shared service: either we
/// own the weights or we hold a client to the process that does.
static SHARED: RwLock<Option<Arc<Elected>>> = RwLock::new(None);
static SHARED_INIT_LOCK: TokioMutex<()> = TokioMutex::const_new(());
static CACHE: OnceLock<RwLock<VectorCache>> = OnceLock::new();
const MAX_CACHED_VECTORS: usize = 8192;

#[derive(Default)]
struct VectorCache {
	vectors: HashMap<u64, Vec<f32>>,
	order: VecDeque<u64>,
}

impl VectorCache {
	fn insert(&mut self, key: u64, vector: Vec<f32>) {
		if !self.vectors.contains_key(&key) {
			if self.vectors.len() == MAX_CACHED_VECTORS {
				let oldest = self.order.pop_front().expect("full vector cache has an oldest entry");
				self.vectors.remove(&oldest);
			}
			self.order.push_back(key);
		}
		self.vectors.insert(key, vector);
	}
}
/// One-shot guard ensuring the on-disk cache is read in only once per process.
static DISK_CACHE_LOADED: OnceLock<()> = OnceLock::new();
/// Serializes concurrent writers within a single process. Cross-process
/// concurrency is handled by writing to a temp file and renaming atomically;
/// the last writer wins. Lost entries are deterministically re-derivable from
/// trigger text, so the cost of a lost write is one extra embed per text.
static DISK_WRITE_LOCK: Mutex<()> = Mutex::new(());

/// On-disk cache **file-format** version. Bump this only when the cache
/// *layout* below changes in code (fields added/reordered, encoding changed)
/// so old files are rejected instead of misparsed. This is orthogonal to the
/// *model*: a weights change is caught separately by the HF commit SHA stored
/// in the header (`Model::revision`). OEC2 = the layout that carries that SHA.
const CACHE_MAGIC: &[u8; 4] = b"OEC2";

fn cache() -> &'static RwLock<VectorCache> {
	CACHE.get_or_init(|| RwLock::new(VectorCache::default()))
}

/// Path to the on-disk embedding cache for the current model.
///
/// File name embeds the model identity so switching MODEL_NAME (e.g. retraining
/// `muvon/octomind-embed`) automatically opens a fresh file instead of
/// pointing the new model at vectors produced by the old one. The header also
/// stores the model name + dim as belt-and-suspenders.
///
/// The backend tag is part of the name because the ONNX (int8) and candle
/// (fp32) paths produce slightly different vectors for identical text. Mixing
/// them in one file would silently shift cosine scores against a threshold
/// tuned for one of them, so each backend owns its own cache file.
fn disk_cache_path() -> Result<std::path::PathBuf> {
	let dir = crate::directories::get_cache_dir()?.join("embeddings");
	std::fs::create_dir_all(&dir)?;
	let safe_name = MODEL_NAME.replace('/', "_");
	let backend = backend_tag();
	Ok(dir.join(format!("triggers-{safe_name}-{backend}.bin")))
}

/// Read the on-disk cache into the given map, merging without overwriting.
/// In-memory entries take precedence on key collision (they reflect the
/// current process's freshly-computed work).
///
/// A header for another model, dim or revision is ignored: `Ok(0)` with
/// nothing added. A read that fails part-way (truncated file, IO error) returns
/// the error with the entries read before the failure already merged — each is
/// complete, so nothing wrong is kept and the next save rewrites the file.
/// The model name and dim in the header are validated to defend against the
/// theoretical case where the path filter is bypassed (e.g. user copies the
/// file across machines with different model installs).
fn load_disk_cache(revision: &str) -> Result<usize> {
	let path = disk_cache_path()?;
	if !path.exists() {
		return Ok(0);
	}
	let file = std::fs::File::open(&path)?;
	let mut r = BufReader::new(file);

	let mut magic = [0u8; 4];
	r.read_exact(&mut magic)?;
	if &magic != CACHE_MAGIC {
		return Ok(0);
	}

	let model_name_len = read_u32(&mut r)? as usize;
	if model_name_len != MODEL_NAME.len() {
		return Ok(0);
	}
	let mut model_name_bytes = vec![0u8; model_name_len];
	r.read_exact(&mut model_name_bytes)?;
	let model_name = std::str::from_utf8(&model_name_bytes)?;
	if model_name != MODEL_NAME {
		return Ok(0);
	}

	let dim = read_u32(&mut r)? as usize;
	if dim != EMBED_DIM {
		return Ok(0);
	}

	// Model content fingerprint. If the loaded weights' commit SHA differs
	// from the one that produced these vectors, the model was swapped under
	// the same name — drop the stale cache and re-embed.
	let rev_len = read_u32(&mut r)? as usize;
	if rev_len != revision.len() {
		return Ok(0);
	}
	let mut rev_bytes = vec![0u8; rev_len];
	r.read_exact(&mut rev_bytes)?;
	if std::str::from_utf8(&rev_bytes)? != revision {
		return Ok(0);
	}

	let count = read_u32(&mut r)? as usize;
	let mut loaded = 0;
	let mut buf = vec![0u8; dim * 4];
	let mut c = cache().write().unwrap();
	for _ in 0..count {
		let key = read_u64(&mut r)?;
		r.read_exact(&mut buf)?;
		if c.vectors.contains_key(&key) {
			continue;
		}
		let mut vec = Vec::with_capacity(dim);
		for chunk in buf.as_chunks::<4>().0 {
			vec.push(f32::from_le_bytes(*chunk));
		}
		c.insert(key, vec);
		loaded += 1;
	}
	Ok(loaded)
}

/// Snapshot the in-memory cache and persist it atomically. Writes to a temp
/// file in the same directory and renames into place — readers always see a
/// fully-formed file or the previous one, never a partial.
///
/// Skips entirely if another writer holds the lock; the next batched embed
/// will retry. This is intentional: we'd rather lose a write than block the
/// hot path.
fn save_disk_cache_locked(revision: &str) {
	let Ok(_guard) = DISK_WRITE_LOCK.try_lock() else {
		return;
	};
	// Write straight out of the map under a read lock. Materializing a
	// `Vec<(u64, Vec<f32>)>` first duplicated every cached vector in memory for
	// the duration of the write; the lock is held instead, which only blocks
	// concurrent embed inserts for the length of the (buffered) file write.
	let snapshot = cache().read().unwrap();
	let path = match disk_cache_path() {
		Ok(p) => p,
		Err(e) => {
			crate::log_debug!("embeddings: cache path resolution failed: {}", e);
			return;
		}
	};
	let tmp_path = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
	let write_result = (|| -> Result<()> {
		let file = std::fs::File::create(&tmp_path)?;
		let mut w = BufWriter::new(file);
		w.write_all(CACHE_MAGIC)?;
		let name_bytes = MODEL_NAME.as_bytes();
		w.write_all(&(name_bytes.len() as u32).to_le_bytes())?;
		w.write_all(name_bytes)?;
		w.write_all(&(EMBED_DIM as u32).to_le_bytes())?;
		// Model content fingerprint (HF commit SHA) — lets the cache
		// self-invalidate when new weights are published under the same name.
		let rev_bytes = revision.as_bytes();
		w.write_all(&(rev_bytes.len() as u32).to_le_bytes())?;
		w.write_all(rev_bytes)?;
		w.write_all(&(snapshot.vectors.len() as u32).to_le_bytes())?;
		for key in &snapshot.order {
			let vec = &snapshot.vectors[key];
			w.write_all(&key.to_le_bytes())?;
			for f in vec {
				w.write_all(&f.to_le_bytes())?;
			}
		}
		w.flush()?;
		drop(w);
		std::fs::rename(&tmp_path, &path)?;
		Ok(())
	})();
	if let Err(e) = write_result {
		let _ = std::fs::remove_file(&tmp_path);
		crate::log_debug!("embeddings: failed to persist cache: {}", e);
	}
}

fn read_u32<R: Read>(r: &mut R) -> Result<u32> {
	let mut buf = [0u8; 4];
	r.read_exact(&mut buf)?;
	Ok(u32::from_le_bytes(buf))
}

fn read_u64<R: Read>(r: &mut R) -> Result<u64> {
	let mut buf = [0u8; 8];
	r.read_exact(&mut buf)?;
	Ok(u64::from_le_bytes(buf))
}

/// First-call lazy load of the on-disk cache into memory. Idempotent across
/// the process — subsequent calls are a no-op atomic check. Called from the
/// public embed entry points so it happens *after* the embedding model is
/// available (and after `model()` has resolved directory bootstrapping).
fn ensure_disk_cache_loaded(revision: &str) {
	DISK_CACHE_LOADED.get_or_init(|| match load_disk_cache(revision) {
		Ok(0) => {}
		Ok(n) => crate::log_debug!("embeddings: loaded {} cached vectors from disk", n),
		Err(e) => crate::log_debug!("embeddings: disk cache load failed: {}", e),
	});
}

#[cfg(test)]
pub(crate) fn is_reusably_cached(text: &str) -> bool {
	cache().read().unwrap().vectors.contains_key(&cache_key(text))
}

fn cache_key(text: &str) -> u64 {
	let mut h = std::collections::hash_map::DefaultHasher::new();
	text.hash(&mut h);
	h.finish()
}

async fn model() -> Result<&'static Model> {
	// Fast path: already initialized, lock-free atomic read.
	if let Some(m) = MODEL.get() {
		return Ok(m);
	}
	// Slow path: serialize the actual download/load so concurrent tasks
	// don't race the hf_hub cache. Re-check after acquiring the lock — a
	// peer task may have completed init while we were waiting.
	let _guard = INIT_LOCK.lock().await;
	if let Some(m) = MODEL.get() {
		return Ok(m);
	}
	let provider =
		octolib::create_embedding_provider_from_parts(&EMBED_BACKEND, &format!("{MODEL_NAME}@{MODEL_REVISION}"))
			.await?;
	// Both are `Some` for every in-process provider (ONNX and HuggingFace);
	// `None` is the API-provider case, which `EMBED_BACKEND` rules out.
	let revision = provider
		.model_revision()
		.await?
		.expect("local embedding provider reports its revision");
	// A branch, tag or short SHA would load, but report the full commit and
	// never equal the pin that shared-model clients compare against.
	anyhow::ensure!(
		revision == MODEL_REVISION,
		"embedding model loaded revision {revision}, this build pins {MODEL_REVISION}"
	);
	let tokenizer = provider
		.tokenizer()
		.await?
		.expect("HuggingFace provider exposes its tokenizer");
	// `set` returns Err only if some other task slipped in between our
	// check and set — in that case use whichever value won.
	let _ = MODEL.set(Model {
		provider,
		revision,
		tokenizer,
	});
	Ok(MODEL.get().expect("MODEL set above"))
}

/// Join the machine-wide shared embedding service.
///
/// Processes using the same runtime directory elect one weights owner. Peers
/// hold only a loopback client and tokenizer. Clients that lose their owner
/// re-elect on the next inference call.
async fn shared() -> Result<Arc<Elected>> {
	if let Some(s) = SHARED.read().unwrap().as_ref().filter(|s| s.is_live()) {
		return Ok(Arc::clone(s));
	}
	let _guard = SHARED_INIT_LOCK.lock().await;
	if let Some(s) = SHARED.read().unwrap().as_ref().filter(|s| s.is_live()) {
		return Ok(Arc::clone(s));
	}
	let elected = Arc::new(shared::join().await?);
	*SHARED.write().unwrap() = Some(Arc::clone(&elected));
	Ok(elected)
}

/// Embed via whichever side of the service this process is on: local
/// inference for the owner, a request to the owner for everyone else.
async fn embed_via_service(
	elected: &Arc<Elected>,
	texts: &[String],
	policy: shared::CachePolicy,
) -> Result<Vec<Vec<f32>>> {
	let vectors = match &elected.role {
		Role::Owner(_) => embed_local(texts).await?,
		Role::Client(client) => match client.embed_many(texts, policy).await {
			Ok(vectors) => vectors,
			Err(error) if shared::is_disconnected(&error) => {
				let replacement = {
					let _guard = SHARED_INIT_LOCK.lock().await;
					let current = SHARED.read().unwrap().clone();
					if let Some(current) = current.filter(|current| !Arc::ptr_eq(current, elected)) {
						current
					} else {
						let replacement = Arc::new(shared::join().await?);
						anyhow::ensure!(
							replacement.revision == elected.revision,
							"embedding model revision changed during owner recovery"
						);
						*SHARED.write().unwrap() = Some(Arc::clone(&replacement));
						replacement
					}
				};
				// Inference is read-only: after a dead owner, one resubmission is safe.
				match &replacement.role {
					Role::Owner(_) => embed_local(texts).await?,
					Role::Client(client) => client.embed_many(texts, policy).await?,
				}
			}
			Err(error) => return Err(error),
		},
	};
	anyhow::ensure!(
		vectors.len() == texts.len(),
		"embedding service returned {} vectors for {} texts",
		vectors.len(),
		texts.len()
	);
	anyhow::ensure!(
		vectors
			.iter()
			.all(|vector| vector.len() == EMBED_DIM && vector.iter().all(|value| value.is_finite())),
		"embedding service returned an invalid vector; expected {} finite dimensions",
		EMBED_DIM
	);
	Ok(vectors)
}

/// Kick off model initialization in the background so the first real
/// `embed()` / `embed_many()` call doesn't pay the download/load cost.
///
/// Spawns a tokio task that calls `model()` once. If weights need to be
/// downloaded (~50MB on first ever run), that happens off the hot path.
/// If init fails (no network, restricted env), the failure is logged and
/// callers fall back to whatever path they implement (e.g. capability
/// discover falls back to keyword scoring).
///
/// Also lazily loads the on-disk vector cache once the model is ready, so
/// the first user message doesn't pay the file-read cost either. The disk
/// load is synchronous (~5 ms for ~90 KB) but happens inside the spawned
/// task, before `is_ready()` flips true.
///
/// Idempotent: subsequent calls observe the already-initialized singleton
/// and return immediately. Safe to call from multiple places — only the
/// first one actually triggers init.
pub fn warmup() {
	tokio::spawn(async move {
		match shared().await {
			Ok(s) => {
				ensure_disk_cache_loaded(&s.revision);
				crate::log_debug!("embeddings: shared model + disk cache ready");
			}
			Err(e) => {
				crate::log_debug!(
					"embeddings: warmup failed ({}) — features that need embeddings will fall back",
					e
				);
			}
		}
	});
}

/// Pre-embed a batch of texts in the background after model warmup completes.
/// Used at boot to prime the in-memory + on-disk caches for stable trigger
/// sets (capability triggers, skill semantic phrases) — that way the first
/// auto-activation after `is_ready()` flips true gets all cache hits instead
/// of paying ~300-500 ms to embed the trigger batch on the user's hot path.
///
/// Fire-and-forget: spawns its own tokio task. Errors are logged and dropped;
/// the auto-activation path falls back to lazy embedding on first use, so a
/// prewarm failure is invisible to the user — they just pay the cost they
/// would have paid without this function.
///
/// Cache-aware: texts already present in the cache (whether from this
/// process's prior calls or loaded from disk) are skipped by `embed_many`,
/// so the steady-state second-run cost is just the disk read in `warmup()`.
pub fn prewarm(texts: Vec<String>) {
	if texts.is_empty() {
		return;
	}
	tokio::spawn(async move {
		match embed_many(&texts).await {
			Ok(_) => crate::log_debug!("embeddings: prewarmed {} texts", texts.len()),
			Err(e) => crate::log_debug!("embeddings: prewarm failed ({})", e),
		}
	});
}

/// Whether the embedding model is initialized and ready (no further
/// download/load cost). Useful for status UI; not required for correctness.
pub fn is_ready() -> bool {
	SHARED.read().unwrap().as_ref().is_some_and(|shared| shared.is_live())
}

/// Embed a single text. Returns a cached vector if the same text was
/// embedded earlier in the same process (or in a prior process whose vectors
/// were loaded from disk on first call).
///
/// Does NOT persist on miss. Single-text embeds are dominated by per-turn
/// user input, which is high-volume and low-reuse — persisting it would
/// bloat the cache file without payoff. Only batched embeds (used for
/// trigger sets, which are stable across runs) write back to disk.
pub async fn embed(text: &str) -> Result<Vec<f32>> {
	let s = shared().await?;
	ensure_disk_cache_loaded(&s.revision);
	let key = cache_key(text);
	if let Some(v) = cache().read().unwrap().vectors.get(&key) {
		return Ok(v.clone());
	}
	let v = embed_via_service(
		&s,
		std::slice::from_ref(&text.to_string()),
		shared::CachePolicy::Reusable,
	)
	.await?
	.into_iter()
	.next()
	.context("embedding service returned no vector")?;
	cache().write().unwrap().insert(key, v.clone());
	Ok(v)
}

/// Embed many texts in one batch. Cached entries (from this process's memory
/// or loaded from disk on first call) are returned without re-running
/// inference; uncached entries are batched together.
///
/// After computing new entries, the whole in-memory cache is snapshotted and
/// persisted atomically (temp-write + rename). This is the path that
/// auto-activation uses for trigger sets — tap update → some trigger texts
/// change → those hash to new keys → only the delta is re-embedded → the
/// fresh cache replaces the file on disk. The cache evicts its oldest entries
/// at capacity; eviction only causes inference to run again on the next miss.
pub async fn embed_many(texts: &[String]) -> Result<Vec<Vec<f32>>> {
	let s = shared().await?;
	ensure_disk_cache_loaded(&s.revision);
	embed_many_cached(texts, &s.revision, Inference::Shared(&s)).await
}

/// Conversation vectors belong to the caller's bounded session index.
pub(crate) async fn embed_transient(texts: &[String]) -> Result<Vec<Vec<f32>>> {
	embed_via_service(&shared().await?, texts, shared::CachePolicy::Transient).await
}

async fn embed_local(texts: &[String]) -> Result<Vec<Vec<f32>>> {
	Ok(model()
		.await?
		.provider
		.generate_embeddings_batch(texts.to_vec(), InputType::None)
		.await?
		.0)
}

enum Inference<'a> {
	Shared(&'a Arc<Elected>),
	Local,
}

async fn embed_many_cached(texts: &[String], revision: &str, inference: Inference<'_>) -> Result<Vec<Vec<f32>>> {
	let mut result: Vec<Option<Vec<f32>>> = Vec::with_capacity(texts.len());
	let mut to_compute: Vec<(usize, String)> = Vec::new();
	{
		let cache_r = cache().read().unwrap();
		for (i, t) in texts.iter().enumerate() {
			if let Some(v) = cache_r.vectors.get(&cache_key(t)) {
				result.push(Some(v.clone()));
			} else {
				result.push(None);
				to_compute.push((i, t.clone()));
			}
		}
	}

	if !to_compute.is_empty() {
		// Dedup identical inputs: an overlapping/repeated text is embedded ONCE
		// and fanned out to every position that needs it. Embedding is a pure
		// function of text — two equal texts must map to the same vector — so
		// computing each occurrence separately only wastes inference.
		let mut unique: Vec<String> = Vec::new();
		let mut seen = std::collections::HashSet::new();
		for (_, t) in &to_compute {
			if seen.insert(cache_key(t)) {
				unique.push(t.clone());
			}
		}

		let computed = match inference {
			Inference::Shared(elected) => embed_via_service(elected, &unique, shared::CachePolicy::Reusable).await?,
			Inference::Local => embed_local(&unique).await?,
		};
		anyhow::ensure!(
			computed.len() == unique.len(),
			"embedding service returned the wrong vector count"
		);
		anyhow::ensure!(
			computed
				.iter()
				.all(|vector| vector.len() == EMBED_DIM && vector.iter().all(|value| value.is_finite())),
			"embedding service returned an invalid vector"
		);
		let computed: HashMap<_, _> = unique
			.into_iter()
			.zip(computed)
			.map(|(text, vector)| (cache_key(&text), vector))
			.collect();
		for (idx, text) in to_compute {
			result[idx] = Some(
				computed
					.get(&cache_key(&text))
					.context("computed embedding missing for input")?
					.clone(),
			);
		}
		{
			let mut cache_w = cache().write().unwrap();
			for (key, vector) in computed {
				cache_w.insert(key, vector);
			}
		}
		// Persist after the write lock is released so the snapshot inside
		// `save_disk_cache_locked` doesn't deadlock against itself.
		save_disk_cache_locked(revision);
	}

	result
		.into_iter()
		.map(|vector| vector.context("embedding result missing for input"))
		.collect()
}

/// Cosine similarity between two equal-length vectors.
/// Returns 0.0 if lengths differ or either vector is zero.
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
	if a.len() != b.len() || a.is_empty() {
		return 0.0;
	}
	let mut dot = 0.0_f32;
	let mut na = 0.0_f32;
	let mut nb = 0.0_f32;
	for (x, y) in a.iter().zip(b.iter()) {
		dot += x * y;
		na += x * x;
		nb += y * y;
	}
	let denom = na.sqrt() * nb.sqrt();
	if denom == 0.0 {
		0.0
	} else {
		dot / denom
	}
}

/// The model's own tokenizer with truncation switched off: a whole text must be
/// counted and cut, not only the part the model accepts. The elected service
/// derives it from the tokenizer the owner serialized into the handshake and
/// its clients parse, so both sides chunk identically. `None` until the
/// service is joined; callers then fall back to a char estimate.
fn tokenizer() -> Option<Arc<Tokenizer>> {
	Some(Arc::clone(&SHARED.read().unwrap().as_ref()?.whole_text_tokenizer))
}

/// Split `text` into chunks that each fit MiniLM-L6's token window (reserving 2
/// tokens for the [CLS]/[SEP] the model adds at embed time); nothing is
/// dropped. A cut is moved back to the start of a character a token begins
/// inside, and a window is shortened until the piece fits when encoded alone;
/// one character is the floor. Text within the window returns as one chunk. The
/// char-window fallback is taken when there is no tokenizer, when the encode
/// fails, or when the split comes back empty.
pub fn chunk_to_token_limit(text: &str, max_tokens: usize) -> Vec<String> {
	let trimmed = text.trim();
	if trimmed.is_empty() {
		return Vec::new();
	}
	let content_cap = max_tokens.saturating_sub(2).max(1);
	let fallback_chars = content_cap.saturating_mul(4).max(1);
	let Some(tok) = tokenizer() else {
		return chunk_by_chars(trimmed, fallback_chars);
	};
	let Ok(enc) = tok.encode(trimmed, false) else {
		return chunk_by_chars(trimmed, fallback_chars);
	};
	if enc.len() <= content_cap {
		return vec![trimmed.to_string()];
	}
	// A piece is embedded on its own, so it must fit the window when counted
	// alone; a piece that cannot be counted is treated as too big and shrinks
	// to the floor.
	let pieces = split_at_token_offsets(trimmed, enc.get_offsets(), content_cap, |piece| {
		tok.encode(piece, false).map_or(usize::MAX, |alone| alone.len())
	});
	if pieces.is_empty() {
		return chunk_by_chars(trimmed, fallback_chars);
	}
	pieces
}

/// Cut `text` into pieces that tile it by byte position, each within
/// `content_cap` tokens when `count_alone` counts it out of its context.
///
/// Token offsets come from a byte-level BPE, which can start a token on a
/// continuation byte of a multi-byte character, so a cut taken at a token start
/// moves back to the start of the character it falls in: the leading bytes go to
/// the next piece, never to both and never to neither. Every offset used for
/// slicing is therefore a character boundary.
fn split_at_token_offsets(
	text: &str,
	offsets: &[(usize, usize)],
	content_cap: usize,
	count_alone: impl Fn(&str) -> usize,
) -> Vec<String> {
	// The end of a window is where the first token that does not belong starts,
	// or the end of the text for the last window, moved back to a character
	// boundary. A window that falls inside one character takes it whole.
	let window_end = |end_token: usize, start_byte: usize| {
		let mut end = if end_token < offsets.len() {
			offsets[end_token].0
		} else {
			text.len()
		};
		while end > start_byte && !text.is_char_boundary(end) {
			end -= 1;
		}
		if end == start_byte {
			end = start_byte + 1;
			while !text.is_char_boundary(end) {
				end += 1;
			}
		}
		end
	};

	let mut pieces = Vec::new();
	let mut start_byte = 0usize;
	let mut first_token = 0usize;
	while start_byte < text.len() {
		while first_token < offsets.len() && offsets[first_token].0 < start_byte {
			first_token += 1;
		}
		let mut end_token = (first_token + content_cap).min(offsets.len());
		let mut end_byte = window_end(end_token, start_byte);
		// Out of its context a piece can count more tokens than it spans in the
		// text, so hand tokens back until it fits the window it was cut for. One
		// character is the floor: half a character is not text.
		while end_token > first_token && count_alone(text[start_byte..end_byte].trim()) > content_cap {
			end_token -= 1;
			end_byte = window_end(end_token, start_byte);
		}
		let piece = text[start_byte..end_byte].trim();
		if !piece.is_empty() {
			pieces.push(piece.to_string());
		}
		start_byte = end_byte;
	}
	pieces
}

/// Simple char-window splitter — the tokenizer-unavailable fallback. A text
/// within budget returns as one chunk; nothing is dropped.
fn chunk_by_chars(text: &str, max_chars: usize) -> Vec<String> {
	let trimmed = text.trim();
	let chars: Vec<char> = trimmed.chars().collect();
	if chars.is_empty() {
		return Vec::new();
	}
	if chars.len() <= max_chars {
		return vec![trimmed.to_string()];
	}
	chars.chunks(max_chars).map(|c| c.iter().collect()).collect()
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
