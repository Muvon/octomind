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

#[test]
#[serial_test::serial]
fn set_session_title_trims_whitespace() {
	let _guard = SharedDataDir::new();
	let applied = set_session_title("s", Some("  hello world  "), None, None).unwrap();
	assert_eq!(applied.as_deref(), Some("hello world"));
	assert_eq!(get_session_meta("s").unwrap().title.as_deref(), Some("hello world"));
}

#[test]
#[serial_test::serial]
fn set_session_title_caps_at_max_chars() {
	let _guard = SharedDataDir::new();
	let long = format!("  {}  ", "x".repeat(MAX_TITLE_CHARS + 40));
	let applied = set_session_title("s", Some(long.as_str()), None, None)
		.unwrap()
		.expect("non-empty title");
	assert_eq!(applied.chars().count(), MAX_TITLE_CHARS);
	assert!(applied.chars().all(|c| c == 'x'));
}

#[test]
#[serial_test::serial]
fn set_session_title_caps_on_char_boundary_for_multibyte() {
	let _guard = SharedDataDir::new();
	let long = "é".repeat(MAX_TITLE_CHARS + 10);
	let applied = set_session_title("s", Some(long.as_str()), None, None)
		.unwrap()
		.expect("non-empty title");
	// Capped by chars, not bytes — é is 2 bytes in UTF-8.
	assert_eq!(applied.chars().count(), MAX_TITLE_CHARS);
	assert_eq!(applied.len(), MAX_TITLE_CHARS * 2);
}

#[test]
#[serial_test::serial]
fn whitespace_only_title_clears() {
	let _guard = SharedDataDir::new();
	set_session_title("s", Some("real title"), None, None).unwrap();
	let applied = set_session_title("s", Some("   "), None, None).unwrap();
	assert_eq!(applied, None);
	assert!(get_session_meta("s").unwrap().title.is_none());
}

#[test]
#[serial_test::serial]
fn none_title_clears_but_keeps_role_and_model() {
	let _guard = SharedDataDir::new();
	set_session_title("s", Some("title"), Some("developer"), Some("openrouter:m")).unwrap();
	let applied = set_session_title("s", None, None, None).unwrap();
	assert_eq!(applied, None);
	let meta = get_session_meta("s").unwrap();
	assert!(meta.title.is_none());
	assert_eq!(meta.role.as_deref(), Some("developer"));
	assert_eq!(meta.model.as_deref(), Some("openrouter:m"));
}

#[test]
#[serial_test::serial]
fn set_session_title_updates_role_and_model_snapshots() {
	let _guard = SharedDataDir::new();
	set_session_title(
		"s",
		Some("t"),
		Some("developer:general"),
		Some("anthropic:claude-sonnet-4-5"),
	)
	.unwrap();
	let meta = get_session_meta("s").unwrap();
	assert_eq!(meta.role.as_deref(), Some("developer:general"));
	assert_eq!(meta.model.as_deref(), Some("anthropic:claude-sonnet-4-5"));
}

#[test]
#[serial_test::serial]
fn record_session_meta_stores_role_and_model_without_title() {
	let _guard = SharedDataDir::new();
	record_session_meta("s", "developer", "openrouter:m");
	let meta = get_session_meta("s").unwrap();
	assert!(meta.title.is_none());
	assert_eq!(meta.role.as_deref(), Some("developer"));
	assert_eq!(meta.model.as_deref(), Some("openrouter:m"));
}

#[test]
#[serial_test::serial]
fn record_session_meta_preserves_existing_title() {
	let _guard = SharedDataDir::new();
	set_session_title("s", Some("keep me"), None, None).unwrap();
	record_session_meta("s", "developer", "openrouter:m");
	assert_eq!(get_session_meta("s").unwrap().title.as_deref(), Some("keep me"));
}

#[test]
#[serial_test::serial]
fn a_corrupt_store_is_never_overwritten() {
	let _guard = SharedDataDir::new();
	let dir = crate::directories::get_sessions_dir().unwrap();
	let store = dir.join("titles.json");
	std::fs::write(&store, "not valid json {{{").unwrap();
	assert!(get_session_meta("s").is_none());

	// Saving over it as an empty map would erase every title it held, so the
	// unreadable bytes are moved aside and the sidecar starts again from empty.
	set_session_title("s", Some("fresh"), None, None).unwrap();
	record_session_meta("s", "developer", "openrouter:m");
	assert_eq!(
		std::fs::read_to_string(dir.join("titles.json.corrupt")).unwrap(),
		"not valid json {{{"
	);
	assert_eq!(get_session_meta("s").unwrap().title.as_deref(), Some("fresh"));
}

/// A directory in place of the store is an IO error, not a parse failure:
/// quarantining it would rename the directory and hide the real problem.
#[test]
#[serial_test::serial]
fn an_unreadable_store_is_not_quarantined() {
	let _guard = SharedDataDir::new();
	let dir = crate::directories::get_sessions_dir().unwrap();
	let store = dir.join("titles.json");
	std::fs::create_dir(&store).unwrap();

	assert!(set_session_title("s", Some("fresh"), None, None).is_err());
	assert!(store.is_dir(), "the store must be left exactly as it was");
	assert!(
		!dir.join("titles.json.corrupt").exists(),
		"an IO error must not quarantine"
	);
}

/// Sessions that start or rename at the same moment must not drop each other's titles.
#[test]
#[serial_test::serial]
fn concurrent_writers_keep_every_title() {
	const WRITERS: usize = 16;
	let _guard = SharedDataDir::new();
	set_session_title("existing", Some("kept"), None, None).unwrap();

	let writers: Vec<_> = (0..WRITERS)
		.map(|i| {
			std::thread::spawn(move || {
				let name = format!("s{i}");
				set_session_title(&name, Some(&format!("title {i}")), None, None).unwrap();
				record_session_meta(&name, "developer", "openrouter:m");
			})
		})
		.collect();
	for writer in writers {
		writer.join().unwrap();
	}

	assert_eq!(get_session_meta("existing").unwrap().title.as_deref(), Some("kept"));
	for i in 0..WRITERS {
		let meta = get_session_meta(&format!("s{i}")).unwrap();
		assert_eq!(meta.title, Some(format!("title {i}")));
		assert_eq!(meta.role.as_deref(), Some("developer"));
	}
}
