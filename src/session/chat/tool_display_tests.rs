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
use serde_json::json;

// Gated to unix: the probe helper this imports is unix-only.
#[cfg(unix)]
use crate::session::chat::test_support::{is_probe_child, probe_stdout, PROBE_BEGIN, PROBE_END, PROBE_MODE_ENV};

#[test]
fn key_width_is_the_longest_key_clamped_to_twenty() {
	assert_eq!(key_width(Vec::<&str>::new()), 0);
	assert_eq!(key_width(["a", "bbb", "cc"]), 3);
	assert_eq!(key_width(["x".repeat(50)]), 20);
	// Counted in chars, not bytes, so alignment survives non-ASCII keys.
	assert_eq!(key_width(["日本語"]), 3);
}

#[test]
fn smart_value_quotes_short_strings_and_marks_empty_ones() {
	assert_eq!(format_parameter_value_smart(&json!("ls -la")), "\"ls -la\"");
	assert!(format_parameter_value_smart(&json!("")).contains("\"\""));
}

#[test]
fn smart_value_truncates_long_strings_by_chars() {
	let long = "x".repeat(500);
	let out = format_parameter_value_smart(&json!(long));
	// 97 kept + "..." inside quotes.
	assert_eq!(out.chars().count(), 102);
	assert!(out.ends_with("...\""));

	// Multi-byte input must not panic or split a char.
	let cjk = "語".repeat(500);
	let out = format_parameter_value_smart(&json!(cjk));
	assert_eq!(out.chars().count(), 102);
}

#[test]
fn smart_value_summarises_multiline_strings() {
	let out = format_parameter_value_smart(&json!("first\nsecond\nthird"));
	assert_eq!(out, "\"first\" [+2 lines]");

	// A single line with a trailing newline reports no extra lines.
	assert_eq!(format_parameter_value_smart(&json!("only\n")), "\"only\"");
}

#[test]
fn smart_value_collapses_big_arrays_and_objects() {
	assert_eq!(format_parameter_value_smart(&json!([])), "[]");
	assert_eq!(format_parameter_value_smart(&json!([1, 2, 3])), "[1, 2, 3]");
	assert_eq!(format_parameter_value_smart(&json!([1, 2, 3, 4])), "[4 items]");
	assert_eq!(format_parameter_value_smart(&json!({})), "{}");

	let big = json!({ "k": "v".repeat(200) });
	assert_eq!(format_parameter_value_smart(&big), "{...} (1 keys)");
}

#[test]
fn smart_value_shortens_long_strings_inside_small_arrays() {
	let out = format_parameter_value_smart(&json!(["y".repeat(50), "short"]));
	assert!(out.starts_with("[\"yyy"));
	assert!(out.contains("...\""));
	assert!(out.ends_with("\"short\"]"));
}

#[test]
fn full_value_does_not_truncate() {
	let long = "z".repeat(500);
	let out = format_parameter_value_full(&json!(long));
	assert_eq!(out.chars().count(), 502);
	assert!(!out.contains("..."));
}

// ---------------------------------------------------------------------------
// Printed output: these functions print through the crate macros, and libtest
// captures print! on the test thread and on every thread it spawns, so the
// printing half of each test below runs in a child process started with
// --nocapture and the parent asserts on what that process wrote to stdout.
// The child is started by the shared `probe_stdout` in `test_support`, and
// each printing half prints between the probe markers, so the parent reads the
// test's own lines and not libtest's.
// ---------------------------------------------------------------------------

// Gated to unix: only the child-process probe calls it, and that probe is
// verified on unix only.
#[cfg(unix)]
fn template_config() -> Config {
	toml::from_str::<Config>(include_str!("../../../config-templates/default.toml"))
		.expect("parse default config template")
}

// Gated to unix: only the child-process probe calls it, and that probe is verified on unix only.
#[cfg(unix)]
fn probe_call(parameters: serde_json::Value) -> crate::mcp::McpToolCall {
	crate::mcp::McpToolCall {
		tool_name: "tool_display_probe".to_string(),
		parameters,
		tool_id: "t1".to_string(),
	}
}

#[test]
fn smart_value_truncates_a_long_first_line_of_a_multiline_string() {
	let first = "a".repeat(81);
	let out = format_parameter_value_smart(&json!(format!("{first}\nsecond\nthird")));
	assert_eq!(out, format!("\"{}...\" [+2 lines]", "a".repeat(77)));
}

#[test]
fn smart_value_renders_bools_and_null() {
	assert_eq!(format_parameter_value_smart(&json!(true)), "true");
	assert_eq!(format_parameter_value_smart(&json!(false)), "false");
	assert!(format_parameter_value_smart(&json!(null)).contains("null"));
}

#[test]
fn smart_value_keeps_a_small_object_inline() {
	assert_eq!(
		format_parameter_value_smart(&json!({"a": 1, "b": "x"})),
		"{\"a\":1,\"b\":\"x\"}"
	);
}

#[test]
fn full_value_pretty_prints_non_strings() {
	assert_eq!(format_parameter_value_full(&json!({"a": 1})), "{\n  \"a\": 1\n}");
}

// Gated to unix: the probe helper it calls is unix-only.
#[cfg(unix)]
#[test]
fn tool_output_smart_cuts_a_single_line_longer_than_the_limit() {
	if is_probe_child("tool_display::tests::tool_output_smart_cuts_a_single_line_longer_than_the_limit") {
		println!("{PROBE_BEGIN}");
		display_tool_output_smart(&"x".repeat(2500));
		println!("{PROBE_END}");
		return;
	}

	let printed = probe_stdout(
		"tool_display::tests::tool_output_smart_cuts_a_single_line_longer_than_the_limit",
		None,
	);
	assert!(printed.contains(&format!("{}...", "x".repeat(1997))), "{printed}");
	assert!(
		!printed.contains(&"x".repeat(1998)),
		"a single line over the limit must be cut at 1997 chars"
	);
}

// Gated to unix: the probe helper it calls is unix-only.
#[cfg(unix)]
#[test]
fn tool_parameters_full_prints_untruncated_values_in_debug_mode() {
	if is_probe_child("tool_display::tests::tool_parameters_full_prints_untruncated_values_in_debug_mode") {
		let mut config = template_config();
		config.log_level = crate::config::LogLevel::Debug;
		println!("{PROBE_BEGIN}");
		display_tool_parameters_full(&probe_call(json!({ "body": "z".repeat(500) })), &config);
		println!("{PROBE_END}");
		return;
	}

	let printed = probe_stdout(
		"tool_display::tests::tool_parameters_full_prints_untruncated_values_in_debug_mode",
		None,
	);
	assert!(printed.contains("body"), "{printed}");
	assert!(
		printed.contains(&"z".repeat(500)),
		"debug mode must not truncate a parameter value"
	);
}

// Gated to unix: the probe helper it calls is unix-only.
#[cfg(unix)]
#[test]
fn tool_parameters_full_falls_back_for_non_object_parameters() {
	let long = json!(["y".repeat(60), "y".repeat(60)]);
	let full = serde_json::to_string(&long).expect("serialize payload");

	if is_probe_child("tool_display::tests::tool_parameters_full_falls_back_for_non_object_parameters") {
		let mode = std::env::var(PROBE_MODE_ENV).unwrap_or_default();
		let mut config = template_config();
		config.log_level = if mode == "debug" {
			crate::config::LogLevel::Debug
		} else {
			crate::config::LogLevel::Info
		};
		println!("{PROBE_BEGIN}");
		match mode.as_str() {
			"long" => display_tool_parameters_full(&probe_call(long), &config),
			"debug" => display_tool_parameters_full(&probe_call(long), &config),
			"null" => display_tool_parameters_full(&probe_call(json!(null)), &config),
			_ => display_tool_parameters_full(&probe_call(json!([1, 2, 3])), &config),
		}
		println!("{PROBE_END}");
		return;
	}

	// Short payload: printed whole.
	let printed = probe_stdout(
		"tool_display::tests::tool_parameters_full_falls_back_for_non_object_parameters",
		None,
	);
	assert!(printed.contains("params"), "{printed}");
	assert!(printed.contains("[1,2,3]"), "{printed}");

	// Long payload: cut to 97 chars plus an ellipsis.
	let printed = probe_stdout(
		"tool_display::tests::tool_parameters_full_falls_back_for_non_object_parameters",
		Some("long"),
	);
	assert!(
		printed.contains(&format!("{}...", full.chars().take(97).collect::<String>())),
		"{printed}"
	);
	assert!(!printed.contains(&full.chars().take(98).collect::<String>()));

	// Debug mode prints the same payload without any cut.
	let printed = probe_stdout(
		"tool_display::tests::tool_parameters_full_falls_back_for_non_object_parameters",
		Some("debug"),
	);
	assert!(printed.contains(&full), "{printed}");

	// A null payload is not a parameter block at all.
	let printed = probe_stdout(
		"tool_display::tests::tool_parameters_full_falls_back_for_non_object_parameters",
		Some("null"),
	);
	assert!(!printed.contains("\u{2502}"), "no rail line may be printed: {printed}");
}

// Gated to unix: the probe helper it calls is unix-only.
#[cfg(unix)]
#[tokio::test]
async fn tool_header_with_params_prints_the_header_and_its_parameters() {
	if is_probe_child("tool_display::tests::tool_header_with_params_prints_the_header_and_its_parameters") {
		let mut config = template_config();
		config.log_level = crate::config::LogLevel::Info;
		let call = probe_call(json!({ "path": "src/lib.rs" }));
		println!("{PROBE_BEGIN}");
		display_individual_tool_header_with_params("tool_display_probe", &Some(call), &config, 0).await;
		println!("{PROBE_END}");
		return;
	}

	let printed = probe_stdout(
		"tool_display::tests::tool_header_with_params_prints_the_header_and_its_parameters",
		None,
	);
	let header = printed
		.lines()
		.find(|line| line.contains("tool_display_probe"))
		.expect("header line");
	assert!(header.contains("\u{256d}"), "header must open the block: {header}");
	// The whole row, as display_tool_parameters_full builds it: rail, key
	// padded to the longest key, then the value.
	assert!(
		printed.lines().any(|line| line == "\u{2502} path \"src/lib.rs\""),
		"{printed}"
	);
}

// Gated to unix: the probe helper it calls is unix-only.
#[cfg(unix)]
#[tokio::test]
async fn tool_header_with_context_puts_the_context_on_the_header_line() {
	if is_probe_child("tool_display::tests::tool_header_with_context_puts_the_context_on_the_header_line") {
		let config = template_config();
		println!("{PROBE_BEGIN}");
		display_individual_tool_header_with_context("tool_display_probe", &None, &config, 0, Some("layer_review"))
			.await;
		println!("{PROBE_END}");
		return;
	}

	let printed = probe_stdout(
		"tool_display::tests::tool_header_with_context_puts_the_context_on_the_header_line",
		None,
	);
	let header = printed
		.lines()
		.find(|line| line.contains("tool_display_probe"))
		.expect("header line");
	assert!(
		header.contains("layer_review"),
		"context must be part of the header: {header}"
	);
}

// Gated to unix: the probe helper it calls is unix-only.
#[cfg(unix)]
#[test]
fn script_calls_render_arguments_and_the_outcome_of_each_call() {
	if is_probe_child("tool_display::tests::script_calls_render_arguments_and_the_outcome_of_each_call") {
		let calls = vec![
			crate::mcp::ScriptCall {
				id: "c1:0".to_string(),
				server: "core".to_string(),
				tool: "view".to_string(),
				arguments: json!([1, 2, 3]),
				output: "ok".to_string(),
				error: false,
				denied: false,
			},
			crate::mcp::ScriptCall {
				id: "c1:1".to_string(),
				server: "core".to_string(),
				tool: "shell".to_string(),
				arguments: json!({ "cmd": "ls" }),
				output: "blocked".to_string(),
				error: false,
				denied: true,
			},
			crate::mcp::ScriptCall {
				id: "c1:2".to_string(),
				server: "core".to_string(),
				tool: "shell".to_string(),
				arguments: json!({ "cmd": "rm" }),
				output: "boom".to_string(),
				error: true,
				denied: false,
			},
		];
		println!("{PROBE_BEGIN}");
		display_script_calls(&calls);
		println!("{PROBE_END}");
		return;
	}

	let printed = probe_stdout(
		"tool_display::tests::script_calls_render_arguments_and_the_outcome_of_each_call",
		None,
	);
	// One whole line per call, as display_script_calls builds it.
	assert!(
		printed
			.lines()
			.any(|line| line == "\u{2502} \u{25b8} core.view([1, 2, 3]) \u{2713}"),
		"{printed}"
	);
	assert!(
		printed
			.lines()
			.any(|line| line == "\u{2502} \u{25b8} core.shell(cmd: \"ls\") denied"),
		"{printed}"
	);
	assert!(
		printed
			.lines()
			.any(|line| line == "\u{2502} \u{25b8} core.shell(cmd: \"rm\") \u{2717}"),
		"{printed}"
	);
}
