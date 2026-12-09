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
use std::time::{SystemTime, UNIX_EPOCH};

fn message(role: &str, content: &str) -> Message {
	Message {
		role: role.to_string(),
		content: content.to_string(),
		..Default::default()
	}
}

#[test]
fn test_summarize_empty_messages() {
	let summarizer = SmartSummarizer::new();
	let result = summarizer.summarize_messages(&[]).unwrap();
	assert_eq!(result, "No messages to summarize.");
}

#[test]
fn test_contains_technical_content() {
	let summarizer = SmartSummarizer::new();

	assert!(summarizer.contains_technical_content("Let's create a new function"));
	assert!(summarizer.contains_technical_content("Update the config file"));
	assert!(summarizer.contains_technical_content("Fix the API endpoint"));
	assert!(!summarizer.contains_technical_content("Hello, how are you?"));
}

#[test]
fn test_contains_file_modifications() {
	let summarizer = SmartSummarizer::new();

	assert!(summarizer.contains_file_modifications("I created a new file"));
	assert!(summarizer.contains_file_modifications("Modified src/main.rs"));
	assert!(summarizer.contains_file_modifications("Updated the .toml configuration"));
	assert!(!summarizer.contains_file_modifications("Just talking about code"));
}

#[test]
fn test_summarize_simple_conversation() {
	let summarizer = SmartSummarizer::new();

	let messages = vec![
		Message {
			role: "user".to_string(),
			content: "Can you help me create a function to parse JSON?".to_string(),
			timestamp: SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs(),
			cached: false,
			cache_ttl: None,
			tool_call_id: None,
			name: None,
			tool_calls: None,
			provider_items: None,
			images: None,
			videos: None,
			thinking: None,
			id: None,
			script_calls: Vec::new(),
		},
		Message {
			role: "assistant".to_string(),
			content: "I'll help you create a JSON parsing function. Let me create a new file for this.".to_string(),
			timestamp: SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs(),
			cached: false,
			cache_ttl: None,
			tool_call_id: None,
			name: None,
			tool_calls: None,
			provider_items: None,
			images: None,
			videos: None,
			thinking: None,
			id: None,
			script_calls: Vec::new(),
		},
	];

	let result = summarizer.summarize_messages(&messages).unwrap();
	assert!(result.contains("function"));
	assert!(result.contains("JSON") || result.contains("json"));
}

#[test]
fn system_messages_are_skipped_and_other_roles_keep_their_name() {
	let summarizer = SmartSummarizer::new();
	let messages = vec![
		message("system", "system prompt that must not be summarized"),
		message("user", "hello"),
		message("reviewer", "a note from another role"),
	];

	let result = summarizer.summarize_messages(&messages).unwrap();

	assert!(result.contains("Conversation Overview:"));
	assert!(result.contains("1. User: hello"));
	assert!(result.contains("2. reviewer: a note from another role"));
	assert!(!result.contains("system prompt"));
}

#[test]
fn technical_context_reports_the_code_line_it_found() {
	let summarizer = SmartSummarizer::new();
	let messages = vec![message(
		"user",
		"Please add a parser.\nfn parse_json(input: &str) -> Result<Value> {\n}",
	)];

	let result = summarizer.summarize_messages(&messages).unwrap();

	let technical = result
		.split("\nTechnical Context:")
		.nth(1)
		.expect("technical context section");
	// The technical entry is the first line that looks like code, not the whole message
	assert!(
		technical.starts_with("\n1. fn parse_json(input: &str) -> Result<Value> {"),
		"technical: {technical}"
	);
}

#[test]
fn assistant_message_yields_file_modification_and_decision_entries() {
	let summarizer = SmartSummarizer::new();
	let messages = vec![message(
		"assistant",
		"I created the src/main.rs file. We decided to use serde_json for parsing.",
	)];

	let result = summarizer.summarize_messages(&messages).unwrap();

	assert!(result.contains("\nFile Modifications:"), "result: {result}");
	assert!(result.contains("1. created src/main.rs"), "result: {result}");
	assert!(result.contains("\nKey Decisions:"), "result: {result}");
	assert!(
		result.contains("1. We decided to use serde_json for parsing"),
		"result: {result}"
	);
}

#[test]
fn file_info_falls_back_to_key_points_without_an_action_file_pair() {
	let summarizer = SmartSummarizer::new();

	// Mentions a file keyword, but no `<action> <something> <file>` triple
	assert_eq!(
		summarizer.extract_file_info("the file is fine"),
		"the file is fine".to_string()
	);
	// An action without a path-like third word is not a modification record
	assert_eq!(
		summarizer.extract_file_info("created the parser"),
		"created the parser".to_string()
	);
	assert_eq!(
		summarizer.extract_file_info("modified the Cargo.toml file"),
		"modified Cargo.toml".to_string()
	);
}

#[test]
fn tool_results_are_summarized_and_counted() {
	let summarizer = SmartSummarizer::new();
	let long = "z".repeat(60);
	let messages = vec![message("tool", "ok"), message("tool", &long)];

	let result = summarizer.summarize_messages(&messages).unwrap();

	assert!(result.contains("\nTool Usage:"), "result: {result}");
	assert!(result.contains("Used 2 development tools:"), "result: {result}");
	assert!(result.contains("tool execution (ok)"), "result: {result}");
	let truncated = format!("tool execution ({}...)", "z".repeat(47));
	assert!(result.contains(&truncated), "result: {result}");
}

#[test]
fn a_first_sentence_over_the_limit_is_truncated_with_an_ellipsis() {
	let summarizer = SmartSummarizer::new();
	let long = "y".repeat(200);
	let messages = vec![message("user", &format!("{long}. and a second sentence"))];

	let result = summarizer.summarize_messages(&messages).unwrap();

	let expected = format!("1. User: {}...", "y".repeat(147));
	assert!(result.contains(&expected), "result: {result}");
	assert!(!result.contains("second sentence"), "result: {result}");
}

#[test]
fn new_builds_a_working_summarizer() {
	let summarizer = SmartSummarizer::new();
	assert_eq!(
		summarizer.summarize_messages(&[]).unwrap(),
		"No messages to summarize.".to_string()
	);
}
