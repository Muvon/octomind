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

fn entry(name: &str, title: Option<&str>, role: Option<&str>, model: Option<&str>, created_at: u64) -> PickerEntry {
	PickerEntry {
		name: name.to_string(),
		title: title.map(|t| t.to_string()),
		role: role.map(|r| r.to_string()),
		model: model.map(|m| m.to_string()),
		created_at,
		in_current_project: false,
	}
}

fn project_entry(name: &str, created_at: u64, in_current_project: bool) -> PickerEntry {
	PickerEntry {
		in_current_project,
		..entry(name, None, None, None, created_at)
	}
}

fn names(entries: &[PickerEntry]) -> Vec<&str> {
	entries.iter().map(|e| e.name.as_str()).collect()
}

#[test]
fn current_project_sessions_come_first_and_each_group_stays_newest_first() {
	let mut entries = vec![
		project_entry("other-new", 400, false),
		project_entry("mine-new", 300, true),
		project_entry("other-old", 200, false),
		project_entry("mine-old", 100, true),
	];
	current_project_first(&mut entries);
	assert_eq!(names(&entries), ["mine-new", "mine-old", "other-new", "other-old"]);
}

#[test]
fn order_is_unchanged_when_no_session_belongs_to_the_current_project() {
	let mut entries = vec![project_entry("b", 200, false), project_entry("a", 100, false)];
	current_project_first(&mut entries);
	assert_eq!(names(&entries), ["b", "a"]);
}

#[test]
fn current_project_rows_are_never_dimmed() {
	let entries = vec![project_entry("mine", 200, true), project_entry("other", 100, false)];
	let labels = row_labels(&entries);
	assert_eq!(labels[0], entries[0].label());
}

#[test]
fn nothing_is_dimmed_when_no_session_belongs_to_the_current_project() {
	let entries = vec![project_entry("b", 200, false), project_entry("a", 100, false)];
	let labels = row_labels(&entries);
	assert_eq!(labels, [entries[0].label(), entries[1].label()]);
}

/// The label starts with a `%Y-%m-%d %H:%M` timestamp. The wall-clock value is
/// timezone-dependent (local time), so assert the shape, not the exact date.
fn has_timestamp_prefix(label: &str) -> bool {
	let b = label.as_bytes();
	b.len() >= 16
		&& b[..4].iter().all(|c| c.is_ascii_digit())
		&& b[4] == b'-'
		&& b[5..7].iter().all(|c| c.is_ascii_digit())
		&& b[7] == b'-'
		&& b[8..10].iter().all(|c| c.is_ascii_digit())
		&& b[10] == b' '
		&& b[11..13].iter().all(|c| c.is_ascii_digit())
		&& b[13] == b':'
		&& b[14..16].iter().all(|c| c.is_ascii_digit())
}

#[test]
fn label_with_title_uses_em_dash_and_all_fields() {
	let e = entry(
		"abc123",
		Some("Fix login flow"),
		Some("developer"),
		Some("anthropic/claude-opus-4-7"),
		1_700_000_000,
	);
	let label = e.label();
	assert!(has_timestamp_prefix(&label), "missing date prefix: {label}");
	assert!(
		label.contains("abc123 — Fix login flow  developer  claude-opus-4-7"),
		"unexpected label layout: {label}"
	);
}

#[test]
fn label_without_title_omits_em_dash_separator() {
	let e = entry(
		"abc123",
		None,
		Some("developer"),
		Some("claude-opus-4-7"),
		1_700_000_000,
	);
	let label = e.label();
	assert!(!label.contains('—'), "no title must mean no em dash: {label}");
	assert!(
		label.contains("abc123  developer  claude-opus-4-7"),
		"unexpected label layout: {label}"
	);
}

#[test]
fn label_with_empty_title_string_is_treated_as_missing() {
	let e = entry("abc123", Some(""), Some("developer"), None, 1_700_000_000);
	let label = e.label();
	assert!(!label.contains('—'), "empty title must not render em dash: {label}");
	assert!(label.contains("abc123  developer"), "unexpected label layout: {label}");
}

#[test]
fn label_shortens_model_to_last_slash_segment() {
	let e = entry(
		"s1",
		None,
		None,
		Some("openrouter/google/gemini-3-pro-preview"),
		1_700_000_000,
	);
	let label = e.label();
	assert!(
		label.contains("gemini-3-pro-preview"),
		"model short name missing: {label}"
	);
	assert!(
		!label.contains("openrouter/google"),
		"full model path must be shortened: {label}"
	);
}

#[test]
fn label_without_model_and_role_leaves_only_name_after_date() {
	let e = entry("abc123", None, None, None, 1_700_000_000);
	let label = e.label();
	assert!(has_timestamp_prefix(&label), "missing date prefix: {label}");
	let after_name = label
		.split_once("abc123")
		.expect("label must contain the session name")
		.1;
	assert!(
		after_name.trim().is_empty() && after_name.len() >= 4,
		"only separator whitespace may follow the name: {label:?}"
	);
}

#[test]
fn label_out_of_range_timestamp_renders_empty_date() {
	// i64::MAX seconds is far beyond chrono's representable range —
	// from_timestamp returns None, the label falls back to an empty date,
	// so the label starts with the two-space separator.
	let e = entry("abc123", Some("t"), None, None, i64::MAX as u64);
	let label = e.label();
	assert!(
		label.starts_with("  abc123"),
		"invalid timestamp must yield an empty date field: {label}"
	);
	assert!(!has_timestamp_prefix(&label), "no date expected: {label}");
}

#[test]
fn label_epoch_timestamp_still_formats() {
	let e = entry("abc123", None, None, None, 0);
	let label = e.label();
	assert!(
		has_timestamp_prefix(&label),
		"epoch must format as YYYY-MM-DD HH:MM (local): {label}"
	);
}

#[test]
fn label_renders_local_time_not_utc() {
	// 2026-03-15 12:00:00 UTC. In any zone east of UTC the local rendering
	// must differ from the UTC one, which is what `naive_local` on a
	// `DateTime<Utc>` used to produce. Comparing against `chrono::Local`
	// keeps the assertion true in every timezone, UTC included.
	let ts = 1_773_576_000u64;
	let expected = chrono::DateTime::<chrono::Utc>::from_timestamp(ts as i64, 0)
		.map(|dt| dt.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
		.unwrap();
	let e = entry("abc123", None, None, None, ts);
	let label = e.label();
	assert!(
		label.starts_with(&expected),
		"label must use local time: expected prefix {expected:?}, got {label:?}"
	);
}
