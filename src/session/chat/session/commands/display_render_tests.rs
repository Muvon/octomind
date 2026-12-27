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

//! Direct render tests for the CLI display arms the dispatch tests cannot
//! reach (they need live data from network-backed commands: usage, login,
//! share, agents, learning, skills, mcp health…). Each arm is rendered in a
//! child process and asserted on the frame its payload produces — the padding
//! and truncation code here is exactly where malformed width math bites.

use super::render_support;
use super::*;
use crate::session::chat::session::commands::UsageWindow;
use serde_json::json;

/// Selects the cases the child renders, comma separated.
const CASE_ENV: &str = "OCTOMIND_RENDER_CASE";

/// Full path of the child test, as libtest names it.
const CHILD: &str = "session::chat::session::commands::display::render_tests::render_child";

/// The child side of `render`: prints every named case behind its own marker,
/// so one child answers for all the arms a test needs.
#[test]
fn render_child() {
	let Ok(cases) = std::env::var(CASE_ENV) else {
		return;
	};
	for case in cases.split(',') {
		crate::println!("@@case:{}@@", case);
		render_case(case);
	}
	crate::println!("@@end@@");
}

/// Render the named cases in a child process and return each frame with its
/// case name.
fn render(cases: &[&str]) -> Vec<(String, String)> {
	let stdout = render_support::child_stdout(CASE_ENV, CHILD, &cases.join(","), false);
	let (_, mut rest) = stdout
		.split_once("@@case:")
		.unwrap_or_else(|| panic!("child rendered nothing for {cases:?}: {stdout:?}"));
	let mut frames = Vec::new();
	while !rest.is_empty() {
		let (name, after) = rest
			.split_once("@@\n")
			.unwrap_or_else(|| panic!("case marker without a name: {rest:?}"));
		let (drawn, tail) = match after.split_once("@@case:") {
			Some((drawn, tail)) => (drawn, Some(tail)),
			None => {
				let (drawn, _) = after
					.split_once("@@end@@")
					.unwrap_or_else(|| panic!("child did not close the frame for {name}: {after:?}"));
				(drawn, None)
			}
		};
		frames.push((name.to_string(), drawn.to_string()));
		match tail {
			Some(tail) => rest = tail,
			None => break,
		}
	}
	assert_eq!(frames.len(), cases.len(), "child did not render every case: {stdout:?}");
	for (name, drawn) in &frames {
		assert!(
			!drawn.contains('\x1b'),
			"colour was suppressed but escaped for {name}: {drawn:?}"
		);
	}
	frames
}

/// The frame of one case out of what `render` returned.
fn frame<'a>(frames: &'a [(String, String)], case: &str) -> &'a str {
	frames
		.iter()
		.find(|(name, _)| name == case)
		.map(|(_, drawn)| drawn.as_str())
		.unwrap_or_else(|| panic!("the child did not render {case}"))
}

/// The first line of a frame that carries `needle`.
fn row<'a>(frame: &'a str, needle: &str) -> &'a str {
	frame
		.lines()
		.find(|line| line.contains(needle))
		.unwrap_or_else(|| panic!("no line with {needle}: {frame}"))
}

/// The indented rows that belong to the entry `name`, up to the next line that
/// is not indented. The entry is matched exactly — the text after the rail and
/// its padding, up to the line's first two-space gap — so `bare` never matches
/// `barely`; a frame without the entry fails the test instead of yielding an
/// empty region.
fn rows_under<'a>(frame: &'a str, name: &str) -> Vec<&'a str> {
	let mut lines = frame.lines();
	lines
		.find(|line| line.trim_start_matches(['│', ' ']).split("  ").next() == Some(name))
		.unwrap_or_else(|| panic!("no entry {name}: {frame}"));
	lines.take_while(|line| line.starts_with("│   ")).collect()
}

/// The value a row carries after `key` and its padding.
fn field<'a>(line: &'a str, key: &str) -> &'a str {
	line.split_once(key)
		.map(|(_, value)| value.trim())
		.unwrap_or_else(|| panic!("no {key} in {line}"))
}

/// An arm that is handed another command's output draws nothing at all.
fn assert_silent(frames: &[(String, String)], case: &str) {
	let drawn = frame(frames, case);
	assert!(drawn.trim().is_empty(), "{case} drew something: {drawn:?}");
}

/// One named arm of the renderers under test, with the payload that decides
/// which rows it draws.
fn render_case(case: &str) {
	match case {
		// `/info` reads the title from the session store, so this case needs a
		// data directory of its own: it is the only case of its child.
		"info-title" => {
			let _data = crate::directories::test_support::SharedDataDir::new();
			let session_name = "info-title-render";
			// The writer is async; this child renders from a plain test thread.
			tokio::runtime::Builder::new_current_thread()
				.build()
				.expect("current-thread runtime")
				.block_on(crate::session::titles::set_session_title(
					session_name,
					Some("Cover the renderers"),
					None,
					None,
				))
				.expect("write the session title");
			// The row is drawn only when the store has a title for this session.
			assert_eq!(
				crate::session::titles::get_session_meta(session_name)
					.and_then(|meta| meta.title)
					.as_deref(),
				Some("Cover the renderers")
			);
			display_info(&CommandOutput::Info {
				session_name: session_name.to_string(),
				model: "ollama:fake-model".to_string(),
				role: "assistant".to_string(),
				tokens_input: 0,
				tokens_output: 0,
				tokens_used: 0,
				tokens_cached: 0,
				tokens_cache_write: 0,
				tokens_reasoning: 0,
				total_cost: 0.0,
				main_cost: Some(0.0),
				usage_windows: Default::default(),
				cache_savings: 0.0,
				tokens_per_second: 0.0,
				timing: Default::default(),
				avg_tokens_per_compression: 0.0,
				avg_tokens_per_tool: 0.0,
				avg_tokens_per_response: 0.0,
				avg_input_tokens: 0.0,
				compression_stats: None,
				cache_markers_system: 0,
				cache_markers_tool: 0,
				cache_markers_content: 0,
				cache_non_cached_tokens: 0,
				keepalive: None,
				agents_stats: None,
				supervisor_accounting: Default::default(),
				plugins: Vec::new(),
			});
		}
		"info-compression" => display_info(&CommandOutput::Info {
			session_name: "info-compression-render".to_string(),
			model: "ollama:fake-model".to_string(),
			role: "assistant".to_string(),
			tokens_input: 1_000,
			tokens_output: 200,
			tokens_used: 1_200,
			tokens_cached: 0,
			tokens_cache_write: 0,
			tokens_reasoning: 0,
			total_cost: 0.5,
			// The main model's own cost is unknown: the row says so.
			main_cost: None,
			usage_windows: Default::default(),
			cache_savings: 0.0,
			tokens_per_second: 55.5,
			// No model time was measured, so the throughput row leaves it off.
			timing: Default::default(),
			avg_tokens_per_compression: 0.0,
			avg_tokens_per_tool: 0.0,
			avg_tokens_per_response: 0.0,
			avg_input_tokens: 0.0,
			compression_stats: Some(crate::session::CompressionStats {
				task_compressions: 1,
				phase_compressions: 2,
				project_compressions: 3,
				conversation_compressions: 4,
				total_messages_removed: 10,
				total_tokens_saved: 20_000,
				input_tokens: 1_200,
				output_tokens: 800,
				reasoning_tokens: 200,
				cost: 0.0123,
				api_time_ms: 4_000,
			}),
			cache_markers_system: 0,
			cache_markers_tool: 0,
			cache_markers_content: 0,
			cache_non_cached_tokens: 0,
			keepalive: None,
			agents_stats: Some(json!({
				"total": 5,
				"running": 0,
				"done": 1,
				"failed": 0,
				"unattached": 2,
				"cancelled": 1,
				"unpriced": 1,
				"tokens_input": 10,
				"tokens_output": 2,
				"tokens_cached": 0,
				"total_cost": 0.25
			})),
			supervisor_accounting: Default::default(),
			plugins: vec![crate::session::chat::session::commands::PluginRows {
				plugin: "besydr".to_string(),
				rows: vec![crate::plugins::protocol::Row {
					label: "lessons".to_string(),
					value: "3".to_string(),
				}],
			}],
		}),
		"model-set" => display_model(&CommandOutput::Model {
			old_model: None,
			new_model: "openai:gpt-4o".to_string(),
			changed: true,
			saved: Some(true),
			save_error: None,
		}),
		"model-unchanged" => display_model(&CommandOutput::Model {
			old_model: None,
			new_model: "openai:gpt-4o".to_string(),
			changed: false,
			saved: None,
			save_error: None,
		}),
		"effort-set" => display_effort(&CommandOutput::Effort {
			old_effort: None,
			new_effort: "high".to_string(),
			changed: true,
			saved: Some(false),
			save_error: Some("config is read-only".to_string()),
		}),
		"effort-unchanged" => display_effort(&CommandOutput::Effort {
			old_effort: None,
			new_effort: "high".to_string(),
			changed: false,
			saved: None,
			save_error: None,
		}),
		"role-set" => display_role(&CommandOutput::Role {
			old_role: None,
			new_role: "developer".to_string(),
			current_role: None,
			available_roles: None,
			changed: true,
			saved: Some(false),
			save_error: Some("config is read-only".to_string()),
		}),
		"role-current" => display_role(&CommandOutput::Role {
			old_role: None,
			new_role: "developer".to_string(),
			current_role: Some("developer".to_string()),
			available_roles: None,
			changed: false,
			saved: None,
			save_error: None,
		}),
		"role-none" => display_role(&CommandOutput::Role {
			old_role: None,
			new_role: "developer".to_string(),
			current_role: None,
			available_roles: None,
			changed: false,
			saved: None,
			save_error: None,
		}),
		"change-other" => {
			display_model(&CommandOutput::Help { commands: Vec::new() });
			display_effort(&CommandOutput::Help { commands: Vec::new() });
			display_role(&CommandOutput::Help { commands: Vec::new() });
		}
		"plan-active" => display_plan(&CommandOutput::Plan {
			has_plan: true,
			plan: None,
			display: None,
			knowledge: Vec::new(),
		}),
		"plan-knowledge" => display_plan(&CommandOutput::Plan {
			has_plan: false,
			plan: None,
			display: None,
			knowledge: vec!["first entry\nsecond line".to_string()],
		}),
		"plan-other" => display_plan(&CommandOutput::Help { commands: Vec::new() }),
		"image-attached" => display_image(&CommandOutput::Image {
			image_attached: true,
			path: None,
			error: None,
		}),
		"video-attached" => display_video(&CommandOutput::Video {
			video_attached: true,
			path: None,
			error: None,
		}),
		"attachment-other" => {
			display_image(&CommandOutput::Help { commands: Vec::new() });
			display_video(&CommandOutput::Help { commands: Vec::new() });
		}
		"prompt-list-missing" => display_prompt(&CommandOutput::Prompt {
			data: json!({"action": "list"}),
		}),
		"prompt-applied" => display_prompt(&CommandOutput::Prompt {
			data: json!({"action": "execute", "success": true}),
		}),
		"prompt-error" => display_prompt(&CommandOutput::Prompt {
			data: json!({
				"action": "execute",
				"success": false,
				"error": "no such template",
				"available_prompts": []
			}),
		}),
		"prompt-error-missing" => display_prompt(&CommandOutput::Prompt {
			data: json!({"action": "execute", "success": false}),
		}),
		// A failure that can list the prompts but carries no error string.
		"prompt-failed-list-without-error" => display_prompt(&CommandOutput::Prompt {
			data: json!({
				"action": "execute",
				"success": false,
				"available_prompts": ["estimate", "review"]
			}),
		}),
		"prompt-bogus" => display_prompt(&CommandOutput::Prompt {
			data: json!({"action": "bogus"}),
		}),
		"prompt-empty" => display_prompt(&CommandOutput::Prompt { data: json!({}) }),
		"done-other" => display_done(&CommandOutput::Help { commands: Vec::new() }),
		"run-list-missing" => display_run(
			&CommandOutput::Run {
				command_executed: "list".to_string(),
				data: json!({"action": "list"}),
			},
			&test_config(),
			"assistant",
		),
		"run-error" => display_run(
			&CommandOutput::Run {
				command_executed: "bogus".to_string(),
				data: json!({
					"action": "execute",
					"success": false,
					"error": "unknown command",
					"available_commands": []
				}),
			},
			&test_config(),
			"assistant",
		),
		"run-success-missing" => display_run(
			&CommandOutput::Run {
				command_executed: "estimate".to_string(),
				data: json!({"action": "execute", "success": true}),
			},
			&test_config(),
			"assistant",
		),
		"run-bogus" => display_run(
			&CommandOutput::Run {
				command_executed: "bogus".to_string(),
				data: json!({"action": "bogus"}),
			},
			&test_config(),
			"assistant",
		),
		"run-empty" => display_run(
			&CommandOutput::Run {
				command_executed: "list".to_string(),
				data: json!({}),
			},
			&test_config(),
			"assistant",
		),
		"mcp-other" => display_mcp(&CommandOutput::Help { commands: Vec::new() }),
		"mcp-list-nonarray" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "list".to_string(),
			data: json!({"subcommand": "list", "servers": {"github": "not-an-array"}}),
		}),
		"mcp-info-tools" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "info".to_string(),
			data: json!({
				"subcommand": "info",
				"tools": {
					"github": [
						{"name": "issues", "description": "list issues"},
						{"description": "a tool without a name"}
					]
				}
			}),
		}),
		"mcp-info-nonarray" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "info".to_string(),
			data: json!({"subcommand": "info", "tools": {"github": "not-an-array"}}),
		}),
		"mcp-full-message" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "full".to_string(),
			data: json!({"subcommand": "full", "message": "MCP disabled for this role"}),
		}),
		"mcp-full-empty" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "full".to_string(),
			data: json!({"subcommand": "full", "tools": {}}),
		}),
		"mcp-full-params" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "full".to_string(),
			data: json!({
				"subcommand": "full",
				"tools": {
					"github": [
						{"name": "issues", "parameters": {"type": "object", "properties": {}}},
						{"name": "pulls", "parameters": {"type": "string"}}
					]
				}
			}),
		}),
		"mcp-full-nonarray" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "full".to_string(),
			data: json!({"subcommand": "full", "tools": {"github": "not-an-array"}}),
		}),
		"mcp-full-notools" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "full".to_string(),
			data: json!({"subcommand": "full"}),
		}),
		"mcp-health-empty" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "health".to_string(),
			data: json!({"subcommand": "health", "monitor_running": true, "servers": []}),
		}),
		"mcp-validate-invalid" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "validate".to_string(),
			data: json!({
				"subcommand": "validate",
				"tools": [{"name": "broken", "valid": false}],
				"all_valid": false
			}),
		}),
		"report-rows" => display_report(
			&CommandOutput::Report {
				entries: vec![
					json!({
						"user_request": "two  spaces\nand a newline",
						"lines": 12,
						"read_share": 0.5,
						"rubber_stamp": true
					}),
					json!({"user_request": "lines nobody read", "lines": 5}),
				],
				totals: json!({"timing": {}}),
			},
			&test_config(),
		),
		"report-other" => display_report(&CommandOutput::Help { commands: Vec::new() }, &test_config()),
		"list-other" => display_list(&CommandOutput::Help { commands: Vec::new() }, &test_config()),
		"schedule-other" => display_schedule(&CommandOutput::Help { commands: Vec::new() }),
		"skill-bogus" => display_skill(&CommandOutput::Skill {
			data: json!({"subcommand": "bogus"}),
		}),
		"skill-other" => display_skill(&CommandOutput::Help { commands: Vec::new() }),
		"skill-list" => display_skill(&CommandOutput::Skill {
			data: json!({
				"subcommand": "list",
				"total": 1,
				"active_count": 0,
				"page": 1,
				"total_pages": 1,
				"skills": [{
					"name": "other-namespace",
					"description": "loaded as instructions only",
					"active": false,
					"namespace": "acme"
				}]
			}),
		}),
		"usage-other" => display_usage(&CommandOutput::Help { commands: Vec::new() }),
		"login-other" => display_login(&CommandOutput::Help { commands: Vec::new() }),
		"share-other" => display_share(&CommandOutput::Help { commands: Vec::new() }),
		// ── /done ──────────────────────────────────────────────────────
		"done-all" => display_done(&CommandOutput::Done {
			done: true,
			memorized: Some(true),
			summarized: Some(true),
			saved: Some(true),
		}),
		"done-none" => display_done(&CommandOutput::Done {
			done: false,
			memorized: None,
			summarized: None,
			saved: None,
		}),
		// ── /run ───────────────────────────────────────────────────────
		"run-list" => display_run(
			&CommandOutput::Run {
				command_executed: "list".to_string(),
				data: json!({"action": "list", "commands": ["estimate", "review"]}),
			},
			&test_config(),
			"assistant",
		),
		"run-list-empty" => display_run(
			&CommandOutput::Run {
				command_executed: "list".to_string(),
				data: json!({"action": "list", "commands": []}),
			},
			&test_config(),
			"assistant",
		),
		// A result with nothing for the markdown printer to style keeps the frame plain.
		"run-success" => display_run(
			&CommandOutput::Run {
				command_executed: "estimate".to_string(),
				data: json!({"action": "execute", "success": true, "result": "All good."}),
			},
			&test_config(),
			"assistant",
		),
		"run-failed-list" => display_run(
			&CommandOutput::Run {
				command_executed: "bogus".to_string(),
				data: json!({
					"action": "execute",
					"success": false,
					"error": "unknown command",
					"available_commands": ["estimate"]
				}),
			},
			&test_config(),
			"assistant",
		),
		// ── /prompt ────────────────────────────────────────────────────
		"prompt-list" => display_prompt(&CommandOutput::Prompt {
			data: json!({"action": "list", "prompts": [
				{"name": "estimate", "description": "estimate a task"},
				{"name": "review", "description": "review a diff"}
			]}),
		}),
		"prompt-list-empty" => display_prompt(&CommandOutput::Prompt {
			data: json!({"action": "list", "prompts": []}),
		}),
		"prompt-applied-name" => display_prompt(&CommandOutput::Prompt {
			data: json!({"action": "execute", "success": true, "prompt_name": "estimate"}),
		}),
		"prompt-failed-list" => display_prompt(&CommandOutput::Prompt {
			data: json!({
				"action": "execute",
				"success": false,
				"error": "no such template",
				"available_prompts": ["estimate", "review"]
			}),
		}),
		// ── /plan ──────────────────────────────────────────────────────
		"plan-full" => display_plan(&CommandOutput::Plan {
			has_plan: true,
			plan: None,
			display: Some("Task 1: build\nTask 2: test".to_string()),
			knowledge: vec![
				"first knowledge entry\nwith a continuation line".to_string(),
				"second entry".to_string(),
			],
		}),
		"plan-empty" => display_plan(&CommandOutput::Plan {
			has_plan: false,
			plan: None,
			display: None,
			knowledge: Vec::new(),
		}),
		// ── /image and /video ──────────────────────────────────────────
		"image-path" => display_image(&CommandOutput::Image {
			image_attached: true,
			path: Some("shot.png".to_string()),
			error: None,
		}),
		"image-error" => display_image(&CommandOutput::Image {
			image_attached: false,
			path: None,
			error: Some("no such file".to_string()),
		}),
		"image-clipboard" => display_image(&CommandOutput::Image {
			image_attached: true,
			path: Some("clipboard".to_string()),
			error: None,
		}),
		"image-usage" => display_image(&CommandOutput::Image {
			image_attached: false,
			path: None,
			error: None,
		}),
		"video-path" => display_video(&CommandOutput::Video {
			video_attached: true,
			path: Some("clip.mp4".to_string()),
			error: None,
		}),
		"video-error" => display_video(&CommandOutput::Video {
			video_attached: false,
			path: None,
			error: Some("unsupported codec".to_string()),
		}),
		"video-usage" => display_video(&CommandOutput::Video {
			video_attached: false,
			path: None,
			error: None,
		}),
		// ── /model, /effort, /role, /loglevel ──────────────────────────
		"model-changed" => display_model(&CommandOutput::Model {
			old_model: Some("ollama:old".to_string()),
			new_model: "ollama:new".to_string(),
			changed: true,
			saved: Some(false),
			save_error: Some("config file is read-only".to_string()),
		}),
		"model-set-unsaved" => display_model(&CommandOutput::Model {
			old_model: None,
			new_model: "ollama:new".to_string(),
			changed: true,
			saved: None,
			save_error: None,
		}),
		"effort-changed" => display_effort(&CommandOutput::Effort {
			old_effort: Some("low".to_string()),
			new_effort: "high".to_string(),
			changed: true,
			saved: Some(false),
			save_error: Some("could not persist".to_string()),
		}),
		"effort-saved" => display_effort(&CommandOutput::Effort {
			old_effort: Some("low".to_string()),
			new_effort: "high".to_string(),
			changed: true,
			saved: Some(true),
			save_error: None,
		}),
		"role-changed" => display_role(&CommandOutput::Role {
			old_role: Some("assistant".to_string()),
			new_role: "task_refiner".to_string(),
			current_role: None,
			available_roles: None,
			changed: true,
			saved: Some(false),
			save_error: Some("could not persist".to_string()),
		}),
		"role-saved" => display_role(&CommandOutput::Role {
			old_role: Some("assistant".to_string()),
			new_role: "task_refiner".to_string(),
			current_role: None,
			available_roles: None,
			changed: true,
			saved: Some(true),
			save_error: None,
		}),
		"role-available" => display_role(&CommandOutput::Role {
			old_role: None,
			new_role: String::new(),
			current_role: Some("assistant".to_string()),
			available_roles: Some(vec!["assistant".to_string(), "reduce".to_string()]),
			changed: false,
			saved: None,
			save_error: None,
		}),
		"loglevel-changed" => display_loglevel(&CommandOutput::Loglevel {
			old_level: Some("info".to_string()),
			new_level: Some("debug".to_string()),
			current_level: None,
			available_levels: vec!["none".to_string(), "info".to_string(), "debug".to_string()],
			changed: true,
		}),
		"loglevel-changed-bare" => display_loglevel(&CommandOutput::Loglevel {
			old_level: None,
			new_level: None,
			current_level: None,
			available_levels: Vec::new(),
			changed: true,
		}),
		"loglevel-current" => display_loglevel(&CommandOutput::Loglevel {
			old_level: None,
			new_level: None,
			current_level: Some("debug".to_string()),
			available_levels: vec!["none".to_string(), "info".to_string(), "debug".to_string()],
			changed: false,
		}),
		"loglevel-none" => display_loglevel(&CommandOutput::Loglevel {
			old_level: None,
			new_level: None,
			current_level: None,
			available_levels: Vec::new(),
			changed: false,
		}),
		// ── /help ──────────────────────────────────────────────────────
		"help-custom" => {
			use crate::session::layers::layer_trait::{InputMode, LayerConfig, OutputMode, OutputRole};

			let mut config = test_config();
			config.commands = Some(vec![LayerConfig {
				name: "estimate".to_string(),
				description: "estimate a task".to_string(),
				command: "task-estimator".to_string(),
				workdir: ".".to_string(),
				input_mode: InputMode::Last,
				output_mode: OutputMode::None,
				output_role: OutputRole::Assistant,
			}]);
			display_help(
				&CommandOutput::Help { commands: Vec::new() },
				&config,
				"no-plugin-session",
			);
		}
		// The default template ships a command of its own; without any the custom
		// section is gone.
		"help-builtin" => {
			let mut config = test_config();
			config.commands = None;
			display_help(
				&CommandOutput::Help { commands: Vec::new() },
				&config,
				"no-plugin-session",
			);
		}
		// ── /usage, /login, /share, /analyze ───────────────────────────
		"usage-signed-in" => display_usage(&CommandOutput::Usage {
			signed_in: true,
			account: Some("dev@example.com".to_string()),
			windows: vec![UsageWindow {
				label: "billing period".to_string(),
				spent_usd: 16.0,
				reserved_usd: Some(0.75),
				allowance_usd: 20.0,
				resets_at: "2026-08-24T00:00:00Z".to_string(),
			}],
			balance_usd: 12.34,
			storage_gb: 1.5,
			storage_quota_gb: 10.0,
			network_used_gb: 120.0,
			network_included_gb: 100.0,
		}),
		"usage-signed-out" => display_usage(&CommandOutput::Usage {
			signed_in: false,
			account: None,
			windows: Vec::new(),
			balance_usd: 0.0,
			storage_gb: 0.0,
			storage_quota_gb: 0.0,
			network_used_gb: 0.0,
			network_included_gb: 0.0,
		}),
		"login-signed-in" => display_login(&CommandOutput::Login {
			already_signed_in: true,
			account: Some("dev@example.com".to_string()),
			verification_url: None,
			user_code: None,
		}),
		"login-verify" => display_login(&CommandOutput::Login {
			already_signed_in: false,
			account: None,
			verification_url: Some("https://octomind.run/verify".to_string()),
			user_code: Some("ABCD-1234".to_string()),
		}),
		"share-remote" => display_share(&CommandOutput::Share {
			id: "sh-1".to_string(),
			url: "https://octomind.run/s/sh-1".to_string(),
		}),
		"share-local" => display_share(&CommandOutput::Share {
			id: "sh-2".to_string(),
			url: "http://localhost:8080/s/sh-2".to_string(),
		}),
		"analyze-url" => display_analyze(&CommandOutput::Analyze {
			url: "http://127.0.0.1:4321/?token=tok".to_string(),
			port: 4321,
			token: "tok".to_string(),
		}),
		// ── /schedule ──────────────────────────────────────────────────
		"schedule-help" => display_schedule(&CommandOutput::Schedule {
			data: json!({"subcommand": "help"}),
		}),
		"schedule-error" => display_schedule(&CommandOutput::Schedule {
			data: json!({"subcommand": "error", "message": "bad when= expression"}),
		}),
		"schedule-list-empty" => display_schedule(&CommandOutput::Schedule {
			data: json!({"subcommand": "list", "is_error": false, "message": "No scheduled entries."}),
		}),
		"schedule-list" => display_schedule(&CommandOutput::Schedule {
			data: json!({"subcommand": "list", "is_error": false, "message": "2 scheduled entries:\n\n[1] 2026-08-19 11:00:00 (in 5m)\n  Message: check build\n[2] 2026-08-19 12:00:00 (in 1h)\n  Message: run tests"}),
		}),
		"schedule-list-failed" => display_schedule(&CommandOutput::Schedule {
			data: json!({"subcommand": "list", "is_error": true, "message": "scheduler unavailable"}),
		}),
		"schedule-add" => display_schedule(&CommandOutput::Schedule {
			data: json!({"subcommand": "add", "is_error": false, "message": "scheduled #3"}),
		}),
		"schedule-generic-error" => display_schedule(&CommandOutput::Schedule {
			data: json!({"subcommand": "remove", "is_error": true, "message": "no such entry"}),
		}),
		// ── /status ────────────────────────────────────────────────────
		"status-error" => display_status(&CommandOutput::Status {
			data: json!({"view": "error", "message": "no such status item"}),
		}),
		"status-overview-idle" => display_status(&CommandOutput::Status {
			data: json!({"view": "overview", "active": 0, "agents": [], "jobs": [], "monitors": []}),
		}),
		"status-monitors" => display_status(&CommandOutput::Status {
			data: json!({"view": "monitors", "active": 1, "monitors": [{
				"id": "mon-1", "description": "watching the build log", "command": "tail -f build.log",
				"workdir": "/tmp", "elapsed_secs": 2, "flush_interval_secs": 5,
				"max_batch_bytes": 4096, "timeout_ms": null
			}]}),
		}),
		"status-agents-empty" => display_status(&CommandOutput::Status {
			data: json!({"view": "agents", "running": [], "finished": [], "detail": null, "total": 0}),
		}),
		"status-agents-millions" => display_status(&CommandOutput::Status {
			data: json!({
				"view": "agents",
				"running": [],
				"finished": [json!({
					"id": "run-0",
					"role": "researcher",
					"status": "done",
					"ago_secs": 600,
					"tokens_input": 3_000_000,
					"tokens_output": 1_000,
					"cost": 1.25
				})],
				"detail": null,
				"total": 1
			}),
		}),
		"status-agents-sparse" => display_status(&CommandOutput::Status {
			data: json!({
				"view": "agents",
				"running": [json!({"id": "r-min", "role": "researcher", "elapsed_secs": 3})],
				"finished": [json!({
					"id": "f-cancel",
					"role": "developer",
					"status": "cancelled",
					"ago_secs": 45
				})],
				"detail": null,
				"total": 2
			}),
		}),
		"status-agent-detail-minimal" => display_status(&CommandOutput::Status {
			data: json!({
				"view": "agents",
				"running": [],
				"finished": [],
				"detail": json!({
					"id": "d-min",
					"role": "developer",
					"status": "running",
					"elapsed_secs": 7
				}),
				"total": 1
			}),
		}),
		// ── /skill ─────────────────────────────────────────────────────
		"skill-list-two" => display_skill(&CommandOutput::Skill {
			data: json!({
				"subcommand": "list",
				"total": 2,
				"active_count": 1,
				"page": 1,
				"total_pages": 2,
				"pattern": "",
				"skills": [
					{
						"name": "code-review",
						"description": "Reviews code with a very long description that should be truncated because it goes far past the eighty character display ceiling for a single line",
						"active": true,
						"capabilities": ["review"],
						"domains": ["rust"],
						"scripts": ["lint.sh"]
					},
					{"name": "bare", "description": "", "active": false}
				]
			}),
		}),
		"skill-list-empty" => display_skill(&CommandOutput::Skill {
			data: json!({"subcommand": "list", "total": 0, "active_count": 0, "skills": []}),
		}),
		"skill-list-filter" => display_skill(&CommandOutput::Skill {
			data: json!({
				"subcommand": "list",
				"total": 40,
				"active_count": 1,
				"page": 2,
				"total_pages": 3,
				"pattern": "cov*",
				"skills": [
					{"name": "coverage", "description": "Measures coverage", "active": true,
					 "scripts": ["activate", "validate"]},
					{"name": "cov-report", "description": "", "active": false}
				]
			}),
		}),
		"skill-use" => display_skill(&CommandOutput::Skill {
			data: json!({"subcommand": "use", "name": "code-review"}),
		}),
		"skill-forget" => display_skill(&CommandOutput::Skill {
			data: json!({"subcommand": "forget", "name": "code-review"}),
		}),
		"skill-error" => display_skill(&CommandOutput::Skill {
			data: json!({"subcommand": "error", "message": "no such skill"}),
		}),
		// ── /report and /list ──────────────────────────────────────────
		"report-cells" => display_report(
			&CommandOutput::Report {
				entries: vec![json!({
					"user_request": "a multi\nline request\twith tabs that is quite long and will be truncated in the table cell",
					"cost": "$0.0421",
					"tool_calls": 7,
					"task_time": "1.2s",
					"ai_time": "800ms",
					"processing_time": "400ms"
				})],
				totals: json!({
					"cost": "$0.0421",
					"tool_calls": 7,
					"task_time": "1.2s",
					"ai_time": "800ms",
					"processing_time": "400ms"
				}),
			},
			&test_config(),
		),
		"report-empty" => display_report(
			&CommandOutput::Report {
				entries: Vec::new(),
				totals: json!({}),
			},
			&test_config(),
		),
		"report-sparse" => display_report(
			&CommandOutput::Report {
				entries: vec![
					json!({"user_request": "sparse row"}),
					json!({"user_request": "only cost", "cost": "$0.10"}),
				],
				totals: json!({"cost": "$0.10"}),
			},
			&test_config(),
		),
		"list-rows" => display_list(
			&CommandOutput::List {
				sessions: vec![
					json!({
						"name": "a-session-with-an-extremely-long-name-that-truncates",
						"created": "2026-08-18 10:00",
						"model": "openrouter:anthropic/claude-sonnet-5",
						"tokens": 123_456,
						"cost": 1.2345,
						"is_current": true
					}),
					json!({"name": "bare", "model": "plain-model", "tokens": 10, "cost": 0.0}),
				],
				total_sessions: 2,
				page: 1,
				total_pages: 1,
				plain_text: None,
			},
			&test_config(),
		),
		"list-empty" => display_list(
			&CommandOutput::List {
				sessions: Vec::new(),
				total_sessions: 0,
				page: 1,
				total_pages: 1,
				plain_text: None,
			},
			&test_config(),
		),
		"list-mid-page" => display_list(
			&CommandOutput::List {
				sessions: vec![json!({
					"name": "mid-page",
					"created": "2026-08-19 11:00",
					"model": "ollama:fake-model",
					"tokens": 500,
					"cost": 0.5,
					"is_current": false
				})],
				total_sessions: 40,
				page: 2,
				total_pages: 3,
				plain_text: None,
			},
			&test_config(),
		),
		"list-plain-text" => display_list(
			&CommandOutput::List {
				sessions: Vec::new(),
				total_sessions: 1,
				page: 1,
				total_pages: 1,
				plain_text: Some("just-a-session-name".to_string()),
			},
			&test_config(),
		),
		// ── /mcp ───────────────────────────────────────────────────────
		"mcp-list" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "list".to_string(),
			data: json!({"subcommand": "list", "servers": {
				"developer": ["shell", "text_edit"],
				"orchestration": ["schedule", "monitor"]
			}}),
		}),
		"mcp-list-empty" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "list".to_string(),
			data: json!({"subcommand": "list", "servers": {}}),
		}),
		"mcp-list-bare" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "list".to_string(),
			data: json!({"subcommand": "list"}),
		}),
		"mcp-info-servers" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "info".to_string(),
			data: json!({
				"subcommand": "info",
				"servers": [
					{"name": "developer", "health": "healthy", "connection_type": "builtin",
					 "tools": [{"name": "shell", "description": "Run a command"}]},
					{"name": "flaky", "health": "dead", "connection_type": "stdio",
					 "restart_count": 3, "consecutive_failures": 2,
					 "tools": [{"name": "probe", "description": "Probe things"}]}
				]
			}),
		}),
		"mcp-info-configured" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "info".to_string(),
			data: json!({
				"subcommand": "info",
				"servers": [
					{"name": "configured", "health": "healthy", "connection_type": "stdio",
					 "tools": ["alpha", "beta"]},
					{"name": "bare", "health": "healthy", "connection_type": "http", "tools": []}
				]
			}),
		}),
		"mcp-info-message" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "info".to_string(),
			data: json!({"subcommand": "info", "servers": [], "message": "No MCP servers configured"}),
		}),
		"mcp-info-empty-tools" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "info".to_string(),
			data: json!({"subcommand": "info", "servers": [], "tools": {}}),
		}),
		"mcp-full-servers" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "full".to_string(),
			data: json!({
				"subcommand": "full",
				"servers": [
					{"name": "developer", "health": "healthy", "connection_type": "builtin",
					 "tools": ["shell", "text_edit"]},
					{"name": "flaky", "health": "dead", "connection_type": "stdio",
					 "restart_count": 2, "consecutive_failures": 1}
				],
				"tools": {"developer": [{
					"name": "shell",
					"description": "Run a command",
					"parameters": {"type": "object", "properties": {"cmd": {"type": "string"}}}
				}]}
			}),
		}),
		"mcp-full-schema" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "full".to_string(),
			data: json!({
				"subcommand": "full",
				"servers": [
					{"name": "cov", "health": "healthy", "connection_type": "builtin",
					 "tools": ["t1", "t2", "t3"]},
					{"name": "empty", "health": "healthy", "connection_type": "builtin", "tools": []}
				],
				"tools": {
					"cov": [
						{"name": "t1", "description": "",
						 "parameters": {"type": "object",
							"properties": {"mode": {"type": "string", "enum": ["fast", "slow"],
								"default": "fast", "description": "How to run"}},
							"required": ["mode"]}},
						{"name": "t2", "description": "Non-object schema",
						 "parameters": {"type": "string"}},
						{"name": "t3", "description": "Plain",
						 "parameters": {"type": "object", "properties": {"n": {"type": "number"}}}}
					],
					"empty": []
				}
			}),
		}),
		"mcp-health-servers" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "health".to_string(),
			data: json!({
				"subcommand": "health",
				"monitor_running": true,
				"servers": [
					{"name": "developer", "health": "healthy", "last_checked_secs_ago": 12},
					{"name": "flaky", "health": "dead", "restart_count": 3, "consecutive_failures": 2}
				]
			}),
		}),
		"mcp-health-bare" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "health".to_string(),
			data: json!({
				"subcommand": "health",
				"monitor_running": true,
				"servers": [{"name": "z", "health": "running", "last_checked_secs_ago": null}]
			}),
		}),
		"mcp-health-message" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "health".to_string(),
			data: json!({"subcommand": "health", "message": "MCP disabled for this role"}),
		}),
		"mcp-health-error" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "health".to_string(),
			data: json!({"subcommand": "health", "monitor_running": false, "error": "monitor not reachable"}),
		}),
		"mcp-health-stopped" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "health".to_string(),
			data: json!({"subcommand": "health", "monitor_running": false}),
		}),
		"mcp-dump" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "dump".to_string(),
			data: json!({"subcommand": "dump", "tools": [
				{"name": "shell", "description": "Run a command",
				 "parameters": {"type": "object", "properties": {"cmd": {"type": "string"}}}}
			]}),
		}),
		"mcp-dump-empty" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "dump".to_string(),
			data: json!({"subcommand": "dump", "tools": []}),
		}),
		"mcp-dump-missing" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "dump".to_string(),
			data: json!({"subcommand": "dump"}),
		}),
		"mcp-validate-mixed" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "validate".to_string(),
			data: json!({
				"subcommand": "validate",
				"all_valid": false,
				"tools": [
					{"name": "good_tool", "valid": true},
					{"name": "bad_tool", "valid": false, "issues": ["missing description"]}
				]
			}),
		}),
		"mcp-validate-valid" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "validate".to_string(),
			data: json!({"subcommand": "validate", "all_valid": true, "tools": [{"name": "good_tool", "valid": true}]}),
		}),
		"mcp-validate-empty" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "validate".to_string(),
			data: json!({"subcommand": "validate", "all_valid": true, "tools": []}),
		}),
		"mcp-invalid" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "bogus".to_string(),
			data: json!({"subcommand": "invalid"}),
		}),
		"mcp-unknown" => display_mcp(&CommandOutput::Mcp {
			mcp_command: "other".to_string(),
			data: json!({"subcommand": "??", "message": "unknown mcp subcommand"}),
		}),
		// ── /info ──────────────────────────────────────────────────────
		"info-full" => {
			let mut info = crate::session::SessionInfo::default();
			info.supervisor_accounting.kinds.insert(
				crate::session::accounting::CallKind::Gate,
				crate::session::accounting::Usage {
					calls: 2,
					input_tokens: 50,
					output_tokens: 10,
					reasoning_tokens: 5,
					api_time_ms: 100,
					blocking_wall_time_ms: 250,
					cost: 0.02,
					..Default::default()
				},
			);
			info.supervisor_accounting.seams.insert(
				crate::session::accounting::Seam::Gate,
				crate::session::accounting::Usage {
					calls: 1,
					background_wall_time_ms: 100,
					..Default::default()
				},
			);
			info.supervisor_accounting.turn_time = crate::session::accounting::TurnTime {
				completed: 3,
				total_time_ms: 240_000,
				main_api_time_ms: 180_000,
				blocking_supervisor_time_ms: 20_000,
			};
			display_info(&CommandOutput::Info {
				session_name: "info-full-render".to_string(),
				model: "ollama:fake-model".to_string(),
				role: "assistant".to_string(),
				tokens_input: 120_000,
				tokens_output: 8_500,
				tokens_used: 224_000,
				tokens_cached: 90_000,
				tokens_cache_write: 4_000,
				tokens_reasoning: 1_500,
				total_cost: 1.2345,
				main_cost: Some(1.2345),
				usage_windows: Default::default(),
				cache_savings: 0.42,
				tokens_per_second: 55.5,
				timing: crate::session::chat::session::commands::InfoTiming {
					model_time_ms: 180_000,
					turn_model_time_ms: 180_000,
					split_turns: 3,
					split_time_ms: 240_000,
					supervisor_blocking_time_ms: 20_000,
					tools_runtime_time_ms: 40_000,
					requests: 12,
					avg_request_time_ms: 15_000,
					completed_turns: 3,
					total_turn_time_ms: 240_000,
					avg_turn_time_ms: 80_000,
					last_turn_time_ms: 65_000,
				},
				avg_tokens_per_compression: 4_500.0,
				avg_tokens_per_tool: 800.0,
				avg_tokens_per_response: 1_200.0,
				avg_input_tokens: 20_000.0,
				compression_stats: None,
				cache_markers_system: 1,
				cache_markers_tool: 2,
				cache_markers_content: 2,
				cache_non_cached_tokens: 12_000,
				keepalive: Some(crate::session::cache_keepalive::KeepaliveReport {
					pings_sent: 3,
					ping_cost: 0.0027,
					last_budget: crate::session::cache_keepalive::BudgetDecision {
						kind: crate::session::cache_keepalive::WaitKind::Reply,
						pings: 4,
						bound: 24,
						basis: crate::session::cache_keepalive::BudgetBasis::Learned,
					},
				}),
				agents_stats: None,
				supervisor_accounting: crate::session::accounting::report::SupervisorReport::for_session(&info),
				plugins: Vec::new(),
			});
		}
		"info-minimal" => display_info(&CommandOutput::Info {
			session_name: "info-minimal-render".to_string(),
			model: "m".to_string(),
			role: "assistant".to_string(),
			tokens_input: 0,
			tokens_output: 0,
			tokens_used: 0,
			tokens_cached: 0,
			tokens_cache_write: 0,
			tokens_reasoning: 0,
			total_cost: 0.0,
			main_cost: Some(0.0),
			usage_windows: Default::default(),
			cache_savings: 0.0,
			tokens_per_second: 0.0,
			timing: Default::default(),
			avg_tokens_per_compression: 0.0,
			avg_tokens_per_tool: 0.0,
			avg_tokens_per_response: 0.0,
			avg_input_tokens: 0.0,
			compression_stats: None,
			cache_markers_system: 0,
			cache_markers_tool: 0,
			cache_markers_content: 0,
			cache_non_cached_tokens: 0,
			keepalive: None,
			agents_stats: None,
			supervisor_accounting: Default::default(),
			plugins: Vec::new(),
		}),
		"info-partial" => display_info(&CommandOutput::Info {
			session_name: "info-partial-render".to_string(),
			model: "ollama:fake-model".to_string(),
			role: "assistant".to_string(),
			tokens_input: 10,
			tokens_output: 5,
			tokens_used: 15,
			tokens_cached: 0,
			tokens_cache_write: 0,
			tokens_reasoning: 0,
			total_cost: 0.01,
			main_cost: Some(0.01),
			usage_windows: Default::default(),
			cache_savings: 0.0,
			tokens_per_second: 0.0,
			timing: Default::default(),
			avg_tokens_per_compression: 0.0,
			avg_tokens_per_tool: 0.0,
			avg_tokens_per_response: 0.0,
			avg_input_tokens: 0.0,
			compression_stats: Some(crate::session::CompressionStats::default()),
			cache_markers_system: 0,
			cache_markers_tool: 0,
			cache_markers_content: 0,
			cache_non_cached_tokens: 0,
			keepalive: None,
			agents_stats: Some(json!({
				"total": 1, "running": 0, "done": 1, "failed": 0,
				"tokens_input": 10, "tokens_output": 2, "tokens_cached": 0, "total_cost": 0.01
			})),
			supervisor_accounting: Default::default(),
			plugins: Vec::new(),
		}),
		// A plugin that registered commands for the session lists them under a
		// section of their own; the session ends when the case is rendered.
		"help-plugin" => {
			use crate::plugins::protocol::event;
			use crate::plugins::test_support::{connect_stub, StubPlugin};

			let session_id = "help-plugin-session";
			// `StubPlugin::new` gives the stub a plugin name of its own, which the
			// module doc of `test_support` asks for.
			let stub = StubPlugin::new(&[event::COMMAND]).init_field(
				"commands",
				json!([
					{"name": "estimate-cost", "hint": "<task>", "description": "estimate a task"},
					{"name": "review", "hint": "", "description": "review a diff"},
				]),
			);
			// The host answers `initialize` on a runtime of its own; the child
			// renders from a plain test thread.
			tokio::runtime::Builder::new_current_thread()
				.enable_all()
				.build()
				.expect("current-thread runtime")
				.block_on(connect_stub(session_id, "assistant", &std::env::temp_dir(), &stub));
			let mut config = test_config();
			// The template ships a command of its own; without it the count is the
			// built-ins plus the plugin rows.
			config.commands = None;
			display_help(&CommandOutput::Help { commands: Vec::new() }, &config, session_id);
			crate::plugins::end_session(session_id);
		}
		other => panic!("unknown render case: {other}"),
	}
}

fn test_config() -> crate::config::Config {
	let mut config: crate::config::Config =
		toml::from_str(include_str!("../../../../../config-templates/default.toml"))
			.expect("parse default config template");
	config.build_role_map();
	config
}

#[test]
fn test_effort_levels_start_with_none() {
	// `/effort` accepts `none`; the levels it prints have to say so.
	assert!(effort_levels().starts_with("none"));
}

#[test]
fn test_fmt_tokens_scales() {
	assert_eq!(fmt_tokens(850), "850");
	assert_eq!(fmt_tokens(12_400), "12.4k");
	assert_eq!(fmt_tokens(999_949), "999.9k");
	assert_eq!(fmt_tokens(999_950), "1.0M");
	assert_eq!(fmt_tokens(999_999), "1.0M");
	assert_eq!(fmt_tokens(3_000_000), "3.0M");
}

#[test]
fn test_mcp_health_display_known_and_unknown() {
	for health in ["healthy", "dead", "degraded", "unknown", "bogus"] {
		assert!(!mcp_health_display(health).is_empty());
	}
}

#[test]
fn test_bar_handles_zero_and_over_limit() {
	// Zero limit must not divide by zero; over-limit must not over-index
	assert!(!money_bar(1.0, 0.0).is_empty());
	assert!(!money_bar(15.0, 10.0).is_empty());
	assert!(!gb_bar(0.0, 100.0).is_empty());
	assert!(!gb_bar(120.0, 100.0).is_empty());
}

#[test]
fn test_render_done_all_flags() {
	let frames = render(&["done-all", "done-none"]);

	// Every layer the command ran is named, then the reset note closes the block.
	let all = frame(&frames, "done-all");
	assert!(all.contains("╭ /done"), "{all}");
	assert!(row(all, "memorized").contains("insights persisted"), "{all}");
	assert!(row(all, "summarized").contains("session compressed"), "{all}");
	assert!(row(all, "saved").contains("session written to disk"), "{all}");
	assert!(all.contains("Layered processing reset for next task."), "{all}");
	assert!(all.contains("╰ ✓ /done · task finalized"), "{all}");

	// Nothing was finalized: no block at all.
	assert_silent(&frames, "done-none");
}

#[test]
fn test_render_run_list_and_execute() {
	let frames = render(&["run-list", "run-list-empty", "run-success", "run-failed-list"]);

	let list = frame(&frames, "run-list");
	assert!(list.contains("╭ /run"), "{list}");
	assert!(list.contains("│ commands"), "{list}");
	assert_eq!(row(list, "/run estimate"), "│   /run estimate", "{list}");
	assert_eq!(row(list, "/run review"), "│   /run review", "{list}");
	assert!(list.contains("Usage: /run <command_name>"), "{list}");
	assert!(list.contains("╰ ✓ /run · 2 command(s)"), "{list}");

	let empty = frame(&frames, "run-list-empty");
	assert!(empty.contains("No command layers configured."), "{empty}");
	assert!(
		empty.contains("Define in the global [[commands]] section of your config."),
		"{empty}"
	);
	assert!(empty.contains("╰ ✓ /run · empty"), "{empty}");

	// A run that succeeded prints its result as an answer, not as a block.
	let success = frame(&frames, "run-success");
	assert!(success.contains("All good."), "{success}");
	assert!(!success.contains("╭ /run"), "a result is not a block: {success}");

	let failed = frame(&frames, "run-failed-list");
	assert!(failed.contains("│ available"), "{failed}");
	assert_eq!(row(failed, "estimate"), "│   estimate", "{failed}");
	assert!(failed.contains("╰ ✗ /run · unknown command"), "{failed}");
}

#[test]
fn test_render_mcp_health_variants() {
	let frames = render(&["mcp-health-servers", "mcp-health-message", "mcp-health-error"]);

	let servers = frame(&frames, "mcp-health-servers");
	assert!(servers.contains("╭ /mcp health"), "{servers}");
	assert!(row(servers, "monitor").contains("running"), "{servers}");
	assert!(servers.contains("│ servers"), "{servers}");
	assert!(row(servers, "developer").contains("healthy"), "{servers}");
	assert!(row(servers, "developer").contains("checked 12s ago"), "{servers}");
	// A dead server carries its restart counters.
	let dead = row(servers, "flaky");
	assert!(dead.contains("✗ dead"), "{servers}");
	assert!(dead.contains("restarts: 3"), "{servers}");
	assert!(dead.contains("failures: 2"), "{servers}");
	assert!(servers.contains("╰ ✓ /mcp health · 2 server(s)"), "{servers}");

	// A message instead of servers closes the block without a count.
	let message = frame(&frames, "mcp-health-message");
	assert!(message.contains("MCP disabled for this role"), "{message}");
	assert!(
		message.lines().any(|line| line.trim_end() == "╰ ✓ /mcp health"),
		"{message}"
	);

	// A monitor that cannot be reached closes on its error.
	let error = frame(&frames, "mcp-health-error");
	assert!(row(error, "monitor").contains("stopped"), "{error}");
	assert!(error.contains("╰ ✗ /mcp health · monitor not reachable"), "{error}");
}

#[test]
fn test_render_skill_variants() {
	let frames = render(&[
		"skill-list-two",
		"skill-list-empty",
		"skill-use",
		"skill-forget",
		"skill-error",
	]);

	let list = frame(&frames, "skill-list-two");
	assert!(list.contains("╭ /skill · 2 available · 1 active"), "{list}");
	// An active skill says so in its section header.
	assert!(list.contains("│ code-review · active"), "{list}");
	// A description past the ceiling is cut and marked.
	let description = row(list, "Reviews code with");
	assert!(description.trim_end().ends_with('…'), "{list}");
	assert!(!list.contains("for a single line"), "the tail was cut: {list}");
	assert!(
		list.contains("capabilities: review | domains: rust | scripts: lint.sh"),
		"{list}"
	);
	// A skill without a description or metadata keeps its section only: the rows
	// that belong to it are the indented lines under its header, up to the next
	// section, and there are none.
	let bare_rows = rows_under(list, "bare");
	assert!(bare_rows.is_empty(), "no metadata was reported: {list}");
	// Page one of two offers the next page.
	assert!(list.contains("Page 1/2  /skill 2"), "{list}");
	assert!(list.contains("╰ ✓ /skill · 2 skill(s) · 1 active"), "{list}");

	let empty = frame(&frames, "skill-list-empty");
	assert!(empty.contains("╭ /skill · 0 available · 0 active"), "{empty}");
	assert!(empty.contains("No skills found."), "{empty}");
	assert!(empty.contains("╰ ✓ /skill · empty"), "{empty}");

	let used = frame(&frames, "skill-use");
	assert!(row(used, "enabled").contains("code-review"), "{used}");
	assert!(used.contains("╰ ✓ /skill · code-review"), "{used}");

	let forgotten = frame(&frames, "skill-forget");
	assert!(row(forgotten, "disabled").contains("code-review"), "{forgotten}");
	assert!(forgotten.contains("╰ ✓ /skill · code-review"), "{forgotten}");

	let error = frame(&frames, "skill-error");
	assert!(error.contains("╰ ✗ /skill · no such skill"), "{error}");
}

#[test]
fn test_render_usage_signed_in_and_out() {
	let frames = render(&["usage-signed-in", "usage-signed-out"]);

	let signed_in = frame(&frames, "usage-signed-in");
	assert!(signed_in.contains("╭ /usage"), "{signed_in}");
	assert!(row(signed_in, "account").contains("dev@example.com"), "{signed_in}");
	assert!(signed_in.contains("│ spend"), "{signed_in}");
	// The reserved part of the allowance is shown next to what was spent.
	let window = row(signed_in, "billing period");
	assert!(window.contains("80.0%"), "{signed_in}");
	assert!(window.contains("$16.00 / $20.00"), "{signed_in}");
	assert!(window.contains("+$0.75 reserved"), "{signed_in}");
	assert!(signed_in.contains("│ resources"), "{signed_in}");
	assert!(row(signed_in, "balance").contains("$12.34"), "{signed_in}");
	assert!(row(signed_in, "storage").contains("1.50 / 10 GB"), "{signed_in}");
	// Over the included network: the bar is full.
	assert!(row(signed_in, "network").contains("100.0%"), "{signed_in}");
	assert!(row(signed_in, "network").contains("120.00 / 100 GB"), "{signed_in}");
	// The summary counts what is committed, not what was spent.
	assert!(signed_in.contains("╰ ✓ /usage · 84% of allowance"), "{signed_in}");

	let signed_out = frame(&frames, "usage-signed-out");
	assert!(signed_out.contains("Not signed in to Octomind."), "{signed_out}");
	assert!(
		signed_out.contains("Run `octomind login` to see your allowances."),
		"{signed_out}"
	);
	assert!(signed_out.contains("╰ ✓ /usage · signed out"), "{signed_out}");
}

#[test]
fn test_render_login_share_analyze() {
	let frames = render(&[
		"login-signed-in",
		"login-verify",
		"share-remote",
		"share-local",
		"analyze-url",
	]);

	let signed_in = frame(&frames, "login-signed-in");
	assert!(signed_in.contains("╭ /login · octomind account"), "{signed_in}");
	assert!(row(signed_in, "dev@example.com").contains("account"), "{signed_in}");
	assert!(signed_in.contains("╰ ✓ /login · already signed in"), "{signed_in}");

	let verify = frame(&frames, "login-verify");
	assert!(row(verify, "code").contains("ABCD-1234"), "{verify}");
	assert!(row(verify, "url").contains("https://octomind.run/verify"), "{verify}");
	assert!(
		verify.contains("Confirm the code in your browser to finish signing in."),
		"{verify}"
	);
	assert!(verify.contains("╰ ✓ /login · waiting…"), "{verify}");

	let remote = frame(&frames, "share-remote");
	assert!(row(remote, "url").contains("https://octomind.run/s/sh-1"), "{remote}");
	assert!(row(remote, "id").contains("sh-1"), "{remote}");
	assert!(!remote.contains("Local share"), "a public URL is not local: {remote}");
	assert!(remote.contains("╰ ✓ /share · sh-1"), "{remote}");

	let local = frame(&frames, "share-local");
	assert!(
		local.contains("⚠  Local share — visible only from this machine."),
		"{local}"
	);
	assert!(
		local.contains("Unset OCTOMIND_SHARE_URL (or set to https://octomind.run) to share publicly."),
		"{local}"
	);
	assert!(local.contains("╰ ✓ /share · sh-2"), "{local}");

	let analyze = frame(&frames, "analyze-url");
	assert!(
		row(analyze, "url").contains("http://127.0.0.1:4321/?token=tok"),
		"{analyze}"
	);
	assert!(
		row(analyze, "port").contains("127.0.0.1:4321 (loopback only)"),
		"{analyze}"
	);
	assert!(analyze.contains("╰ ✓ /analyze · :4321"), "{analyze}");
}

#[test]
fn test_render_agents_list_and_detail() {
	let frames = render(&["status-agents-empty", "status-agents-millions"]);

	// Nothing was offloaded: the list says so instead of drawing sections.
	let empty = frame(&frames, "status-agents-empty");
	assert!(empty.contains("╭ /status agents · 0 running · 0 recent"), "{empty}");
	assert!(empty.contains("No agents offloaded in this session."), "{empty}");
	assert!(empty.contains("╰ ✓ /status agents · 0 agents"), "{empty}");

	// A finished run's tokens are scaled, and its age is read from `ago_secs`.
	let millions = frame(&frames, "status-agents-millions");
	assert!(
		millions.contains("╭ /status agents · 0 running · 1 recent"),
		"{millions}"
	);
	assert!(millions.contains("✓ researcher  done · 10m ago"), "{millions}");
	assert!(millions.contains("3.0M in 1.0k out · $1.2500"), "{millions}");
	assert!(millions.contains("╰ ✓ /status agents · 1 total"), "{millions}");
}

#[test]
fn test_render_report_and_list_tables() {
	let frames = render(&["report-cells", "report-empty", "list-rows", "list-empty"]);

	// A request cell is one line, cut to the column and marked when it was cut.
	let report = frame(&frames, "report-cells");
	assert!(report.contains("╭ /report"), "{report}");
	let cell = row(report, "a multi line request");
	assert!(cell.contains('…'), "{report}");
	assert!(!report.contains("table cell"), "the cell is cut: {report}");
	assert!(cell.contains("$0.0421"), "{report}");
	assert!(cell.contains("1.2s"), "{report}");
	assert!(cell.contains("800ms"), "{report}");
	assert!(cell.contains("400ms"), "{report}");
	// Totals that do not carry the keys the footer reads count as zero.
	assert!(report.contains("1 request(s)"), "{report}");
	assert!(report.contains("╰ ✓ /report · 1 request(s) · $0.00000"), "{report}");

	let empty = frame(&frames, "report-empty");
	assert!(empty.contains("No requests recorded yet."), "{empty}");
	assert!(empty.contains("╰ ✓ /report · empty"), "{empty}");

	let list = frame(&frames, "list-rows");
	assert!(list.contains("╭ /list"), "{list}");
	// The current session is marked, and its name is cut to the column.
	let current = row(list, "a-session-with-an-extremely");
	assert!(current.contains('→'), "{list}");
	assert!(current.contains('…'), "{list}");
	// The provider and vendor prefixes are stripped from the model.
	assert!(current.contains("claude-sonnet-5"), "{list}");
	assert!(current.contains("123K"), "{list}");
	assert!(current.contains("$1.23450"), "{list}");
	// A row without a title, created or provider keeps its cells empty.
	let bare = row(list, "bare");
	assert!(bare.contains("plain-model"), "{list}");
	assert!(bare.contains("$0.00000"), "{list}");
	assert!(list.contains("╰ ✓ /list · 2 session(s) · page 1/1"), "{list}");

	let no_sessions = frame(&frames, "list-empty");
	assert!(no_sessions.contains("No sessions found."), "{no_sessions}");
	assert!(no_sessions.contains("╰ ✓ /list · empty"), "{no_sessions}");
}

#[test]
fn test_render_schedule_and_status_arms() {
	let frames = render(&[
		"schedule-help",
		"schedule-error",
		"status-error",
		"status-overview-idle",
	]);

	let help = frame(&frames, "schedule-help");
	assert!(help.contains("╭ /schedule · inject a user message later"), "{help}");
	assert!(help.contains("│ usage"), "{help}");
	assert!(row(help, "/schedule remove <id>").contains("cancel an entry"), "{help}");
	assert!(help.contains("│ keys (add/edit)"), "{help}");
	assert!(help.contains("in 1h30m"), "{help}");
	assert!(help.contains("╰ ✓ /schedule · help"), "{help}");

	let error = frame(&frames, "schedule-error");
	assert!(error.contains("╭ /schedule"), "{error}");
	assert!(error.contains("╰ ✗ /schedule · bad when= expression"), "{error}");

	// A status view that does not exist closes on the message it was given.
	let status = frame(&frames, "status-error");
	assert!(status.contains("╭ /status"), "{status}");
	assert!(status.contains("╰ ✗ /status · no such status item"), "{status}");

	let idle = frame(&frames, "status-overview-idle");
	assert!(idle.contains("╭ /status · 0 active"), "{idle}");
	assert!(
		idle.contains("No active agents, MCP jobs, or command monitors."),
		"{idle}"
	);
	assert!(idle.contains("╰ ✓ /status · 0 active"), "{idle}");
}

#[test]
fn test_render_mcp_list_full_validate_payloads() {
	let frames = render(&[
		"mcp-list",
		"mcp-list-empty",
		"mcp-full-servers",
		"mcp-validate-mixed",
		"mcp-validate-valid",
		"mcp-info-servers",
		"mcp-unknown",
	]);

	let list = frame(&frames, "mcp-list");
	assert!(list.contains("╭ /mcp list"), "{list}");
	assert!(list.contains("│ developer"), "{list}");
	assert_eq!(row(list, "shell"), "│   shell", "{list}");
	assert!(list.contains("│ orchestration"), "{list}");
	assert!(list.contains("╰ ✓ /mcp list · 2 server(s) · 4 tool(s)"), "{list}");

	let empty = frame(&frames, "mcp-list-empty");
	assert!(empty.contains("No tools available."), "{empty}");
	assert!(empty.contains("╰ ✓ /mcp list · empty"), "{empty}");

	let full = frame(&frames, "mcp-full-servers");
	assert!(full.contains("╭ /mcp full"), "{full}");
	assert!(full.contains("│ servers"), "{full}");
	assert!(full.contains("configured: shell, text_edit"), "{full}");
	assert!(full.contains("restarts: 2 · failures: 1"), "{full}");
	assert!(full.contains("│ tools · developer"), "{full}");
	assert!(full.contains("Run a command"), "{full}");
	assert!(full.contains("cmd: string"), "{full}");
	assert!(full.contains("╰ ✓ /mcp full · 2 server(s) · 1 tool(s)"), "{full}");

	let mixed = frame(&frames, "mcp-validate-mixed");
	assert!(mixed.contains("╭ /mcp validate"), "{mixed}");
	assert!(mixed.contains("✓ good_tool"), "{mixed}");
	assert!(mixed.contains("✗ bad_tool"), "{mixed}");
	assert!(mixed.contains("- missing description"), "{mixed}");
	assert!(mixed.contains("╰ ✗ /mcp validate · 1 invalid, 1 valid"), "{mixed}");

	let valid = frame(&frames, "mcp-validate-valid");
	assert!(valid.contains("✓ good_tool"), "{valid}");
	assert!(valid.contains("╰ ✓ /mcp validate · all 1 schema(s) valid"), "{valid}");

	let info = frame(&frames, "mcp-info-servers");
	assert!(info.contains("╭ /mcp info"), "{info}");
	assert!(row(info, "developer").contains("(builtin)"), "{info}");
	assert!(row(info, "flaky").contains("✗ dead"), "{info}");
	// A tool list of objects is not a configured-name list.
	assert!(!info.contains("configured:"), "{info}");
	assert!(info.contains("╰ ✓ /mcp info · 2 server(s) · 0 tool(s)"), "{info}");

	// A subcommand the renderer does not know still gets its message.
	let unknown = frame(&frames, "mcp-unknown");
	assert!(unknown.contains("╭ /mcp"), "{unknown}");
	assert!(unknown.contains("unknown mcp subcommand"), "{unknown}");
	assert!(unknown.lines().any(|line| line.trim_end() == "╰ ✓ /mcp"), "{unknown}");
}

#[test]
fn test_render_plan_variants() {
	let frames = render(&["plan-full", "plan-empty"]);

	let full = frame(&frames, "plan-full");
	assert!(full.contains("╭ /plan"), "{full}");
	assert!(full.contains("│ plan"), "{full}");
	assert!(full.contains("Task 1: build"), "{full}");
	assert!(full.contains("Task 2: test"), "{full}");
	assert!(full.contains("│ knowledge (2 entries)"), "{full}");
	assert!(full.contains("1. first knowledge entry"), "{full}");
	// A continuation line is indented under its entry, not renumbered.
	assert!(full.contains("with a continuation line"), "{full}");
	assert!(full.contains("2. second entry"), "{full}");
	assert!(full.contains("╰ ✓ /plan · active · 2 knowledge"), "{full}");

	let empty = frame(&frames, "plan-empty");
	assert!(empty.contains("No active plan."), "{empty}");
	assert!(empty.contains("╰ ✓ /plan · empty"), "{empty}");
}

#[test]
fn test_render_image_video_variants() {
	let frames = render(&["image-path", "image-error", "video-path", "video-error"]);

	let image = frame(&frames, "image-path");
	assert!(image.contains("╭ /image"), "{image}");
	assert!(row(image, "path").contains("shot.png"), "{image}");
	assert!(
		row(image, "note").contains("will be attached to next message"),
		"{image}"
	);
	assert!(image.contains("╰ ✓ /image · attached"), "{image}");

	let image_error = frame(&frames, "image-error");
	assert!(image_error.contains("╭ /image"), "{image_error}");
	assert!(image_error.contains("╰ ✗ /image · no such file"), "{image_error}");
	assert!(!image_error.contains("note"), "nothing was attached: {image_error}");

	let video = frame(&frames, "video-path");
	assert!(row(video, "path").contains("clip.mp4"), "{video}");
	assert!(video.contains("╰ ✓ /video · attached"), "{video}");

	let video_error = frame(&frames, "video-error");
	assert!(video_error.contains("╰ ✗ /video · unsupported codec"), "{video_error}");
}

#[test]
fn test_render_info_full_and_minimal() {
	let frames = render(&["info-full", "info-minimal"]);

	let full = frame(&frames, "info-full");
	assert!(full.contains("╭ /info"), "{full}");
	assert!(full.contains("│ session · info-full-render"), "{full}");
	assert!(row(full, "model").contains("ollama:fake-model"), "{full}");
	assert!(row(full, "tokens").contains("224K total"), "{full}");
	assert!(
		row(full, "breakdown").contains("120K in · 8.5K out · 90K cache rd · 4K cache wr · 1.5K reasoning"),
		"{full}"
	);
	assert!(row(full, "cost").contains("$1.23450 total · $1.23450 main"), "{full}");
	// The model time was measured, so the throughput row names it.
	assert!(row(full, "throughput").contains("55.5 tok/s · 3m model time"), "{full}");
	// One row per period, even before anything was used in it.
	assert!(full.contains("│ recent usage"), "{full}");
	assert!(row(full, "last 24h").contains("$0.00000 total"), "{full}");
	// Timing rows exist only because the session measured them.
	assert!(full.contains("│ timing"), "{full}");
	assert!(row(full, "requests").contains("12 · 15s avg"), "{full}");
	assert!(row(full, "turns").contains("3 completed · 4m active"), "{full}");
	assert!(row(full, "avg turn").contains("1m 20s · 1m 5s last"), "{full}");
	assert!(row(full, "main API").contains("3m"), "{full}");
	assert!(
		row(full, "supervisor").contains("20s blocking · 8% of turn time"),
		"{full}"
	);
	assert!(row(full, "tools + runtime").contains("40s"), "{full}");
	assert!(full.contains("│ averages"), "{full}");
	assert!(row(full, "saved / compression").contains("4.5K tok"), "{full}");
	assert!(full.contains("│ cache"), "{full}");
	assert_eq!(field(row(full, "system markers"), "system markers"), "1", "{full}");
	assert!(
		row(full, "keepalive").contains("3 ping(s) · $0.00270 · last budget 4/24 (Learned, Reply wait)"),
		"{full}"
	);
	assert!(full.contains("│ supervisor · this session"), "{full}");
	assert!(full.contains("╰ ✓ /info · info-full-render"), "{full}");

	let minimal = frame(&frames, "info-minimal");
	assert!(minimal.contains("│ session · info-minimal-render"), "{minimal}");
	assert!(row(minimal, "tokens").contains("0 total"), "{minimal}");
	// Nothing was measured, so no timing, averages, compression, agents or supervisor.
	assert!(!minimal.contains("│ timing"), "{minimal}");
	assert!(!minimal.contains("│ averages"), "{minimal}");
	assert!(!minimal.contains("│ compression"), "{minimal}");
	assert!(!minimal.contains("│ agents"), "{minimal}");
	assert!(!minimal.contains("│ supervisor"), "{minimal}");
	assert!(!minimal.contains("keepalive"), "{minimal}");
	// The cache section is always drawn.
	assert!(minimal.contains("│ cache"), "{minimal}");
	assert!(minimal.contains("╰ ✓ /info · info-minimal-render"), "{minimal}");
}

#[test]
fn test_render_change_variants_model_effort_role() {
	let frames = render(&[
		"model-changed",
		"model-set-unsaved",
		"effort-changed",
		"effort-saved",
		"role-changed",
		"role-saved",
		"role-available",
	]);

	// A change from a previous value shows both ends and why it was not saved.
	let model = frame(&frames, "model-changed");
	assert!(model.contains("╭ /model"), "{model}");
	assert!(row(model, "from").contains("ollama:old"), "{model}");
	assert!(row(model, "to").contains("ollama:new"), "{model}");
	assert!(row(model, "warning").contains("config file is read-only"), "{model}");
	assert!(!model.contains("note"), "nothing was saved to the session: {model}");
	assert!(model.contains("╰ ✓ /model · ollama:old → ollama:new"), "{model}");

	// A first set whose save result was never reported says nothing about it.
	let unsaved = frame(&frames, "model-set-unsaved");
	assert!(row(unsaved, "set to").contains("ollama:new"), "{unsaved}");
	assert!(!unsaved.contains("note"), "{unsaved}");
	assert!(!unsaved.contains("warning"), "{unsaved}");
	assert!(unsaved.contains("╰ ✓ /model · ollama:new"), "{unsaved}");

	for case in ["effort-saved", "role-saved"] {
		let saved = frame(&frames, case);
		assert!(
			row(saved, "note").contains("saved to session; config unchanged"),
			"{saved}"
		);
		assert!(!saved.contains("runtime only"), "{saved}");
	}

	let effort = frame(&frames, "effort-changed");
	assert!(row(effort, "from").contains("low"), "{effort}");
	assert!(row(effort, "to").contains("high"), "{effort}");
	assert!(row(effort, "note").contains("runtime only — not saved"), "{effort}");
	assert!(row(effort, "warning").contains("could not persist"), "{effort}");
	assert!(effort.contains("╰ ✓ /effort · low → high"), "{effort}");

	let role = frame(&frames, "role-changed");
	assert!(row(role, "from").contains("assistant"), "{role}");
	assert!(row(role, "to").contains("task_refiner"), "{role}");
	assert!(row(role, "warning").contains("could not persist"), "{role}");
	assert!(role.contains("╰ ✓ /role · assistant → task_refiner"), "{role}");

	// The current role is marked in the list of the ones that exist.
	let available = frame(&frames, "role-available");
	assert!(row(available, "current").contains("assistant"), "{available}");
	assert!(available.contains("│ available"), "{available}");
	assert!(available.contains("→ assistant"), "{available}");
	assert!(available.contains("  reduce"), "{available}");
	assert!(available.contains("╰ ✓ /role · assistant"), "{available}");
}

#[test]
fn test_render_prompt_arms() {
	let frames = render(&[
		"prompt-list",
		"prompt-list-empty",
		"prompt-applied-name",
		"prompt-failed-list",
	]);

	let list = frame(&frames, "prompt-list");
	assert!(list.contains("╭ /prompt"), "{list}");
	assert!(list.contains("│ templates"), "{list}");
	assert!(row(list, "estimate").contains("estimate a task"), "{list}");
	assert!(row(list, "review").contains("review a diff"), "{list}");
	assert!(list.contains("Usage: /prompt <template_name>"), "{list}");
	assert!(list.contains("╰ ✓ /prompt · 2 template(s)"), "{list}");

	let empty = frame(&frames, "prompt-list-empty");
	assert!(empty.contains("No prompt templates configured."), "{empty}");
	assert!(
		empty.contains("Define in the [[prompts]] section of your config."),
		"{empty}"
	);
	assert!(empty.contains("╰ ✓ /prompt · empty"), "{empty}");

	let applied = frame(&frames, "prompt-applied-name");
	assert!(row(applied, "applied").contains("estimate"), "{applied}");
	assert!(applied.contains("╰ ✓ /prompt · estimate"), "{applied}");

	let failed = frame(&frames, "prompt-failed-list");
	assert!(failed.contains("│ available"), "{failed}");
	assert_eq!(row(failed, "estimate"), "│   estimate", "{failed}");
	assert_eq!(row(failed, "review"), "│   review", "{failed}");
	assert!(failed.contains("╰ ✗ /prompt · no such template"), "{failed}");
}

#[test]
fn test_render_schedule_and_monitor_list_arms() {
	let frames = render(&[
		"schedule-list-empty",
		"schedule-list",
		"schedule-list-failed",
		"schedule-add",
		"status-monitors",
	]);

	// Nothing scheduled: the block explains how to add an entry.
	let empty = frame(&frames, "schedule-list-empty");
	assert!(empty.contains("╭ /schedule · nothing scheduled yet"), "{empty}");
	assert!(
		empty.contains("Schedule a message to be injected as a user message later."),
		"{empty}"
	);
	assert!(empty.contains("│ examples"), "{empty}");
	assert!(empty.contains("│ manage"), "{empty}");
	assert!(empty.contains("╰ ✓ /schedule · 0 scheduled"), "{empty}");

	// Entries are drawn as they came, and the close counts them.
	let list = frame(&frames, "schedule-list");
	assert!(list.contains("2 scheduled entries:"), "{list}");
	assert!(list.contains("[1] 2026-08-19 11:00:00 (in 5m)"), "{list}");
	assert!(list.contains("Message: run tests"), "{list}");
	assert!(list.contains("Manage: /schedule remove <id>"), "{list}");
	assert!(list.contains("╰ ✓ /schedule · 2 scheduled"), "{list}");

	let failed = frame(&frames, "schedule-list-failed");
	assert!(failed.contains("scheduler unavailable"), "{failed}");
	assert!(failed.contains("╰ ✗ /schedule · failed"), "{failed}");

	// Any other subcommand shows its message and closes without a count.
	let add = frame(&frames, "schedule-add");
	assert!(add.contains("scheduled #3"), "{add}");
	assert!(add.lines().any(|line| line.trim_end() == "╰ ✓ /schedule"), "{add}");

	let monitors = frame(&frames, "status-monitors");
	assert!(monitors.contains("╭ /status monitors · 1 active"), "{monitors}");
	assert!(monitors.contains("│ watching the build log · 0m02s"), "{monitors}");
	assert!(row(monitors, "id").contains("mon-1"), "{monitors}");
	assert!(row(monitors, "command").contains("tail -f build.log"), "{monitors}");
	assert!(row(monitors, "workdir").contains("/tmp"), "{monitors}");
	assert!(
		row(monitors, "delivery").contains("every 5s · max 4096 bytes"),
		"{monitors}"
	);
	// Without a timeout the monitor lives as long as the session.
	assert!(row(monitors, "lifetime").contains("persistent"), "{monitors}");
	assert!(monitors.contains("╰ ✓ /status monitors · 1 active"), "{monitors}");
}

#[test]
fn test_render_mcp_info_string_tools_and_empty() {
	let frames = render(&["mcp-info-configured", "mcp-info-message"]);

	let configured = frame(&frames, "mcp-info-configured");
	assert!(configured.contains("╭ /mcp info"), "{configured}");
	assert!(configured.contains("configured: alpha, beta"), "{configured}");
	// A server that was configured without tools draws no configured line: the
	// rows that belong to it are the indented lines under its row, up to the
	// next section, and there are none.
	assert!(row(configured, "bare").contains("(http)"), "{configured}");
	let bare_rows = rows_under(configured, "bare");
	assert!(bare_rows.is_empty(), "no tools were configured: {configured}");
	assert!(
		configured.contains("╰ ✓ /mcp info · 2 server(s) · 0 tool(s)"),
		"{configured}"
	);

	// A message instead of servers closes the block without a count.
	let message = frame(&frames, "mcp-info-message");
	assert!(message.contains("No MCP servers configured"), "{message}");
	assert!(
		message.lines().any(|line| line.trim_end() == "╰ ✓ /mcp info"),
		"{message}"
	);
}

#[test]
fn test_render_mcp_servers_count() {
	let data = json!({
		"servers": [
			{"name": "a", "health": "running", "connection_type": "stdio"},
			{"name": "b", "health": "dead", "connection_type": "http",
			 "restart_count": 2, "consecutive_failures": 1}
		]
	});
	assert_eq!(render_mcp_servers(&data), 2);
	assert_eq!(render_mcp_servers(&json!({"servers": []})), 0);
	assert_eq!(render_mcp_servers(&json!({"subcommand": "info"})), 0);
}

#[test]
fn test_render_mcp_full_schema_edge_cases() {
	let frames = render(&["mcp-full-schema"]);
	let full = frame(&frames, "mcp-full-schema");

	assert!(full.contains("╭ /mcp full"), "{full}");
	assert!(full.contains("configured: t1, t2, t3"), "{full}");
	// A required parameter is starred, with its options and default under it.
	assert!(full.contains("*mode: string"), "{full}");
	assert!(full.contains("How to run"), "{full}");
	assert!(full.contains("options: fast, slow"), "{full}");
	assert!(row(full, "default:").contains("fast"), "{full}");
	// A plain object parameter has no marker, options or default.
	assert!(full.contains(" n: number"), "{full}");
	assert!(full.contains("Legend: * required parameter"), "{full}");
	assert!(full.contains("╰ ✓ /mcp full · 2 server(s) · 3 tool(s)"), "{full}");
}

#[test]
fn test_render_mcp_health_zero_extras() {
	let frames = render(&["mcp-health-bare"]);
	let health = frame(&frames, "mcp-health-bare");

	assert!(health.contains("╭ /mcp health"), "{health}");
	// A server that was never checked and never restarted carries no extras.
	let server = row(health, "z");
	assert!(server.contains("✓ running"), "{health}");
	assert!(!server.contains('·'), "no extras were reported: {health}");
	assert!(health.contains("╰ ✓ /mcp health · 1 server(s)"), "{health}");
}

#[test]
fn test_render_skill_pattern_and_mid_page() {
	let frames = render(&["skill-list-filter"]);
	let list = frame(&frames, "skill-list-filter");

	assert!(
		list.contains("╭ /skill · filter 'cov*' · 40 found · 1 active"),
		"{list}"
	);
	assert!(list.contains("│ coverage · active"), "{list}");
	assert!(list.contains("scripts: activate validate"), "{list}");
	// A middle page offers both neighbours, with the filter kept in the command.
	assert!(list.contains("Page 2/3  /skill cov* 1  /skill cov* 3"), "{list}");
	assert!(list.contains("╰ ✓ /skill · 40 skill(s) · 1 active"), "{list}");
}

#[test]
fn test_render_list_mid_page_nav_and_plain_text() {
	let frames = render(&["list-mid-page", "list-plain-text"]);

	let mid = frame(&frames, "list-mid-page");
	assert!(mid.contains("╭ /list"), "{mid}");
	assert!(row(mid, "mid-page").contains("fake-model"), "{mid}");
	// A middle page offers both neighbours.
	assert!(mid.contains("Page 2/3  /list 1  /list 3"), "{mid}");
	assert!(mid.contains("╰ ✓ /list · 40 session(s) · page 2/3"), "{mid}");

	// The legacy plain text is not drawn: the table replaces it.
	let plain = frame(&frames, "list-plain-text");
	assert!(!plain.contains("just-a-session-name"), "{plain}");
	assert!(plain.contains("No sessions found."), "{plain}");
	assert!(plain.contains("╰ ✓ /list · empty"), "{plain}");
}

#[test]
fn test_render_status_agents_and_minimal_detail() {
	let frames = render(&["status-agents-sparse", "status-agent-detail-minimal"]);

	let sparse = frame(&frames, "status-agents-sparse");
	assert!(sparse.contains("╭ /status agents · 1 running · 1 recent"), "{sparse}");
	// A running row that reported no usage has no token line.
	assert!(sparse.contains("● researcher  0m03s"), "{sparse}");
	assert!(!sparse.contains(" in 0 out"), "no usage was reported: {sparse}");
	// A cancelled run gets its own glyph and its age.
	assert!(sparse.contains("⊘ developer  cancelled · 45s ago"), "{sparse}");
	assert!(sparse.contains("╰ ✓ /status agents · 2 total"), "{sparse}");

	let detail = frame(&frames, "status-agent-detail-minimal");
	assert!(detail.contains("╭ /status agents · d-min"), "{detail}");
	assert!(row(detail, "role").contains("developer"), "{detail}");
	assert!(row(detail, "running · 0m07s").contains("status"), "{detail}");
	// Rows the run did not report are left out; the last one has a placeholder.
	assert!(!detail.contains("model"), "{detail}");
	assert!(!detail.contains("tokens"), "{detail}");
	assert!(!detail.contains("cost"), "{detail}");
	assert!(row(detail, "last").contains("(no activity yet)"), "{detail}");
	assert!(detail.contains("╰ ✓ /status agents · running"), "{detail}");
}

#[test]
fn test_render_loglevel_direct_arms() {
	let frames = render(&[
		"loglevel-changed",
		"loglevel-changed-bare",
		"loglevel-current",
		"loglevel-none",
	]);

	let changed = frame(&frames, "loglevel-changed");
	assert!(changed.contains("╭ /loglevel"), "{changed}");
	assert!(row(changed, "from").contains("info"), "{changed}");
	assert!(row(changed, "to").contains("debug"), "{changed}");
	assert!(row(changed, "note").contains("runtime only — not saved"), "{changed}");
	assert!(changed.contains("╰ ✓ /loglevel · set to debug"), "{changed}");

	// A change without a level closes on the bare fact.
	let bare = frame(&frames, "loglevel-changed-bare");
	assert!(bare.contains("╭ /loglevel"), "{bare}");
	assert!(!bare.contains("note"), "{bare}");
	assert!(bare.contains("╰ ✓ /loglevel · changed"), "{bare}");

	let current = frame(&frames, "loglevel-current");
	assert!(row(current, "current").contains("debug"), "{current}");
	assert!(row(current, "available").contains("none, info, debug"), "{current}");
	assert!(
		current.contains("Usage: /loglevel <level> (e.g., /loglevel debug)"),
		"{current}"
	);
	assert!(current.contains("╰ ✓ /loglevel · debug"), "{current}");

	// Nothing to report at all: the block opens and closes.
	let none = frame(&frames, "loglevel-none");
	assert!(none.contains("╭ /loglevel"), "{none}");
	assert!(none.lines().any(|line| line.trim_end() == "╰ ✓ /loglevel"), "{none}");
}

#[test]
fn test_help_rows_mention_aliases() {
	use crate::session::chat::commands::*;

	let rows = help_builtin_rows();
	assert!(
		rows.iter()
			.any(|(cmd, desc)| *cmd == HELP_COMMAND && desc.contains(HELP_COMMAND_ALT)),
		"help row must mention the {} alias",
		HELP_COMMAND_ALT
	);
	assert!(
		rows.iter()
			.any(|(cmd, desc)| *cmd == EXIT_COMMAND && desc.contains(QUIT_COMMAND)),
		"exit row must mention the {} alias",
		QUIT_COMMAND
	);
}

#[test]
fn test_render_help_with_custom_commands() {
	let frames = render(&["help-custom", "help-builtin"]);
	let builtins = help_builtin_rows().len();

	// The custom command is listed under its own section and counted.
	let custom = frame(&frames, "help-custom");
	assert!(custom.contains("╭ /help"), "{custom}");
	assert!(custom.contains("│ commands"), "{custom}");
	assert!(custom.contains("│ custom"), "{custom}");
	assert!(row(custom, "/run estimate").contains("estimate a task"), "{custom}");
	assert!(
		custom.contains(&format!("╰ ✓ /help · {} commands", builtins + 1)),
		"{custom}"
	);

	// Without custom commands the section is gone and the count drops.
	let builtin = frame(&frames, "help-builtin");
	assert!(!builtin.contains("│ custom"), "{builtin}");
	assert!(
		builtin.contains(&format!("╰ ✓ /help · {} commands", builtins)),
		"{builtin}"
	);
}

#[test]
fn test_render_help_with_plugin_commands() {
	let frames = render(&["help-plugin", "help-builtin"]);
	let builtins = help_builtin_rows().len();
	let plugin = frame(&frames, "help-plugin");

	// The commands a plugin registered for the session get a section of their
	// own, a hint behind the description, and are counted.
	assert!(plugin.contains("│ plugin"), "{plugin}");
	let rows = rows_under(plugin, "plugin");
	assert_eq!(rows.len(), 2, "{plugin}");
	assert_eq!(field(rows[0], "/estimate-cost"), "estimate a task <task>", "{plugin}");
	assert_eq!(field(rows[1], "/review"), "review a diff", "{plugin}");
	// The rows are padded to the longest name of the frame, the plugin's own
	// included, and an empty hint adds nothing behind the description.
	assert_eq!(rows[0], "│   /estimate-cost  estimate a task <task>", "{plugin}");
	assert_eq!(rows[1], "│   /review         review a diff", "{plugin}");
	assert!(
		plugin.contains(&format!("╰ ✓ /help · {} commands", builtins + 2)),
		"{plugin}"
	);

	// The other case's session has no plugin, so no plugin section is drawn.
	let builtin = frame(&frames, "help-builtin");
	assert!(!builtin.contains("│ plugin"), "{builtin}");
}

#[test]
fn test_render_report_sparse_rows() {
	let frames = render(&["report-sparse"]);
	let report = frame(&frames, "report-sparse");

	assert!(report.contains("╭ /report"), "{report}");
	// A row that reports nothing but the request falls back to placeholders.
	let sparse = row(report, "sparse row");
	assert!(sparse.contains("$0"), "{report}");
	assert!(sparse.contains("0ms"), "{report}");
	assert!(sparse.contains('–'), "{report}");
	// The second row keeps the cost it reported.
	assert!(row(report, "only cost").contains("$0.10"), "{report}");
	assert!(report.contains("2 request(s)"), "{report}");
	assert!(report.contains("╰ ✓ /report · 2 request(s) · $0.00000"), "{report}");
}

#[test]
fn test_render_info_partial_sections() {
	let frames = render(&["info-partial"]);
	let info = frame(&frames, "info-partial");

	assert!(info.contains("│ session · info-partial-render"), "{info}");
	// A compression record that never ran draws its section and no rows.
	assert!(info.contains("│ compression"), "{info}");
	assert!(!info.contains("runs"), "{info}");
	assert!(!info.contains("tokens saved"), "{info}");
	// The agents it did offload are counted, and only the counts that are not zero.
	assert!(info.contains("│ agents"), "{info}");
	assert!(info.contains("1 total · 1 done"), "{info}");
	assert!(info.contains("10 in · 2 out · 0 cache rd"), "{info}");
	assert!(info.contains("$0.01000"), "{info}");
	// Nothing was measured, so there is no timing section.
	assert!(!info.contains("│ timing"), "{info}");
	assert!(info.contains("╰ ✓ /info · info-partial-render"), "{info}");
}

#[test]
fn test_render_mcp_dump_variants() {
	let frames = render(&["mcp-dump", "mcp-dump-empty", "mcp-dump-missing"]);

	let dump = frame(&frames, "mcp-dump");
	assert!(dump.contains("╭ /mcp dump"), "{dump}");
	assert!(dump.contains("│ 1. shell"), "{dump}");
	assert!(dump.contains("Run a command"), "{dump}");
	assert!(dump.contains("cmd"), "{dump}");
	assert!(dump.contains("╰ ✓ /mcp dump · 1 tool(s)"), "{dump}");

	let empty = frame(&frames, "mcp-dump-empty");
	assert!(empty.contains("No tools available."), "{empty}");
	assert!(empty.contains("╰ ✓ /mcp dump · empty"), "{empty}");

	// No tools key at all closes the block without a line.
	let missing = frame(&frames, "mcp-dump-missing");
	assert!(missing.contains("╭ /mcp dump"), "{missing}");
	assert!(!missing.contains("No tools available."), "{missing}");
	assert!(missing.contains("╰ ✓ /mcp dump · empty"), "{missing}");
}

#[test]
fn test_render_mcp_invalid_validate_empty_and_bare_list() {
	let frames = render(&["mcp-invalid", "mcp-validate-empty", "mcp-list-bare"]);

	let invalid = frame(&frames, "mcp-invalid");
	assert!(invalid.contains("╭ /mcp"), "{invalid}");
	assert!(invalid.contains("Invalid subcommand."), "{invalid}");
	assert!(invalid.contains("│ subcommands"), "{invalid}");
	assert!(
		row(invalid, "dump").contains("Dump raw tool definitions in JSON"),
		"{invalid}"
	);
	assert!(invalid.contains("╰ ✗ /mcp · unknown subcommand"), "{invalid}");

	let validate = frame(&frames, "mcp-validate-empty");
	assert!(validate.contains("No tools available to validate."), "{validate}");
	assert!(validate.contains("╰ ✓ /mcp validate · empty"), "{validate}");

	// A list without a servers key closes without a line.
	let bare = frame(&frames, "mcp-list-bare");
	assert!(bare.contains("╭ /mcp list"), "{bare}");
	assert!(!bare.contains("No tools available."), "{bare}");
	assert!(bare.contains("╰ ✓ /mcp list · empty"), "{bare}");
}

#[test]
fn test_render_mcp_info_empty_tools_map_and_health_stopped() {
	let frames = render(&["mcp-info-empty-tools", "mcp-health-stopped"]);

	let info = frame(&frames, "mcp-info-empty-tools");
	assert!(info.contains("│ tools"), "{info}");
	assert!(info.contains("No tools available."), "{info}");
	assert!(info.contains("╰ ✓ /mcp info · 0 server(s) · 0 tool(s)"), "{info}");

	let health = frame(&frames, "mcp-health-stopped");
	assert!(row(health, "monitor").contains("stopped"), "{health}");
	assert!(
		health.contains("Dead servers will be automatically restarted by the monitor."),
		"{health}"
	);
	assert!(health.contains("╰ ✓ /mcp health · 0 server(s)"), "{health}");
}

#[test]
fn test_render_image_video_usage_and_clipboard() {
	let frames = render(&["image-clipboard", "image-usage", "video-usage"]);

	let clipboard = frame(&frames, "image-clipboard");
	assert!(row(clipboard, "path").contains("clipboard"), "{clipboard}");
	assert!(clipboard.contains("╰ ✓ /image · attached"), "{clipboard}");

	let image = frame(&frames, "image-usage");
	assert!(image.contains("│ usage"), "{image}");
	assert!(image.contains("/image <path_or_url>"), "{image}");
	assert!(image.contains("│ examples"), "{image}");
	assert!(image.contains("/image screenshot.png"), "{image}");
	assert!(
		image.contains("Formats: PNG, JPEG, GIF, WebP — or clipboard"),
		"{image}"
	);
	assert!(image.contains("╰ ✓ /image · usage"), "{image}");

	let video = frame(&frames, "video-usage");
	assert!(video.contains("/video <path_or_url>"), "{video}");
	assert!(
		video.contains("Formats: MP4, MOV, AVI, WebM, MKV, M4V, 3GP — max 100MB"),
		"{video}"
	);
	assert!(video.contains("╰ ✓ /video · usage"), "{video}");
}

#[test]
fn test_gb_bar_zero_limit_is_unlimited() {
	assert!(!gb_bar(1.0, 0.0).is_empty());
}

#[test]
fn test_render_schedule_generic_error_close() {
	let frames = render(&["schedule-generic-error"]);
	let error = frame(&frames, "schedule-generic-error");

	// A subcommand that is not `error` still closes red when it failed.
	assert!(error.contains("╭ /schedule"), "{error}");
	assert!(error.contains("no such entry"), "{error}");
	assert!(error.contains("╰ ✗ /schedule · failed"), "{error}");
}

#[test]
fn supervisor_table_merges_seams_hides_zero_rows_and_only_shows_real_background() {
	use crate::session::accounting::{
		report::{Outcome, SupervisorReport},
		CallKind, Seam, TurnTime, Usage,
	};
	let mut info = crate::session::SessionInfo::default();
	info.supervisor_accounting.kinds.insert(
		CallKind::Condense,
		Usage {
			blocking_wall_time_ms: 1_400,
			outcome: [(Outcome::Condensed, 2), (Outcome::SavedTokens, 5_700)].into(),
			..Default::default()
		},
	);
	let decision = Usage {
		calls: 2,
		input_tokens: 31_900,
		output_tokens: 2_300,
		api_time_ms: 1_300,
		cost: 0.0013,
		blocking_wall_time_ms: 1_300,
		..Default::default()
	};
	info.supervisor_accounting
		.kinds
		.insert(CallKind::Evaluate, decision.clone());
	info.supervisor_accounting.seams.insert(Seam::Condense, decision);
	info.supervisor_accounting
		.kinds
		.insert(CallKind::Resolve, Usage::default());
	info.supervisor_accounting.turn_time = TurnTime {
		completed: 1,
		total_time_ms: 2_000,
		main_api_time_ms: 100,
		blocking_supervisor_time_ms: 1_400,
	};
	info.supervisor_accounting.blocking_wall_time_ms = 1_400;
	let report = SupervisorReport::for_session(&info);
	let table = plain_info_render(&supervisor_table(&report, 120));
	assert!(table.contains("chat"));
	assert!(table.contains("decision"));
	assert!(table.contains("1s 400ms"));
	assert!(table.contains("1s 300ms"));
	assert!(table.contains("2 condensed · saved 5.7K tok"));
	assert!(!table.contains("evaluate"));
	assert!(!table.contains("resolve"));
	assert!(!table.contains("background"));
	assert_eq!(table.lines().filter(|line| line.starts_with("condense")).count(), 1);
	assert_eq!(report.mechanics["condense"]["chat_calls"], 0);
	assert_eq!(report.mechanics["condense"]["decision_calls"], 2);
	let timing_rows = info_timing_rows(&super::super::InfoTiming {
		split_time_ms: report.turn_time.total_time_ms,
		turn_model_time_ms: report.turn_time.main_api_time_ms,
		supervisor_blocking_time_ms: report.turn_time.blocking_supervisor_time_ms,
		tools_runtime_time_ms: 500,
		..Default::default()
	});
	assert_eq!(plain_info_render(&timing_rows[0].1), "100ms");
	assert_eq!(
		plain_info_render(&timing_rows[1].1),
		"1s 400ms blocking · 70% of turn time"
	);
	assert_eq!(plain_info_render(&timing_rows[2].1), "500ms");
	info.supervisor_accounting.kinds.insert(
		CallKind::Distill,
		Usage {
			calls: 1,
			background_wall_time_ms: 500,
			..Default::default()
		},
	);
	info.supervisor_accounting.background_wall_time_ms = Some(500);
	assert!(supervisor_table(&SupervisorReport::for_session(&info), 120).contains("background"));
}

#[test]
fn supervisor_wall_only_and_local_rows_preserve_usage_without_duplicate_outcomes() {
	use crate::session::accounting::{report::SupervisorReport, CallKind, Usage};
	let mut info = crate::session::SessionInfo::default();
	info.supervisor_accounting.kinds.insert(
		CallKind::Condense,
		Usage {
			blocking_wall_time_ms: 1_400,
			..Default::default()
		},
	);
	info.supervisor_accounting.kinds.insert(
		CallKind::Hindsight,
		Usage {
			calls: 2,
			blocking_wall_time_ms: 800,
			..Default::default()
		},
	);
	let table = plain_info_render(&supervisor_table(&SupervisorReport::for_session(&info), 120));
	assert!(table
		.lines()
		.any(|line| line.starts_with("condense") && line.contains("1s 400ms")));
	assert!(!table.contains("no model usage"));
	assert!(table
		.lines()
		.any(|line| line.starts_with("hindsight") && line.contains("local") && line.contains("800ms")));
}

#[test]
fn supervisor_sample_renders_one_session_table_and_one_timing_split() {
	use crate::session::accounting::{
		report::{Outcome, SupervisorReport},
		CallKind, Seam, TurnTime, Usage,
	};
	let mut info = crate::session::SessionInfo::default();
	for (kind, calls, input, output, wall, api, cost) in [
		(CallKind::Gate, 4, 24_000, 1_600, 17_600, 12_000, 0.006),
		(CallKind::Authorize, 1, 8_000, 200, 9_400, 2_400, 0.004),
		(CallKind::Condense, 0, 0, 0, 1_400, 0, 0.0),
		(CallKind::Recall, 1, 6_000, 300, 2_200, 1_000, 0.0003),
		(CallKind::Resolve, 1, 200, 100, 1_300, 1_300, 0.0002),
		(CallKind::Hindsight, 2, 0, 0, 800, 0, 0.0),
	] {
		info.supervisor_accounting.kinds.insert(
			kind,
			Usage {
				calls,
				input_tokens: input,
				output_tokens: output,
				blocking_wall_time_ms: wall,
				api_time_ms: api,
				cost,
				..Default::default()
			},
		);
	}
	for (seam, calls, input, output, api, cost) in [
		(Seam::Gate, 2, 4_400, 400, 2_900, 0.0007),
		(Seam::Authorizer, 8, 37_100, 600, 3_200, 0.0012),
		(Seam::Condense, 2, 31_900, 2_300, 1_300, 0.0013),
		(Seam::Recall, 1, 2_000, 100, 200, 0.0001),
		(Seam::Capabilities, 1, 500, 100, 1_600, 0.0),
	] {
		info.supervisor_accounting.seams.insert(
			seam,
			Usage {
				calls,
				input_tokens: input,
				output_tokens: output,
				api_time_ms: api,
				blocking_wall_time_ms: api,
				cost,
				..Default::default()
			},
		);
	}
	info.supervisor_accounting
		.kinds
		.get_mut(&CallKind::Gate)
		.unwrap()
		.outcome = [(Outcome::Runs, 2), (Outcome::Fail, 1), (Outcome::RefutedGaps, 2)].into();
	info.supervisor_accounting
		.kinds
		.get_mut(&CallKind::Authorize)
		.unwrap()
		.outcome
		.insert(Outcome::SkippedJudge, 7);
	info.supervisor_accounting
		.kinds
		.get_mut(&CallKind::Condense)
		.unwrap()
		.outcome = [(Outcome::Condensed, 2), (Outcome::SavedTokens, 5_700)].into();
	info.supervisor_accounting
		.kinds
		.get_mut(&CallKind::Recall)
		.unwrap()
		.outcome
		.insert(Outcome::Items, 9);
	info.supervisor_accounting.blocking_wall_time_ms = 34_300;
	info.supervisor_accounting.turn_time = TurnTime {
		completed: 1,
		total_time_ms: 130_000,
		main_api_time_ms: 90_000,
		blocking_supervisor_time_ms: 34_300,
	};
	let report = SupervisorReport::for_session(&info);
	assert_eq!(
		(
			report.totals.chat_calls,
			report.totals.decision_calls,
			report.totals.api_ms
		),
		(9, 14, 25_900)
	);
	assert_eq!(
		(report.totals.input_tokens, report.totals.output_tokens),
		(114_100, 5_700)
	);
	let table = plain_info_render(&supervisor_table(&report, 120));
	assert!(!table.contains("evaluate"));
	assert!(!table.contains("background"));
	assert!(table.contains("$0.01380"));
	println!("supervisor · this session");
	println!("{}", table);
}

fn plain_info_render(text: &str) -> String {
	regex::Regex::new(r"\x1b\[[0-9;]*m")
		.expect("ANSI color pattern")
		.replace_all(text, "")
		.into_owned()
}

fn owner_info_timing() -> super::super::InfoTiming {
	super::super::InfoTiming {
		requests: 17,
		avg_request_time_ms: 6_688,
		completed_turns: 1,
		total_turn_time_ms: 135_799,
		avg_turn_time_ms: 135_799,
		last_turn_time_ms: 135_799,
		model_time_ms: 113_700,
		turn_model_time_ms: 113_700,
		split_turns: 1,
		split_time_ms: 135_799,
		supervisor_blocking_time_ms: 21_200,
		tools_runtime_time_ms: 936,
	}
}

/// Change one of octomind's own rows of a report.
fn edit_row(
	report: &mut crate::session::accounting::report::SupervisorReport,
	mechanic: crate::session::accounting::report::Mechanic,
	edit: impl FnOnce(&mut crate::session::accounting::report::MechanicUsage),
) {
	let row = report.mechanics.get_mut(mechanic.name()).expect("sample mechanic");
	let mut usage: crate::session::accounting::report::MechanicUsage =
		serde_json::from_value(row.clone()).expect("sample row");
	edit(&mut usage);
	*row = serde_json::to_value(usage).expect("sample row JSON");
}

fn owner_supervisor_report() -> crate::session::accounting::report::SupervisorReport {
	use crate::session::accounting::report::{Mechanic, MechanicUsage, Outcome, SupervisorReport, Totals};
	let mut report = SupervisorReport::default();
	for (mechanic, chat, decision, wall, api, input, output, cost) in [
		(Mechanic::Gate, 2, 0, 3_500, 3_500, 10_000, 268, 0.0018),
		(Mechanic::Authorize, 1, 16, 9_800, 9_700, 67_000, 1_100, 0.0032),
		(Mechanic::Condense, 0, 5, 2_900, 2_800, 66_000, 4_700, 0.0028),
		(Mechanic::Recall, 1, 1, 1_500, 1_500, 8_001, 371, 0.0004),
		(Mechanic::Resolve, 1, 0, 1_400, 1_400, 239, 80, 0.0001),
		(Mechanic::Hindsight, 1, 0, 994, 0, 0, 0, 0.0),
		(Mechanic::Capabilities, 0, 1, 1_100, 1_100, 527, 67, 0.0),
	] {
		report.mechanics.insert(
			mechanic.name().to_owned(),
			serde_json::to_value(MechanicUsage {
				chat_calls: chat,
				decision_calls: decision,
				wall_blocking_ms: wall,
				api_ms: api,
				input_tokens: input,
				output_tokens: output,
				cost,
				..Default::default()
			})
			.expect("sample row JSON"),
		);
	}
	for (mechanic, outcomes) in [
		(Mechanic::Gate, vec![(Outcome::Runs, 1), (Outcome::Pass, 1)]),
		(
			Mechanic::Authorize,
			vec![
				(Outcome::Checked, 17),
				(Outcome::SkippedJudge, 16),
				(Outcome::Applied, 15),
				(Outcome::Replaced, 15),
			],
		),
		(
			Mechanic::Condense,
			vec![
				(Outcome::Condensed, 5),
				(Outcome::SavedTokens, 19_000),
				(Outcome::Applied, 5),
				(Outcome::Replaced, 5),
			],
		),
		(Mechanic::Recall, vec![(Outcome::Items, 10), (Outcome::Applied, 9)]),
	] {
		edit_row(&mut report, mechanic, |row| {
			row.outcome = outcomes
				.into_iter()
				.map(|(outcome, count)| (outcome.name(), count))
				.collect();
		});
	}
	report.totals = Totals {
		chat_calls: 6,
		decision_calls: 23,
		wall_blocking_ms: 21_200,
		api_ms: 19_900,
		input_tokens: 153_000,
		output_tokens: 6_500,
		cost: 0.0083,
		..Default::default()
	};
	report.turn_time = crate::session::accounting::TurnTime {
		completed: 1,
		total_time_ms: 135_799,
		main_api_time_ms: 113_700,
		blocking_supervisor_time_ms: 21_200,
	};
	report
}

#[test]
fn info_timing_split_uses_shared_durations_and_matched_turn_measurements() {
	let mut timing = owner_info_timing();
	timing.model_time_ms = 999_999;
	let before = serde_json::to_value(&timing).expect("timing JSON");
	let rows = info_timing_rows(&timing);
	assert_eq!(
		rows.iter().map(|(key, _)| *key).collect::<Vec<_>>(),
		[
			"requests",
			"turns",
			"avg turn",
			"main API",
			"supervisor",
			"tools + runtime",
		]
	);
	assert_eq!(plain_info_render(&rows[0].1), "17 · 6s 688ms avg");
	assert_eq!(plain_info_render(&rows[1].1), "1 completed · 2m 15s 799ms active");
	assert_eq!(plain_info_render(&rows[2].1), "2m 15s 799ms · 2m 15s 799ms last");
	assert_eq!(plain_info_render(&rows[3].1), "1m 53s 700ms");
	assert_eq!(plain_info_render(&rows[4].1), "21s 200ms blocking · 16% of turn time");
	assert_eq!(plain_info_render(&rows[5].1), "936ms");
	assert_eq!(serde_json::to_value(&timing).expect("timing JSON"), before);

	timing.split_time_ms = 0;
	timing.split_turns = 0;
	assert_eq!(info_timing_rows(&timing).len(), 3);
	assert!(info_timing_rows(&Default::default()).is_empty());
}

#[test]
fn info_supervisor_owner_sample_fits_widths_preserves_payload_and_styles_values() {
	let report = owner_supervisor_report();
	let before = serde_json::to_value(&report).expect("supervisor JSON");
	for width in [120, 100, 80] {
		let styled = supervisor_table(&report, width);
		let table = plain_info_render(&styled);
		for line in table.lines() {
			assert!(
				line.chars().count() + "│   ".chars().count() <= width,
				"{width} columns: {line}"
			);
		}
		assert_eq!(table.lines().filter(|line| line.starts_with("total")).count(), 1);
		assert_eq!(table.lines().filter(|line| line.starts_with("authorize")).count(), 1);
		assert_eq!(table.lines().next().expect("header").contains("outcome"), width == 120);
		assert!(table.contains("1 run · 1 pass"));
		assert!(table.contains("17 checked · 16 skipped judge"));
		assert!(table.contains("5 condensed · saved 19K tok"));
		assert!(table.contains("10 items · 9 filtered"));
		assert!(table.contains("$0.00830"));
		assert!(!table.contains("decision applied"));
		assert!(!table.contains("chat calls replaced"));
		assert!(!table.contains("1 runs"));
		assert!(!table.contains('-'));
		let total = table
			.lines()
			.position(|line| line.starts_with("total"))
			.expect("total row");
		assert!(table
			.lines()
			.nth(total - 1)
			.expect("total rule")
			.chars()
			.all(|c| c == '─'));
		if width == 80 {
			let mut lines = table.lines();
			let gate = lines.find(|line| line.starts_with("gate")).expect("gate row");
			assert!(!gate.contains("run"));
			assert_eq!(lines.next(), Some("  1 run · 1 pass"));
			assert!(styled.contains(&"  1 run · 1 pass".dimmed().to_string()));
		}
		assert!(styled.contains(&"gate        ".bright_black().to_string()));
		assert!(styled.contains(&"    10K".bright_blue().to_string()));
		assert!(styled.contains(&"268".bright_green().to_string()));
		assert!(styled.contains(&"$0.00180".bright_yellow().to_string()));
	}
	assert_eq!(serde_json::to_value(&report).expect("supervisor JSON"), before);
}

#[test]
fn info_supervisor_background_long_durations_and_outcomes_fit_without_losing_values() {
	use crate::session::accounting::report::{Mechanic, Outcome};
	let mut report = owner_supervisor_report();
	edit_row(&mut report, Mechanic::Gate, |gate| {
		gate.wall_background_ms = 3_661_500;
		gate.outcome = [
			(Outcome::Runs, 1),
			(Outcome::Pass, 2),
			(Outcome::Fail, 3),
			(Outcome::RefutedGaps, 4),
			(Outcome::Unavailable, 5),
			(Outcome::DecisionUnavailable, 6),
		]
		.map(|(outcome, count)| (outcome.name(), count))
		.into();
	});
	for width in [120, 100, 80] {
		let table = plain_info_render(&supervisor_table(&report, width));
		assert!(table.contains("background"));
		assert!(table.contains(&format_duration(3_661_500)));
		assert!(table.contains("6 decision unavailable"));
		assert!(table.contains("1 run · 2 passes · 3 fails"));
		assert!(table.contains('–'));
		for line in table.lines() {
			assert!(
				line.chars().count() + "│   ".chars().count() <= width,
				"{width} columns: {line}"
			);
		}
	}
}

#[test]
fn info_supervisor_outcomes_pluralize_counts_and_keep_mechanic_results() {
	use crate::session::accounting::report::{Mechanic, MechanicUsage, Outcome};
	for (outcome, singular, plural) in [
		(Outcome::Runs, "run", "runs"),
		(Outcome::Pass, "pass", "passes"),
		(Outcome::Fail, "fail", "fails"),
		(Outcome::RefutedGaps, "gap refuted", "gaps refuted"),
		(Outcome::Items, "item", "items"),
		(Outcome::Lessons, "lesson", "lessons"),
		(Outcome::Experiences, "experience", "experiences"),
		(Outcome::PlanCalls, "planner call", "planner calls"),
		(Outcome::Skips, "skip", "skips"),
	] {
		for (count, label) in [(1, singular), (2, plural)] {
			let usage = MechanicUsage {
				outcome: [(outcome.name(), count)].into(),
				..Default::default()
			};
			assert_eq!(
				supervisor_outcome(Some(Mechanic::Gate), &usage),
				format!("{count} {label}")
			);
		}
	}
	for (mechanic, label) in [
		(Mechanic::Skills, "activated"),
		(Mechanic::Capabilities, "activated"),
		(Mechanic::Recall, "filtered"),
		(Mechanic::Compression, "demoted"),
	] {
		let usage = MechanicUsage {
			outcome: [(Outcome::Applied.name(), 1)].into(),
			..Default::default()
		};
		assert_eq!(supervisor_outcome(Some(mechanic), &usage), format!("1 {label}"));
	}
}

#[test]
fn info_restyle_render_samples() {
	let timing = owner_info_timing();
	let report = owner_supervisor_report();
	for width in [120, 80] {
		println!("INFO SAMPLE {width}");
		block_section("timing");
		let rows = info_timing_rows(&timing);
		let kw = key_width(rows.iter().map(|(key, _)| *key));
		for (key, value) in &rows {
			block_row(key, value, kw);
		}
		block_section_with("supervisor", "this session");
		for line in supervisor_table(&report, width).lines() {
			block_row_text(line);
		}
		println!("END INFO SAMPLE");
	}
	println!("INFO SAMPLE zero activity");
	let mut empty_report = crate::session::accounting::report::SupervisorReport::default();
	empty_report.turn_time.completed = 1;
	assert!(supervisor_table(&empty_report, 80).is_empty());
	display_info(&CommandOutput::Info {
		session_name: "zero-supervisor".into(),
		model: "m".into(),
		role: "assistant".into(),
		tokens_input: 0,
		tokens_output: 0,
		tokens_used: 0,
		tokens_cached: 0,
		tokens_cache_write: 0,
		tokens_reasoning: 0,
		total_cost: 0.0,
		main_cost: Some(0.0),
		usage_windows: Default::default(),
		cache_savings: 0.0,
		tokens_per_second: 0.0,
		timing: Default::default(),
		avg_tokens_per_compression: 0.0,
		avg_tokens_per_tool: 0.0,
		avg_tokens_per_response: 0.0,
		avg_input_tokens: 0.0,
		compression_stats: None,
		cache_markers_system: 0,
		cache_markers_tool: 0,
		cache_markers_content: 0,
		cache_non_cached_tokens: 0,
		keepalive: None,
		agents_stats: None,
		supervisor_accounting: empty_report,
		plugins: Vec::new(),
	});
	println!("END INFO SAMPLE");
}
#[test]
fn format_minutes_reads_like_people_say_it() {
	// Under an hour: minutes only. A whole hour drops the minutes. Rounding happens first.
	assert_eq!(format_minutes(0.0), "0m");
	assert_eq!(format_minutes(15.0), "15m");
	assert_eq!(format_minutes(59.4), "59m");
	assert_eq!(format_minutes(59.6), "1h");
	assert_eq!(format_minutes(60.0), "1h");
	assert_eq!(format_minutes(75.0), "1h 15m");
	assert_eq!(format_minutes(120.0), "2h");
	assert_eq!(format_minutes(135.5), "2h 16m");
	// A negative total must not print garbage: the split's integer casts saturate it to zero.
	assert_eq!(format_minutes(-5.0), "0m");
}

#[test]
fn timing_field_readers_default_instead_of_failing() {
	let value = json!({
		"minutes": 12.5,
		"whole": 3,
		"flag": true,
		"off": false,
		"text": "12",
		"null": null
	});
	assert_eq!(number(&value, "minutes"), 12.5);
	assert_eq!(number(&value, "whole"), 3.0);
	// A field of the wrong type is absent, not a parse error.
	assert_eq!(number(&value, "text"), 0.0);
	assert_eq!(number(&value, "null"), 0.0);
	assert_eq!(number(&value, "missing"), 0.0);

	assert!(is_set(&value, "flag"));
	assert!(!is_set(&value, "off"));
	assert!(!is_set(&value, "text"));
	assert!(!is_set(&value, "missing"));

	let timing = json!({"sessions": [{"name": "a"}, {"name": "b"}]});
	assert_eq!(timing_sessions(&timing).len(), 2);
	assert_eq!(timing_sessions(&timing)[0]["name"], "a");
	assert!(timing_sessions(&json!({})).is_empty());
	assert!(timing_sessions(&json!({"sessions": {}})).is_empty());
}

#[test]
fn read_share_and_lines_summary_report_what_was_read() {
	assert_eq!(read_cell(&json!({"lines": 4, "lines_read": 3})), "75%");
	assert_eq!(read_cell(&json!({"lines": 3, "lines_read": 1})), "33%");
	// Out of contract: timing.rs clamps read_share to 1.0, but read_cell does not clamp today.
	assert_eq!(read_cell(&json!({"lines": 2, "lines_read": 4})), "200%");
	// Nothing changed: there is no share to show.
	assert_eq!(read_cell(&json!({"lines": 0, "lines_read": 0})), "–");
	assert_eq!(read_cell(&json!({"lines_read": 5})), "–");

	assert_eq!(lines_summary(120.0, 60.0), "120 lines changed, 50% read");
	assert_eq!(lines_summary(0.0, 0.0), "no code changed");
	assert_eq!(lines_summary(0.0, 40.0), "no code changed");
}

#[test]
fn rubber_stamps_count_only_approved_large_changes() {
	let timing = json!({"sessions": [
		{"turns": [{"rubber_stamp": true}, {"rubber_stamp": false}, {}]},
		{"turns": [{"rubber_stamp": true}]},
		{"no_turns": true},
		{"turns": "not an array"}
	]});
	assert_eq!(rubber_stamps(&timing), 2);
	assert_eq!(rubber_stamps(&json!({})), 0);
	assert_eq!(
		rubber_stamp_flag(2),
		"2 large change(s) approved before even the agent's summary could be read"
	);
}

#[test]
fn time_cells_line_up_with_their_headers() {
	let row = json!({"time_min": 75.0, "code_min": 30.0, "energy_dhe": 3.5, "lines": 120, "lines_read": 60});
	let cells = [" 1h 15m", "    30m", " 3.50", "  120", "   50%"].join("  ");
	assert_eq!(plain_info_render(&time_cells(&row)), cells);
	// A row that recorded nothing still fills every cell.
	let empty = ["     0m", "     0m", " 0.00", "    0", "     –"].join("  ");
	assert_eq!(plain_info_render(&time_cells(&json!({}))), empty);
	let headers = ["  human", "   code", "  DHE", "lines", "  read"].join("  ");
	assert_eq!(time_headers(), headers);
	let dividers = ["───────", "───────", "─────", "─────", "──────"].join("  ");
	assert_eq!(time_dividers(), dividers);
	// Header and divider are the same width, so the columns of every row line up.
	assert_eq!(headers.chars().count(), dividers.chars().count());
}

#[test]
fn status_field_readers_fall_back_to_their_defaults() {
	let row = json!({"role": "developer", "elapsed_secs": 42, "negative": -1, "text": "7"});
	assert_eq!(status_str(&row, "role", "agent"), "developer");
	assert_eq!(status_str(&row, "missing", "agent"), "agent");
	assert_eq!(status_str(&row, "elapsed_secs", "agent"), "agent");
	assert_eq!(status_u64(&row, "elapsed_secs"), 42);
	assert_eq!(status_u64(&row, "negative"), 0);
	assert_eq!(status_u64(&row, "text"), 0);
	assert_eq!(status_u64(&row, "missing"), 0);
}

#[test]
fn mcp_health_display_glyphs_name_each_state() {
	for (state, expected) in [
		("running", "✓ running"),
		("dead", "✗ dead"),
		("restarting", "↻ restarting"),
		("failed", "✗ failed"),
		// An auth failure is not a crash: the label says what failed.
		("unreachable", "✗ auth failed"),
		// A state octomind does not know is shown as the caller named it.
		("degraded", "degraded"),
	] {
		assert_eq!(plain_info_render(&mcp_health_display(state)), expected);
	}
}

#[test]
fn known_outcome_text_covers_every_outcome_the_report_names() {
	use crate::session::accounting::report::{Mechanic, Outcome};

	let gate = Some(Mechanic::Gate);
	for (outcome, count, expected) in [
		(Outcome::Stall, 3, "3 stalled"),
		(Outcome::Readback, 1, "1 readback"),
		(Outcome::FormatRepair, 2, "2 format repair"),
		(Outcome::Reported, 1, "1 finding reported"),
		(Outcome::Reported, 2, "2 findings reported"),
		(Outcome::Checked, 17, "17 checked"),
		(Outcome::Blocked, 4, "4 blocked"),
		(Outcome::Cached, 9, "9 cached"),
		(Outcome::Unavailable, 5, "5 unavailable"),
		(Outcome::SkippedJudge, 16, "16 skipped judge"),
		(Outcome::Condensed, 5, "5 condensed"),
		(Outcome::SavedTokens, 5_700, "saved 5.7K tok"),
		(Outcome::SavedTokens, 19_000, "saved 19K tok"),
		(Outcome::Used, 2, "2 used"),
		(Outcome::Orientation, 1, "1 orientation"),
		(Outcome::DecisionUnavailable, 6, "6 decision unavailable"),
		(Outcome::Consolidated, 3, "3 consolidated"),
		(Outcome::Archived, 8, "8 archived"),
		(Outcome::Advised, 2, "2 advised"),
		(Outcome::AdviceSkipped, 1, "1 advice skipped"),
		(Outcome::AdviceControl, 7, "7 advice control"),
	] {
		let text = known_outcome_text(gate, outcome, count);
		assert_eq!(text.as_deref(), Some(expected));
	}

	// `applied` means something only for the mechanics that apply something …
	for (mechanic, label) in [
		(Mechanic::Skills, "activated"),
		(Mechanic::Capabilities, "activated"),
		(Mechanic::Recall, "filtered"),
		(Mechanic::Compression, "demoted"),
		(Mechanic::Taps, "routed"),
	] {
		let text = known_outcome_text(Some(mechanic), Outcome::Applied, 1);
		assert_eq!(text, Some(format!("1 {label}")));
	}
	// … so it stays out of the row of a mechanic that never applies, and out of a plugin's row.
	assert_eq!(known_outcome_text(gate, Outcome::Applied, 1), None);
	assert_eq!(known_outcome_text(None, Outcome::Applied, 1), None);
	// A replaced row duplicates one already shown: it adds nothing.
	assert_eq!(known_outcome_text(gate, Outcome::Replaced, 4), None);
}

#[test]
fn supervisor_outcome_orders_known_outcomes_skips_zeros_and_keeps_plugin_names() {
	use crate::session::accounting::report::{Mechanic, MechanicUsage, Outcome};

	let usage = MechanicUsage {
		outcome: [
			(Outcome::Fail.name(), 3),
			(Outcome::Pass.name(), 0),
			(Outcome::Runs.name(), 2),
			("plugin_made_this_up".to_string(), 4),
		]
		.into(),
		..Default::default()
	};
	let outcome = supervisor_outcome(Some(Mechanic::Gate), &usage);
	assert_eq!(outcome, "2 runs · 3 fails · 4 plugin made this up");
	assert_eq!(supervisor_outcome(None, &MechanicUsage::default()), "");
}

#[test]
fn supervisor_table_shows_a_row_it_cannot_read_as_a_name_only() {
	use crate::session::accounting::report::{MechanicUsage, SupervisorReport};

	let mut report = SupervisorReport::default();
	report.mechanics.insert(
		"gate".to_string(),
		serde_json::to_value(MechanicUsage {
			chat_calls: 1,
			..Default::default()
		})
		.expect("row JSON"),
	);
	report
		.mechanics
		.insert("plugin_row".to_string(), json!("not a usage row"));

	let table = plain_info_render(&supervisor_table(&report, 200));
	let rows: Vec<&str> = table.lines().filter(|line| !line.starts_with('─')).collect();
	// Header, octomind's own row, the plugin's row, the total.
	assert_eq!(rows.len(), 4);
	assert!(rows[0].contains("chat") && rows[0].contains("outcome"));
	assert!(rows[1].starts_with("gate"));
	assert_eq!(rows[2].trim(), "plugin_row");
	assert!(rows[3].starts_with("total"));
	// A row of an unknown shape shows its name and no numbers at all.
	assert!(!rows[2].chars().any(|c| c.is_ascii_digit()));
	assert!(!table.contains("not a usage row"));
}

#[test]
fn supervisor_table_background_column_shows_a_dash_when_the_total_is_unknown() {
	use crate::session::accounting::report::{MechanicUsage, SupervisorReport};

	let mut report = SupervisorReport::default();
	report.mechanics.insert(
		"gate".to_string(),
		serde_json::to_value(MechanicUsage {
			chat_calls: 1,
			wall_background_ms: 500,
			..Default::default()
		})
		.expect("row JSON"),
	);
	// A journal that predates the background union cannot reconstruct the total.
	assert!(report.totals.wall_background_ms.is_none());

	let table = plain_info_render(&supervisor_table(&report, 200));
	let header = table.lines().next().expect("header");
	assert!(header.contains("background"));
	let gate: Vec<&str> = table
		.lines()
		.find(|line| line.starts_with("gate"))
		.expect("gate row")
		.split_whitespace()
		.collect();
	assert_eq!(gate[4], "500ms");
	let total: Vec<&str> = table
		.lines()
		.find(|line| line.starts_with("total"))
		.expect("total row")
		.split_whitespace()
		.collect();
	assert_eq!(total[4], "–");
}

#[test]
fn supervisor_table_stacks_key_value_rows_when_the_terminal_is_narrow() {
	use crate::session::accounting::report::{MechanicUsage, Outcome, SupervisorReport};

	let mut report = SupervisorReport::default();
	report.mechanics.insert(
		"gate".to_string(),
		serde_json::to_value(MechanicUsage {
			chat_calls: 1,
			decision_calls: 2,
			wall_blocking_ms: 1_400,
			api_ms: 300,
			outcome: [(Outcome::Runs.name(), 1)].into(),
			..Default::default()
		})
		.expect("row JSON"),
	);

	let table = plain_info_render(&supervisor_table(&report, 30));
	// The header row cannot fit: each row becomes a name plus one line per column.
	assert_eq!(table.lines().next(), Some("gate"));
	for (key, value) in [
		("chat", "1"),
		("decision", "2"),
		("wall", "1s 400ms"),
		("API", "300ms"),
		("tokens in/out", "0 / 0"),
		("cost", "$0.00000"),
	] {
		let line = table
			.lines()
			.find(|line| line.starts_with(&format!("  {key}")))
			.unwrap_or_else(|| panic!("stacked row for {key}"));
		assert!(line.ends_with(value), "{line} must end with {value}");
	}
	// No cell shares a line with the mechanic's name.
	for line in table.lines() {
		assert!(!(line.contains("gate") && line.contains("$0.00000")), "{line}");
	}
	// The outcome keeps its own indented line; the total is ruled off at the terminal width.
	assert!(table.lines().any(|line| line == "  1 run"));
	let rule = table.lines().find(|line| line.starts_with('─')).expect("total rule");
	assert!(rule.chars().all(|c| c == '─'));
	assert_eq!(rule.chars().count(), 26);
}

#[test]
fn supervisor_table_wraps_a_long_outcome_onto_more_lines() {
	use crate::session::accounting::report::{MechanicUsage, Outcome, SupervisorReport};

	let mut report = SupervisorReport::default();
	report.mechanics.insert(
		"gate".to_string(),
		serde_json::to_value(MechanicUsage {
			outcome: [
				(Outcome::Runs.name(), 1),
				(Outcome::Pass.name(), 2),
				(Outcome::Fail.name(), 3),
				(Outcome::RefutedGaps.name(), 4),
				(Outcome::Items.name(), 5),
				(Outcome::Lessons.name(), 6),
			]
			.into(),
			..Default::default()
		})
		.expect("row JSON"),
	);

	let table = plain_info_render(&supervisor_table(&report, 70));
	let outcome: Vec<&str> = table
		.lines()
		.skip_while(|line| !line.starts_with("gate"))
		.skip(1)
		.take_while(|line| line.starts_with("  "))
		.collect();
	// Everything that fits stays on one line; what does not fit starts the next one.
	let expected = ["  1 run · 2 passes · 3 fails · 4 gaps refuted · 5 items", "  6 lessons"];
	assert_eq!(outcome, expected);
}
#[test]
fn supervisor_table_keeps_a_short_outcome_on_the_row_it_belongs_to() {
	use crate::session::accounting::report::{MechanicUsage, Outcome, SupervisorReport};

	let mut report = SupervisorReport::default();
	report.mechanics.insert(
		"gate".to_string(),
		serde_json::to_value(MechanicUsage {
			chat_calls: 1,
			outcome: [(Outcome::Runs.name(), 2)].into(),
			..Default::default()
		})
		.expect("row JSON"),
	);

	let table = plain_info_render(&supervisor_table(&report, 200));
	let row = table.lines().find(|line| line.starts_with("gate")).expect("gate row");
	// The outcome rides along with the numbers it belongs to …
	assert!(row.ends_with("2 runs"));
	// … so nothing is indented under the row.
	assert!(!table.lines().any(|line| line.starts_with("  2 runs")));
}

#[test]
fn supervisor_table_marks_the_columns_a_mechanic_does_not_use() {
	use crate::session::accounting::report::{MechanicUsage, SupervisorReport};

	let mut report = SupervisorReport::default();
	report.mechanics.insert(
		"skills".to_string(),
		serde_json::to_value(MechanicUsage {
			chat_calls: 3,
			..Default::default()
		})
		.expect("row JSON"),
	);
	report.mechanics.insert(
		"resolve".to_string(),
		serde_json::to_value(MechanicUsage {
			decision_calls: 4,
			..Default::default()
		})
		.expect("row JSON"),
	);
	report.mechanics.insert(
		"hindsight".to_string(),
		serde_json::to_value(MechanicUsage {
			chat_calls: 1,
			..Default::default()
		})
		.expect("row JSON"),
	);

	let table = plain_info_render(&supervisor_table(&report, 200));
	let skills: Vec<&str> = table
		.lines()
		.find(|line| line.starts_with("skills"))
		.expect("skills row")
		.split_whitespace()
		.collect();
	// A mechanic that never calls the chat model has no chat count to show.
	assert_eq!(skills[1], "–");
	assert_eq!(skills[2], "0");

	let resolve: Vec<&str> = table
		.lines()
		.find(|line| line.starts_with("resolve"))
		.expect("resolve row")
		.split_whitespace()
		.collect();
	// A mechanic that only decides has no decision calls to show.
	assert_eq!(resolve[1], "0");
	assert_eq!(resolve[2], "–");

	let hindsight: Vec<&str> = table
		.lines()
		.find(|line| line.starts_with("hindsight"))
		.expect("hindsight row")
		.split_whitespace()
		.collect();
	// Hindsight runs locally: no API time, no tokens, no cost.
	assert_eq!(hindsight[2], "–");
	assert_eq!(hindsight[4], "–");
	assert_eq!(hindsight[5], "local");
	assert_eq!(hindsight[6], "–");
}

/// The title row is drawn from the session store, so the child owns a data
/// directory of its own.
#[test]
fn info_shows_the_title_the_session_was_given() {
	let frames = render(&["info-title"]);
	let frame = frame(&frames, "info-title");
	assert!(frame.contains("╭ /info"), "{frame}");
	assert!(frame.contains("session · info-title-render"), "{frame}");
	// The row is drawn only when the store has a title for this session.
	let title_row = row(frame, "Cover the renderers");
	assert!(title_row.contains("title"), "{frame}");
	assert!(frame.contains("╰ ✓ /info · info-title-render"), "{frame}");
}

/// The `/info` rows that need a session which spent on compression, on agents
/// and on plugins, and whose main cost and model time were never measured.
#[test]
fn info_shows_compression_throughput_agent_and_plugin_rows() {
	let frames = render(&["info-compression"]);
	let frame = frame(&frames, "info-compression");
	assert!(frame.contains("╭ /info"), "{frame}");
	assert!(frame.contains("session · info-compression-render"), "{frame}");
	// The main model's own cost is unknown: the row says so.
	assert!(frame.contains("$0.50000 total · unknown main"), "{frame}");
	// No model time was measured, so the throughput row leaves it off.
	assert!(!row(frame, "55.5 tok/s").contains("model time"), "{frame}");
	// Ten runs of four kinds, what they removed and saved, and the compression
	// model's own tokens, throughput and cost.
	assert!(
		frame.contains("10 · 1 task · 2 phase · 3 project · 4 conversation"),
		"{frame}"
	);
	assert!(row(frame, "messages removed").contains("10"), "{frame}");
	assert!(row(frame, "tokens saved").contains("20K"), "{frame}");
	assert!(row(frame, "avg ratio").contains("66.7%"), "{frame}");
	assert!(frame.contains("1.2K in · 800 out"), "{frame}");
	assert!(frame.contains("250.0 tok/s · 4s model time"), "{frame}");
	assert!(frame.contains("$0.01230"), "{frame}");
	// Agents: the counts that are not zero, their tokens and the unpriced ones.
	assert!(
		frame.contains("5 total · 1 done · 2 unattached · 1 cancelled"),
		"{frame}"
	);
	assert!(frame.contains("10 in · 2 out · 0 cache rd"), "{frame}");
	assert!(frame.contains("$0.25000 known · 1 unpriced"), "{frame}");
	// The plugin's own block with its row.
	assert!(frame.contains("besydr"), "{frame}");
	assert!(row(frame, "lessons").contains('3'), "{frame}");
	assert!(frame.contains("╰ ✓ /info · info-compression-render"), "{frame}");
}

/// First set (nothing to change from), unchanged, and the arms that are not
/// even this command's output.
#[test]
fn test_render_change_arms_first_set_and_unchanged() {
	let frames = render(&[
		"model-set",
		"model-unchanged",
		"effort-set",
		"effort-unchanged",
		"role-set",
		"role-current",
		"role-none",
		"change-other",
	]);

	// First set: nothing to change from, so only the new value and the note.
	let set = frame(&frames, "model-set");
	assert!(set.contains("╭ /model"), "{set}");
	assert!(set.contains("openai:gpt-4o"), "{set}");
	assert!(set.contains("saved to session; config unchanged"), "{set}");
	assert!(set.contains("╰ ✓ /model · openai:gpt-4o"), "{set}");
	assert!(!set.contains('→'), "nothing to change from: {set}");

	// Unchanged: the current value and how to change it.
	let unchanged = frame(&frames, "model-unchanged");
	assert!(unchanged.contains("current"), "{unchanged}");
	assert!(unchanged.contains("openai:gpt-4o"), "{unchanged}");
	assert!(
		unchanged.contains("Usage: /model <provider:model> (e.g., /model openai:gpt-4o)"),
		"{unchanged}"
	);
	assert!(unchanged.contains("╰ ✓ /model · openai:gpt-4o"), "{unchanged}");

	// Effort: the level, that it is runtime only, and why it was not saved.
	let effort = frame(&frames, "effort-set");
	assert!(effort.contains("high"), "{effort}");
	assert!(effort.contains("runtime only — not saved"), "{effort}");
	assert!(effort.contains("config is read-only"), "{effort}");
	assert!(effort.contains("╰ ✓ /effort · high"), "{effort}");
	assert!(!effort.contains('→'), "nothing to change from: {effort}");

	let effort_now = frame(&frames, "effort-unchanged");
	assert!(effort_now.contains("current"), "{effort_now}");
	assert!(effort_now.contains("available"), "{effort_now}");
	assert!(effort_now.contains("none"), "the levels start with none: {effort_now}");
	assert!(
		effort_now.contains("Usage: /effort <level> (e.g., /effort high)"),
		"{effort_now}"
	);
	assert!(effort_now.contains("╰ ✓ /effort · high"), "{effort_now}");

	// Role: first set, the current one, and no role at all.
	let role = frame(&frames, "role-set");
	assert!(role.contains("developer"), "{role}");
	assert!(role.contains("runtime only — not saved"), "{role}");
	assert!(role.contains("config is read-only"), "{role}");
	assert!(role.contains("╰ ✓ /role · developer"), "{role}");

	let current = frame(&frames, "role-current");
	assert!(current.contains("current"), "{current}");
	assert!(current.contains("developer"), "{current}");
	assert!(current.contains("Usage: /role <role_name>"), "{current}");
	assert!(current.contains("╰ ✓ /role · developer"), "{current}");
	assert!(!current.contains("available"), "no roles were listed: {current}");

	let none = frame(&frames, "role-none");
	assert!(none.contains("╭ /role"), "{none}");
	assert!(none.lines().any(|line| line.trim_end() == "╰ ✓ /role"), "{none}");

	// Renderers handed another command's output draw nothing.
	assert_silent(&frames, "change-other");
}

/// A plan without a display text, knowledge without a plan, and no plan output
/// at all.
#[test]
fn test_render_plan_display_and_knowledge_arms() {
	let frames = render(&["plan-active", "plan-knowledge", "plan-other"]);

	let active = frame(&frames, "plan-active");
	assert!(active.contains("╭ /plan"), "{active}");
	assert!(active.lines().any(|line| line.trim() == "│ plan"), "{active}");
	assert!(active.contains("╰ ✓ /plan · active"), "{active}");

	let knowledge = frame(&frames, "plan-knowledge");
	assert!(knowledge.contains("No active plan."), "{knowledge}");
	assert!(
		knowledge.contains("Create with plan(command=\"start\", title=\"...\", tasks=[...])"),
		"{knowledge}"
	);
	assert!(knowledge.contains("knowledge (1 entries)"), "{knowledge}");
	assert!(knowledge.contains("1. first entry"), "{knowledge}");
	assert!(knowledge.contains("second line"), "{knowledge}");
	assert!(knowledge.contains("╰ ✓ /plan · no plan · 1 knowledge"), "{knowledge}");

	assert_silent(&frames, "plan-other");
}

/// An attachment whose path was not reported still gets its note row.
#[test]
fn test_render_image_and_video_without_a_path() {
	let frames = render(&["image-attached", "video-attached", "attachment-other"]);

	let image = frame(&frames, "image-attached");
	assert!(image.contains("╭ /image"), "{image}");
	assert!(image.contains("will be attached to next message"), "{image}");
	assert!(image.contains("╰ ✓ /image · attached"), "{image}");
	assert!(!image.contains("path"), "no path was reported: {image}");

	let video = frame(&frames, "video-attached");
	assert!(video.contains("╭ /video"), "{video}");
	assert!(video.contains("will be attached to next message"), "{video}");
	assert!(video.contains("╰ ✓ /video · attached"), "{video}");
	assert!(!video.contains("path"), "no path was reported: {video}");

	assert_silent(&frames, "attachment-other");
}

/// The `/prompt` and `/run` arms whose payload leaves a row out.
#[test]
fn test_render_prompt_and_run_arms_without_their_payloads() {
	let frames = render(&[
		"prompt-list-missing",
		"prompt-applied",
		"prompt-error",
		"prompt-error-missing",
		"prompt-failed-list-without-error",
		"prompt-bogus",
		"prompt-empty",
		"done-other",
		"run-list-missing",
		"run-error",
		"run-success-missing",
		"run-bogus",
		"run-empty",
	]);

	// Applied without a name: the block opens and closes without a row.
	let applied = frame(&frames, "prompt-applied");
	assert!(applied.contains("╭ /prompt"), "{applied}");
	assert!(
		applied.lines().any(|line| line.trim_end() == "╰ ✓ /prompt"),
		"{applied}"
	);

	// A failure with nothing to list closes on the error itself.
	let error = frame(&frames, "prompt-error");
	assert!(error.contains("╭ /prompt"), "{error}");
	assert!(error.contains("╰ ✗ /prompt · no such template"), "{error}");
	assert!(!error.contains("available"), "the list was empty: {error}");

	let run_error = frame(&frames, "run-error");
	assert!(run_error.contains("╭ /run"), "{run_error}");
	assert!(run_error.contains("╰ ✗ /run · unknown command"), "{run_error}");
	assert!(!run_error.contains("available"), "the list was empty: {run_error}");

	// A failure without an error string still closes the block it opened, on
	// the fallback text `/run` uses for the same shape.
	let no_error = frame(&frames, "prompt-error-missing");
	assert!(no_error.contains("╭ /prompt"), "{no_error}");
	assert!(no_error.contains("╰ ✗ /prompt · unknown error"), "{no_error}");

	// The prompts it can offer are drawn before the block closes.
	let listed = frame(&frames, "prompt-failed-list-without-error");
	assert!(listed.contains("╭ /prompt"), "{listed}");
	assert!(listed.contains("│ available"), "{listed}");
	assert_eq!(row(listed, "estimate"), "│   estimate", "{listed}");
	assert_eq!(row(listed, "review"), "│   review", "{listed}");
	let section = listed.find("│ available").expect("the section is drawn");
	let close = listed.find("╰ ✗ /prompt · unknown error").expect("the block is closed");
	assert!(section < close, "the list must be drawn before the close: {listed}");

	// Every other arm is missing the payload it draws from.
	for case in [
		"prompt-list-missing",
		"prompt-bogus",
		"prompt-empty",
		"done-other",
		"run-list-missing",
		"run-success-missing",
		"run-bogus",
		"run-empty",
	] {
		assert_silent(&frames, case);
	}
}

/// The `/mcp` arms whose payload is not the shape the arm expects.
#[test]
fn test_render_mcp_arms_without_their_payloads() {
	let frames = render(&[
		"mcp-other",
		"mcp-list-nonarray",
		"mcp-info-tools",
		"mcp-info-nonarray",
		"mcp-full-message",
		"mcp-full-empty",
		"mcp-full-params",
		"mcp-full-nonarray",
		"mcp-full-notools",
		"mcp-health-empty",
		"mcp-validate-invalid",
	]);

	// A server whose tool list is not an array gets a section and no tools.
	let list = frame(&frames, "mcp-list-nonarray");
	assert!(list.contains("╭ /mcp list"), "{list}");
	assert!(list.contains("github"), "{list}");
	assert!(
		list.contains("Use '/mcp info' for descriptions or '/mcp full' for parameters."),
		"{list}"
	);
	assert!(list.contains("╰ ✓ /mcp list · 1 server(s) · 0 tool(s)"), "{list}");

	// Two tools, one of them without a name: both are counted.
	let info = frame(&frames, "mcp-info-tools");
	assert!(info.contains("tools · github"), "{info}");
	assert!(info.contains("issues"), "{info}");
	assert!(info.contains("list issues"), "{info}");
	assert!(info.contains("unknown"), "{info}");
	assert!(info.contains("╰ ✓ /mcp info · 0 server(s) · 2 tool(s)"), "{info}");

	let info_nonarray = frame(&frames, "mcp-info-nonarray");
	assert!(info_nonarray.contains("tools · github"), "{info_nonarray}");
	assert!(
		info_nonarray.contains("╰ ✓ /mcp info · 0 server(s) · 0 tool(s)"),
		"{info_nonarray}"
	);

	// A message instead of tools closes the block without a count.
	let message = frame(&frames, "mcp-full-message");
	assert!(message.contains("╭ /mcp full"), "{message}");
	assert!(message.contains("MCP disabled for this role"), "{message}");
	assert!(
		message.lines().any(|line| line.trim_end() == "╰ ✓ /mcp full"),
		"{message}"
	);

	let empty = frame(&frames, "mcp-full-empty");
	assert!(empty.contains("No tools available."), "{empty}");
	assert!(!empty.contains("Legend"), "no tool was listed: {empty}");
	assert!(empty.contains("╰ ✓ /mcp full · 0 server(s) · 0 tool(s)"), "{empty}");

	// Empty properties print nothing; a parameter schema without them prints itself.
	let params = frame(&frames, "mcp-full-params");
	assert!(params.contains("tools · github"), "{params}");
	assert!(params.contains("issues"), "{params}");
	assert!(params.contains("pulls"), "{params}");
	assert_eq!(
		params.lines().filter(|line| line.contains("schema:")).count(),
		1,
		"{params}"
	);
	assert!(row(params, "schema:").contains("\"type\":\"string\""), "{params}");
	assert!(params.contains("Legend: * required parameter"), "{params}");
	assert!(params.contains("╰ ✓ /mcp full · 0 server(s) · 2 tool(s)"), "{params}");

	let full_nonarray = frame(&frames, "mcp-full-nonarray");
	assert!(full_nonarray.contains("tools · github"), "{full_nonarray}");
	assert!(
		full_nonarray.contains("╰ ✓ /mcp full · 0 server(s) · 0 tool(s)"),
		"{full_nonarray}"
	);

	// No tools at all: no section, no legend.
	let notools = frame(&frames, "mcp-full-notools");
	assert!(!notools.contains("Legend"), "{notools}");
	assert!(!notools.contains("No tools available."), "{notools}");
	assert!(notools.contains("╰ ✓ /mcp full · 0 server(s) · 0 tool(s)"), "{notools}");

	// The monitor runs and there is no server to list.
	let health = frame(&frames, "mcp-health-empty");
	assert!(health.contains("╭ /mcp health"), "{health}");
	assert!(row(health, "monitor").contains("running"), "{health}");
	assert!(
		!health.lines().any(|line| line.trim() == "│ servers"),
		"no server was listed: {health}"
	);
	assert!(
		health.contains("Dead servers will be automatically restarted by the monitor."),
		"{health}"
	);
	assert!(health.contains("╰ ✓ /mcp health · 0 server(s)"), "{health}");

	// An invalid schema without a list of issues still counts as invalid.
	let validate = frame(&frames, "mcp-validate-invalid");
	assert!(validate.contains("╭ /mcp validate"), "{validate}");
	assert!(validate.contains("✗ broken"), "{validate}");
	assert!(
		validate.contains("╰ ✗ /mcp validate · 1 invalid, 0 valid"),
		"{validate}"
	);

	assert_silent(&frames, "mcp-other");
}

/// Request cells collapse their whitespace, unread lines say so, and a
/// rubber-stamped row is marked.
#[test]
fn test_render_report_rows_and_the_arms_that_are_not_reports() {
	let frames = render(&["report-rows", "report-other", "list-other"]);
	let report = frame(&frames, "report-rows");
	assert!(report.contains("╭ /report"), "{report}");
	// The request cell is one line: the newline and the double space collapse.
	assert!(report.contains("two spaces and a newline"), "{report}");
	assert!(!report.contains("two  spaces"), "{report}");
	// Its lines were read: half of them, and the row is rubber-stamped.
	let first = row(report, "two spaces and a newline");
	assert!(first.contains("50%"), "{report}");
	assert!(first.contains("⚠ rubber-stamp"), "{report}");
	// The second request has lines nobody read.
	let second = row(report, "lines nobody read");
	assert!(second.contains("unread"), "{report}");
	assert!(!second.contains('⚠'), "{report}");
	// The totals row counts both requests, over the timing of an empty total.
	assert!(report.contains("Σ"), "{report}");
	assert!(report.contains("2 request(s)"), "{report}");
	assert!(report.contains("code review 0m"), "{report}");
	assert!(report.contains("energy 0.00 of 0 DHE · no code changed"), "{report}");
	assert!(report.contains("╰ ✓ /report · 2 request(s) · $0.00000"), "{report}");

	assert_silent(&frames, "report-other");
	assert_silent(&frames, "list-other");
}

/// Renderers that are handed another command's output draw nothing, and the
/// skill list has rows for a namespace and for a single page.
#[test]
fn test_render_arms_that_are_not_their_own_output() {
	let frames = render(&[
		"schedule-other",
		"skill-bogus",
		"skill-other",
		"skill-list",
		"usage-other",
		"login-other",
		"share-other",
	]);

	let list = frame(&frames, "skill-list");
	assert!(list.contains("╭ /skill · 1 available · 0 active"), "{list}");
	assert!(list.contains("other-namespace"), "{list}");
	assert!(list.contains("loaded as instructions only"), "{list}");
	assert!(list.contains("from acme · instructions only"), "{list}");
	assert!(
		list.contains("Use '/skill <name>' to toggle, '/skill *pattern* [page]' to filter."),
		"{list}"
	);
	assert!(list.contains("╰ ✓ /skill · 1 skill(s) · 0 active"), "{list}");

	for case in [
		"schedule-other",
		"skill-bogus",
		"skill-other",
		"usage-other",
		"login-other",
		"share-other",
	] {
		assert_silent(&frames, case);
	}
}
