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

#[test]
fn default_meta_has_all_fields_none() {
	let meta = SessionMeta::default();
	assert!(meta.title.is_none());
	assert!(meta.role.is_none());
	assert!(meta.model.is_none());
}

#[test]
fn max_title_chars_is_160() {
	assert_eq!(MAX_TITLE_CHARS, 160);
}

#[test]
fn meta_serde_round_trip_skips_none_fields() {
	let empty = SessionMeta::default();
	assert_eq!(serde_json::to_string(&empty).unwrap(), "{}");

	let full = SessionMeta {
		title: Some("t".into()),
		role: Some("developer".into()),
		model: Some("openrouter:m".into()),
	};
	let json = serde_json::to_string(&full).unwrap();
	let back: SessionMeta = serde_json::from_str(&json).unwrap();
	assert_eq!(back.title.as_deref(), Some("t"));
	assert_eq!(back.role.as_deref(), Some("developer"));
	assert_eq!(back.model.as_deref(), Some("openrouter:m"));

	// Absent fields deserialize to None (serde default)
	let partial: SessionMeta = serde_json::from_str(r#"{"role":"dev"}"#).unwrap();
	assert!(partial.title.is_none());
	assert_eq!(partial.role.as_deref(), Some("dev"));
}

#[test]
#[serial_test::serial]
fn missing_session_has_no_meta() {
	let _guard = SharedDataDir::new();
	assert!(get_session_meta("no-such-session").is_none());
}

#[tokio::test]
#[serial_test::serial]
async fn a_new_snapshot_picks_up_renames() {
	let _guard = SharedDataDir::new();
	set_session_title("s", Some("before"), None, None).await.unwrap();
	let snapshot = session_meta_snapshot();
	set_session_title("s", Some("after"), None, None).await.unwrap();

	assert_eq!(snapshot["s"].title.as_deref(), Some("before"));
	assert_eq!(session_meta_snapshot()["s"].title.as_deref(), Some("after"));
}

#[tokio::test]
#[serial_test::serial]
async fn set_session_title_trims_whitespace() {
	let _guard = SharedDataDir::new();
	let applied = set_session_title("s", Some("  hello world  "), None, None)
		.await
		.unwrap();
	assert_eq!(applied.as_deref(), Some("hello world"));
	assert_eq!(get_session_meta("s").unwrap().title.as_deref(), Some("hello world"));
}

#[tokio::test]
#[serial_test::serial]
async fn set_session_title_caps_at_max_chars() {
	let _guard = SharedDataDir::new();
	let long = format!("  {}  ", "x".repeat(MAX_TITLE_CHARS + 40));
	let applied = set_session_title("s", Some(long.as_str()), None, None)
		.await
		.unwrap()
		.expect("non-empty title");
	assert_eq!(applied.chars().count(), MAX_TITLE_CHARS);
	assert!(applied.chars().all(|c| c == 'x'));
}

#[tokio::test]
#[serial_test::serial]
async fn set_session_title_caps_on_char_boundary_for_multibyte() {
	let _guard = SharedDataDir::new();
	let long = "é".repeat(MAX_TITLE_CHARS + 10);
	let applied = set_session_title("s", Some(long.as_str()), None, None)
		.await
		.unwrap()
		.expect("non-empty title");
	// Capped by chars, not bytes — é is 2 bytes in UTF-8.
	assert_eq!(applied.chars().count(), MAX_TITLE_CHARS);
	assert_eq!(applied.len(), MAX_TITLE_CHARS * 2);
}

#[tokio::test]
#[serial_test::serial]
async fn whitespace_only_title_clears() {
	let _guard = SharedDataDir::new();
	set_session_title("s", Some("real title"), None, None).await.unwrap();
	let applied = set_session_title("s", Some("   "), None, None).await.unwrap();
	assert_eq!(applied, None);
	assert!(get_session_meta("s").unwrap().title.is_none());
}

#[tokio::test]
#[serial_test::serial]
async fn none_title_clears_but_keeps_role_and_model() {
	let _guard = SharedDataDir::new();
	set_session_title("s", Some("title"), Some("developer"), Some("openrouter:m"))
		.await
		.unwrap();
	let applied = set_session_title("s", None, None, None).await.unwrap();
	assert_eq!(applied, None);
	let meta = get_session_meta("s").unwrap();
	assert!(meta.title.is_none());
	assert_eq!(meta.role.as_deref(), Some("developer"));
	assert_eq!(meta.model.as_deref(), Some("openrouter:m"));
}

#[tokio::test]
#[serial_test::serial]
async fn set_session_title_updates_role_and_model_snapshots() {
	let _guard = SharedDataDir::new();
	set_session_title(
		"s",
		Some("t"),
		Some("developer:general"),
		Some("anthropic:claude-sonnet-4-5"),
	)
	.await
	.unwrap();
	let meta = get_session_meta("s").unwrap();
	assert_eq!(meta.role.as_deref(), Some("developer:general"));
	assert_eq!(meta.model.as_deref(), Some("anthropic:claude-sonnet-4-5"));
}

#[tokio::test]
#[serial_test::serial]
async fn record_session_meta_stores_role_and_model_without_title() {
	let _guard = SharedDataDir::new();
	record_session_meta("s", "developer", "openrouter:m").await;
	let meta = get_session_meta("s").unwrap();
	assert!(meta.title.is_none());
	assert_eq!(meta.role.as_deref(), Some("developer"));
	assert_eq!(meta.model.as_deref(), Some("openrouter:m"));
}

#[tokio::test]
#[serial_test::serial]
async fn record_session_meta_preserves_existing_title() {
	let _guard = SharedDataDir::new();
	set_session_title("s", Some("keep me"), None, None).await.unwrap();
	record_session_meta("s", "developer", "openrouter:m").await;
	assert_eq!(get_session_meta("s").unwrap().title.as_deref(), Some("keep me"));
}

#[tokio::test]
#[serial_test::serial]
async fn a_corrupt_store_is_never_overwritten() {
	let _guard = SharedDataDir::new();
	let dir = crate::directories::get_sessions_dir().unwrap();
	let store = dir.join("titles.json");
	std::fs::write(&store, "not valid json {{{").unwrap();
	assert!(get_session_meta("s").is_none());

	// Saving over it as an empty map would erase every title it held, so the
	// unreadable bytes are moved aside and the sidecar starts again from empty.
	set_session_title("s", Some("fresh"), None, None).await.unwrap();
	record_session_meta("s", "developer", "openrouter:m").await;
	assert_eq!(
		std::fs::read_to_string(dir.join("titles.json.corrupt")).unwrap(),
		"not valid json {{{"
	);
	assert_eq!(get_session_meta("s").unwrap().title.as_deref(), Some("fresh"));
}

/// A directory in place of the store is an IO error, not a parse failure:
/// quarantining it would rename the directory and hide the real problem.
#[tokio::test]
#[serial_test::serial]
async fn an_unreadable_store_is_not_quarantined() {
	let _guard = SharedDataDir::new();
	let dir = crate::directories::get_sessions_dir().unwrap();
	let store = dir.join("titles.json");
	std::fs::create_dir(&store).unwrap();

	assert!(set_session_title("s", Some("fresh"), None, None).await.is_err());
	assert!(store.is_dir(), "the store must be left exactly as it was");
	assert!(
		!dir.join("titles.json.corrupt").exists(),
		"an IO error must not quarantine"
	);
}

/// The store's lock is what keeps a writer from saving back a map another
/// writer is replacing: hold it here, and the writer must still be waiting.
#[tokio::test]
#[serial_test::serial]
async fn a_writer_waits_for_the_store_lock() {
	// Long enough that a writer ignoring the lock has certainly finished, short
	// enough that a waiting writer is not mistaken for a hang.
	const LOCK_HELD: std::time::Duration = std::time::Duration::from_millis(500);
	// The lock is free again: taking it and writing one file is instant, so a
	// writer that never arrives is a hang, not a slow write.
	const LOCK_FREE: std::time::Duration = std::time::Duration::from_secs(10);

	let _guard = SharedDataDir::new();
	let dir = crate::directories::get_sessions_dir().unwrap();
	set_session_title("existing", Some("kept"), None, None).await.unwrap();

	let lock = crate::utils::atomic_file::lock(&dir.join("titles.lock")).unwrap();
	let (started_tx, started_rx) = std::sync::mpsc::channel();
	let (done_tx, done_rx) = std::sync::mpsc::channel();
	let writer = std::thread::spawn(move || {
		let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
		started_tx.send(()).unwrap();
		let applied = runtime
			.block_on(set_session_title("blocked", Some("after the lock"), None, None))
			.unwrap();
		done_tx.send(applied).unwrap();
	});

	// The clock on the held lock starts once the writer is up: a thread that
	// never got scheduled must not pass as a waiting one.
	started_rx.recv_timeout(LOCK_FREE).expect("the writer thread started");
	assert!(
		matches!(
			done_rx.recv_timeout(LOCK_HELD),
			Err(std::sync::mpsc::RecvTimeoutError::Timeout)
		),
		"the writer finished while the store lock was held"
	);
	drop(lock);

	let applied = done_rx
		.recv_timeout(LOCK_FREE)
		.expect("the writer finishes once the lock is free");
	assert_eq!(applied.as_deref(), Some("after the lock"));
	writer.join().unwrap();

	assert_eq!(get_session_meta("existing").unwrap().title.as_deref(), Some("kept"));
	assert_eq!(
		get_session_meta("blocked").unwrap().title.as_deref(),
		Some("after the lock")
	);
}
