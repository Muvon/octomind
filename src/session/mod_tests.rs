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
use crate::session::persistence::has_incomplete_tool_calls;
use serde_json::json;

#[test]
fn turn_timing_records_completed_turns_and_average() {
	let mut timing = TurnTimingStats::default();
	timing.record(std::time::Duration::from_millis(1_500));
	timing.record(std::time::Duration::from_millis(500));

	assert_eq!(timing.completed, 2);
	assert_eq!(timing.total_time_ms, 2_000);
	assert_eq!(timing.average_time_ms(), 1_000);
	assert_eq!(timing.last_time_ms, 500);
}

#[test]
fn turn_timing_defaults_for_old_sessions() {
	let old: SessionInfo = serde_json::from_value(json!({
		"name": "old",
		"created_at": 1,
		"model": "test",
		"role": "assistant",
		"input_tokens": 0,
		"output_tokens": 0,
		"cache_read_tokens": 0,
		"cache_write_tokens": 0,
		"total_cost": 0.0,
		"duration_seconds": 0,
		"layer_stats": []
	}))
	.unwrap();
	assert_eq!(old.turn_timing.completed, 0);
}

#[test]
fn cache_touch_fields_round_trip_and_default_for_old_sessions() {
	let old: SessionInfo = serde_json::from_value(json!({
		"name": "old",
		"created_at": 1,
		"model": "test",
		"role": "assistant",
		"input_tokens": 0,
		"output_tokens": 0,
		"cache_read_tokens": 0,
		"cache_write_tokens": 0,
		"total_cost": 0.0,
		"duration_seconds": 0,
		"layer_stats": []
	}))
	.unwrap();
	assert_eq!(old.last_cache_touch, None);
	assert_eq!(old.cache_lifetime_secs, None);
	assert_eq!(old.cache_model, None);

	let current = SessionInfo {
		last_cache_touch: Some(1_700_000_000),
		cache_lifetime_secs: Some(300),
		cache_model: Some("anthropic:claude-sonnet-5-5".to_string()),
		..Default::default()
	};
	let restored: SessionInfo = serde_json::from_str(&serde_json::to_string(&current).unwrap()).unwrap();
	assert_eq!(restored.last_cache_touch, Some(1_700_000_000));
	assert_eq!(restored.cache_lifetime_secs, Some(300));
	assert_eq!(restored.cache_model.as_deref(), Some("anthropic:claude-sonnet-5-5"));
}

#[test]
fn latest_task_timestamp_is_the_live_request_message_timestamp() {
	let user = |content: &str, timestamp: u64| Message {
		role: "user".into(),
		content: content.into(),
		timestamp,
		..Default::default()
	};
	let mut assistant = user("working on it", 15);
	assistant.role = "assistant".into();
	let messages = vec![
		user("first task", 10),
		assistant,
		user("<system-note>not a task</system-note>", 20),
		user("newest real task", 30),
		user(
			"<background_job resource=\"job-1\" state=\"status_check\">still running</background_job>",
			40,
		),
		user("<background_job task=\"job-1\">Tests: 12 passed</background_job>", 50),
	];
	assert_eq!(latest_task_timestamp(&messages), Some(30));
	assert_eq!(latest_real_user_task_content(&messages), Some("newest real task"));
	assert_eq!(latest_task_timestamp(&[]), None);
}

fn create_test_message(
	role: &str,
	content: &str,
	tool_calls: Option<serde_json::Value>,
	tool_call_id: Option<String>,
) -> Message {
	Message {
		role: role.to_string(),
		content: content.to_string(),
		timestamp: 1234567890,
		cached: false,
		cache_ttl: None,
		tool_call_id,
		name: None,
		tool_calls,
		provider_items: None,
		images: None,
		videos: None,
		thinking: None,
		id: None,
		script_calls: Vec::new(),
		tool_result_status: None,
	}
}
#[test]
fn latest_task_falls_back_to_continuation_after_compaction() {
	let wrapper = "<continuation>\nResume from where the previous turn left off.\n<task>\nprepare the benchmark script\n</task>\n</continuation>";

	// While a genuine user turn survives, it wins outright.
	let live = vec![
		create_test_message("system", "sys", None, None),
		create_test_message("user", wrapper, None, None),
		create_test_message("user", "prepare the benchmark script", None, None),
	];
	assert_eq!(
		latest_real_user_task_content(&live),
		Some("prepare the benchmark script")
	);

	// After compaction drains every raw user turn, the wrapper carries the
	// live request — without this the whole supervisor stack goes blind.
	let compacted = vec![
		create_test_message("system", "sys", None, None),
		create_test_message("assistant", "<conversation_summary/>", None, None),
		create_test_message("user", wrapper, None, None),
	];
	assert_eq!(
		latest_real_user_task_content(&compacted),
		Some("prepare the benchmark script")
	);

	// The synthetic placeholder is not intent — it must not resolve.
	let barren = vec![create_test_message(
		"user",
		&format!(
			"<continuation>\n<task>\n{}\n</task>\n</continuation>",
			CONTINUATION_FALLBACK_INTENT
		),
		None,
		None,
	)];
	assert_eq!(latest_real_user_task_content(&barren), None);

	// Non-wrappers and malformed wrappers never yield a task.
	assert_eq!(continuation_task("just a user message"), None);
	assert_eq!(continuation_task("<continuation>\nno task tag"), None);
	assert_eq!(continuation_task("<continuation>\n<task>\n</task>"), None);
}

#[test]
fn continuation_keeps_user_request_separate_from_resumption_action() {
	let wrapper = "<continuation>\n<request>\nShould work now\n</request>\n<task>\nContinue monitoring the active benchmark; the monitor is already running.\n</task>\n</continuation>";

	assert_eq!(continuation_task(wrapper), Some("Should work now"));
}

#[test]
fn ensure_system_managed_wraps_unmarked_content_only() {
	// Marked content passes through untouched.
	for marked in [
		"<pay-attention>\nnote\n</pay-attention>",
		"<recall>\nlessons\n</recall>",
		"<instructions>\nrole\n</instructions>",
		"<system-note>\nalready wrapped\n</system-note>",
		"<background_job resource=\"job-1\" state=\"status_check\">still running</background_job>",
		"<background_job task=\"job-1\">Tests: 12 passed</background_job>",
		"<standing_block name=\"besydr:protocol\">\nWork in small steps.\n</standing_block>",
	] {
		assert_eq!(ensure_system_managed(marked), marked);
		assert!(is_system_managed_user_content(marked));
	}
	// Unmarked injection content (inbox reports, tool-usage hints) is wrapped
	// so it can never classify as a genuine user turn.
	let report = "[Tap-run 'x' (dev) completed]\n\nall done";
	let wrapped = ensure_system_managed(report);
	assert!(wrapped.starts_with("<system-note>"));
	assert!(wrapped.contains(report));
	assert!(is_system_managed_user_content(&wrapped));
	assert!(!is_real_user_task_message(&create_test_message(
		"user", &wrapped, None, None
	)));
}

#[test]
fn test_has_incomplete_tool_calls_complete_sequence() {
	// Test complete tool call sequence: assistant -> tool_calls -> tool_response
	let messages = vec![
		create_test_message("user", "List files", None, None),
		create_test_message(
			"assistant",
			"I'll list the files for you.",
			Some(json!([{"id": "call_123", "name": "list_files", "arguments": {"directory": "."}}])),
			None,
		),
		create_test_message("tool", "file1.txt\nfile2.txt", None, Some("call_123".to_string())),
		create_test_message("assistant", "Here are the files in the directory.", None, None),
	];

	// This should NOT be considered incomplete
	assert!(!has_incomplete_tool_calls(&messages));
}

#[test]
fn test_has_incomplete_tool_calls_incomplete_sequence() {
	// Test incomplete tool call sequence: assistant -> tool_calls -> [missing tool response]
	let messages = vec![
		create_test_message("user", "List files", None, None),
		create_test_message(
			"assistant",
			"I'll list the files for you.",
			Some(json!([{"id": "call_123", "name": "list_files", "arguments": {"directory": "."}}])),
			None,
		),
		// Missing tool response - this should be detected as incomplete
	];

	// This SHOULD be considered incomplete
	assert!(has_incomplete_tool_calls(&messages));
}

#[test]
fn test_has_incomplete_tool_calls_multiple_calls_partial() {
	// Test multiple tool calls where some have responses and some don't
	let messages = vec![
		create_test_message("user", "Do multiple things", None, None),
		create_test_message(
			"assistant",
			"I'll do multiple things.",
			Some(json!([
				{"id": "call_123", "name": "list_files", "arguments": {"directory": "."}},
				{"id": "call_456", "name": "shell", "arguments": {"command": "pwd"}}
			])),
			None,
		),
		create_test_message("tool", "file1.txt\nfile2.txt", None, Some("call_123".to_string())),
		// Missing response for call_456 - this should be detected as incomplete
	];

	// This SHOULD be considered incomplete (call_456 has no response)
	assert!(has_incomplete_tool_calls(&messages));
}

#[test]
fn test_has_incomplete_tool_calls_no_tool_calls() {
	// Test messages with no tool calls
	let messages = vec![
		create_test_message("user", "Hello", None, None),
		create_test_message("assistant", "Hello! How can I help you?", None, None),
	];

	// This should NOT be considered incomplete
	assert!(!has_incomplete_tool_calls(&messages));
}

#[test]
fn test_clean_interrupted_tool_calls_preserves_complete() {
	// Test that complete sequences are preserved
	let mut messages = vec![
		create_test_message("user", "List files", None, None),
		create_test_message(
			"assistant",
			"I'll list the files for you.",
			Some(json!([{"id": "call_123", "name": "list_files", "arguments": {"directory": "."}}])),
			None,
		),
		create_test_message("tool", "file1.txt\nfile2.txt", None, Some("call_123".to_string())),
		create_test_message("assistant", "Here are the files.", None, None),
	];

	let original_count = messages.len();
	let cleaned = clean_interrupted_tool_calls(&mut messages, "Test");

	// Should not clean anything (complete sequence)
	assert!(!cleaned);
	assert_eq!(messages.len(), original_count);
}

#[test]
fn test_clean_interrupted_tool_calls_inserts_synthetic_result() {
	// Test that incomplete sequences get a synthetic tool result instead of truncation
	let mut messages = vec![
		create_test_message("user", "List files", None, None),
		create_test_message(
			"assistant",
			"I'll list the files for you.",
			Some(
				json!([{"id": "call_123", "function": {"name": "list_files", "arguments": "{\"directory\": \".\"}"}}]),
			),
			None,
		),
		// Missing tool response - a synthetic result should be inserted
	];

	let cleaned = clean_interrupted_tool_calls(&mut messages, "Test");

	// Should insert a synthetic tool result, preserving all messages
	assert!(cleaned);
	assert_eq!(messages.len(), 3); // user + assistant + synthetic tool result
	assert_eq!(messages[0].role, "user");
	assert_eq!(messages[1].role, "assistant");
	assert_eq!(messages[2].role, "tool");
	assert_eq!(messages[2].tool_call_id.as_deref(), Some("call_123"));
	assert!(messages[2].content.contains("interrupted"));
}

#[test]
fn test_session_loading_preserves_stats_from_summary() {
	// Test that SUMMARY is the source of truth and old STATS don't overwrite it
	use crate::session::persistence::append_to_session_file;
	use tempfile::NamedTempFile;

	// Create a temporary session file
	let temp_file = NamedTempFile::new().expect("Failed to create temp file");
	let path = temp_file.path().to_path_buf();

	// Write initial SUMMARY with some stats
	append_to_session_file(
		&path,
		&serde_json::to_string(&json!({
			"type": "SUMMARY",
			"timestamp": 1000,
			"session_info": {
				"name": "test-session",
				"created_at": 1000,
				"model": "openrouter:anthropic/claude-sonnet-4",
				"role": "developer",
				"provider": "openrouter",
				"input_tokens": 100,
				"output_tokens": 50,
				"cache_read_tokens": 20,
				"cache_write_tokens": 5,
				"total_cost": 0.001,
				"duration_seconds": 10,
				"layer_stats": [
					{
						"layer_type": "main",
						"model": "openrouter:anthropic/claude-sonnet-4",
						"input_tokens": 100,
						"output_tokens": 50,
						"cost": 0.001,
						"timestamp": 1000,
						"api_time_ms": 500,
						"tool_time_ms": 100,
						"total_time_ms": 600
					}
				],
				"tool_calls": 5,
				"total_api_time_ms": 500,
				"total_tool_time_ms": 100,
				"total_layer_time_ms": 600,
				"compression_stats": {
					"task_compressions": 0,
					"phase_compressions": 0,
					"project_compressions": 0,
					"conversation_compressions": 0,
					"total_messages_removed": 0,
					"total_tokens_saved": 0
				},

				"total_api_calls": 1,
				"current_non_cached_tokens": 0,
				"current_total_tokens": 0,
				"last_cache_checkpoint_time": 1000,
				"spending_threshold_checkpoint": 0.0,

			}
		}))
		.unwrap(),
	)
	.expect("Failed to write SUMMARY");

	// Write some STATS entries with OLDER timestamps (should be ignored)
	append_to_session_file(
		&path,
		&serde_json::to_string(&json!({
			"type": "STATS",
			"timestamp": 900, // OLDER than SUMMARY
			"total_cost": 0.0,
			"input_tokens": 0,
			"output_tokens": 0,
			"cache_read_tokens": 0,
			"cache_write_tokens": 0,
			"tool_calls": 0,
			"total_api_time_ms": 0,
			"total_tool_time_ms": 0,
			"total_layer_time_ms": 0,
			"model": "openrouter:anthropic/claude-sonnet-4",
			"provider": "openrouter"
		}))
		.unwrap(),
	)
	.expect("Failed to write old STATS");

	// Write a user message
	append_to_session_file(
		&path,
		&serde_json::to_string(&json!({
			"role": "user",
			"content": "Hello",
			"timestamp": 1100,
			"cached": false
		}))
		.unwrap(),
	)
	.expect("Failed to write message");

	// Write final SUMMARY with updated stats (should be used)
	append_to_session_file(
		&path,
		&serde_json::to_string(&json!({
			"type": "SUMMARY",
			"timestamp": 2000, // NEWER timestamp
			"session_info": {
				"name": "test-session",
				"created_at": 1000,
				"model": "openrouter:anthropic/claude-sonnet-4",
				"role": "developer",
				"provider": "openrouter",
				"input_tokens": 200, // Updated values
				"output_tokens": 100,
				"cache_read_tokens": 40,
				"cache_write_tokens": 10,
				"total_cost": 0.002,
				"duration_seconds": 20,
				"layer_stats": [
					{
						"layer_type": "main",
						"model": "openrouter:anthropic/claude-sonnet-4",
						"input_tokens": 200,
						"output_tokens": 100,
						"cost": 0.002,
						"timestamp": 2000,
						"api_time_ms": 1000,
						"tool_time_ms": 200,
						"total_time_ms": 1200
					}
				],
				"tool_calls": 10,
				"total_api_time_ms": 1000,
				"total_tool_time_ms": 200,
				"total_layer_time_ms": 1200,
				"compression_stats": {
					"task_compressions": 0,
					"phase_compressions": 0,
					"project_compressions": 0,
					"conversation_compressions": 0,
					"total_messages_removed": 0,
					"total_tokens_saved": 0
				},

				"total_api_calls": 2,
				"current_non_cached_tokens": 0,
				"current_total_tokens": 0,
				"last_cache_checkpoint_time": 2000,
				"spending_threshold_checkpoint": 0.0,

			}
		}))
		.unwrap(),
	)
	.expect("Failed to write final SUMMARY");

	// Load the session
	let session = load_session(&path).expect("Failed to load session");

	// Verify that the FINAL SUMMARY values are used, not the old STATS
	assert_eq!(
		session.info.input_tokens, 200,
		"Input tokens should be from final SUMMARY"
	);
	assert_eq!(
		session.info.output_tokens, 100,
		"Output tokens should be from final SUMMARY"
	);
	assert_eq!(
		session.info.cache_read_tokens, 40,
		"Cache read tokens should be from final SUMMARY"
	);
	assert_eq!(
		session.info.total_cost, 0.002,
		"Total cost should be from final SUMMARY"
	);
	assert_eq!(session.info.tool_calls, 10, "Tool calls should be from final SUMMARY");
	assert_eq!(
		session.info.total_api_time_ms, 1000,
		"API time should be from final SUMMARY"
	);
	assert_eq!(
		session.info.total_tool_time_ms, 200,
		"Tool time should be from final SUMMARY"
	);
	assert_eq!(
		session.info.total_layer_time_ms, 1200,
		"Layer time should be from final SUMMARY"
	);

	// CRITICAL: Verify layer_stats are preserved
	assert_eq!(session.info.layer_stats.len(), 1, "Layer stats should be preserved");
	assert_eq!(
		session.info.layer_stats[0].input_tokens, 200,
		"Layer stats should match final SUMMARY"
	);
	assert_eq!(
		session.info.layer_stats[0].output_tokens, 100,
		"Layer stats should match final SUMMARY"
	);
	assert_eq!(
		session.info.layer_stats[0].cost, 0.002,
		"Layer stats cost should match final SUMMARY"
	);

	// Verify messages are loaded
	assert_eq!(session.messages.len(), 1, "Should have 1 message");
	assert_eq!(session.messages[0].role, "user", "Message should be user message");

	// Verify model is preserved from SUMMARY
	assert_eq!(
		session.info.model, "openrouter:anthropic/claude-sonnet-4",
		"Model should be from SUMMARY"
	);
}

#[test]
fn test_session_loading_restores_model_from_command() {
	// Test that model changes via /model command are properly restored
	use crate::session::persistence::append_to_session_file;
	use tempfile::NamedTempFile;

	let temp_file = NamedTempFile::new().expect("Failed to create temp file");
	let path = temp_file.path().to_path_buf();

	// Write initial SUMMARY with original model
	append_to_session_file(
		&path,
		&serde_json::to_string(&json!({
			"type": "SUMMARY",
			"timestamp": 1000,
			"session_info": {
				"name": "test-session",
				"created_at": 1000,
				"model": "openrouter:anthropic/claude-sonnet-4",
				"role": "developer",
				"provider": "openrouter",
				"input_tokens": 100,
				"output_tokens": 50,
				"cache_read_tokens": 20,
				"cache_write_tokens": 5,
				"total_cost": 0.001,
				"duration_seconds": 10,
				"layer_stats": [],
				"tool_calls": 5,
				"total_api_time_ms": 500,
				"total_tool_time_ms": 100,
				"total_layer_time_ms": 600,
				"compression_stats": {
					"task_compressions": 0,
					"phase_compressions": 0,
					"project_compressions": 0,
					"conversation_compressions": 0,
					"total_messages_removed": 0,
					"total_tokens_saved": 0
				},
				"total_api_calls": 1,
				"current_non_cached_tokens": 0,
				"current_total_tokens": 0,
				"last_cache_checkpoint_time": 1000,
				"spending_threshold_checkpoint": 0.0,

			}
		}))
		.unwrap(),
	)
	.expect("Failed to write SUMMARY");

	// Write a /model command that changes the model
	append_to_session_file(
		&path,
		&serde_json::to_string(&json!({
			"type": "COMMAND",
			"timestamp": 1500,
			"command": "/model openrouter:openai/gpt-4o"
		}))
		.unwrap(),
	)
	.expect("Failed to write COMMAND");

	// Write a user message
	append_to_session_file(
		&path,
		&serde_json::to_string(&json!({
			"role": "user",
			"content": "Hello with new model",
			"timestamp": 1600,
			"cached": false
		}))
		.unwrap(),
	)
	.expect("Failed to write message");

	// Write final SUMMARY with the changed model
	append_to_session_file(
		&path,
		&serde_json::to_string(&json!({
			"type": "SUMMARY",
			"timestamp": 2000,
			"session_info": {
				"name": "test-session",
				"created_at": 1000,
				"model": "openrouter:openai/gpt-4o",
				"role": "developer",
				"provider": "openrouter",
				"input_tokens": 200,
				"output_tokens": 100,
				"cache_read_tokens": 40,
				"cache_write_tokens": 10,
				"total_cost": 0.002,
				"duration_seconds": 20,
				"layer_stats": [],
				"tool_calls": 10,
				"total_api_time_ms": 1000,
				"total_tool_time_ms": 200,
				"total_layer_time_ms": 1200,
				"compression_stats": {
					"task_compressions": 0,
					"phase_compressions": 0,
					"project_compressions": 0,
					"conversation_compressions": 0,
					"total_messages_removed": 0,
					"total_tokens_saved": 0
				},
				"total_api_calls": 2,
				"current_non_cached_tokens": 0,
				"current_total_tokens": 0,
				"last_cache_checkpoint_time": 2000,
				"spending_threshold_checkpoint": 0.0,

			}
		}))
		.unwrap(),
	)
	.expect("Failed to write final SUMMARY");

	// Load the session
	let session = load_session(&path).expect("Failed to load session");

	// Verify that the changed model is restored
	// The /model command should be detected and applied
	assert_eq!(
		session.info.model, "openrouter:openai/gpt-4o",
		"Model should be restored from /model command and final SUMMARY"
	);

	// Verify stats are also correct
	assert_eq!(session.info.input_tokens, 200);
	assert_eq!(session.info.total_cost, 0.002);
}

#[test]
fn test_session_loading_model_without_command() {
	// Test that model is restored from SUMMARY when no /model command was used
	use crate::session::persistence::append_to_session_file;
	use tempfile::NamedTempFile;

	let temp_file = NamedTempFile::new().expect("Failed to create temp file");
	let path = temp_file.path().to_path_buf();

	// Write SUMMARY with a specific model (no /model command in session)
	append_to_session_file(
		&path,
		&serde_json::to_string(&json!({
			"type": "SUMMARY",
			"timestamp": 1000,
			"session_info": {
				"name": "test-session",
				"created_at": 1000,
				"model": "openrouter:google/gemini-2.0-flash-exp:free",
				"role": "developer",
				"provider": "openrouter",
				"input_tokens": 100,
				"output_tokens": 50,
				"cache_read_tokens": 20,
				"cache_write_tokens": 5,
				"total_cost": 0.001,
				"duration_seconds": 10,
				"layer_stats": [],
				"tool_calls": 5,
				"total_api_time_ms": 500,
				"total_tool_time_ms": 100,
				"total_layer_time_ms": 600,
				"compression_stats": {
					"task_compressions": 0,
					"phase_compressions": 0,
					"project_compressions": 0,
					"conversation_compressions": 0,
					"total_messages_removed": 0,
					"total_tokens_saved": 0
				},
				"total_api_calls": 1,
				"current_non_cached_tokens": 0,
				"current_total_tokens": 0,
				"last_cache_checkpoint_time": 1000,
				"spending_threshold_checkpoint": 0.0,

			}
		}))
		.unwrap(),
	)
	.expect("Failed to write SUMMARY");

	// Write a user message (no /model command)
	append_to_session_file(
		&path,
		&serde_json::to_string(&json!({
			"role": "user",
			"content": "Hello",
			"timestamp": 1100,
			"cached": false
		}))
		.unwrap(),
	)
	.expect("Failed to write message");

	// Load the session
	let session = load_session(&path).expect("Failed to load session");

	// Verify that the model from SUMMARY is preserved
	assert_eq!(
		session.info.model, "openrouter:google/gemini-2.0-flash-exp:free",
		"Model should be restored from SUMMARY when no /model command exists"
	);
}

#[test]
fn normalized_token_totals_include_each_category_once() {
	for (input, read, write, output, reasoning, prompt, total) in [
		(100, 500, 20, 40, 5, 620, 665),
		(0, 0, 20, 0, 0, 20, 20),
		(0, 500, 0, 0, 0, 500, 500),
		(0, 0, 0, 0, 5, 0, 5),
		(0, 0, 0, 0, 0, 0, 0),
	] {
		let info = SessionInfo {
			input_tokens: input,
			cache_read_tokens: read,
			cache_write_tokens: write,
			output_tokens: output,
			reasoning_tokens: reasoning,
			..Default::default()
		};
		assert_eq!(info.prompt_tokens(), prompt);
		assert_eq!(info.total_tokens(), total);
		let restored: SessionInfo = serde_json::from_value(serde_json::to_value(&info).unwrap()).unwrap();
		assert_eq!(restored.prompt_tokens(), prompt);
		assert_eq!(restored.total_tokens(), total);
	}
}

#[test]
fn main_cost_tracks_only_main_calls_and_unknown_history_stays_unknown() {
	let mut info = SessionInfo {
		main_cost: Some(0.0),
		..Default::default()
	};
	info.record_main_cost(Some(0.354));
	info.total_cost += 1.57457;
	assert!((info.total_cost - 1.92857).abs() < 1e-10);
	assert_eq!(info.main_cost, Some(0.354));
	let mut resumed: SessionInfo = serde_json::from_str(&serde_json::to_string(&info).unwrap()).unwrap();
	resumed.record_main_cost(Some(0.1));
	assert!((resumed.main_cost.unwrap() - 0.454).abs() < 1e-10);
	resumed.record_main_cost(None);
	resumed.record_main_cost(Some(0.2));
	assert!(resumed.main_cost.is_none());
	let mut legacy = SessionInfo {
		total_cost: 1.92857,
		..Default::default()
	};
	legacy.record_main_cost(Some(0.1));
	assert!(legacy.main_cost.is_none());
}

#[test]
fn new_session_sets_identity_and_zeroes_counters() {
	let session = Session::new("name".into(), "model".into());
	let info = &session.info;
	assert_eq!(info.name, "name");
	assert_eq!(info.model, "model");
	assert_eq!(info.created_at, info.last_cache_checkpoint_time);
	// The one counter that differs from `Default`: a new session knows its main
	// spend is zero, while `None` marks legacy history whose spend is unknown.
	assert_eq!(info.main_cost, Some(0.0));
	assert_eq!(info.role, "");
	assert_eq!(info.total_cost, 0.0);
	assert_eq!(info.tool_calls, 0);
}

fn agent_run(id: &str, status: tap_runs::TapJobStatus, cost: Option<f64>) -> tap_runs::TapJobInfo {
	tap_runs::TapJobInfo {
		mode: Default::default(),
		id: id.to_string(),
		role: "developer:general".to_string(),
		workdir: "/tmp".to_string(),
		started_at: std::time::UNIX_EPOCH,
		status,
		error: None,
		live: tap_runs::TapLiveState {
			last_action: None,
			usage: cost.map(|cost| tap_runs::TapLiveUsage {
				input_tokens: 1,
				output_tokens: 1,
				cache_read_tokens: 1,
				cache_write_tokens: 0,
				reasoning_tokens: 0,
				cost,
			}),
			model: None,
		},
	}
}

fn logged_agent_run_ids(path: &std::path::Path, entry_type: &str) -> Vec<Vec<String>> {
	use std::io::BufRead;
	let reader = std::io::BufReader::new(zstd::stream::read::Decoder::new(std::fs::File::open(path).unwrap()).unwrap());
	reader
		.lines()
		.map(|line| serde_json::from_str::<serde_json::Value>(&line.unwrap()).unwrap())
		.filter(|entry| entry["type"] == entry_type)
		.map(|entry| {
			let runs = match entry_type {
				"SUMMARY" => &entry["session_info"]["agent_runs"],
				_ => &entry["agent_runs"],
			};
			runs.as_array()
				.unwrap()
				.iter()
				.map(|run| run["id"].as_str().unwrap().to_string())
				.collect()
		})
		.collect()
}

#[test]
fn snapshots_log_only_changed_runs_and_loading_rebuilds_the_full_history() {
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("delta-round-trip.jsonl.zst");
	let mut session = Session::new("delta-round-trip".into(), "test/model".into());
	session.session_file = Some(path.clone());
	session.info.agent_runs = (0..10)
		.map(|index| agent_run(&format!("run-{index}"), tap_runs::TapJobStatus::Running, None))
		.collect();

	session.save().unwrap();
	// Nothing changed: the second SUMMARY carries no runs.
	session.save().unwrap();

	session.info.agent_runs[3].status = tap_runs::TapJobStatus::Done;
	session
		.info
		.agent_runs
		.push(agent_run("run-10", tap_runs::TapJobStatus::Running, None));
	crate::session::logger::log_stats_checkpoint(&path, &session.info).unwrap();

	session.info.agent_runs[5].live.usage = agent_run("run-5", tap_runs::TapJobStatus::Running, Some(2.0))
		.live
		.usage;
	session.save().unwrap();
	crate::session::logger::log_stats_checkpoint(&path, &session.info).unwrap();

	let summaries = logged_agent_run_ids(&path, "SUMMARY");
	assert_eq!(summaries.len(), 3);
	assert_eq!(summaries[0].len(), 10);
	assert!(summaries[1].is_empty());
	assert_eq!(summaries[2], vec!["run-5"]);
	let checkpoints = logged_agent_run_ids(&path, "STATS");
	assert_eq!(checkpoints.len(), 2);
	assert_eq!(checkpoints[0], ["run-3", "run-10"]);
	assert!(checkpoints[1].is_empty());
	// The live history is never trimmed by writing deltas.
	assert_eq!(session.info.agent_runs.len(), 11);

	let loaded = load_session(&path).unwrap();
	// The loader returns runs in the order the log first names them, so compare by id.
	let mut loaded_runs = loaded.info.agent_runs;
	loaded_runs.sort_by(|left, right| left.id.cmp(&right.id));
	let mut expected = session.info.agent_runs.clone();
	expected.sort_by(|left, right| left.id.cmp(&right.id));
	assert_eq!(loaded_runs, expected);
	tap_runs::clear_for_session(&session.info.name);
}

const HISTORY_ENTRY_COUNT: usize = 300;
// Counters and timestamps may gain a digit between two snapshots; nothing else may grow.
const SNAPSHOT_DIGIT_ALLOWANCE_BYTES: usize = 32;

fn logged_entry_lengths(path: &std::path::Path, entry_type: &str) -> Vec<usize> {
	use std::io::BufRead;
	let reader = std::io::BufReader::new(zstd::stream::read::Decoder::new(std::fs::File::open(path).unwrap()).unwrap());
	reader
		.lines()
		.map(|line| line.unwrap())
		.filter(|line| serde_json::from_str::<serde_json::Value>(line).unwrap()["type"] == entry_type)
		.map(|line| line.len())
		.collect()
}

#[test]
fn snapshot_size_does_not_grow_with_session_history() {
	let dir = tempfile::tempdir().unwrap();
	let path = dir.path().join("snapshot-size.jsonl.zst");
	let mut session = Session::new("snapshot-size".into(), "test/model".into());
	session.session_file = Some(path.clone());

	session.save().unwrap();
	crate::session::logger::log_stats_checkpoint(&path, &session.info).unwrap();

	session.info.agent_runs = (0..HISTORY_ENTRY_COUNT)
		.map(|index| agent_run(&format!("run-{index}"), tap_runs::TapJobStatus::Done, Some(1.0)))
		.collect();
	session.info.supervisor_accounting.background_runs = (0..HISTORY_ENTRY_COUNT)
		.map(|index| format!("background-{index}"))
		.collect();
	session.save().unwrap();
	crate::session::logger::log_stats_checkpoint(&path, &session.info).unwrap();

	session.save().unwrap();
	crate::session::logger::log_stats_checkpoint(&path, &session.info).unwrap();

	for entry_type in ["SUMMARY", "STATS"] {
		let lengths = logged_entry_lengths(&path, entry_type);
		let first = lengths[0];
		let last = *lengths.last().unwrap();
		assert!(
			last <= first + SNAPSHOT_DIGIT_ALLOWANCE_BYTES,
			"a snapshot field grows with session history: the last {entry_type} is {last} bytes, the first {first}"
		);
	}

	let loaded = load_session(&path).unwrap();
	assert_eq!(loaded.info.agent_runs.len(), HISTORY_ENTRY_COUNT);
	assert_eq!(
		loaded.info.supervisor_accounting.background_runs,
		session.info.supervisor_accounting.background_runs
	);
	assert_eq!(
		session.info.supervisor_accounting.background_runs.len(),
		HISTORY_ENTRY_COUNT
	);
	tap_runs::clear_for_session(&session.info.name);
}
