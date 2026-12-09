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

// ---- file-backed history: legacy migration and the read/decode loop ----

// The data-dir sandbox is a process-wide slot, so these tests hold the default
// serial key, the one every other sandboxed test in the crate holds. Without it
// a sandbox installed by an unrelated test could replace ours between the
// guard and the first lookup.

#[test]
#[serial_test::serial]
fn legacy_history_is_migrated_into_the_core_role_file() {
	let sandbox = SharedDataDir::new();
	let data_dir = crate::directories::get_octomind_data_dir().expect("data dir");
	assert_eq!(data_dir, sandbox.path(), "the test must run in its own data dir");

	let legacy = data_dir.join("history.legacy");
	std::fs::write(&legacy, "first entry\n\nsecond\\entry\n").expect("write legacy history");

	let entries = load_session_history_from_file("core").expect("load core history");

	assert_eq!(entries, vec!["first entry".to_string(), "second\\entry".to_string()]);

	let role_file = get_session_history_file_path("core").expect("core history path");
	assert_eq!(
		std::fs::read_to_string(&role_file).expect("read migrated history"),
		"# OCTOMIND_HISTORY_VERSION=1\nfirst entry\nsecond\\\\entry\n"
	);
	assert!(!legacy.exists(), "the legacy file is renamed once it is migrated");
	assert_eq!(
		std::fs::read_to_string(data_dir.join("history.migrated")).expect("read migration marker"),
		"first entry\n\nsecond\\entry\n"
	);
}

#[test]
#[serial_test::serial]
fn legacy_history_is_left_alone_for_every_role_but_core() {
	let sandbox = SharedDataDir::new();
	let data_dir = crate::directories::get_octomind_data_dir().expect("data dir");
	assert_eq!(data_dir, sandbox.path(), "the test must run in its own data dir");

	let legacy = data_dir.join("history.legacy");
	std::fs::write(&legacy, "legacy entry\n").expect("write legacy history");

	let entries = load_session_history_from_file("developer").expect("load developer history");

	assert!(entries.is_empty(), "a non-core role has no history of its own yet");
	assert_eq!(
		std::fs::read_to_string(&legacy).expect("legacy file survives"),
		"legacy entry\n"
	);
	assert!(!data_dir.join("history.migrated").exists());
	assert!(!get_session_history_file_path("developer")
		.expect("developer history path")
		.exists());
}

#[test]
#[serial_test::serial]
fn an_existing_core_history_file_is_never_overwritten_by_the_legacy_file() {
	let sandbox = SharedDataDir::new();
	let data_dir = crate::directories::get_octomind_data_dir().expect("data dir");
	assert_eq!(data_dir, sandbox.path(), "the test must run in its own data dir");

	let role_file = get_session_history_file_path("core").expect("core history path");
	std::fs::write(&role_file, "# OCTOMIND_HISTORY_VERSION=1\nkept entry\n").expect("write role history");
	let legacy = data_dir.join("history.legacy");
	std::fs::write(&legacy, "legacy entry\n").expect("write legacy history");

	let entries = load_session_history_from_file("core").expect("load core history");

	assert_eq!(entries, vec!["kept entry".to_string()]);
	assert!(
		legacy.exists(),
		"the legacy file waits for a role that still has no history"
	);
	assert!(!data_dir.join("history.migrated").exists());
}

#[test]
#[serial_test::serial]
fn loading_skips_the_version_marker_and_blank_lines_and_decodes_escapes() {
	let sandbox = SharedDataDir::new();
	let data_dir = crate::directories::get_octomind_data_dir().expect("data dir");
	assert_eq!(data_dir, sandbox.path(), "the test must run in its own data dir");

	let role_file = get_session_history_file_path("core").expect("core history path");
	std::fs::write(
		&role_file,
		"# OCTOMIND_HISTORY_VERSION=1\n\nplain\nmulti\\nline\nback\\\\slash\n   \n",
	)
	.expect("write role history");

	let entries = load_session_history_from_file("core").expect("load core history");

	assert_eq!(
		entries,
		vec![
			"plain".to_string(),
			"multi\nline".to_string(),
			"back\\slash".to_string()
		]
	);
}

#[test]
fn escape_leaves_plain_text_untouched() {
	assert_eq!(escape_history_line("hello"), "hello");
	assert_eq!(escape_history_line(""), "");
}

#[test]
fn escape_doubles_backslashes() {
	assert_eq!(escape_history_line("a\\b"), "a\\\\b");
}

#[test]
fn escape_encodes_newlines() {
	assert_eq!(escape_history_line("a\nb"), "a\\nb");
}

#[test]
fn escape_backslash_then_newline_stays_unambiguous() {
	// A literal backslash directly before a newline must survive as `\\` + `n`
	// so the decoder can never misread it as a single escaped newline.
	assert_eq!(escape_history_line("\\\n"), "\\\\\\n");
}

#[test]
fn unescape_leaves_plain_text_untouched() {
	assert_eq!(unescape_history_line("hello"), "hello");
}

#[test]
fn unescape_collapses_doubled_backslashes() {
	assert_eq!(unescape_history_line("a\\\\b"), "a\\b");
}

#[test]
fn unescape_decodes_newline_escapes() {
	assert_eq!(unescape_history_line("a\\nb"), "a\nb");
}

#[test]
fn unescape_keeps_trailing_lonely_backslash() {
	// A dangling `\` at end of line has no pair — kept verbatim.
	assert_eq!(unescape_history_line("a\\"), "a\\");
}

#[test]
fn unescape_preserves_unknown_escape_sequences() {
	// `\t` is not part of this format — both characters survive as-is.
	assert_eq!(unescape_history_line("a\\tb"), "a\\tb");
}

#[test]
fn escape_unescape_round_trips() {
	let cases = [
		"",
		"hello",
		"a\\b",
		"a\nb",
		"multi\nline\nentry",
		"back\\slash\nand newline",
		"\\\\\n\\n",
		"trailing backslash \\\nend",
	];
	for case in cases {
		assert_eq!(
			unescape_history_line(&escape_history_line(case)),
			case,
			"round-trip failed for {case:?}"
		);
	}
}
