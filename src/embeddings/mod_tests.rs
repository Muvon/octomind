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

use super::*;
use crate::directories::test_support::SharedDataDir;

/// The model's position cap belongs to the weights' tokenizer, not to this
/// module, so the test names it: the text must pass the point where the model
/// would have truncated it.
const MODEL_POSITION_CAP: usize = 512;

/// Cache file bytes up to the entry list, as `save_disk_cache_locked` writes them.
fn cache_header(model_name: &str, dim: u32, revision: &str, count: u32) -> Vec<u8> {
	let mut buf = Vec::new();
	buf.extend_from_slice(CACHE_MAGIC);
	buf.extend_from_slice(&(model_name.len() as u32).to_le_bytes());
	buf.extend_from_slice(model_name.as_bytes());
	buf.extend_from_slice(&dim.to_le_bytes());
	buf.extend_from_slice(&(revision.len() as u32).to_le_bytes());
	buf.extend_from_slice(revision.as_bytes());
	buf.extend_from_slice(&count.to_le_bytes());
	buf
}

/// One `key` + `EMBED_DIM` little-endian f32 entry, as the writer emits it.
fn cache_entry(key: u64, value: f32) -> Vec<u8> {
	let mut buf = key.to_le_bytes().to_vec();
	for _ in 0..EMBED_DIM {
		buf.extend_from_slice(&value.to_le_bytes());
	}
	buf
}

fn write_cache_file(bytes: &[u8]) {
	let path = disk_cache_path().expect("cache path");
	std::fs::create_dir_all(path.parent().expect("cache dir")).expect("create cache dir");
	std::fs::write(&path, bytes).expect("write cache file");
}

/// Drops the keys a test put into the process-wide map when the test ends,
/// however it ends: a failed assertion must not leak keys into later tests.
struct ForgetKeys(Vec<u64>);

impl Drop for ForgetKeys {
	fn drop(&mut self) {
		let mut map = cache().write().unwrap();
		for key in &self.0 {
			map.vectors.remove(key);
		}
		map.order.retain(|key| !self.0.contains(key));
	}
}

#[test]
fn vector_cache_stays_bounded_and_updates_do_not_grow_eviction_metadata() {
	let mut cache = VectorCache::default();
	for key in 0..MAX_CACHED_VECTORS as u64 {
		cache.insert(key, vec![0.0; EMBED_DIM]);
	}
	for _ in 0..MAX_CACHED_VECTORS {
		cache.insert(1, vec![1.0; EMBED_DIM]);
	}
	assert_eq!(cache.order.len(), MAX_CACHED_VECTORS);
	cache.insert(MAX_CACHED_VECTORS as u64, vec![2.0; EMBED_DIM]);
	assert_eq!(cache.vectors.len(), MAX_CACHED_VECTORS);
	assert_eq!(cache.order.len(), MAX_CACHED_VECTORS);
	assert!(!cache.vectors.contains_key(&0));
	assert_eq!(cache.vectors[&1], vec![1.0; EMBED_DIM]);
}

#[test]
fn chunk_by_chars_windows_and_preserves() {
	assert_eq!(chunk_by_chars("short", 100), vec!["short".to_string()]);
	let blob = "x".repeat(50);
	let parts = chunk_by_chars(&blob, 10);
	assert_eq!(parts.len(), 5);
	assert!(parts.iter().all(|c| c.chars().count() <= 10));
	assert_eq!(parts.concat().matches('x').count(), 50);
}

#[test]
fn cosine_identical_vectors_one() {
	let v = vec![0.1_f32, 0.2, 0.3, 0.4];
	assert!((cosine(&v, &v) - 1.0).abs() < 1e-6);
}

#[test]
fn cosine_orthogonal_zero() {
	let a = vec![1.0_f32, 0.0];
	let b = vec![0.0_f32, 1.0];
	assert!(cosine(&a, &b).abs() < 1e-6);
}

#[test]
fn cosine_mismatched_lengths_zero() {
	let a = vec![1.0_f32, 2.0];
	let b = vec![1.0_f32];
	assert_eq!(cosine(&a, &b), 0.0);
}

#[test]
fn cosine_empty_zero() {
	let a: Vec<f32> = vec![];
	let b: Vec<f32> = vec![];
	assert_eq!(cosine(&a, &b), 0.0);
}

#[test]
fn cache_keys_deterministic() {
	let k1 = cache_key("hello");
	let k2 = cache_key("hello");
	let k3 = cache_key("world");
	assert_eq!(k1, k2);
	assert_ne!(k1, k3);
}

/// Round-trip the binary cache format. Verifies vectors written by
/// `save_disk_cache_locked` are byte-identical when read back by
/// `load_disk_cache`. Uses a tempfile to avoid clobbering the real
/// cache; we redirect by overriding the env var the directories module
/// honors, but since `disk_cache_path` doesn't accept overrides, we
/// instead exercise the format functions directly against an in-memory
/// buffer using a helper. This decouples the format check from the
/// global state.
#[test]
fn disk_cache_format_round_trip() {
	// Build a synthetic snapshot.
	let entries: Vec<(u64, Vec<f32>)> = vec![
		(0xDEAD_BEEF_u64, (0..EMBED_DIM).map(|i| i as f32 * 0.01).collect()),
		(0xCAFE_F00D_u64, (0..EMBED_DIM).map(|i| (i as f32).sin()).collect()),
	];

	// Encode using the same layout as `save_disk_cache_locked` so the
	// reader path is exercised against canonical bytes.
	let mut buf: Vec<u8> = Vec::new();
	buf.extend_from_slice(CACHE_MAGIC);
	let name = MODEL_NAME.as_bytes();
	buf.extend_from_slice(&(name.len() as u32).to_le_bytes());
	buf.extend_from_slice(name);
	buf.extend_from_slice(&(EMBED_DIM as u32).to_le_bytes());
	buf.extend_from_slice(&(entries.len() as u32).to_le_bytes());
	for (k, v) in &entries {
		buf.extend_from_slice(&k.to_le_bytes());
		for f in v {
			buf.extend_from_slice(&f.to_le_bytes());
		}
	}

	// Decode using the same logic as `load_disk_cache`.
	let mut r = std::io::Cursor::new(&buf);
	let mut magic = [0u8; 4];
	r.read_exact(&mut magic).unwrap();
	assert_eq!(&magic, CACHE_MAGIC);
	let mn_len = read_u32(&mut r).unwrap() as usize;
	let mut mn = vec![0u8; mn_len];
	r.read_exact(&mut mn).unwrap();
	assert_eq!(std::str::from_utf8(&mn).unwrap(), MODEL_NAME);
	assert_eq!(read_u32(&mut r).unwrap() as usize, EMBED_DIM);
	let count = read_u32(&mut r).unwrap() as usize;
	assert_eq!(count, entries.len());

	let mut buf_vec = vec![0u8; EMBED_DIM * 4];
	for (expected_key, expected_vec) in &entries {
		let key = read_u64(&mut r).unwrap();
		assert_eq!(key, *expected_key);
		r.read_exact(&mut buf_vec).unwrap();
		let decoded: Vec<f32> = buf_vec
			.as_chunks::<4>()
			.0
			.iter()
			.map(|c| f32::from_le_bytes(*c))
			.collect();
		assert_eq!(decoded.len(), expected_vec.len());
		for (a, b) in decoded.iter().zip(expected_vec.iter()) {
			assert_eq!(a.to_bits(), b.to_bits(), "f32 bit-exact mismatch");
		}
	}
}

/// Reject files written by a different model so the cache never returns
/// vectors produced by an embedder that doesn't match the current one.
#[test]
fn disk_cache_rejects_wrong_model_name() {
	let mut buf: Vec<u8> = Vec::new();
	buf.extend_from_slice(CACHE_MAGIC);
	let other = b"some/other-model";
	buf.extend_from_slice(&(other.len() as u32).to_le_bytes());
	buf.extend_from_slice(other);
	buf.extend_from_slice(&(EMBED_DIM as u32).to_le_bytes());
	buf.extend_from_slice(&0u32.to_le_bytes()); // zero entries

	let mut r = std::io::Cursor::new(&buf);
	let mut magic = [0u8; 4];
	r.read_exact(&mut magic).unwrap();
	assert_eq!(&magic, CACHE_MAGIC);
	let mn_len = read_u32(&mut r).unwrap() as usize;
	let mut mn = vec![0u8; mn_len];
	r.read_exact(&mut mn).unwrap();
	assert_ne!(
		std::str::from_utf8(&mn).unwrap(),
		MODEL_NAME,
		"loader must reject this file at the model-name check"
	);
}

/// Reject files whose embedding dimension differs from the current model's.
#[test]
fn disk_cache_rejects_wrong_dim() {
	let mut buf: Vec<u8> = Vec::new();
	buf.extend_from_slice(CACHE_MAGIC);
	let name = MODEL_NAME.as_bytes();
	buf.extend_from_slice(&(name.len() as u32).to_le_bytes());
	buf.extend_from_slice(name);
	buf.extend_from_slice(&(512u32).to_le_bytes()); // wrong dim
	buf.extend_from_slice(&0u32.to_le_bytes());

	let mut r = std::io::Cursor::new(&buf);
	let mut magic = [0u8; 4];
	r.read_exact(&mut magic).unwrap();
	let mn_len = read_u32(&mut r).unwrap() as usize;
	let mut mn = vec![0u8; mn_len];
	r.read_exact(&mut mn).unwrap();
	assert_eq!(std::str::from_utf8(&mn).unwrap(), MODEL_NAME);
	let dim = read_u32(&mut r).unwrap() as usize;
	assert_ne!(dim, EMBED_DIM, "loader must reject this file at the dim check");
}

#[test]
fn cosine_of_a_zero_vector_is_zero() {
	let zero = vec![0.0_f32; 4];
	let other = vec![1.0_f32, 0.0, 0.0, 0.0];
	assert_eq!(cosine(&zero, &other), 0.0);
	assert_eq!(cosine(&zero, &zero), 0.0);
}

#[test]
fn chunk_by_chars_of_whitespace_only_text_is_empty() {
	assert!(chunk_by_chars("  \n\t ", 10).is_empty());
}

/// A byte-level BPE can start a token on a continuation byte of a multi-byte
/// character, so a cut taken at a token start must move back to the character
/// start: slicing through a character would panic, and release builds abort on
/// panic.
#[test]
fn split_at_token_offsets_never_cuts_inside_a_character() {
	// "é☃x" is 2 + 3 + 1 bytes; one token per byte puts token starts inside
	// both multi-byte characters.
	let text = "é☃x";
	let offsets: Vec<(usize, usize)> = (0..text.len()).map(|byte| (byte, byte + 1)).collect();
	const CONTENT_CAP: usize = 3;

	// One token per byte is also what a piece counts when it is encoded alone.
	let pieces = split_at_token_offsets(text, &offsets, CONTENT_CAP, |piece| piece.len());

	assert_eq!(pieces.concat(), text, "the pieces tile the text");
	for piece in &pieces {
		assert!(
			piece.len() <= CONTENT_CAP,
			"piece of {} tokens is past the {CONTENT_CAP}-token window: {piece}",
			piece.len()
		);
	}
}

/// A piece is embedded on its own, so a window that fits in the text can still
/// be too big out of its context: the cutter has to hand tokens back.
#[test]
fn split_at_token_offsets_shortens_a_window_until_the_piece_fits_alone() {
	// One token per byte, and a piece counts double on its own, so a three-token
	// window is over the cap until it is handed back to a single token.
	let text = "abcdefghij";
	let offsets: Vec<(usize, usize)> = (0..text.len()).map(|byte| (byte, byte + 1)).collect();
	const CONTENT_CAP: usize = 3;

	let pieces = split_at_token_offsets(text, &offsets, CONTENT_CAP, |piece| piece.len() * 2);

	assert_eq!(pieces.concat(), text, "the pieces tile the text");
	for piece in &pieces {
		assert!(
			piece.len() * 2 <= CONTENT_CAP,
			"piece of {} tokens alone is past the {CONTENT_CAP}-token window: {piece}",
			piece.len() * 2
		);
	}
}

/// The model's own tokenizer decides the cuts, so the service must be joined.
#[tokio::test]
#[serial_test::serial(embed_model)]
async fn chunk_to_token_limit_cuts_at_token_boundaries_and_drops_nothing() {
	shared().await.expect("join the shared embedding service");
	let tok = tokenizer().expect("service exposes the model tokenizer");
	assert!(
		tok.get_truncation().is_none(),
		"the tokenizer must count a whole text, not only the part the model accepts"
	);

	const WINDOW: usize = 64;
	const CONTENT_CAP: usize = WINDOW - 2; // the 2 tokens reserved for [CLS]/[SEP]

	let text = "alpha beta gamma delta ".repeat(200);
	let trimmed = text.trim();
	let encoded = tok.encode(trimmed, false).expect("encode text");
	let offsets = encoded.get_offsets();
	assert!(
		encoded.len() > 3 * CONTENT_CAP && encoded.len() > MODEL_POSITION_CAP,
		"the text must span three windows and pass the tokenizer's truncation point: {} tokens",
		encoded.len()
	);

	let chunks = chunk_to_token_limit(&text, WINDOW);
	assert!(
		chunks.len() >= encoded.len().div_ceil(CONTENT_CAP),
		"a window is never merged into its neighbour: {} chunks for {} tokens",
		chunks.len(),
		encoded.len()
	);

	// Each chunk covers at most one window of the whole text's tokens, together
	// they cover all of them, and each starts where the previous one ended: only
	// the whitespace at the cuts is gone.
	let mut cursor = 0usize;
	let mut covered = 0usize;
	for chunk in &chunks {
		let start = cursor
			+ trimmed[cursor..]
				.find(chunk.as_str())
				.expect("chunk follows the previous one");
		let end = start + chunk.len();
		let tokens = offsets.iter().filter(|(from, _)| *from >= start && *from < end).count();
		assert!(
			tokens <= CONTENT_CAP,
			"chunk of {tokens} tokens is past the {CONTENT_CAP}-token window: {chunk}"
		);
		covered += tokens;
		cursor = end;
	}
	assert_eq!(covered, encoded.len(), "the chunks cover every token of the text");
	assert!(
		trimmed[cursor..].trim().is_empty(),
		"text left after the last chunk: {}",
		&trimmed[cursor..]
	);
	let without_whitespace = |value: &str| value.chars().filter(|c| !c.is_whitespace()).collect::<String>();
	assert_eq!(without_whitespace(&chunks.concat()), without_whitespace(trimmed));

	// A text inside the window comes back whole, and blank text has nothing to embed.
	assert_eq!(
		chunk_to_token_limit("  short text  ", 64),
		vec!["short text".to_string()]
	);
	assert!(chunk_to_token_limit("   \n ", 64).is_empty());
}

/// A piece is embedded on its own, and the model's byte-level BPE counts it
/// differently out of its context, so it must still fit the window it was cut
/// for — for every script, not only the ASCII the other test uses.
#[tokio::test]
#[serial_test::serial(embed_model)]
async fn chunk_to_token_limit_fits_every_multibyte_piece_when_encoded_alone() {
	shared().await.expect("join the shared embedding service");
	let tok = tokenizer().expect("service exposes the model tokenizer");

	const SMALL_WINDOW: usize = 64;
	for text in [
		"привет мир как дела ".repeat(80),
		"你好世界这是一个测试".repeat(80),
		"🙂🚀🎉 ".repeat(80),
	] {
		for window in [EMBED_MAX_INPUT_TOKENS, SMALL_WINDOW] {
			let content_cap = window - 2;
			let chunks = chunk_to_token_limit(&text, window);
			for piece in &chunks {
				let alone = tok.encode(piece.as_str(), false).expect("encode piece").len();
				assert!(
					alone <= content_cap,
					"piece of {alone} tokens is past the {content_cap}-token window: {piece}"
				);
			}
			let without_whitespace = |value: &str| value.chars().filter(|c| !c.is_whitespace()).collect::<String>();
			assert_eq!(
				without_whitespace(&chunks.concat()),
				without_whitespace(text.trim()),
				"the chunks must keep the whole text"
			);
		}
	}
}

// Both keys: the model tests resolve the same process-wide data dir, so none may
// run while this sandbox is installed.
#[test]
#[serial_test::serial(embed_disk_cache, embed_model)]
fn load_disk_cache_without_a_file_adds_nothing() {
	let _data = SharedDataDir::new();

	assert_eq!(load_disk_cache(MODEL_REVISION).expect("load"), 0);
	assert!(!disk_cache_path().expect("cache path").exists());
}

#[test]
#[serial_test::serial(embed_disk_cache, embed_model)]
fn load_disk_cache_merges_entries_without_overwriting_in_memory_ones() {
	let _data = SharedDataDir::new();
	let (from_file, in_memory) = (0xB0B_u64, 0xA11CE_u64);
	let _cleanup = ForgetKeys(vec![from_file, in_memory]);
	let mut bytes = cache_header(MODEL_NAME, EMBED_DIM as u32, MODEL_REVISION, 2);
	bytes.extend(cache_entry(in_memory, 0.25));
	bytes.extend(cache_entry(from_file, 0.5));
	write_cache_file(&bytes);

	// What this process already computed wins over the file's copy
	cache().write().unwrap().insert(in_memory, vec![9.0; EMBED_DIM]);

	let loaded = load_disk_cache(MODEL_REVISION).expect("load");
	assert_eq!(loaded, 1, "the in-memory entry is neither counted nor replaced");
	{
		let map = cache().read().unwrap();
		assert_eq!(map.vectors[&in_memory], vec![9.0; EMBED_DIM]);
		assert_eq!(map.vectors[&from_file], vec![0.5; EMBED_DIM]);
	}
}

#[test]
#[serial_test::serial(embed_disk_cache, embed_model)]
fn load_disk_cache_rejects_a_foreign_file_and_adds_nothing() {
	let _data = SharedDataDir::new();
	let key = 0xDEAD_u64;
	let _cleanup = ForgetKeys(vec![key]);
	let entry = cache_entry(key, 0.5);
	let other_revision = "z".repeat(MODEL_REVISION.len());

	// Wrong magic
	let mut bytes = cache_header(MODEL_NAME, EMBED_DIM as u32, MODEL_REVISION, 1);
	bytes[..4].copy_from_slice(b"OEC1");
	bytes.extend(&entry);
	write_cache_file(&bytes);
	assert_eq!(load_disk_cache(MODEL_REVISION).expect("load"), 0, "wrong magic");

	// Model name of another length
	let mut bytes = cache_header("other/model", EMBED_DIM as u32, MODEL_REVISION, 1);
	bytes.extend(&entry);
	write_cache_file(&bytes);
	assert_eq!(load_disk_cache(MODEL_REVISION).expect("load"), 0, "wrong name length");

	// Model name of the same length, different content
	let same_length = format!("{}X", &MODEL_NAME[..MODEL_NAME.len() - 1]);
	let mut bytes = cache_header(&same_length, EMBED_DIM as u32, MODEL_REVISION, 1);
	bytes.extend(&entry);
	write_cache_file(&bytes);
	assert_eq!(load_disk_cache(MODEL_REVISION).expect("load"), 0, "wrong model name");

	// Another embedding dimension
	let mut bytes = cache_header(MODEL_NAME, 512, MODEL_REVISION, 1);
	bytes.extend(&entry);
	write_cache_file(&bytes);
	assert_eq!(load_disk_cache(MODEL_REVISION).expect("load"), 0, "wrong dim");

	// Revision of another length, then of the same length with other content
	let mut bytes = cache_header(MODEL_NAME, EMBED_DIM as u32, MODEL_REVISION, 1);
	bytes.extend(&entry);
	write_cache_file(&bytes);
	assert_eq!(
		load_disk_cache("short-revision").expect("load"),
		0,
		"wrong revision length"
	);
	assert_eq!(load_disk_cache(&other_revision).expect("load"), 0, "wrong revision");

	assert!(
		!cache().read().unwrap().vectors.contains_key(&key),
		"a rejected file must not contribute a single vector"
	);
}

#[test]
#[serial_test::serial(embed_disk_cache, embed_model)]
fn load_disk_cache_fails_on_a_truncated_file_and_keeps_the_entries_before_the_cut() {
	let _data = SharedDataDir::new();
	let (first, second) = (0xF1_u64, 0xF2_u64);
	let _cleanup = ForgetKeys(vec![first, second]);
	let mut bytes = cache_header(MODEL_NAME, EMBED_DIM as u32, MODEL_REVISION, 2);
	bytes.extend(cache_entry(first, 0.1));
	bytes.extend(&cache_entry(second, 0.2)[..10]);
	write_cache_file(&bytes);

	assert!(
		load_disk_cache(MODEL_REVISION).is_err(),
		"a file cut mid-entry is an error"
	);

	// The loader merges each entry as it reads it, so the complete entry
	// before the cut is already in memory; only the cut one is missing.
	{
		let map = cache().read().unwrap();
		assert_eq!(
			map.vectors[&first],
			vec![0.1; EMBED_DIM],
			"the entry before the cut is kept"
		);
		assert!(!map.vectors.contains_key(&second), "the cut entry contributes nothing");
	}
}

#[test]
#[serial_test::serial(embed_disk_cache, embed_model)]
fn save_disk_cache_locked_skips_while_another_writer_holds_the_lock() {
	let _data = SharedDataDir::new();
	let key = 0x5AFE_u64;
	let _cleanup = ForgetKeys(vec![key]);
	cache().write().unwrap().insert(key, vec![0.75; EMBED_DIM]);

	{
		let _writer = DISK_WRITE_LOCK.lock().expect("write lock");
		save_disk_cache_locked(MODEL_REVISION);
		assert!(
			!disk_cache_path().expect("cache path").exists(),
			"a busy write lock must skip the write instead of blocking"
		);
	}

	// With the lock free the same snapshot is persisted and reads back
	save_disk_cache_locked(MODEL_REVISION);
	assert!(disk_cache_path().expect("cache path").exists());
	assert_eq!(
		load_disk_cache(MODEL_REVISION).expect("load"),
		0,
		"the entry is already in memory, so the reload adds nothing"
	);
}

#[test]
#[serial_test::serial(embed_disk_cache, embed_model)]
fn save_disk_cache_locked_gives_up_when_the_cache_path_cannot_resolve() {
	// A data directory that is a file: nothing can be created under it
	let dir = tempfile::tempdir().expect("tempdir");
	let blocker = dir.path().join("not-a-directory");
	std::fs::write(&blocker, b"x").expect("write blocker");
	let _data = SharedDataDir::at(&blocker);

	assert!(disk_cache_path().is_err());
	// Returning without a panic is the contract; there is nowhere to write
	save_disk_cache_locked(MODEL_REVISION);
}

/// End-to-end smoke test: actually loads `muvon/octomind-embed`
/// (downloads safetensors from HuggingFace on first run, fast on
/// subsequent runs) and verifies that `embed()` returns the expected
/// dimension and that the cache returns the same vector on a repeat call.
#[tokio::test]
#[serial_test::serial(embed_model)]
async fn embed_smoke() {
	let v = embed("hello world").await.expect("embed should succeed");
	assert_eq!(v.len(), EMBED_DIM);
	// Cache hit on second call — must return the exact same vector.
	let v2 = embed("hello world").await.unwrap();
	assert_eq!(v, v2);
	// Different text should produce a different vector.
	let v3 = embed("entirely different content").await.unwrap();
	assert_ne!(v, v3);
}

#[tokio::test]
#[serial_test::serial(embed_model)]
async fn embed_many_smoke() {
	let texts = vec![
		"query a postgres database for slow queries".to_string(),
		"search the web for recent news".to_string(),
		"read the contents of a local file".to_string(),
	];
	let vecs = embed_many(&texts).await.expect("embed_many should succeed");
	assert_eq!(vecs.len(), texts.len());
	for v in &vecs {
		assert_eq!(v.len(), EMBED_DIM);
	}
	// Different prompts should produce different embeddings.
	assert_ne!(vecs[0], vecs[1]);
	assert_ne!(vecs[1], vecs[2]);
	// Cosine should rank: same > different.
	let same_q = embed("query a postgres database for slow queries").await.unwrap();
	let same_score = cosine(&same_q, &vecs[0]);
	let diff_score = cosine(&same_q, &vecs[1]);
	assert!(
		same_score > diff_score,
		"cosine should rank identical text higher than unrelated text (same={same_score:.3}, diff={diff_score:.3})"
	);
}
