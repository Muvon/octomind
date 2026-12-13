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

// Session command processing - refactored into separate modules

mod agents;
mod clear;
mod context;
mod copy;
pub use copy::CopyScope;
mod display;
mod done;
pub use done::{handle_done, DoneOutcome};
mod analyze;
mod effort;
mod help;
mod image;
mod info;
mod list;
mod login;
mod loglevel;
mod mcp;
mod model;
mod new;
mod plan;
mod prompt;
mod rename;
mod reply;
pub use reply::{age, assistant_replies, matches_words, quote, Reply};
mod report;
mod role;
mod run;
mod schedule;
mod share;
mod skill;
mod status;
mod usage;
pub use usage::UsageWindow;
mod utils;
mod video;
mod workflow;

use super::super::commands::*;
use super::core::ChatSession;
use crate::config::Config;
use crate::session::chat::tool_display::{
	block_close_err, block_close_ok, block_line, block_open, block_row, key_width,
};
use anyhow::Result;
use colored::Colorize;
use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
pub struct InfoTiming {
	pub model_time_ms: u64,
	/// Matched completed-turn measurements; older sessions have zero split coverage.
	pub turn_model_time_ms: u64,
	pub split_turns: u64,
	pub split_time_ms: u64,
	pub supervisor_blocking_time_ms: u64,
	pub tools_runtime_time_ms: u64,
	pub requests: usize,
	pub avg_request_time_ms: u64,
	pub completed_turns: u64,
	pub total_turn_time_ms: u64,
	pub avg_turn_time_ms: u64,
	pub last_turn_time_ms: u64,
}

/// The `/info` rows of one plugin.
#[derive(Debug, Clone, Serialize)]
pub struct PluginRows {
	pub plugin: String,
	pub rows: Vec<crate::plugins::protocol::Row>,
}

/// What the session used in recent periods. A session can run for weeks, and
/// its totals alone do not say what it uses now.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SessionUsageWindows {
	pub last_24h: crate::session::report::UsageTotals,
	pub last_7d: crate::session::report::UsageTotals,
	/// Since the local midnight that opened the current calendar month.
	pub this_month: crate::session::report::UsageTotals,
}

// Strongly-typed command outputs
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "command_type", rename_all = "snake_case")]
// `Info` is a large display DTO, but every `CommandOutput` is returned boxed
// (`HandledWithOutput(Box<CommandOutput>)`) so it always lives on the heap.
#[allow(clippy::large_enum_variant)]
pub enum CommandOutput {
	Help {
		commands: Vec<String>,
	},
	Info {
		session_name: String,
		model: String,
		role: String,
		tokens_input: u64,
		tokens_output: u64,
		tokens_used: u64,
		tokens_cached: u64,
		tokens_cache_write: u64,
		tokens_reasoning: u64,
		total_cost: f64,
		main_cost: Option<f64>,
		usage_windows: SessionUsageWindows,
		cache_savings: f64,
		tokens_per_second: f64,
		timing: InfoTiming,
		avg_tokens_per_compression: f64,
		avg_tokens_per_tool: f64,
		avg_tokens_per_response: f64,
		avg_input_tokens: f64,
		compression_stats: Option<crate::session::CompressionStats>,
		// Cache marker stats (from CacheManager)
		cache_markers_system: u64,
		cache_markers_tool: u64,
		cache_markers_content: u64,
		cache_non_cached_tokens: u64,
		/// Aggregated stats from all tap-offloaded agents this session.
		agents_stats: Option<serde_json::Value>,
		/// Cache keepalive pings, their cost and the last ping budget; `None`
		/// until a wait was measured.
		keepalive: Option<crate::session::cache_keepalive::KeepaliveReport>,
		supervisor_accounting: crate::session::accounting::report::SupervisorReport,
		/// One block per plugin that answered the status request. Left out of
		/// the JSON when none did, so sessions without plugins serialise as before.
		#[serde(skip_serializing_if = "Vec::is_empty")]
		plugins: Vec<PluginRows>,
	},
	Model {
		old_model: Option<String>,
		new_model: String,
		changed: bool,
		saved: Option<bool>,
		save_error: Option<String>,
	},
	Effort {
		old_effort: Option<String>,
		new_effort: String,
		changed: bool,
		saved: Option<bool>,
		save_error: Option<String>,
	},
	Role {
		old_role: Option<String>,
		new_role: String,
		current_role: Option<String>,
		available_roles: Option<Vec<String>>,
		changed: bool,
		saved: Option<bool>,
		save_error: Option<String>,
	},
	Loglevel {
		old_level: Option<String>,
		new_level: Option<String>,
		current_level: Option<String>,
		available_levels: Vec<String>,
		changed: bool,
	},
	Copy {
		copied: bool,
		length: Option<usize>,
		/// Which slice of the session was copied: `last`, `assistant`, `user`, `all`.
		scope: String,
	},
	/// `/reply`: an earlier assistant reply as a markdown quote. The CLI starts
	/// its next prompt with `quote`; other clients get it as data.
	Reply {
		/// 1 is the latest reply.
		number: usize,
		/// Unix seconds the reply was recorded at.
		timestamp: u64,
		lines: usize,
		quote: String,
	},
	Clear {
		success: bool,
		message: String,
	},
	Plan {
		has_plan: bool,
		plan: Option<serde_json::Value>,
		display: Option<String>,
		// Critical knowledge entries accumulated from conversation compressions.
		// Empty when the session has never been compressed.
		knowledge: Vec<String>,
	},
	Context {
		filter: String,
		total_messages: usize,
		filtered_messages: Vec<serde_json::Value>,
	},
	Image {
		image_attached: bool,
		path: Option<String>,
		error: Option<String>,
	},
	Video {
		video_attached: bool,
		path: Option<String>,
		error: Option<String>,
	},
	Prompt {
		data: serde_json::Value,
	},
	Done {
		done: bool,
		memorized: Option<bool>,
		summarized: Option<bool>,
		saved: Option<bool>,
	},
	List {
		sessions: Vec<serde_json::Value>,
		total_sessions: usize,
		page: usize,
		total_pages: usize,
		plain_text: Option<String>,
	},
	Run {
		command_executed: String,
		data: serde_json::Value,
	},
	Mcp {
		mcp_command: String,
		data: serde_json::Value,
	},
	Report {
		entries: Vec<serde_json::Value>,
		totals: serde_json::Value,
	},
	/// `/report day|week|month [here]`: human time and energy of interactive
	/// sessions per day and project.
	ReportPeriod {
		period: String,
		/// Set by `here`: only this project's sessions are counted.
		project: Option<String>,
		/// Days with turns: `date`, `sessions` (names in `timing.sessions`
		/// order), `projects` and the day's `timing`.
		days: Vec<serde_json::Value>,
		/// Period totals per project, most time first.
		projects: serde_json::Value,
	},
	Skill {
		data: serde_json::Value,
	},
	Schedule {
		data: serde_json::Value,
	},
	Workflow {
		data: serde_json::Value,
	},
	Status {
		data: serde_json::Value,
	},
	/// Answer of a command a plugin provides. `data` is what the plugin sent
	/// for structured clients, or `{"text": ..}` when it sent only text.
	Plugin {
		plugin: String,
		command: String,
		text: String,
		data: serde_json::Value,
		/// `view` is what the plugin asked to be drawn, when it sent one.
		#[serde(default, skip_serializing_if = "Option::is_none")]
		view: Option<crate::plugins::protocol::View>,
	},
	Share {
		id: String,
		url: String,
	},
	/// Octomind account spend + quotas. `signed_in: false` is the normal not-logged-in
	/// state, with every number left at zero — there is nothing to report.
	Usage {
		signed_in: bool,
		account: Option<String>,
		windows: Vec<UsageWindow>,
		balance_usd: f64,
		storage_gb: f64,
		storage_quota_gb: f64,
		network_used_gb: f64,
		network_included_gb: f64,
	},
	/// Result of starting an Octomind sign-in. When `already_signed_in`, the URL
	/// and code are absent — there was nothing to do. Otherwise the client opens
	/// `verification_url`, shows `user_code`, and polls `/usage` for completion.
	Login {
		already_signed_in: bool,
		account: Option<String>,
		verification_url: Option<String>,
		user_code: Option<String>,
	},
	Analyze {
		url: String,
		port: u16,
		token: String,
	},
	/// Result of `/rename`: the new display title (None = cleared).
	Rename {
		session_name: String,
		title: Option<String>,
	},
	Error {
		error: String,
		context: Option<serde_json::Value>,
	},
}

impl CommandOutput {
	/// Convert to JSON for WebSocket/API clients
	pub fn to_json(&self) -> serde_json::Value {
		serde_json::to_value(self).unwrap_or_else(|e| {
			serde_json::json!({
				"command_type": "error",
				"error": format!("Failed to serialize command output: {}", e)
			})
		})
	}

	/// Display output in CLI mode
	pub async fn display_cli(&mut self, session: &mut ChatSession, config: &Config) {
		match self {
			Self::Help { .. } => display::display_help(self, config, &session.session.info.name),
			Self::Info { .. } => display::display_info(self),
			Self::Model { .. } => display::display_model(self),
			Self::Effort { .. } => display::display_effort(self),
			Self::Role { .. } => display::display_role(self),
			Self::Loglevel { .. } => display::display_loglevel(self),
			Self::Copy { copied, length, scope } => {
				block_open("/copy", Some(scope.as_str()));
				if *copied {
					if let Some(len) = length {
						let kw = key_width(["copied"]);
						block_row(
							"copied",
							&format!("{} chars to clipboard", len).bright_green().to_string(),
							kw,
						);
						block_close_ok("/copy", Some(&format!("{} chars", len)));
					} else {
						block_close_ok("/copy", Some("clipboard"));
					}
				} else {
					block_line(&"Nothing to copy yet.".yellow().to_string());
					block_close_ok("/copy", Some("empty"));
				}
				println!();
			}
			Self::Reply { timestamp, lines, .. } => {
				let sent = age(*timestamp, crate::utils::time::now_secs());
				block_open("/reply", Some(&format!("reply from {}", sent)));
				let noun = if *lines == 1 { "line" } else { "lines" };
				block_close_ok("/reply", Some(&format!("{} {} quoted", lines, noun)));
				println!();
			}
			Self::Clear { message, .. } => {
				print!("\x1B[2J\x1B[1;1H");
				std::io::Write::flush(&mut std::io::stdout()).unwrap_or(());
				block_open("/clear", None);
				if !message.is_empty() {
					block_line(message);
				}
				block_close_ok("/clear", Some("screen reset"));
				println!();
			}
			Self::Plan { .. } => display::display_plan(self),
			Self::Context { .. } => display::display_context(self, session, config).await,
			Self::Image { .. } => display::display_image(self),
			Self::Video { .. } => display::display_video(self),
			Self::Prompt { .. } => display::display_prompt(self),
			Self::Done { .. } => display::display_done(self),
			Self::List { .. } => display::display_list(self, config),

			Self::Run { .. } => display::display_run(self, config, &session.role),
			Self::Mcp { .. } => display::display_mcp(self),
			Self::Report { .. } => display::display_report(self, config),
			Self::ReportPeriod { .. } => display::display_report_period(self),
			Self::Skill { .. } => display::display_skill(self),
			Self::Schedule { .. } => display::display_schedule(self),
			Self::Workflow { .. } => display::display_workflow(self),
			Self::Status { .. } => display::display_status(self),
			Self::Plugin { .. } => display::display_plugin(self),
			Self::Share { .. } => display::display_share(self),
			Self::Usage { .. } => display::display_usage(self),
			Self::Login { .. } => display::display_login(self),
			Self::Analyze { .. } => display::display_analyze(self),
			Self::Rename { session_name, title } => {
				block_open("/rename", None);
				match title {
					Some(t) => {
						let kw = key_width(["title"]);
						block_row("title", &t.bright_green().to_string(), kw);
						block_close_ok("/rename", Some(session_name));
					}
					None => {
						block_line(&"Session title cleared.".yellow().to_string());
						block_close_ok("/rename", Some(session_name));
					}
				}
				println!();
			}
			Self::Error { error, .. } => {
				block_open("/error", None);
				block_close_err("error", error);
				println!();
			}
		}
	}
}

// Command processing result
#[derive(Debug)]
pub enum CommandResult {
	Handled,                               // Command was processed successfully, continue session
	HandledWithOutput(Box<CommandOutput>), // Command was processed with typed output
	SwitchSession(String),
	Exit,             // Exit the session
	TreatAsUserInput, // This input should be treated as user input, not a command
}

/// Send `command` to the plugin that provides it. `None` when no plugin that
/// is on for the session provides it.
async fn run_plugin_command(session: &mut ChatSession, command: &str, input: &str) -> Option<CommandOutput> {
	let name = command.strip_prefix('/')?;
	let session_id = session.session.info.name.clone();
	let provider = crate::plugins::commands(&session_id)
		.into_iter()
		.find(|candidate| candidate.spec.name == name)?;
	// `command` is the first word of `input`, so what follows it is the argument text.
	let arguments = input.trim_start()[command.len()..].trim_start().to_string();

	let parts = crate::plugins::payload::ContextParts::of(session);
	let answer = {
		let ctx = parts.context(&session.session.messages, None);
		let payload = crate::plugins::protocol::Command {
			name: name.to_string(),
			arguments,
		};
		crate::plugins::command(&ctx, &provider.plugin, payload).await
	};
	crate::plugins::apply::settle(&session_id, Some(&mut session.session));

	Some(match answer {
		Some(answer) => {
			let text = answer.text.unwrap_or_default();
			let data = answer.data.unwrap_or_else(|| serde_json::json!({ "text": text }));
			CommandOutput::Plugin {
				plugin: provider.plugin,
				command: command.to_string(),
				text,
				data,
				view: answer.view,
			}
		}
		None => CommandOutput::Error {
			error: format!("Plugin {} did not answer {}", provider.plugin, command),
			context: None,
		},
	})
}

// Process user commands
pub async fn process_command(
	session: &mut ChatSession,
	input: &str,
	config: &mut Config,
	_role: &str, // Original role - now unused, keeping for API compatibility
	operation_cancelled: tokio::sync::watch::Receiver<bool>,
) -> Result<CommandResult> {
	// Extract command and potential parameters. Empty/whitespace-only input is
	// not a command — reachable from the ACP/WebSocket command paths, where
	// indexing [0] would panic the connection task.
	let input_parts: Vec<&str> = input.split_whitespace().collect();
	let Some(&command) = input_parts.first() else {
		return Ok(CommandResult::TreatAsUserInput);
	};
	let params = if input_parts.len() > 1 { &input_parts[1..] } else { &[] };

	// Use current session role instead of original startup role
	let current_role = session.role.clone();

	// A plugin command wins over a built-in of the same name.
	if let Some(output) = run_plugin_command(session, command, input).await {
		return Ok(CommandResult::HandledWithOutput(Box::new(output)));
	}

	// These start child `octomind` processes that are not read-only.
	if session.session.info.readonly && matches!(command, WORKFLOW_COMMAND | RUN_COMMAND) {
		return Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Error {
			error: format!("{command} is not available in a read-only session."),
			context: None,
		})));
	}

	let result = match command {
		EXIT_COMMAND | QUIT_COMMAND => Ok(CommandResult::Exit),
		HELP_COMMAND | HELP_COMMAND_ALT => help::handle_help(config, &current_role).await,
		COPY_COMMAND => copy::handle_copy(session, params),
		REPLY_COMMAND => reply::handle_reply(session, params),
		CLEAR_COMMAND => clear::handle_clear(),
		INFO_COMMAND => info::handle_info(session, config).await,
		REPORT_COMMAND => report::handle_report(session, config, params),

		CONTEXT_COMMAND => context::handle_context(session, params),
		LOGLEVEL_COMMAND => loglevel::handle_loglevel(config, params),
		DONE_COMMAND => {
			// The CLI main loop and the ACP prompt path intercept /done before
			// dispatch, but the ACP `octomind/command` ext-method and WebSocket
			// command messages route it straight here — so handle it for real
			// instead of panicking the connection task. handle_done is
			// transport-agnostic; the CLI still uses its own lifecycle path.
			match done::handle_done(session, config, operation_cancelled).await? {
				done::DoneOutcome::Compressed => Ok(CommandResult::Handled),
				done::DoneOutcome::NothingToCompress => Ok(CommandResult::Handled),
				done::DoneOutcome::Failed(e) => Err(anyhow::anyhow!("/done failed: {}", e)),
			}
		}
		LIST_COMMAND => list::handle_list(session, config, params),
		MODEL_COMMAND => model::handle_model(session, params),
		EFFORT_COMMAND => effort::handle_effort(session, config, params),
		NEW_COMMAND => new::handle_new(session, params).await,
		MCP_COMMAND => mcp::handle_mcp(config, &current_role, params).await,
		RUN_COMMAND => run::handle_run(session, config, &current_role, params, operation_cancelled).await,

		IMAGE_COMMAND => image::handle_image(session, params).await,
		VIDEO_COMMAND => video::handle_video(session, params).await,
		ROLE_COMMAND => role::handle_role(session, config, params).await,
		PROMPT_COMMAND => prompt::handle_prompt(session, config, &current_role, params).await,
		PLAN_COMMAND => plan::handle_plan(session).await,
		SKILL_COMMAND => skill::handle_skill(session, config, params).await,
		SCHEDULE_COMMAND => schedule::handle_schedule(input, params).await,
		WORKFLOW_COMMAND => workflow::handle_workflow(input, params).await,
		STATUS_COMMAND => {
			if params.first().is_some_and(|filter| *filter == "agents") {
				agents::sync_history(&mut session.session.info);
			}
			status::handle_status(params, &session.session.info.agent_runs).await
		}
		SHARE_COMMAND => share::handle_share(session).await,
		ANALYZE_COMMAND => analyze::handle_analyze(session).await,
		USAGE_COMMAND => usage::handle_usage().await,
		LOGIN_COMMAND => login::handle_login().await,
		RENAME_COMMAND => rename::handle_rename(session, params).await,
		_ => {
			// Unknown command - treat as user input instead of showing error
			Ok(CommandResult::TreatAsUserInput)
		}
	};

	// Which slash commands people reach for is the clearest signal of which
	// surfaces earn their keep. Only count what actually dispatched — anything
	// else was chat that happened to start with a slash.
	if !matches!(result, Ok(CommandResult::TreatAsUserInput)) {
		crate::telemetry::record_command(command);
	}

	result
}

#[cfg(test)]
#[path = "dispatch_tests.rs"]
mod dispatch_tests;

#[cfg(test)]
#[path = "plugin_commands_tests.rs"]
mod plugin_commands_tests;
