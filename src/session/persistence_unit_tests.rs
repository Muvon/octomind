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

//! Unit tests for the pure helpers in `persistence.rs`: incomplete-tool-call
//! detection and cleanup, log-line parsing (current JSON and legacy prefix
//! formats), session listing, project-session matching, and append framing.
//!
//! Filesystem-touching tests sandbox `OCTOMIND_DATA_DIR` and must stay
//! `#[serial_test::serial]` because env vars are process-global.

use super::*;
use crate::directories::test_support::SharedDataDir;
use serde_json::json;
use std::io::BufRead;
use std::path::{Path, PathBuf};

// ---- helpers ----

fn plain_msg(role: &str, content: &str) -> Message {
	Message {
		role: role.to_string(),
		content: content.to_string(),
		timestamp: 1_700_000_000,
		..Default::default()
	}
}

fn assistant_with_tool_calls(tool_calls: serde_json::Value) -> Message {
	Message {
		role: "assistant".to_string(),
		content: String::new(),
		tool_calls: Some(tool_calls),
		..Default::default()
	}
}

fn tool_msg(call_id: &str, name: &str) -> Message {
	Message {
		role: "tool".to_string(),
		content: "result".to_string(),
		tool_call_id: Some(call_id.to_string()),
		name: Some(name.to_string()),
		..Default::default()
	}
}

fn call(id: &str, name: &str) -> serde_json::Value {
	json!({
		"id": id,
		"type": "function",
		"function": {"name": name, "arguments": {}}
	})
}

fn test_session_info(name: &str) -> SessionInfo {
	SessionInfo {
		name: name.to_string(),
		created_at: 1_700_000_000,
		model: "test/model".to_string(),
		..Default::default()
	}
}

fn parse_result(lines: &[String]) -> Result<ParsedLogLines> {
	let jsonl = format!("{}\n", lines.join("\n"));
	let compressed = zstd::encode_all(jsonl.as_bytes(), 1)?;
	let mut log = SessionLog::new(Cursor::new(compressed));
	parse_log_lines(&mut log, None)
}

fn parse(lines: &[String]) -> ParsedLogLines {
	parse_result(lines).expect("parse log lines")
}

fn summary_json_line(info: &SessionInfo, timestamp: u64) -> String {
	json!({
		"type": "SUMMARY",
		"timestamp": timestamp,
		"session_info": info,
	})
	.to_string()
}

fn msg_json_line(role: &str, content: &str) -> String {
	serde_json::to_string(&plain_msg(role, content)).expect("serialize message")
}

/// Append lines to `<sessions dir>/<name>.jsonl.zst` and return the path.
fn write_named_session(name: &str, lines: &[String]) -> PathBuf {
	let dir = get_sessions_dir().expect("sessions dir");
	let path = dir.join(format!("{name}.jsonl.zst"));
	for line in lines {
		append_to_session_file(&path, line).expect("append session line");
	}
	path
}

fn set_mtime(path: &Path, secs: u64) {
	let file = std::fs::File::options().write(true).open(path).expect("open for mtime");
	file.set_times(
		std::fs::FileTimes::new()
			.set_modified(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs)),
	)
	.expect("set mtime");
}

// ---- has_incomplete_tool_calls ----

#[test]
fn has_incomplete_tool_calls_empty_is_false() {
	assert!(!has_incomplete_tool_calls(&[]));
}

#[test]
fn has_incomplete_tool_calls_complete_sequence_is_false() {
	let messages = vec![
		plain_msg("user", "go"),
		assistant_with_tool_calls(json!([call("call_1", "view")])),
		tool_msg("call_1", "view"),
		plain_msg("assistant", "done"),
	];
	assert!(!has_incomplete_tool_calls(&messages));
}

#[test]
fn has_incomplete_tool_calls_missing_response_is_true() {
	let messages = vec![
		plain_msg("user", "go"),
		assistant_with_tool_calls(json!([call("call_1", "view")])),
	];
	assert!(has_incomplete_tool_calls(&messages));
}

#[test]
fn has_incomplete_tool_calls_one_of_several_missing_is_true() {
	let messages = vec![
		assistant_with_tool_calls(json!([call("call_1", "view"), call("call_2", "shell")])),
		tool_msg("call_1", "view"),
	];
	assert!(has_incomplete_tool_calls(&messages));
}

#[test]
fn has_incomplete_tool_calls_response_before_assistant_does_not_count() {
	// The response must appear AFTER the assistant message that issued the call.
	let messages = vec![
		tool_msg("call_1", "view"),
		assistant_with_tool_calls(json!([call("call_1", "view")])),
	];
	assert!(has_incomplete_tool_calls(&messages));
}

#[test]
fn has_incomplete_tool_calls_non_assistant_messages_only_is_false() {
	let messages = vec![plain_msg("user", "hi"), plain_msg("tool", "orphan result")];
	assert!(!has_incomplete_tool_calls(&messages));
}

#[test]
fn has_incomplete_tool_calls_malformed_entries_are_skipped() {
	// A non-array tool_calls value and a call without an id carry no
	// checkable identity — neither may flag the conversation as incomplete.
	let messages = vec![
		Message {
			role: "assistant".to_string(),
			content: String::new(),
			tool_calls: Some(json!({"not": "an array"})),
			..Default::default()
		},
		Message {
			role: "assistant".to_string(),
			content: String::new(),
			tool_calls: Some(json!([{"type": "function", "function": {"name": "view"}}])),
			..Default::default()
		},
	];
	assert!(!has_incomplete_tool_calls(&messages));
}

// ---- clean_interrupted_tool_calls ----

#[test]
fn clean_interrupted_tool_calls_empty_is_noop() {
	let mut messages = Vec::new();
	assert!(!clean_interrupted_tool_calls(&mut messages, "test"));
	assert!(messages.is_empty());
}

#[test]
fn clean_interrupted_tool_calls_complete_sequence_untouched() {
	let messages = vec![
		assistant_with_tool_calls(json!([call("call_1", "view")])),
		tool_msg("call_1", "view"),
	];
	let mut cleaned = messages.clone();
	assert!(!clean_interrupted_tool_calls(&mut cleaned, "test"));
	assert_eq!(cleaned.len(), 2);
}

#[test]
fn clean_interrupted_tool_calls_inserts_synthetic_response() {
	let mut messages = vec![
		plain_msg("user", "go"),
		assistant_with_tool_calls(json!([call("call_1", "view")])),
		plain_msg("user", "interrupted here"),
	];
	assert!(clean_interrupted_tool_calls(&mut messages, "test"));

	assert_eq!(messages.len(), 4);
	let synthetic = &messages[2]; // directly after the assistant message
	assert_eq!(synthetic.role, "tool");
	assert_eq!(synthetic.content, "[Tool execution was interrupted by user]");
	assert_eq!(synthetic.tool_call_id.as_deref(), Some("call_1"));
	assert_eq!(synthetic.name.as_deref(), Some("view"));
	assert!(synthetic.tool_calls.is_none());
}

#[test]
fn clean_interrupted_tool_calls_patches_every_missing_call_in_order() {
	let mut messages = vec![assistant_with_tool_calls(json!([
		call("call_1", "view"),
		call("call_2", "shell"),
	]))];
	assert!(clean_interrupted_tool_calls(&mut messages, "test"));

	assert_eq!(messages.len(), 3);
	assert_eq!(messages[1].tool_call_id.as_deref(), Some("call_2"));
	assert_eq!(messages[2].tool_call_id.as_deref(), Some("call_1"));
	assert_eq!(messages[1].content, "[Tool execution was interrupted by user]");
	assert_eq!(messages[2].content, "[Tool execution was interrupted by user]");
}

#[test]
fn clean_interrupted_tool_calls_inserts_after_existing_responses() {
	// call_1 is already answered: the synthetic result for call_2 must land
	// after the real tool response, not between it and the assistant.
	let mut messages = vec![
		assistant_with_tool_calls(json!([call("call_1", "view"), call("call_2", "shell")])),
		tool_msg("call_1", "view"),
	];
	assert!(clean_interrupted_tool_calls(&mut messages, "test"));

	assert_eq!(messages.len(), 3);
	assert_eq!(messages[1].tool_call_id.as_deref(), Some("call_1"));
	assert_eq!(messages[1].content, "result");
	assert_eq!(messages[2].tool_call_id.as_deref(), Some("call_2"));
}

#[test]
fn clean_interrupted_tool_calls_is_idempotent_and_skips_idless_calls() {
	let mut messages = vec![assistant_with_tool_calls(json!([call("call_1", "view")]))];
	assert!(clean_interrupted_tool_calls(&mut messages, "test"));
	assert!(
		!clean_interrupted_tool_calls(&mut messages, "test"),
		"second run must find nothing to do"
	);
	assert_eq!(messages.len(), 2);

	// A call without an id cannot be paired with a synthetic response.
	let mut idless = vec![Message {
		role: "assistant".to_string(),
		content: String::new(),
		tool_calls: Some(json!([{"type": "function", "function": {"name": "view"}}])),
		..Default::default()
	}];
	assert!(!clean_interrupted_tool_calls(&mut idless, "test"));
	assert_eq!(idless.len(), 1);
}

#[test]
fn clean_interrupted_tool_calls_defaults_missing_tool_name_to_unknown() {
	let mut messages = vec![assistant_with_tool_calls(json!([{
		"id": "call_9",
		"type": "function",
		"function": {},
	}]))];
	assert!(clean_interrupted_tool_calls(&mut messages, "test"));
	assert_eq!(messages[1].name.as_deref(), Some("unknown"));
}

#[test]
fn clean_interrupted_tool_calls_ignores_a_tool_calls_value_that_is_not_a_list() {
	// The scan needs a list of calls to look for ids in. A payload that is not a
	// list cannot be scanned, so nothing is inserted and the message stays as it is.
	let mut messages = vec![
		assistant_with_tool_calls(json!({"id": "call_1"})),
		plain_msg("user", "after"),
	];

	assert!(!clean_interrupted_tool_calls(&mut messages, "test"));
	assert_eq!(messages.len(), 2);
	assert_eq!(messages[0].tool_calls, Some(json!({"id": "call_1"})));
	assert_eq!(messages[1].content, "after");
}

// ---- parse_log_lines ----

#[test]
fn parse_log_lines_empty_input_yields_empty_state() {
	let parsed = parse(&[]);
	assert!(parsed.session_info.is_none());
	assert!(parsed.messages.is_empty());
	assert!(parsed.restoration_messages.is_empty());
	assert!(!parsed.restoration_point_found);
}

#[test]
fn parse_log_lines_json_summary_populates_session_info() {
	let info = test_session_info("json-summary");
	let parsed = parse(&[summary_json_line(&info, 1_700_000_500)]);
	let parsed_info = parsed.session_info.expect("session info");
	assert_eq!(parsed_info.name, "json-summary");
	assert_eq!(parsed_info.model, "test/model");
}

#[test]
fn parse_log_lines_legacy_summary_prefix_populates_session_info() {
	let info = test_session_info("legacy-summary");
	let line = format!("SUMMARY: {}", serde_json::to_string(&info).unwrap());
	let parsed = parse(&[line]);
	assert_eq!(parsed.session_info.expect("session info").name, "legacy-summary");
}

#[test]
fn parse_log_lines_legacy_info_prefix_zeroes_counters() {
	let mut info = test_session_info("legacy-info");
	info.input_tokens = 1234;
	info.output_tokens = 5678;
	info.total_cost = 9.0;
	info.tool_calls = 42;
	let line = format!("INFO: {}", serde_json::to_string(&info).unwrap());
	let parsed = parse(&[line]);
	let parsed_info = parsed.session_info.expect("session info");
	assert_eq!(parsed_info.name, "legacy-info");
	assert_eq!(parsed_info.input_tokens, 0);
	assert_eq!(parsed_info.output_tokens, 0);
	assert_eq!(parsed_info.total_cost, 0.0);
	assert_eq!(parsed_info.tool_calls, 0);
}

#[test]
fn parse_log_lines_restoration_point_routes_subsequent_messages() {
	let parsed = parse(&[
		summary_json_line(&test_session_info("rp"), 1),
		msg_json_line("user", "before"),
		json!({"type": "RESTORATION_POINT"}).to_string(),
		msg_json_line("user", "after"),
	]);
	assert!(parsed.restoration_point_found);
	assert!(parsed.messages.is_empty(), "pre-restoration messages are dropped");
	assert_eq!(parsed.restoration_messages.len(), 1);
	assert_eq!(parsed.restoration_messages[0].content, "after");
}

#[test]
fn parse_log_lines_legacy_restoration_point_prefix_also_resets() {
	let parsed = parse(&[
		msg_json_line("user", "before"),
		"RESTORATION_POINT: fresh start".to_string(),
		msg_json_line("assistant", "after"),
	]);
	assert!(parsed.restoration_point_found);
	assert!(parsed.messages.is_empty());
	assert_eq!(parsed.restoration_messages.len(), 1);
}

/// A message line that does not start with a brace reaches the last-resort
/// branch: the JSON-object branch above needs the brace, and `legacy_metadata`
/// only knows its own prefixes.
fn indented_msg_line(role: &str, content: &str) -> String {
	format!("  {{\"role\": \"{role}\", \"content\": \"{content}\", \"timestamp\": 1}}")
}

/// The prefixed legacy lines reach their own branch only when the line holds
/// neither `"role":` nor `"content":` — the unprefixed-JSON branch above claims
/// every line that does. A space before each colon keeps the payload valid JSON.
fn prefixed_msg_line(prefix: &str, role: &str, content: &str) -> String {
	format!("{prefix}{{\"role\" : \"{role}\", \"content\" : \"{content}\", \"timestamp\": 1}}")
}

fn roles_and_contents(messages: &[Message]) -> Vec<(&str, &str)> {
	messages
		.iter()
		.map(|message| (message.role.as_str(), message.content.as_str()))
		.collect()
}

#[test]
fn parse_log_lines_indented_json_messages_land_on_both_sides_of_a_restoration_point() {
	let before = parse(&[indented_msg_line("user", "before")]);
	assert_eq!(roles_and_contents(&before.messages), vec![("user", "before")]);

	let after = parse(&[
		indented_msg_line("user", "before"),
		json!({"type": "RESTORATION_POINT"}).to_string(),
		indented_msg_line("assistant", "after"),
	]);
	assert!(after.restoration_point_found);
	assert!(
		after.messages.is_empty(),
		"everything before the restoration point is dropped"
	);
	assert_eq!(
		roles_and_contents(&after.restoration_messages),
		vec![("assistant", "after")]
	);
}

#[test]
fn parse_log_lines_legacy_system_prefixed_lines_land_on_both_sides_of_a_restoration_point() {
	let before = parse(&[prefixed_msg_line("SYSTEM: ", "system", "before")]);
	assert_eq!(roles_and_contents(&before.messages), vec![("system", "before")]);

	let after = parse(&[
		prefixed_msg_line("SYSTEM: ", "system", "before"),
		json!({"type": "RESTORATION_POINT"}).to_string(),
		prefixed_msg_line("SYSTEM: ", "system", "after"),
	]);
	assert!(after.restoration_point_found);
	assert!(
		after.messages.is_empty(),
		"everything before the restoration point is dropped"
	);
	assert_eq!(
		roles_and_contents(&after.restoration_messages),
		vec![("system", "after")]
	);
}

#[test]
fn parse_log_lines_legacy_user_prefixed_lines_land_on_both_sides_of_a_restoration_point() {
	let before = parse(&[prefixed_msg_line("USER: ", "user", "before")]);
	assert_eq!(roles_and_contents(&before.messages), vec![("user", "before")]);

	let after = parse(&[
		prefixed_msg_line("USER: ", "user", "before"),
		json!({"type": "RESTORATION_POINT"}).to_string(),
		prefixed_msg_line("USER: ", "user", "after"),
	]);
	assert!(after.restoration_point_found);
	assert!(
		after.messages.is_empty(),
		"everything before the restoration point is dropped"
	);
	assert_eq!(roles_and_contents(&after.restoration_messages), vec![("user", "after")]);
}

#[test]
fn parse_log_lines_legacy_assistant_prefixed_lines_land_on_both_sides_of_a_restoration_point() {
	let before = parse(&[
		prefixed_msg_line("ASSISTANT: ", "assistant", "before"),
		"ASSISTANT: not json at all".to_string(),
	]);
	assert_eq!(
		roles_and_contents(&before.messages),
		vec![("assistant", "before")],
		"a payload that is not a message is skipped, not fatal"
	);

	let after = parse(&[
		prefixed_msg_line("ASSISTANT: ", "assistant", "before"),
		json!({"type": "RESTORATION_POINT"}).to_string(),
		prefixed_msg_line("ASSISTANT: ", "assistant", "after"),
		"ASSISTANT: {\"role\" : \"assistant\"}".to_string(),
	]);
	assert!(after.restoration_point_found);
	assert!(
		after.messages.is_empty(),
		"everything before the restoration point is dropped"
	);
	assert_eq!(
		roles_and_contents(&after.restoration_messages),
		vec![("assistant", "after")],
		"a payload that is not a message is skipped, not fatal"
	);
}

#[test]
fn parse_log_lines_compression_point_clears_messages() {
	let parsed = parse(&[
		msg_json_line("user", "compressed away"),
		json!({"type": "COMPRESSION_POINT"}).to_string(),
		msg_json_line("system", "[SNAPSHOT]"),
	]);
	assert_eq!(parsed.messages.len(), 1);
	assert_eq!(parsed.messages[0].content, "[SNAPSHOT]");
	assert!(!parsed.restoration_point_found);
}

#[test]
fn parse_log_lines_truncation_point_without_count_is_noop() {
	let parsed = parse(&[
		msg_json_line("user", "a"),
		msg_json_line("assistant", "b"),
		json!({"type": "TRUNCATION_POINT"}).to_string(),
	]);
	assert_eq!(parsed.messages.len(), 2, "no message_count → nothing truncated");
}

#[test]
fn parse_log_lines_output_mode_replace_and_restart_clear_messages() {
	let parsed = parse(&[
		msg_json_line("user", "one"),
		json!({"type": "OUTPUT_MODE_REPLACE", "command": "/compact"}).to_string(),
		msg_json_line("user", "rebuilt"),
		json!({"type": "OUTPUT_MODE_RESTART", "command": "/restart"}).to_string(),
		msg_json_line("user", "rebuilt again"),
	]);
	assert_eq!(parsed.messages.len(), 1);
	assert_eq!(parsed.messages[0].content, "rebuilt again");
}

#[test]
fn parse_log_lines_output_mode_replace_after_restoration_clears_restoration_messages() {
	let parsed = parse(&[
		json!({"type": "RESTORATION_POINT"}).to_string(),
		msg_json_line("user", "restored"),
		json!({"type": "OUTPUT_MODE_REPLACE", "command": "/compact"}).to_string(),
		msg_json_line("user", "rebuilt"),
	]);
	assert!(parsed.restoration_point_found);
	assert!(parsed.messages.is_empty());
	assert_eq!(parsed.restoration_messages.len(), 1);
	assert_eq!(parsed.restoration_messages[0].content, "rebuilt");
}

#[test]
fn parse_log_lines_output_mode_append_and_last_keep_messages() {
	let parsed = parse(&[
		msg_json_line("user", "one"),
		json!({"type": "OUTPUT_MODE_APPEND", "command": "/out append"}).to_string(),
		msg_json_line("assistant", "two"),
		json!({"type": "OUTPUT_MODE_LAST", "command": "/out last"}).to_string(),
	]);
	assert_eq!(parsed.messages.len(), 2);
}

#[test]
fn parse_log_lines_command_and_unknown_types_are_skipped() {
	let parsed = parse(&[
		json!({"type": "COMMAND", "command": "/model test"}).to_string(),
		json!({"type": "API_REQUEST", "payload": "x"}).to_string(),
		json!({"type": "SOME_FUTURE_TYPE"}).to_string(),
		msg_json_line("user", "real"),
	]);
	assert_eq!(parsed.messages.len(), 1);
	assert!(parsed.session_info.is_none());
}

#[test]
fn parse_log_lines_stats_before_any_summary_are_ignored() {
	let parsed = parse(&[json!({
		"type": "STATS",
		"timestamp": 500u64,
		"input_tokens": 10u64,
	})
	.to_string()]);
	assert!(parsed.session_info.is_none(), "no SUMMARY → nothing to update");
}

#[test]
fn parse_log_lines_stats_newer_update_every_counter_upward() {
	let mut info = test_session_info("stats");
	info.input_tokens = 100;
	info.output_tokens = 200;
	info.cache_read_tokens = 300;
	info.cache_write_tokens = 400;
	info.total_cost = 0.5;
	info.tool_calls = 7;
	info.total_api_time_ms = 1_000;
	info.total_tool_time_ms = 2_000;
	info.total_layer_time_ms = 3_000;
	let parsed = parse(&[
		summary_json_line(&info, 1_000),
		json!({
			"type": "STATS",
			"timestamp": 2_000u64,
			"input_tokens": 150u64,
			"output_tokens": 250u64,
			"cache_read_tokens": 350u64,
			"cache_write_tokens": 450u64,
			"total_cost": 0.75,
			"tool_calls": 9u64,
			"total_api_time_ms": 1_500u64,
			"total_tool_time_ms": 2_500u64,
			"total_layer_time_ms": 3_500u64,
		})
		.to_string(),
	]);
	let updated = parsed.session_info.expect("session info");
	assert_eq!(updated.input_tokens, 150);
	assert_eq!(updated.output_tokens, 250);
	assert_eq!(updated.cache_read_tokens, 350);
	assert_eq!(updated.cache_write_tokens, 450);
	assert_eq!(updated.total_cost, 0.75);
	assert_eq!(updated.tool_calls, 9);
	assert_eq!(updated.total_api_time_ms, 1_500);
	assert_eq!(updated.total_tool_time_ms, 2_500);
	assert_eq!(updated.total_layer_time_ms, 3_500);
}

#[test]
fn parse_log_lines_summary_without_session_info_keeps_none() {
	let parsed = parse(&[json!({"type": "SUMMARY", "timestamp": 100u64}).to_string()]);
	assert!(parsed.session_info.is_none());
}

#[test]
fn parse_log_lines_invalid_session_info_in_summary_errors() {
	let result = parse_result(&[json!({"type": "SUMMARY", "session_info": {"name": 123}}).to_string()]);
	assert!(result.is_err());
}

#[test]
fn parse_log_lines_legacy_summary_with_invalid_json_errors() {
	let result = parse_result(&["SUMMARY: not json at all".to_string()]);
	assert!(result.is_err());
}

#[test]
fn parse_log_lines_tool_call_markers_reconstruct_assistant_message() {
	let parsed = parse(&[
		msg_json_line("user", "go"),
		json!({"type": "TOOL_CALL", "tool_name": "shell", "tool_id": "c1", "parameters": {"cmd": "ls"}}).to_string(),
		serde_json::to_string(&tool_msg("c1", "shell")).unwrap(),
	]);
	assert_eq!(parsed.messages.len(), 3, "user + reconstructed assistant + tool");
	let assistant = &parsed.messages[1];
	assert_eq!(assistant.role, "assistant");
	let calls = assistant
		.tool_calls
		.as_ref()
		.expect("tool_calls")
		.as_array()
		.expect("array");
	assert_eq!(calls.len(), 1);
	assert_eq!(calls[0]["id"], "c1");
	assert_eq!(calls[0]["function"]["name"], "shell");
	assert_eq!(
		calls[0]["function"]["arguments"],
		json!("{\"cmd\":\"ls\"}"),
		"arguments are serialized to a JSON string"
	);
}

#[test]
fn parse_log_lines_tool_call_marker_without_id_is_not_collected() {
	let parsed = parse(&[
		json!({"type": "TOOL_CALL", "tool_name": "shell", "parameters": {}}).to_string(),
		serde_json::to_string(&tool_msg("c1", "shell")).unwrap(),
	]);
	assert_eq!(parsed.messages.len(), 1, "no reconstruction without a tool_id");
	assert_eq!(parsed.messages[0].role, "tool");
}

#[test]
fn parse_log_lines_tool_call_reconstruction_skipped_when_assistant_already_logged() {
	let assistant = assistant_with_tool_calls(json!([call("c1", "shell")]));
	let parsed = parse(&[
		serde_json::to_string(&assistant).unwrap(),
		json!({"type": "TOOL_CALL", "tool_name": "shell", "tool_id": "c1", "parameters": {}}).to_string(),
		serde_json::to_string(&tool_msg("c1", "shell")).unwrap(),
	]);
	assert_eq!(
		parsed.messages.len(),
		2,
		"existing assistant message must not be duplicated"
	);
	assert!(parsed.messages[0].tool_calls.is_some());
}

#[test]
fn parse_log_lines_consecutive_tool_call_markers_share_one_assistant_message() {
	let parsed = parse(&[
		json!({"type": "TOOL_CALL", "tool_name": "shell", "tool_id": "c1", "parameters": {}}).to_string(),
		json!({"type": "TOOL_CALL", "tool_name": "view", "tool_id": "c2", "parameters": {}}).to_string(),
		serde_json::to_string(&tool_msg("c1", "shell")).unwrap(),
		serde_json::to_string(&tool_msg("c2", "view")).unwrap(),
	]);
	assert_eq!(parsed.messages.len(), 3, "one assistant + two tool results");
	let calls = parsed.messages[0]
		.tool_calls
		.as_ref()
		.expect("tool_calls")
		.as_array()
		.expect("array");
	assert_eq!(calls.len(), 2);
}

#[test]
fn parse_log_lines_skips_noise_and_unparseable_lines() {
	let parsed = parse(&[
		"API_REQUEST: POST /v1/chat".to_string(),
		"TOOL_CALL: shell".to_string(),
		"TOOL_RESULT: ok".to_string(),
		"CACHE: hit".to_string(),
		"ERROR: boom".to_string(),
		"EXCHANGE: whatever".to_string(),
		String::new(),
		"plain garbage that is not json".to_string(),
		"{\"role\": \"user\", \"content\": truncated".to_string(),
		json!({"untyped": true}).to_string(),
		msg_json_line("user", "survives"),
	]);
	assert_eq!(parsed.messages.len(), 1);
	assert_eq!(parsed.messages[0].content, "survives");
	assert!(parsed.session_info.is_none());
}

// ---- list_available_sessions ----

#[test]
#[serial_test::serial]
fn list_available_sessions_empty_directory_returns_empty() {
	let _guard = SharedDataDir::new();
	let sessions = list_available_sessions().expect("list sessions");
	assert!(sessions.is_empty());
}

#[test]
#[serial_test::serial]
fn list_available_sessions_collects_json_and_legacy_summaries_newest_first() {
	let _guard = SharedDataDir::new();

	let mut newer = test_session_info("s-json");
	newer.created_at = 2_000;
	write_named_session("s-json", &[summary_json_line(&newer, 2_000)]);

	let mut older = test_session_info("s-legacy");
	older.created_at = 1_000;
	write_named_session(
		"s-legacy",
		&[format!("SUMMARY: {}", serde_json::to_string(&older).unwrap())],
	);

	// A .zst file without a SUMMARY in the first 10 lines is not a session.
	write_named_session("s-nosummary", &vec![msg_json_line("user", "x"); 10]);

	// Non-zst files are ignored entirely.
	let dir = get_sessions_dir().expect("sessions dir");
	std::fs::write(dir.join("s-plain.txt"), "SUMMARY: {}").expect("write plain file");

	let sessions = list_available_sessions().expect("list sessions");
	assert_eq!(sessions.len(), 2);
	assert_eq!(sessions[0].0, "s-json", "sorted newest first");
	assert_eq!(sessions[0].1.created_at, 2_000);
	assert_eq!(sessions[1].0, "s-legacy");
	assert_eq!(sessions[1].1.created_at, 1_000);
}

#[test]
fn listed_usage_follows_saved_checkpoints_without_repairing_a_torn_tail() {
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("orchid.jsonl.zst");
	let mut info = test_session_info("orchid");
	append_to_session_file(&path, &format!("SUMMARY: {}", serde_json::to_string(&info).unwrap())).unwrap();
	assert_eq!(listed_session_info(&path).unwrap().total_tokens(), 0);

	info.input_tokens = 10;
	info.output_tokens = 8;
	info.total_cost = 0.01;
	for _ in 0..10 {
		append_to_session_file(&path, &msg_json_line("user", "question")).unwrap();
	}
	append_to_session_file(&path, &summary_json_line(&info, 20)).unwrap();
	for stats in [
		json!({"type":"STATS", "timestamp":19, "input_tokens":99, "total_cost":0.03}),
		json!({"type":"STATS", "timestamp":20, "output_tokens":99}),
		json!({"type":"STATS", "timestamp":21, "input_tokens":5, "output_tokens":16, "total_cost":0.02}),
	] {
		append_to_session_file(&path, &stats.to_string()).unwrap();
	}
	let complete = log_with_torn_final_frame(&path);
	let listed = listed_session_info(&path).unwrap();
	assert!(std::fs::metadata(&path).unwrap().len() > complete);
	assert_eq!(
		(listed.input_tokens, listed.output_tokens, listed.total_cost),
		(10, 16, 0.03)
	);
	let resumed = load_session(&path).unwrap().info;
	assert_eq!(listed.total_tokens(), resumed.total_tokens());
	assert_eq!(listed.total_cost, resumed.total_cost);
}

#[test]
#[serial_test::serial]
fn list_available_sessions_skips_summaries_that_do_not_deserialize() {
	let _guard = SharedDataDir::new();

	// A JSON SUMMARY whose session_info is not a SessionInfo, and a legacy
	// `SUMMARY: ` line whose payload is not JSON: neither may end the scan early
	// nor list a half-built session — so each is followed by a readable summary
	// in the same file, and that summary is what the session is listed with.
	write_named_session(
		"s-broken-json",
		&[
			json!({"type": "SUMMARY", "timestamp": 1, "session_info": {"name": 42}}).to_string(),
			summary_json_line(&test_session_info("s-broken-json"), 2),
		],
	);
	write_named_session(
		"s-broken-legacy",
		&[
			"SUMMARY: not json".to_string(),
			summary_json_line(&test_session_info("s-broken-legacy"), 2),
		],
	);

	write_named_session("s-valid", &[summary_json_line(&test_session_info("s-valid"), 1)]);

	let sessions = list_available_sessions().expect("list sessions");
	let mut listed: Vec<&str> = sessions.iter().map(|(name, _)| name.as_str()).collect();
	listed.sort_unstable();
	assert_eq!(listed, ["s-broken-json", "s-broken-legacy", "s-valid"]);
	for (name, info) in &sessions {
		assert_eq!(&info.name, name, "listed with the summary after the broken line");
	}
}

// ---- find_most_recent_session_for_project ----

#[test]
#[serial_test::serial]
fn find_most_recent_session_empty_project_basename_returns_none() {
	let _guard = SharedDataDir::new();
	write_named_session(
		"260101-120000-myproj-aaaa",
		&[summary_json_line(&test_session_info("x"), 1)],
	);
	let result = find_most_recent_session_for_project(Path::new("/")).expect("find");
	assert_eq!(result, None);
}

#[test]
#[serial_test::serial]
fn find_most_recent_session_without_matches_returns_none() {
	let _guard = SharedDataDir::new();
	write_named_session(
		"260101-120000-otherproj-aaaa",
		&[summary_json_line(&test_session_info("x"), 1)],
	);
	let result = find_most_recent_session_for_project(Path::new("/work/myproj")).expect("find");
	assert_eq!(result, None);
}

#[test]
#[serial_test::serial]
fn find_most_recent_session_matches_dash_delimited_segment_only() {
	let _guard = SharedDataDir::new();
	write_named_session(
		"260101-120000-myapp-aaaa",
		&[summary_json_line(&test_session_info("x"), 1)],
	);
	write_named_session(
		"260101-120001-application-bbbb",
		&[summary_json_line(&test_session_info("x"), 1)],
	);

	// "app" must NOT match "myapp" or "application" — segment match, not substring.
	assert_eq!(
		find_most_recent_session_for_project(Path::new("/work/app")).expect("find"),
		None
	);
	// The full segment does match.
	assert_eq!(
		find_most_recent_session_for_project(Path::new("/work/myapp")).expect("find"),
		Some("260101-120000-myapp-aaaa".to_string())
	);
}

#[test]
#[serial_test::serial]
fn find_most_recent_session_returns_latest_modification_time() {
	let _guard = SharedDataDir::new();
	let older = write_named_session(
		"260101-120000-proj-old",
		&[summary_json_line(&test_session_info("x"), 1)],
	);
	let newer = write_named_session(
		"260101-120001-proj-new",
		&[summary_json_line(&test_session_info("x"), 1)],
	);

	set_mtime(&older, 1_000);
	set_mtime(&newer, 2_000);

	assert_eq!(
		find_most_recent_session_for_project(Path::new("/work/proj")).expect("find"),
		Some("260101-120001-proj-new".to_string())
	);
}

#[test]
#[serial_test::serial]
fn resume_recent_uses_the_whole_project_name_across_generated_id_formats() {
	let _guard = SharedDataDir::new();
	let project = Path::new("/work/cointrapper");
	let old = "261129-cointrapper-1257-0188";
	let new = "261201-cointrapper-1845-session114";
	let lines = [summary_json_line(&test_session_info("x"), 1)];
	let old_path = write_named_session(old, &lines);
	set_mtime(&old_path, 1_000);
	set_mtime(&write_named_session(new, &lines), 2_000);
	for unrelated in [
		"261201-cointrapper-web-2355-session128",
		"261201-cointrapper-web-2355-old-house",
		"261129-125700-web-cointrapper-abcd1234",
	] {
		set_mtime(&write_named_session(unrelated, &lines), 3_000);
	}
	assert_eq!(
		find_most_recent_session_for_project(project).unwrap().as_deref(),
		Some(new)
	);
	// Resuming an older ID makes it most recent even within the same second.
	std::fs::File::options()
		.write(true)
		.open(old_path)
		.unwrap()
		.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(2_000_500))
		.unwrap();
	assert_eq!(
		find_most_recent_session_for_project(project).unwrap().as_deref(),
		Some(old)
	);
	// Names that end in two words are found too.
	let worded = "261202-cointrapper-0900-red-door";
	set_mtime(&write_named_session(worded, &lines), 4_000);
	assert_eq!(
		find_most_recent_session_for_project(project).unwrap().as_deref(),
		Some(worded)
	);
}

// ---- append_to_session_file ----

#[test]
fn append_to_session_file_flattens_embedded_newlines() {
	let tmp = tempfile::Builder::new()
		.suffix(".jsonl.zst")
		.tempfile()
		.expect("tempfile");
	let path = tmp.path().to_path_buf();

	append_to_session_file(&path, "line1\nline2\r\nend").expect("append");

	let file = std::fs::File::open(&path).expect("open");
	let reader = std::io::BufReader::new(zstd::stream::read::Decoder::new(file).expect("decoder"));
	let lines: Vec<String> = reader.lines().map(|l| l.expect("line")).collect();
	assert_eq!(lines, vec!["line1 line2  end".to_string()]);
}

// ---- restore_session_info (load_session without SUMMARY) ----

#[test]
fn load_session_without_summary_synthesizes_default_info() {
	let dir = tempfile::tempdir().expect("tempdir");
	let path = dir.path().join("fallback.jsonl.zst");
	append_to_session_file(&path, &msg_json_line("user", "hello")).expect("append");

	let session = load_session(&path).expect("load session");
	assert_eq!(session.info.name, "fallback", "name derives from the file stem");
	assert_eq!(session.info.model, "openrouter:anthropic/claude-sonnet-4");
	assert_eq!(session.messages.len(), 1);
	assert_eq!(session.messages[0].content, "hello");
}

#[test]
fn load_session_without_summary_recovers_stats_entries() {
	let dir = tempfile::tempdir().expect("tempdir");
	let path = dir.path().join("stats-recovery.jsonl.zst");
	append_to_session_file(&path, &msg_json_line("user", "hi")).expect("append");
	append_to_session_file(
		&path,
		&json!({
			"type": "STATS",
			"input_tokens": 5u64,
			"total_cost": 0.25,
			"tool_calls": 3u64,
		})
		.to_string(),
	)
	.expect("append");
	append_to_session_file(&path, &json!({"type": "STATS", "input_tokens": 9u64}).to_string()).expect("append");

	let session = load_session(&path).expect("load session");
	assert_eq!(session.info.input_tokens, 9, "last STATS wins in recovery");
	assert_eq!(session.info.total_cost, 0.25);
	assert_eq!(session.info.tool_calls, 3);
}

// ---- resume_role ----

#[test]
#[serial_test::serial]
fn resume_role_missing_session_returns_none() {
	let _guard = SharedDataDir::new();
	assert_eq!(resume_role("no-such-session"), None);
}

#[test]
#[serial_test::serial]
fn resume_role_prefers_logged_role_command_over_summary() {
	let _guard = SharedDataDir::new();
	write_named_session(
		"role-cmd",
		&[
			summary_json_line(&test_session_info("role-cmd"), 1),
			json!({"type": "COMMAND", "command": "/role developer:general"}).to_string(),
		],
	);
	assert_eq!(resume_role("role-cmd"), Some("developer:general".to_string()));
}

#[test]
#[serial_test::serial]
fn resume_role_falls_back_to_summary_role() {
	let _guard = SharedDataDir::new();
	let mut info = test_session_info("role-sum");
	info.role = "analyst".to_string();
	write_named_session("role-sum", &[summary_json_line(&info, 1)]);
	assert_eq!(resume_role("role-sum"), Some("analyst".to_string()));

	// An empty role in the SUMMARY is not a role.
	let mut empty = test_session_info("role-empty");
	empty.role = String::new();
	write_named_session("role-empty", &[summary_json_line(&empty, 1)]);
	assert_eq!(resume_role("role-empty"), None);
}

// ---- summary_log_entry ----

#[test]
fn summary_log_entry_snapshots_type_timestamp_and_session_info() {
	let info = test_session_info("snapshot");
	let entry = summary_log_entry(&info);

	assert_eq!(entry["type"], "SUMMARY");
	assert_eq!(entry["session_info"]["name"], "snapshot");
	assert_eq!(entry["session_info"]["model"], "test/model");
	assert_eq!(entry["session_info"]["created_at"], 1_700_000_000u64);
	assert!(
		entry["timestamp"].as_u64().is_some(),
		"timestamp must serialize as seconds"
	);
}

#[test]
fn supervisor_accounting_resume_merges_stats_monotonically_and_defaults_old_sessions() {
	use crate::session::accounting::{CallKind, Seam, Usage};
	let mut info = test_session_info("supervisor-resume");
	info.supervisor_accounting.kinds.insert(
		CallKind::Resolve,
		Usage {
			calls: 2,
			input_tokens: 100,
			cost: 0.2,
			api_time_ms: 50,
			blocking_wall_time_ms: 90,
			..Default::default()
		},
	);
	info.supervisor_accounting.seams.insert(
		Seam::Plan,
		Usage {
			calls: 1,
			cost: 0.1,
			..Default::default()
		},
	);
	info.supervisor_accounting.blocking_wall_time_ms = 90;
	info.supervisor_accounting
		.kinds
		.get_mut(&CallKind::Resolve)
		.unwrap()
		.outcome
		.insert(crate::session::accounting::report::Outcome::Runs, 2);
	let mut later = info.supervisor_accounting.clone();
	later.kinds.get_mut(&CallKind::Resolve).unwrap().calls = 3;
	later.kinds.get_mut(&CallKind::Resolve).unwrap().input_tokens = 50;
	later.kinds.get_mut(&CallKind::Resolve).unwrap().blocking_wall_time_ms = 150;
	later.blocking_wall_time_ms = 150;
	later
		.kinds
		.get_mut(&CallKind::Resolve)
		.unwrap()
		.outcome
		.insert(crate::session::accounting::report::Outcome::Runs, 3);
	let parsed = parse(&[
		summary_json_line(&info, 10),
		json!({"type":"STATS", "timestamp":11, "supervisor_accounting": later}).to_string(),
	]);
	let restored = parsed.session_info.unwrap();
	let usage = &restored.supervisor_accounting.kinds[&CallKind::Resolve];
	assert_eq!(
		(usage.calls, usage.input_tokens, usage.blocking_wall_time_ms),
		(3, 100, 150)
	);
	assert_eq!(restored.supervisor_accounting.seams[&Seam::Plan].calls, 1);
	assert_eq!(restored.supervisor_accounting.blocking_wall_time_ms, 150);
	assert_eq!(
		restored.supervisor_accounting.kinds[&CallKind::Resolve].outcome
			[&crate::session::accounting::report::Outcome::Runs],
		3
	);
	let mut legacy = serde_json::to_value(&info).unwrap();
	legacy.as_object_mut().unwrap().remove("supervisor_accounting");
	let legacy: SessionInfo = serde_json::from_value(legacy).unwrap();
	assert!(legacy.supervisor_accounting.kinds.is_empty());
}

#[test]
fn detached_supervisor_usage_survives_resume_and_is_not_replayed_after_save() {
	use crate::session::accounting::{CallKind, SupervisorAccounting, Usage};
	let dir = tempfile::tempdir().unwrap();
	let file = dir.path().join("supervisor-resume.jsonl.zst");
	let info = test_session_info("supervisor-resume");
	append_to_session_file(&file, &summary_log_entry(&info).to_string()).unwrap();
	let mut accounting = SupervisorAccounting::default();
	accounting.kinds.insert(
		CallKind::Distill,
		Usage {
			calls: 2,
			cost: 0.25,
			background_wall_time_ms: 800,
			..Default::default()
		},
	);
	let delta = json!({"type": "BACKGROUND_SUPERVISOR", "id":"worker-a", "accounting": accounting});
	append_to_session_file(&file, &delta.to_string()).unwrap();
	assert_eq!(listed_session_info(&file).unwrap().total_cost, 0.25);
	let resumed = load_session(&file).unwrap();
	assert_eq!(resumed.info.total_cost, 0.25);
	assert_eq!(
		resumed.info.supervisor_accounting.kinds[&CallKind::Distill].background_wall_time_ms,
		800
	);
	resumed.save().unwrap();
	// A stale SUMMARY from a still-running parent cannot discard the child delta.
	append_to_session_file(&file, &summary_log_entry(&info).to_string()).unwrap();
	let resumed = load_session(&file).unwrap();
	assert_eq!(resumed.info.total_cost, 0.25);
	resumed.save().unwrap();
	assert_eq!(listed_session_info(&file).unwrap().total_cost, 0.25);
	let twice = load_session(&file).unwrap();
	assert_eq!(twice.info.total_cost, 0.25);
	assert_eq!(twice.info.supervisor_accounting.kinds[&CallKind::Distill].calls, 2);
}

#[test]
fn concurrent_background_and_summary_writers_keep_journal_frames_intact() {
	let dir = tempfile::tempdir().unwrap();
	let file = dir.path().join("concurrent.jsonl.zst");
	let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
	std::thread::scope(|scope| {
		for writer in 0..2 {
			let file = &file;
			let barrier = barrier.clone();
			scope.spawn(move || {
				barrier.wait();
				for index in 0..20 {
					append_to_session_file(file, &json!({"writer": writer, "index": index}).to_string()).unwrap();
				}
			});
		}
	});
	let reader = BufReader::new(ZstdDecoder::new(File::open(&file).unwrap()).unwrap());
	let mut entries = std::collections::HashSet::new();
	for line in reader.lines() {
		let value: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
		assert!(entries.insert((value["writer"].as_u64().unwrap(), value["index"].as_u64().unwrap())));
	}
	assert_eq!(entries.len(), 40);
}

// ---- SessionLog: torn final frame vs corruption ----

/// Appends `kept` as a whole frame, then the first half of another frame — what
/// a crash between an append's write and its sync leaves behind. Returns the
/// length of the complete frames.
fn log_with_torn_final_frame(path: &PathBuf) -> u64 {
	append_to_session_file(path, &msg_json_line("user", "kept")).unwrap();
	let complete_len = std::fs::metadata(path).unwrap().len();
	let frame = zstd::encode_all(format!("{}\n", msg_json_line("assistant", "lost")).as_bytes(), 1).unwrap();
	let mut file = OpenOptions::new().append(true).open(path).unwrap();
	file.write_all(&frame[..frame.len() / 2]).unwrap();
	complete_len
}

#[test]
fn torn_final_frame_ends_the_log_and_load_cuts_it_off() {
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("torn.jsonl.zst");
	let complete_len = log_with_torn_final_frame(&path);

	let mut log = SessionLog::open(&path).unwrap();
	let lines: Vec<String> = log.by_ref().map(|line| line.unwrap()).collect();
	assert_eq!(lines, vec![msg_json_line("user", "kept")]);
	assert_eq!(log.torn_at(), Some(complete_len));

	let session = load_session(&path).expect("a torn final frame does not fail the load");
	assert_eq!(session.messages.len(), 1);
	assert_eq!(session.messages[0].content, "kept");
	assert_eq!(
		std::fs::metadata(&path).unwrap().len(),
		complete_len,
		"load cuts the torn frame off"
	);

	append_to_session_file(&path, &msg_json_line("user", "after")).unwrap();
	let session = load_session(&path).expect("the next append follows a complete frame");
	assert_eq!(session.messages.len(), 2);
	assert_eq!(session.messages[1].content, "after");
}

#[test]
fn bytes_that_are_no_frame_mid_log_are_an_error_never_skipped() {
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("zeros.jsonl.zst");
	append_to_session_file(&path, &msg_json_line("user", "first")).unwrap();
	let first_len = std::fs::metadata(&path).unwrap().len();
	// The 2026-10-26 prod damage: a lost write left zero bytes between frames.
	OpenOptions::new()
		.append(true)
		.open(&path)
		.unwrap()
		.write_all(&[0; 64])
		.unwrap();
	append_to_session_file(&path, &msg_json_line("user", "second")).unwrap();
	let len = std::fs::metadata(&path).unwrap().len();

	let lines: Vec<Result<String>> = SessionLog::open(&path).unwrap().collect();
	assert_eq!(
		lines.len(),
		2,
		"the log stops at the corruption, \"second\" is never reached"
	);
	assert_eq!(lines[0].as_ref().unwrap(), &msg_json_line("user", "first"));
	let error = lines[1].as_ref().unwrap_err().to_string();
	assert!(error.contains(&format!("byte {first_len}")), "{error}");

	assert!(load_session(&path).is_err());
	assert_eq!(
		std::fs::metadata(&path).unwrap().len(),
		len,
		"a corrupt log is reported, never cut"
	);
}

#[test]
fn a_damaged_header_that_swallows_later_frames_is_corruption_never_cut() {
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("swallowed.jsonl.zst");
	append_to_session_file(&path, &msg_json_line("user", "first")).unwrap();
	let first_len = std::fs::metadata(&path).unwrap().len();
	// A frame header whose one raw block claims 65,535 bytes: the decoder reads
	// every later frame as that block's payload and runs out at end of file —
	// what a torn final frame also looks like to it.
	let block_header = ((65_535u32 << 3) | 1).to_le_bytes();
	let damaged = [&[0x28, 0xb5, 0x2f, 0xfd, 0x00, 0x30][..], &block_header[..3]].concat();
	OpenOptions::new()
		.append(true)
		.open(&path)
		.unwrap()
		.write_all(&damaged)
		.unwrap();
	append_to_session_file(&path, &msg_json_line("user", "acknowledged")).unwrap();
	let len = std::fs::metadata(&path).unwrap().len();

	let lines: Vec<Result<String>> = SessionLog::open(&path).unwrap().collect();
	assert_eq!(lines.len(), 2);
	let error = lines[1].as_ref().unwrap_err().to_string();
	assert!(error.contains(&format!("byte {first_len}")), "{error}");

	assert!(load_session(&path).is_err());
	assert_eq!(
		std::fs::metadata(&path).unwrap().len(),
		len,
		"the acknowledged frame is never cut"
	);
}

#[test]
fn lines_are_read_across_frames_like_one_stream() {
	// Older logs hold several lines in one frame, or end without a newline.
	let bytes = [
		zstd::encode_all(&b"a\nb\r\nc"[..], 1).unwrap(),
		zstd::encode_all(&b"d\ne"[..], 1).unwrap(),
	]
	.concat();
	let lines: Vec<String> = SessionLog::new(std::io::Cursor::new(&bytes[..]))
		.map(|line| line.unwrap())
		.collect();
	assert_eq!(lines, ["a", "b", "cd", "e"]);
	assert_eq!(session_log_jsonl(&bytes).unwrap(), b"a\nb\ncd\ne\n");
}

#[test]
fn a_single_line_completes_split_utf8_and_crlf_across_frames() {
	let bytes = [
		b"{\"text\":\"\xf0\x9f".as_slice(),
		b"\x98\x80\"}\r".as_slice(),
		b"\n".as_slice(),
	]
	.into_iter()
	.flat_map(|part| zstd::encode_all(part, 1).unwrap())
	.collect::<Vec<_>>();
	let row = "{\"text\":\"😀\"}";
	let lines = SessionLog::new(std::io::Cursor::new(&bytes))
		.collect::<Result<Vec<_>>>()
		.unwrap();
	assert_eq!(lines, [row]);
	assert_eq!(session_log_jsonl(&bytes).unwrap(), format!("{row}\n").as_bytes());
}

#[test]
fn large_complete_frame_does_not_leave_a_line_sized_scratch_buffer() {
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("large-row.jsonl.zst");
	let screenshot = crate::session::image::ImageAttachment {
		data: crate::session::image::ImageData::Base64("aG9s".repeat(1024 * 1024)),
		media_type: "image/png".to_owned(),
		source_type: crate::session::image::SourceType::Clipboard,
		dimensions: None,
		size_bytes: None,
	};
	let mut message = plain_msg("user", "Inspect this screenshot");
	message.images = Some(vec![screenshot]);
	let row = serde_json::to_string(&message).unwrap();
	append_to_session_file(&path, &row).unwrap();
	let following = msg_json_line("assistant", "I see it");
	append_to_session_file(&path, &following).unwrap();

	let mut log = SessionLog::open(&path).unwrap();
	assert_eq!(log.next().unwrap().unwrap(), row);
	assert_eq!(
		log.unterminated.capacity(),
		0,
		"a complete frame has no partial line to keep"
	);
	assert_eq!(log.next().unwrap().unwrap(), following);
	assert!(log.next().is_none());
}

#[test]
fn torn_frame_cannot_finish_a_partial_row_from_a_complete_frame() {
	let mut bytes = zstd::encode_all(&b"kept"[..], 1).unwrap();
	let complete_len = bytes.len() as u64;
	let mut encoder = zstd::stream::Encoder::new(Vec::new(), 1).unwrap();
	encoder.include_checksum(true).unwrap();
	encoder.write_all(b" discarded\nnew row\n").unwrap();
	let torn = encoder.finish().unwrap();
	bytes.extend_from_slice(&torn[..torn.len() - 1]);

	let mut log = SessionLog::new(Cursor::new(bytes));
	assert_eq!(log.next().unwrap().unwrap(), "kept");
	assert!(log.next().is_none());
	assert_eq!(log.torn_at(), Some(complete_len));
}

#[test]
fn empty_frames_and_empty_rows_keep_frame_positions() {
	let empty_frame = zstd::encode_all(&b""[..], 1).unwrap();
	let empty_row = zstd::encode_all(&b"\r\n"[..], 1).unwrap();
	let two_rows = zstd::encode_all(&b"\nlast\n"[..], 1).unwrap();
	let bytes = [&empty_frame[..], &empty_row, &two_rows].concat();
	let start = empty_frame.len() as u64;
	let end = start + empty_row.len() as u64;

	let mut bounded = SessionLog::new(Cursor::new(&bytes)).through(end);
	assert_eq!(bounded.next().unwrap().unwrap(), "");
	assert_eq!(bounded.frame_bounds(), (start, end));
	assert_eq!(bounded.frame_line(), 1);
	assert!(bounded.next().is_none());

	let mut tail = SessionLog::new(Cursor::new(&bytes)).at_frame(end).unwrap();
	assert_eq!(tail.next().unwrap().unwrap(), "");
	assert!(tail.has_buffered_rows());
	assert_eq!(tail.next().unwrap().unwrap(), "last");
	assert_eq!(tail.frame_bounds(), (end, bytes.len() as u64));
	assert_eq!(tail.frame_line(), 2);
	assert!(tail.next().is_none());
}

// ---- append framing: a write that fails must not pass for an append ----

#[test]
#[cfg(target_os = "linux")]
fn a_failed_append_reports_that_the_partial_frame_could_not_be_removed() {
	// Only Linux ships /dev/full: a character device whose every write fails with
	// ENOSPC and whose length cannot be cut back. It is the one way to reach the
	// recovery path without a production seam or a full filesystem.
	use std::os::unix::fs::FileTypeExt;
	let metadata = std::fs::metadata("/dev/full").expect("a Linux system ships /dev/full");
	assert!(
		metadata.file_type().is_char_device(),
		"/dev/full must be the character device whose writes fail"
	);

	let error = append_to_session_file(&PathBuf::from("/dev/full"), "{\"type\":\"COMMAND\"}")
		.expect_err("a write that cannot complete must not be reported as appended");
	assert!(
		error.to_string().contains("partial frame could not be removed"),
		"unexpected error: {error:#}"
	);
}
