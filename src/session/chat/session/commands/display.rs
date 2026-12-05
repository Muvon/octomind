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

//! Display functions for command output in CLI mode
//!
//! This module contains all the formatting logic for displaying command results
//! in the terminal. Commands return strongly-typed CommandOutput enums, and these
//! functions format that output for human-readable CLI display.
//!
//! WebSocket mode sends the raw JSON without using these display functions.

use super::CommandOutput;
use crate::config::{Config, ReasoningEffortConfig};
use crate::session::chat::commands::{alias_of, BUILTIN_COMMANDS};
use crate::session::chat::formatting::format_duration;
use crate::session::chat::tool_display::{
	block_blank, block_close_err, block_close_ok, block_line, block_open, block_row, block_row_text, block_section,
	block_section_with, key_width,
};
use crate::session::timing::{BREAK_MIN, MIN_PER_HOUR};
use colored::Colorize;

/// Width assumed when the terminal size is unknown (piped output), the same default termimad uses.
const FALLBACK_TERMINAL_WIDTH: u16 = 50;

// Note: Main display routing is now in CommandOutput::display_cli()
// These functions handle the actual formatting

/// (command, description) rows rendered by `/help` in the CLI. The argument hint
/// follows the description, and an alias is named so `/?` and `/quit` are
/// discoverable.
fn help_builtin_rows() -> Vec<(&'static str, String)> {
	BUILTIN_COMMANDS
		.iter()
		.map(|&(name, hint, description, _)| {
			let mut text = description.to_string();
			if !hint.is_empty() {
				text = format!("{text} {hint}");
			}
			if let Some(alias) = alias_of(name) {
				text = format!("{text} (alias: {alias})");
			}
			(name, text)
		})
		.collect()
}

/// (command, description) rows of the commands plugins provide for the session,
/// laid out like the built-in rows.
fn help_plugin_rows(session_id: &str) -> Vec<(String, String)> {
	crate::plugins::commands(session_id)
		.into_iter()
		.map(|command| {
			let spec = command.spec;
			let text = if spec.hint.is_empty() {
				spec.description
			} else {
				format!("{} {}", spec.description, spec.hint)
			};
			(format!("/{}", spec.name), text)
		})
		.collect()
}

pub fn display_help(output: &CommandOutput, config: &Config, session_id: &str) {
	if let CommandOutput::Help { .. } = output {
		let builtins = help_builtin_rows();
		let plugin_cmds = help_plugin_rows(session_id);

		let custom_cmds: Vec<(String, &str)> = config
			.commands
			.as_ref()
			.map(|cs| {
				cs.iter()
					.map(|c| (format!("/run {}", c.name), c.description.as_str()))
					.collect()
			})
			.unwrap_or_default();

		// Column width: pad command names so descriptions align.
		let builtins_width = builtins.iter().map(|(c, _)| c.len()).max().unwrap_or(0);
		let custom_width = custom_cmds.iter().map(|(c, _)| c.len()).max().unwrap_or(0);
		let plugin_width = plugin_cmds.iter().map(|(c, _)| c.len()).max().unwrap_or(0);
		let pad = builtins_width.max(custom_width).max(plugin_width).min(24);

		block_open("/help", None);
		block_section("commands");
		for (cmd, desc) in &builtins {
			block_row(cmd, &desc.dimmed().to_string(), pad);
		}
		if !custom_cmds.is_empty() {
			block_section("custom");
			for (cmd, desc) in &custom_cmds {
				block_row(cmd, &desc.dimmed().to_string(), pad);
			}
		}
		if !plugin_cmds.is_empty() {
			block_section("plugin");
			for (cmd, desc) in &plugin_cmds {
				block_row(cmd, &desc.dimmed().to_string(), pad);
			}
		}
		let total = builtins.len() + custom_cmds.len() + plugin_cmds.len();
		block_close_ok("/help", Some(&format!("{} commands", total)));
		println!();
	}
}

pub fn display_loglevel(output: &CommandOutput) {
	if let CommandOutput::Loglevel {
		old_level,
		new_level,
		current_level,
		available_levels,
		changed,
	} = output
	{
		block_open("/loglevel", None);
		if *changed {
			if let Some(level) = new_level {
				let kw = key_width(["from", "to", "note"]);
				if let Some(old) = old_level {
					block_row("from", &old.bright_yellow().to_string(), kw);
				}
				block_row("to", &level.bright_green().to_string(), kw);
				block_row("note", &"runtime only — not saved".dimmed().to_string(), kw);
				block_close_ok("/loglevel", Some(&format!("set to {}", level)));
			} else {
				block_close_ok("/loglevel", Some("changed"));
			}
		} else if let Some(current) = current_level {
			let kw = key_width(["current", "available"]);
			block_row("current", &current.bright_white().to_string(), kw);
			block_row("available", &available_levels.join(", ").dimmed().to_string(), kw);
			block_line(&"Usage: /loglevel <level> (e.g., /loglevel debug)".dimmed().to_string());
			block_close_ok("/loglevel", Some(current));
		} else {
			block_close_ok("/loglevel", None);
		}
		println!();
	}
}

pub fn display_model(output: &CommandOutput) {
	if let CommandOutput::Model {
		old_model,
		new_model,
		changed,
		saved,
		save_error,
	} = output
	{
		block_open("/model", None);
		if *changed {
			let kw = key_width(["from", "to", "note", "warning"]);
			if let Some(old) = old_model {
				block_row("from", &old.bright_yellow().to_string(), kw);
				block_row("to", &new_model.bright_green().to_string(), kw);
			} else {
				block_row("set to", &new_model.bright_green().to_string(), kw);
			}
			if *saved == Some(true) {
				block_row("note", &"saved to session; config unchanged".dimmed().to_string(), kw);
			}
			if let Some(false) = saved {
				if let Some(err) = save_error {
					block_row("warning", &err.bright_red().to_string(), kw);
				}
			}
			let suffix = old_model
				.as_ref()
				.map(|o| format!("{} → {}", o, new_model))
				.unwrap_or_else(|| new_model.clone());
			block_close_ok("/model", Some(&suffix));
		} else {
			let kw = key_width(["current"]);
			block_row("current", &new_model.bright_white().to_string(), kw);
			block_line(
				&"Usage: /model <provider:model> (e.g., /model openai:gpt-4o)"
					.dimmed()
					.to_string(),
			);
			block_close_ok("/model", Some(new_model));
		}
		println!();
	}
}

/// The levels `/effort` accepts, in order. Built from the config so the
/// list cannot drift from the parser - `none` is a real level, and a
/// hand-written list kept forgetting it.
fn effort_levels() -> String {
	ReasoningEffortConfig::ALL
		.iter()
		.map(|level| level.as_str())
		.collect::<Vec<_>>()
		.join(", ")
}

pub fn display_effort(output: &CommandOutput) {
	if let CommandOutput::Effort {
		old_effort,
		new_effort,
		changed,
		saved,
		save_error,
	} = output
	{
		block_open("/effort", None);
		if *changed {
			let kw = key_width(["from", "to", "note", "warning"]);
			if let Some(old) = old_effort {
				block_row("from", &old.bright_yellow().to_string(), kw);
				block_row("to", &new_effort.bright_green().to_string(), kw);
			} else {
				block_row("set to", &new_effort.bright_green().to_string(), kw);
			}
			block_row("note", &"runtime only — not saved".dimmed().to_string(), kw);
			if let Some(false) = saved {
				if let Some(err) = save_error {
					block_row("warning", &err.bright_red().to_string(), kw);
				}
			}
			let suffix = old_effort
				.as_ref()
				.map(|o| format!("{} → {}", o, new_effort))
				.unwrap_or_else(|| new_effort.clone());
			block_close_ok("/effort", Some(&suffix));
		} else {
			let kw = key_width(["current", "available"]);
			block_row("current", &new_effort.bright_white().to_string(), kw);
			block_row("available", &effort_levels().dimmed().to_string(), kw);
			block_line(&"Usage: /effort <level> (e.g., /effort high)".dimmed().to_string());
			block_close_ok("/effort", Some(new_effort));
		}
		println!();
	}
}

pub fn display_role(output: &CommandOutput) {
	if let CommandOutput::Role {
		old_role,
		new_role,
		current_role,
		available_roles,
		changed,
		saved,
		save_error,
	} = output
	{
		block_open("/role", None);
		if *changed {
			let kw = key_width(["from", "to", "note", "warning"]);
			if let Some(old) = old_role {
				block_row("from", &old.bright_yellow().to_string(), kw);
				block_row("to", &new_role.bright_green().to_string(), kw);
			} else {
				block_row("set to", &new_role.bright_green().to_string(), kw);
			}
			block_row("note", &"runtime only — not saved".dimmed().to_string(), kw);
			if let Some(false) = saved {
				if let Some(err) = save_error {
					block_row("warning", &err.bright_red().to_string(), kw);
				}
			}
			let suffix = old_role
				.as_ref()
				.map(|o| format!("{} → {}", o, new_role))
				.unwrap_or_else(|| new_role.clone());
			block_close_ok("/role", Some(&suffix));
		} else if let Some(current) = current_role {
			let kw = key_width(["current"]);
			block_row("current", &current.bright_white().to_string(), kw);
			if let Some(roles) = available_roles {
				block_section("available");
				for role_name in roles {
					let marker = if role_name == current {
						"→".bright_green().to_string()
					} else {
						" ".to_string()
					};
					let line = if role_name == current {
						role_name.bright_white().to_string()
					} else {
						role_name.dimmed().to_string()
					};
					block_row_text(&format!("{} {}", marker, line));
				}
			}
			block_line(&"Usage: /role <role_name>".dimmed().to_string());
			block_close_ok("/role", Some(current));
		} else {
			block_close_ok("/role", None);
		}
		println!();
	}
}

pub fn display_plan(output: &CommandOutput) {
	if let CommandOutput::Plan {
		has_plan,
		plan: _,
		display,
		knowledge,
	} = output
	{
		block_open("/plan", None);

		if *has_plan {
			block_section("plan");
			if let Some(display_text) = display {
				for line in display_text.lines() {
					block_row_text(line);
				}
			}
		} else {
			block_line(&"No active plan.".bright_yellow().to_string());
			block_line(
				&"Create with plan(command=\"start\", title=\"...\", tasks=[...])"
					.dimmed()
					.to_string(),
			);
		}

		// Critical knowledge from compressions — surfaced as a numbered list
		// so each entry is scannable. Only rendered when non-empty.
		if !knowledge.is_empty() {
			block_section(&format!("knowledge ({} entries)", knowledge.len()));
			let num_width = knowledge.len().to_string().chars().count();
			for (i, entry) in knowledge.iter().enumerate() {
				let mut lines = entry.lines();
				let head = lines.next().unwrap_or("");
				block_row_text(&format!(
					"{}. {}",
					format!("{:>width$}", i + 1, width = num_width).bright_cyan(),
					head.bright_white(),
				));
				for cont in lines {
					block_row_text(&format!("{}  {}", " ".repeat(num_width + 2), cont));
				}
			}
		}

		let suffix = if *has_plan {
			if knowledge.is_empty() {
				"active".to_string()
			} else {
				format!("active · {} knowledge", knowledge.len())
			}
		} else if knowledge.is_empty() {
			"empty".to_string()
		} else {
			format!("no plan · {} knowledge", knowledge.len())
		};
		block_close_ok("/plan", Some(&suffix));
		println!();
	}
}

pub fn display_info(output: &CommandOutput) {
	use crate::session::chat::session::utils::format_number;

	if let CommandOutput::Info {
		session_name,
		model,
		tokens_input,
		tokens_output,
		tokens_used,
		tokens_cached,
		tokens_cache_write,
		tokens_reasoning,
		total_cost,
		main_cost,
		tokens_per_second,
		timing,
		avg_tokens_per_compression,
		avg_tokens_per_tool,
		avg_tokens_per_response,
		avg_input_tokens,
		compression_stats,
		cache_markers_system,
		cache_markers_tool,
		cache_markers_content,
		cache_non_cached_tokens,
		agents_stats,
		keepalive,
		supervisor_accounting,
		plugins,
		..
	} = output
	{
		block_open("/info", None);

		// ── session ────────────────────────────────────────────────────
		block_section_with("session", session_name);
		let kw_sess = key_width(["title", "model", "tokens", "breakdown", "cost", "throughput"]);
		if let Some(title) = crate::session::titles::get_session_meta(session_name).and_then(|m| m.title) {
			block_row("title", &title.bright_white().to_string(), kw_sess);
		}
		block_row("model", &model.bright_white().to_string(), kw_sess);
		let total_tokens = *tokens_used;
		block_row(
			"tokens",
			&format!("{} total", format_number(total_tokens).bright_white()),
			kw_sess,
		);
		let dot = "·".bright_black();
		block_row(
			"breakdown",
			&format!(
				"{} in {} {} out {} {} cache rd {} {} cache wr {} {} reasoning",
				format_number(*tokens_input).bright_blue(),
				dot,
				format_number(*tokens_output).bright_green(),
				dot,
				format_number(*tokens_cached).bright_magenta(),
				dot,
				format_number(*tokens_cache_write).bright_cyan(),
				dot,
				format_number(*tokens_reasoning).white(),
			),
			kw_sess,
		);

		let total_str = format!("${:.5}", total_cost).bright_yellow();
		let main_str = match main_cost {
			Some(cost) => format!("${cost:.5}").bright_yellow(),
			None => "unknown".dimmed(),
		};
		block_row("cost", &format!("{} total · {} main", total_str, main_str), kw_sess);
		if *tokens_per_second > 0.0 {
			let model_time = if timing.model_time_ms > 0 {
				format!(" {} {} model time", dot, format_duration(timing.model_time_ms))
			} else {
				String::new()
			};
			block_row(
				"throughput",
				&format!("{:.1} tok/s{}", tokens_per_second, model_time),
				kw_sess,
			);
		}

		// ── timing ─────────────────────────────────────────────────────
		let timing_rows = info_timing_rows(timing);
		if !timing_rows.is_empty() {
			block_section("timing");
			let kw = key_width(timing_rows.iter().map(|(key, _)| *key));
			for (key, value) in &timing_rows {
				block_row(key, value, kw);
			}
		}

		// ── averages ───────────────────────────────────────────────────
		let mut avg_rows: Vec<(&str, String)> = Vec::new();
		if *avg_tokens_per_compression > 0.0 {
			avg_rows.push((
				"saved / compression",
				format!(
					"{} tok",
					format_number(*avg_tokens_per_compression as u64).bright_white()
				),
			));
		}
		if *avg_tokens_per_tool > 0.0 {
			avg_rows.push((
				"output / tool",
				format!("{} tok", format_number(*avg_tokens_per_tool as u64).bright_white()),
			));
		}
		if *avg_tokens_per_response > 0.0 {
			avg_rows.push((
				"output / response",
				format!("{} tok", format_number(*avg_tokens_per_response as u64).bright_white()),
			));
		}
		if *avg_input_tokens > 0.0 {
			avg_rows.push((
				"input / request",
				format!("{} tok", format_number(*avg_input_tokens as u64).bright_white()),
			));
		}
		if !avg_rows.is_empty() {
			block_section("averages");
			let kw = key_width(avg_rows.iter().map(|(k, _)| *k));
			for (k, v) in &avg_rows {
				block_row(k, v, kw);
			}
		}

		// ── compression ───────────────────────────────────────────────
		if let Some(stats) = compression_stats {
			block_section("compression");
			let kw = key_width([
				"runs",
				"messages removed",
				"tokens saved",
				"avg ratio",
				"tokens",
				"throughput",
				"cost",
			]);
			// Runs broken down by kind — same style as the supervisor calls row.
			let total_runs = stats.total_compressions();
			if total_runs > 0 {
				let mut parts = Vec::new();
				if stats.task_compressions > 0 {
					parts.push(format!("{} task", stats.task_compressions));
				}
				if stats.phase_compressions > 0 {
					parts.push(format!("{} phase", stats.phase_compressions));
				}
				if stats.project_compressions > 0 {
					parts.push(format!("{} project", stats.project_compressions));
				}
				if stats.conversation_compressions > 0 {
					parts.push(format!("{} conversation", stats.conversation_compressions));
				}
				let breakdown = if parts.is_empty() {
					format_number(total_runs as u64).bright_white().to_string()
				} else {
					format!(
						"{} {} {}",
						format_number(total_runs as u64).bright_white(),
						dot,
						parts.join(&format!(" {} ", dot))
					)
				};
				block_row("runs", &breakdown, kw);
			}
			if stats.total_messages_removed > 0 {
				block_row(
					"messages removed",
					&format_number(stats.total_messages_removed as u64)
						.bright_green()
						.to_string(),
					kw,
				);
			}
			if stats.total_tokens_saved > 0 {
				block_row(
					"tokens saved",
					&format_number(stats.total_tokens_saved).bright_green().to_string(),
					kw,
				);
			}
			let avg_ratio = stats.avg_compression_ratio() * 100.0;
			if avg_ratio > 0.0 {
				block_row("avg ratio", &format!("{:.1}%", avg_ratio), kw);
			}
			// Compression model's own spend — separate model, so break it out.
			if stats.input_tokens > 0 || stats.output_tokens > 0 {
				block_row(
					"tokens",
					&format!(
						"{} in {} {} out",
						format_number(stats.input_tokens).bright_blue(),
						dot,
						format_number(stats.output_tokens).bright_green(),
					),
					kw,
				);
			}
			if stats.api_time_ms > 0 && stats.output_tokens + stats.reasoning_tokens > 0 {
				// Reasoning tokens are generated in the same request window.
				let tps = (stats.output_tokens + stats.reasoning_tokens) as f64 / (stats.api_time_ms as f64 / 1000.0);
				block_row(
					"throughput",
					&format!(
						"{:.1} tok/s {} {} model time",
						tps,
						dot,
						format_duration(stats.api_time_ms)
					),
					kw,
				);
			}
			if stats.cost > 0.0 {
				block_row("cost", &format!("${:.5}", stats.cost).bright_yellow().to_string(), kw);
			}
		}

		// ── cache ──────────────────────────────────────────────────────
		block_section("cache");
		let kw = key_width([
			"system markers",
			"tool markers",
			"content markers",
			"cache read",
			"cache write",
			"non-cached",
			"keepalive",
		]);
		block_row("system markers", &cache_markers_system.to_string(), kw);
		block_row("tool markers", &cache_markers_tool.to_string(), kw);
		block_row("content markers", &cache_markers_content.to_string(), kw);
		block_row(
			"cache read",
			&format_number(*tokens_cached).bright_magenta().to_string(),
			kw,
		);
		block_row(
			"cache write",
			&format_number(*tokens_cache_write).bright_cyan().to_string(),
			kw,
		);
		block_row(
			"non-cached",
			&format_number(*cache_non_cached_tokens).bright_white().to_string(),
			kw,
		);
		if let Some(report) = keepalive {
			let budget = report.last_budget;
			block_row(
				"keepalive",
				&format!(
					"{} ping(s) {} ${:.5} {} last budget {}/{} ({:?}, {:?} wait)",
					format_number(report.pings_sent).bright_white(),
					dot,
					report.ping_cost,
					dot,
					budget.pings,
					budget.bound,
					budget.basis,
					budget.kind
				),
				kw,
			);
		}

		// ── agents ─────────────────────────────────────────────────────
		if let Some(astats) = agents_stats {
			let get_u64 = |k: &str| astats.get(k).and_then(|v| v.as_u64()).unwrap_or(0);
			let get_f64 = |k: &str| astats.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
			let total_agents = get_u64("total");
			let running = get_u64("running");
			let done = get_u64("done");
			let failed = get_u64("failed");
			let unattached = get_u64("unattached");
			let cancelled = get_u64("cancelled");
			let unpriced = get_u64("unpriced");
			let ag_in = get_u64("tokens_input");
			let ag_out = get_u64("tokens_output");
			let ag_cached = get_u64("tokens_cached");
			let ag_cost = get_f64("total_cost");
			block_section("agents");
			let kw_ag = key_width(["total", "tokens", "cost"]);
			let mut status_parts = vec![format!("{} total", total_agents)];
			if running > 0 {
				status_parts.push(format!("{} running", running).bright_green().to_string());
			}
			if done > 0 {
				status_parts.push(format!("{} done", done));
			}
			if failed > 0 {
				status_parts.push(format!("{} failed", failed).bright_red().to_string());
			}
			if unattached > 0 {
				status_parts.push(format!("{unattached} unattached"));
			}
			if cancelled > 0 {
				status_parts.push(format!("{cancelled} cancelled"));
			}
			block_row("total", &status_parts.join(" · "), kw_ag);
			if ag_in > 0 || ag_out > 0 || ag_cached > 0 {
				let dot = "·".bright_black();
				block_row(
					"tokens",
					&format!(
						"{} in {} {} out {} {} cache rd",
						format_number(ag_in).bright_blue(),
						dot,
						format_number(ag_out).bright_green(),
						dot,
						format_number(ag_cached).bright_magenta(),
					),
					kw_ag,
				);
			}
			if unpriced > 0 {
				block_row("cost", &format!("${ag_cost:.5} known · {unpriced} unpriced"), kw_ag);
			} else if ag_cost > 0.0 {
				block_row("cost", &format!("${ag_cost:.5}").bright_yellow().to_string(), kw_ag);
			}
		}

		if !supervisor_accounting.mechanics.is_empty() {
			block_section_with("supervisor", "this session");
			let terminal_width =
				usize::from(crossterm::terminal::size().map_or(FALLBACK_TERMINAL_WIDTH, |(width, _)| width));
			for line in supervisor_table(supervisor_accounting, terminal_width).lines() {
				block_row_text(line);
			}
		}

		for block in plugins {
			block_section(&block.plugin);
			let kw = key_width(block.rows.iter().map(|row| row.label.as_str()));
			for row in &block.rows {
				block_row(&row.label, &row.value, kw);
			}
		}

		block_close_ok("/info", Some(session_name));
		println!();
	}
}

fn info_timing_rows(timing: &super::InfoTiming) -> Vec<(&'static str, String)> {
	let dot = "·".bright_black();
	let mut rows = Vec::new();
	if timing.requests > 0 {
		rows.push((
			"requests",
			format!(
				"{} {} {} avg",
				timing.requests,
				dot,
				format_duration(timing.avg_request_time_ms)
			),
		));
	}
	if timing.completed_turns > 0 {
		rows.push((
			"turns",
			format!(
				"{} completed {} {} active",
				timing.completed_turns,
				dot,
				format_duration(timing.total_turn_time_ms)
			),
		));
		rows.push((
			"avg turn",
			format!(
				"{} {} {} last",
				format_duration(timing.avg_turn_time_ms),
				dot,
				format_duration(timing.last_turn_time_ms)
			),
		));
	}
	if timing.split_time_ms > 0 {
		rows.extend([
			(
				"main API",
				format_duration(timing.turn_model_time_ms).bright_white().to_string(),
			),
			(
				"supervisor",
				format!(
					"{} blocking {} {:.0}% of turn time",
					format_duration(timing.supervisor_blocking_time_ms).bright_white(),
					dot,
					timing.supervisor_blocking_time_ms as f64 * 100.0 / timing.split_time_ms as f64
				),
			),
			(
				"tools + runtime",
				format_duration(timing.tools_runtime_time_ms).bright_white().to_string(),
			),
		]);
	}
	rows
}

/// `mechanic` is `None` for a row octomind does not know, such as a plugin's own.
fn supervisor_outcome(
	mechanic: Option<crate::session::accounting::report::Mechanic>,
	usage: &crate::session::accounting::report::MechanicUsage,
) -> String {
	use crate::session::accounting::report::Outcome;
	let mut known = Vec::new();
	let mut other = Vec::new();
	for (name, &count) in &usage.outcome {
		if count == 0 {
			continue;
		}
		match Outcome::from_name(name) {
			Some(outcome) => known.push((outcome, count)),
			// A plugin's own outcome is shown as it named it.
			None => other.push(format!("{count} {}", name.replace('_', " "))),
		}
	}
	known.sort_by_key(|(outcome, _)| *outcome);
	let mut parts: Vec<String> = known
		.into_iter()
		.filter_map(|(outcome, count)| known_outcome_text(mechanic, outcome, count))
		.collect();
	parts.extend(other);
	parts.join(" · ")
}

fn known_outcome_text(
	mechanic: Option<crate::session::accounting::report::Mechanic>,
	outcome: crate::session::accounting::report::Outcome,
	count: u64,
) -> Option<String> {
	use crate::session::accounting::report::{Mechanic, Outcome};
	use crate::session::chat::session::utils::format_number;
	let counted = |label: &str| format!("{count} {label}");
	let plural = |singular: &str, plural: &str| counted(if count == 1 { singular } else { plural });
	Some(match outcome {
		Outcome::Runs => plural("run", "runs"),
		Outcome::Pass => plural("pass", "passes"),
		Outcome::Fail => plural("fail", "fails"),
		Outcome::Stall => counted("stalled"),
		Outcome::RefutedGaps => plural("gap refuted", "gaps refuted"),
		Outcome::Reported => plural("finding reported", "findings reported"),
		Outcome::Checked => counted("checked"),
		Outcome::Blocked => counted("blocked"),
		Outcome::Cached => counted("cached"),
		Outcome::Unavailable => counted("unavailable"),
		Outcome::SkippedJudge => counted("skipped judge"),
		Outcome::Condensed => counted("condensed"),
		Outcome::SavedTokens => format!("saved {} tok", format_number(count)),
		Outcome::Items => plural("item", "items"),
		Outcome::Used => counted("used"),
		Outcome::Lessons => plural("lesson", "lessons"),
		Outcome::Experiences => plural("experience", "experiences"),
		Outcome::Orientation => counted("orientation"),
		Outcome::PlanCalls => plural("planner call", "planner calls"),
		Outcome::Skips => plural("skip", "skips"),
		Outcome::Applied => counted(match mechanic {
			Some(Mechanic::Skills | Mechanic::Capabilities) => "activated",
			Some(Mechanic::Recall) => "filtered",
			Some(Mechanic::Compression) => "demoted",
			Some(Mechanic::Taps) => "routed",
			_ => return None,
		}),
		Outcome::DecisionUnavailable => counted("decision unavailable"),
		Outcome::Replaced => return None,
		Outcome::Consolidated => counted("consolidated"),
		Outcome::Archived => counted("archived"),
		Outcome::Advised => counted("advised"),
		Outcome::AdviceSkipped => counted("advice skipped"),
		Outcome::AdviceControl => counted("advice control"),
		Outcome::Readback => counted("readback"),
		Outcome::FormatRepair => counted("format repair"),
	})
}

fn supervisor_table(report: &crate::session::accounting::report::SupervisorReport, terminal_width: usize) -> String {
	use crate::session::accounting::report::{Mechanic, MechanicUsage};
	use crate::session::chat::session::utils::format_number;
	const W_RAIL: usize = 4;
	const W_GAP: usize = 2;
	const W_OUTCOME_INDENT: usize = 2;
	if report.mechanics.is_empty() {
		return String::new();
	}
	// A row that is not in the shape of `MechanicUsage` shows its name and nothing else.
	let mut entries: Vec<(&str, Option<Mechanic>, Option<MechanicUsage>)> = report
		.mechanics
		.iter()
		.map(|(name, row)| {
			(
				name.as_str(),
				Mechanic::from_name(name),
				serde_json::from_value::<MechanicUsage>(row.clone()).ok(),
			)
		})
		.collect();
	// Octomind's own rows first in their usual order, then the others by name (the sort is stable).
	entries.sort_by_key(|(_, mechanic, _)| (mechanic.is_none(), *mechanic));
	let background = entries
		.iter()
		.any(|(_, _, usage)| usage.as_ref().is_some_and(|usage| usage.wall_background_ms > 0));
	let mut headers = vec!["".to_owned(), "chat".into(), "decision".into(), "wall".into()];
	if background {
		headers.push("background".into());
	}
	headers.extend(["API".into(), "tokens in/out".into(), "cost".into(), "outcome".into()]);
	let mut rows = vec![headers];
	for (name, mechanic, usage) in entries {
		let Some(usage) = usage else {
			let mut row = vec![name.to_owned()];
			row.resize(rows[0].len(), String::new());
			rows.push(row);
			continue;
		};
		let chat = if matches!(
			mechanic,
			Some(Mechanic::Skills | Mechanic::Capabilities | Mechanic::Compression | Mechanic::Taps)
		) {
			"–".into()
		} else {
			usage.chat_calls.to_string()
		};
		let decision = if matches!(
			mechanic,
			Some(Mechanic::Resolve | Mechanic::Hindsight | Mechanic::Retention)
		) {
			"–".into()
		} else {
			usage.decision_calls.to_string()
		};
		let mut row = vec![name.into(), chat, decision, format_duration(usage.wall_blocking_ms)];
		if background {
			row.push(format_duration(usage.wall_background_ms));
		}
		if mechanic == Some(Mechanic::Hindsight) {
			row.extend(["–".into(), "local".into(), "–".into()]);
		} else {
			row.extend([
				format_duration(usage.api_ms),
				format!(
					"{} / {}",
					format_number(usage.input_tokens),
					format_number(usage.output_tokens + usage.reasoning_tokens)
				),
				format!("${:.5}", usage.cost),
			]);
		}
		row.push(supervisor_outcome(mechanic, &usage));
		rows.push(row);
	}
	let totals = &report.totals;
	let mut total = vec![
		"total".into(),
		totals.chat_calls.to_string(),
		totals.decision_calls.to_string(),
		format_duration(totals.wall_blocking_ms),
	];
	if background {
		total.push(
			totals
				.wall_background_ms
				.map(format_duration)
				.unwrap_or_else(|| "–".into()),
		);
	}
	total.extend([
		format_duration(totals.api_ms),
		format!(
			"{} / {}",
			format_number(totals.input_tokens),
			format_number(totals.output_tokens + totals.reasoning_tokens)
		),
		format!("${:.5}", totals.cost),
		String::new(),
	]);
	rows.push(total);
	let widths: Vec<usize> = (0..rows[0].len())
		.map(|column| {
			rows.iter()
				.map(|row| row[column].chars().count())
				.max()
				.expect("table header")
		})
		.collect();
	let outcome_column = widths.len() - 1;
	let token_column = outcome_column - 2;
	let cost_column = outcome_column - 1;
	let table_width = widths[..outcome_column].iter().sum::<usize>() + W_GAP * (outcome_column - 1);
	let stacked = W_RAIL + table_width > terminal_width;
	let inline_outcome = W_RAIL + table_width + W_GAP + widths[outcome_column] <= terminal_width;
	let visible_columns = if inline_outcome { widths.len() } else { outcome_column };
	let gap = " ".repeat(W_GAP);
	let stacked_key_width = key_width(rows[0][1..outcome_column].iter());
	let mut lines = Vec::new();
	for (row_index, row) in rows.iter().enumerate() {
		if stacked && row_index == 0 {
			continue;
		}
		if row_index == rows.len() - 1 {
			lines.push(
				"─"
					.repeat(table_width.min(terminal_width.saturating_sub(W_RAIL)))
					.dimmed()
					.to_string(),
			);
		}
		let cells = row[..visible_columns]
			.iter()
			.enumerate()
			.map(|(column, text)| {
				let padded = if stacked {
					text.clone()
				} else if column == 0 {
					format!("{text:<width$}", width = widths[column])
				} else if column == outcome_column {
					text.clone()
				} else {
					format!("{text:>width$}", width = widths[column])
				};
				if row_index == 0 || column == 0 || text.is_empty() || text == "–" || text == "local" {
					padded.bright_black().to_string()
				} else if column == outcome_column {
					padded.dimmed().to_string()
				} else if column == token_column {
					let (input, output) = padded.split_once(" / ").expect("supervisor tokens in / out");
					format!(
						"{} {} {}",
						input.bright_blue(),
						"/".bright_black(),
						output.bright_green()
					)
				} else if column == cost_column {
					padded.bright_yellow().to_string()
				} else {
					padded.bright_white().to_string()
				}
			})
			.collect::<Vec<_>>();
		if stacked {
			lines.push(cells[0].clone());
			for column in 1..outcome_column {
				lines.push(format!(
					"{}{}  {}",
					" ".repeat(W_OUTCOME_INDENT),
					format!("{:<width$}", rows[0][column], width = stacked_key_width).bright_black(),
					cells[column]
				));
			}
		} else {
			lines.push(cells.join(&gap));
		}
		if !inline_outcome && row_index > 0 && !row[outcome_column].is_empty() {
			let mut line = " ".repeat(W_OUTCOME_INDENT);
			for part in row[outcome_column].split(" · ") {
				if line.chars().count() > W_OUTCOME_INDENT {
					if W_RAIL + line.chars().count() + " · ".chars().count() + part.chars().count() > terminal_width {
						lines.push(line.dimmed().to_string());
						line = " ".repeat(W_OUTCOME_INDENT);
					} else {
						line.push_str(" · ");
					}
				}
				line.push_str(part);
			}
			lines.push(line.dimmed().to_string());
		}
	}
	lines.join("\n")
}

pub async fn display_context(output: &CommandOutput, session: &mut super::super::core::ChatSession, config: &Config) {
	if let CommandOutput::Context { filter, .. } = output {
		// Display current session context with filtering (CLI output only)
		session.display_session_context_filtered(config, filter).await;
	}
}

pub fn display_image(output: &CommandOutput) {
	if let CommandOutput::Image {
		image_attached,
		path,
		error,
	} = output
	{
		block_open("/image", None);
		if *image_attached {
			let kw = key_width(["path", "note"]);
			if let Some(p) = path {
				let display_path = if p == "clipboard" { "clipboard" } else { p };
				block_row("path", &display_path.bright_white().to_string(), kw);
			}
			block_row("note", &"will be attached to next message".dimmed().to_string(), kw);
			block_close_ok("/image", Some("attached"));
		} else if let Some(err) = error {
			block_close_err("/image", err);
		} else {
			block_section("usage");
			block_row_text("/image <path_or_url>");
			block_section("examples");
			for ex in &[
				"/image screenshot.png",
				"/image /path/to/image.jpg",
				"/image https://example.com/image.png",
			] {
				block_row_text(&ex.dimmed().to_string());
			}
			block_line(&"Formats: PNG, JPEG, GIF, WebP — or clipboard".dimmed().to_string());
			block_close_ok("/image", Some("usage"));
		}
		println!();
	}
}

pub fn display_video(output: &CommandOutput) {
	if let CommandOutput::Video {
		video_attached,
		path,
		error,
	} = output
	{
		block_open("/video", None);
		if *video_attached {
			let kw = key_width(["path", "note"]);
			if let Some(p) = path {
				block_row("path", &p.bright_white().to_string(), kw);
			}
			block_row("note", &"will be attached to next message".dimmed().to_string(), kw);
			block_close_ok("/video", Some("attached"));
		} else if let Some(err) = error {
			block_close_err("/video", err);
		} else {
			block_section("usage");
			block_row_text("/video <path_or_url>");
			block_section("examples");
			for ex in &[
				"/video recording.mp4",
				"/video /path/to/video.mov",
				"/video https://example.com/video.mp4",
			] {
				block_row_text(&ex.dimmed().to_string());
			}
			block_line(
				&"Formats: MP4, MOV, AVI, WebM, MKV, M4V, 3GP — max 100MB"
					.dimmed()
					.to_string(),
			);
			block_close_ok("/video", Some("usage"));
		}
		println!();
	}
}

pub fn display_prompt(output: &CommandOutput) {
	if let CommandOutput::Prompt { data } = output {
		if let Some(action) = data.get("action").and_then(|v| v.as_str()) {
			match action {
				"list" => {
					if let Some(prompts) = data.get("prompts").and_then(|v| v.as_array()) {
						block_open("/prompt", None);
						if prompts.is_empty() {
							block_line(&"No prompt templates configured.".bright_yellow().to_string());
							block_line(&"Define in the [[prompts]] section of your config.".dimmed().to_string());
							block_close_ok("/prompt", Some("empty"));
						} else {
							block_section("templates");
							let name_width = prompts
								.iter()
								.filter_map(|p| p.get("name").and_then(|v| v.as_str()))
								.map(|n| n.len())
								.max()
								.unwrap_or(0)
								.min(20);
							for prompt in prompts {
								let name = prompt.get("name").and_then(|v| v.as_str()).unwrap_or("");
								let description = prompt.get("description").and_then(|v| v.as_str()).unwrap_or("");
								block_row(name, &description.dimmed().to_string(), name_width);
							}
							block_line(&"Usage: /prompt <template_name>".dimmed().to_string());
							block_close_ok("/prompt", Some(&format!("{} template(s)", prompts.len())));
						}
						println!();
					}
				}
				"execute" => {
					block_open("/prompt", None);
					if let Some(true) = data.get("success").and_then(|v| v.as_bool()) {
						if let Some(name) = data.get("prompt_name").and_then(|v| v.as_str()) {
							let kw = key_width(["applied"]);
							block_row("applied", &name.bright_green().to_string(), kw);
							block_close_ok("/prompt", Some(name));
						} else {
							block_close_ok("/prompt", None);
						}
					} else if let Some(error) = data.get("error").and_then(|v| v.as_str()) {
						if let Some(available) = data.get("available_prompts").and_then(|v| v.as_array()) {
							if !available.is_empty() {
								block_section("available");
								for prompt in available {
									if let Some(name) = prompt.as_str() {
										block_row_text(&name.dimmed().to_string());
									}
								}
							}
						}
						block_close_err("/prompt", error);
					}
					println!();
				}
				_ => {}
			}
		}
	}
}

pub fn display_done(output: &CommandOutput) {
	if let CommandOutput::Done {
		done,
		memorized,
		summarized,
		saved,
	} = output
	{
		if *done {
			block_open("/done", None);
			let kw = key_width(["memorized", "summarized", "saved"]);
			if let Some(true) = memorized {
				block_row("memorized", &"insights persisted".dimmed().to_string(), kw);
			}
			if let Some(true) = summarized {
				block_row("summarized", &"session compressed".dimmed().to_string(), kw);
			}
			if let Some(true) = saved {
				block_row("saved", &"session written to disk".dimmed().to_string(), kw);
			}
			block_line(&"Layered processing reset for next task.".bright_cyan().to_string());
			block_close_ok("/done", Some("task finalized"));
		}
		println!();
	}
}

pub fn display_run(output: &CommandOutput, config: &Config, role: &str) {
	use crate::session::chat::assistant_output::print_assistant_response;

	if let CommandOutput::Run {
		command_executed: _,
		data,
	} = output
	{
		if let Some(action) = data.get("action").and_then(|v| v.as_str()) {
			match action {
				"list" => {
					if let Some(commands) = data.get("commands").and_then(|v| v.as_array()) {
						block_open("/run", None);
						if commands.is_empty() {
							block_line(&"No command layers configured.".bright_yellow().to_string());
							block_line(
								&"Define in the global [[commands]] section of your config."
									.dimmed()
									.to_string(),
							);
							block_close_ok("/run", Some("empty"));
						} else {
							block_section("commands");
							for cmd in commands {
								if let Some(name) = cmd.as_str() {
									block_row_text(&format!("{} {}", "/run".cyan(), name.bright_yellow()));
								}
							}
							block_line(&"Usage: /run <command_name>".dimmed().to_string());
							block_close_ok("/run", Some(&format!("{} command(s)", commands.len())));
						}
						println!();
					}
				}
				"execute" => {
					if let Some(false) = data.get("success").and_then(|v| v.as_bool()) {
						block_open("/run", None);
						if let Some(available) = data.get("available_commands").and_then(|v| v.as_array()) {
							if !available.is_empty() {
								block_section("available");
								for cmd in available {
									if let Some(name) = cmd.as_str() {
										block_row_text(&name.dimmed().to_string());
									}
								}
							}
						}
						let error = data.get("error").and_then(|v| v.as_str()).unwrap_or("unknown error");
						block_close_err("/run", error);
						println!();
					} else if let Some(true) = data.get("success").and_then(|v| v.as_bool()) {
						// Print the result using markdown-aware formatting
						if let Some(result) = data.get("result").and_then(|v| v.as_str()) {
							println!();
							print_assistant_response(result, config, role, &None);
							println!();
						}
					}
				}
				_ => {}
			}
		}
	}
}

pub fn display_mcp(output: &CommandOutput) {
	if let CommandOutput::Mcp { data, .. } = output {
		let subcommand = data.get("subcommand").and_then(|v| v.as_str()).unwrap_or("");

		match subcommand {
			"list" => display_mcp_list(data),
			"info" => display_mcp_info(data),
			"full" => display_mcp_full(data),
			"health" => display_mcp_health(data),
			"dump" => display_mcp_dump(data),
			"validate" => display_mcp_validate(data),
			"invalid" => display_mcp_invalid(data),
			_ => {
				block_open("/mcp", None);
				if let Some(message) = data.get("message").and_then(|v| v.as_str()) {
					block_line(message);
				}
				block_close_ok("/mcp", None);
				println!();
			}
		}
	}
}

/// Format MCP server health into a glyph + label for inline display.
fn mcp_health_display(health: &str) -> String {
	match health {
		"running" => "✓ running".bright_green().to_string(),
		"dead" => "✗ dead".bright_red().to_string(),
		"restarting" => "↻ restarting".bright_yellow().to_string(),
		"failed" => "✗ failed".bright_red().to_string(),
		"unreachable" => "✗ auth failed".bright_red().to_string(),
		other => other.normal().to_string(),
	}
}

fn display_mcp_list(data: &serde_json::Value) {
	block_open("/mcp list", None);
	if let Some(servers) = data.get("servers").and_then(|v| v.as_object()) {
		if servers.is_empty() {
			block_line(&"No tools available.".yellow().to_string());
			block_close_ok("/mcp list", Some("empty"));
		} else {
			let mut total_tools = 0usize;
			for (server_name, tools) in servers {
				block_section(server_name);
				if let Some(tool_array) = tools.as_array() {
					for tool in tool_array {
						if let Some(tool_name) = tool.as_str() {
							block_row_text(&tool_name.bright_white().to_string());
							total_tools += 1;
						}
					}
				}
			}
			block_line(
				&"Use '/mcp info' for descriptions or '/mcp full' for parameters."
					.dimmed()
					.to_string(),
			);
			block_close_ok(
				"/mcp list",
				Some(&format!("{} server(s) · {} tool(s)", servers.len(), total_tools)),
			);
		}
	} else {
		block_close_ok("/mcp list", Some("empty"));
	}
	println!();
}

fn render_mcp_servers(data: &serde_json::Value) -> usize {
	let Some(servers) = data.get("servers").and_then(|v| v.as_array()) else {
		return 0;
	};
	if servers.is_empty() {
		return 0;
	}
	let server_count = servers.len();
	block_section("servers");
	for server in servers {
		let name = server.get("name").and_then(|v| v.as_str()).unwrap_or("unknown");
		let health = server.get("health").and_then(|v| v.as_str()).unwrap_or("unknown");
		let conn_type = server
			.get("connection_type")
			.and_then(|v| v.as_str())
			.unwrap_or("unknown");
		let restart_count = server.get("restart_count").and_then(|v| v.as_u64()).unwrap_or(0);
		let consecutive_failures = server.get("consecutive_failures").and_then(|v| v.as_u64()).unwrap_or(0);

		block_row_text(&format!(
			"{}  {}  {}{}",
			name.bright_white().bold(),
			mcp_health_display(health),
			format!("({})", conn_type).dimmed(),
			if restart_count > 0 {
				format!(" · restarts: {} · failures: {}", restart_count, consecutive_failures)
					.dimmed()
					.to_string()
			} else {
				String::new()
			},
		));
		if let Some(tools) = server.get("tools").and_then(|v| v.as_array()) {
			let tool_names: Vec<&str> = tools.iter().filter_map(|t| t.as_str()).collect();
			if !tool_names.is_empty() {
				block_row_text(&format!("  configured: {}", tool_names.join(", ")).dimmed().to_string());
			}
		}
	}
	server_count
}

fn display_mcp_info(data: &serde_json::Value) {
	block_open("/mcp info", None);

	if let Some(message) = data.get("message").and_then(|v| v.as_str()) {
		block_line(&message.yellow().to_string());
		block_close_ok("/mcp info", None);
		println!();
		return;
	}

	// Server status section
	let server_count = render_mcp_servers(data);

	// Tools section
	let mut total_tools = 0usize;
	if let Some(tools) = data.get("tools").and_then(|v| v.as_object()) {
		if tools.is_empty() {
			block_section("tools");
			block_row_text(&"No tools available.".yellow().to_string());
		} else {
			for (server_name, tool_list) in tools {
				block_section(&format!("tools · {}", server_name));
				if let Some(tool_array) = tool_list.as_array() {
					let name_width = tool_array
						.iter()
						.filter_map(|t| t.get("name").and_then(|v| v.as_str()))
						.map(|n| n.len())
						.max()
						.unwrap_or(0)
						.min(24);
					for tool in tool_array {
						let name = tool.get("name").and_then(|v| v.as_str()).unwrap_or("unknown");
						let desc = tool.get("description").and_then(|v| v.as_str()).unwrap_or("");
						block_row(name, &desc.dimmed().to_string(), name_width);
						total_tools += 1;
					}
				}
			}
		}
	}

	block_line(
		&"Use '/mcp list' for names only or '/mcp full' for parameters."
			.dimmed()
			.to_string(),
	);
	block_close_ok(
		"/mcp info",
		Some(&format!("{} server(s) · {} tool(s)", server_count, total_tools)),
	);
	println!();
}

fn display_mcp_full(data: &serde_json::Value) {
	block_open("/mcp full", None);

	if let Some(msg) = data.get("message").and_then(|v| v.as_str()) {
		block_line(&msg.yellow().to_string());
		block_close_ok("/mcp full", None);
		println!();
		return;
	}

	// Server status section
	let server_count = render_mcp_servers(data);

	// Tools with parameters
	let mut total_tools = 0usize;
	if let Some(tools_by_server) = data.get("tools").and_then(|v| v.as_object()) {
		if tools_by_server.is_empty() {
			block_section("tools");
			block_row_text(&"No tools available.".yellow().to_string());
		} else {
			for (server_name, tools) in tools_by_server {
				block_section(&format!("tools · {}", server_name));
				if let Some(tools_arr) = tools.as_array() {
					for tool in tools_arr {
						let name = tool.get("name").and_then(|v| v.as_str()).unwrap_or("");
						let desc = tool.get("description").and_then(|v| v.as_str()).unwrap_or("");
						block_row_text(&name.bright_white().bold().to_string());
						if !desc.is_empty() {
							block_row_text(&format!("  {}", desc.dimmed()));
						}
						if let Some(params) = tool.get("parameters") {
							if let Some(props) = params.get("properties").and_then(|v| v.as_object()) {
								if !props.is_empty() {
									let required: std::collections::HashSet<String> = params
										.get("required")
										.and_then(|r| r.as_array())
										.map(|arr| {
											arr.iter().filter_map(|v| v.as_str()).map(|s| s.to_string()).collect()
										})
										.unwrap_or_default();
									for (param_name, param_info) in props {
										let marker = if required.contains(param_name) {
											"*".bright_red().to_string()
										} else {
											" ".normal().to_string()
										};
										let ptype = param_info.get("type").and_then(|v| v.as_str()).unwrap_or("any");
										let pdesc =
											param_info.get("description").and_then(|v| v.as_str()).unwrap_or("");
										let suffix = if !pdesc.is_empty() {
											format!(" — {}", pdesc).dimmed().to_string()
										} else {
											String::new()
										};
										block_row_text(&format!(
											"  {}{}: {}{}",
											marker,
											param_name.bright_cyan(),
											ptype.yellow(),
											suffix,
										));
										if let Some(enum_vals) = param_info.get("enum").and_then(|v| v.as_array()) {
											let vals: Vec<&str> = enum_vals.iter().filter_map(|v| v.as_str()).collect();
											if !vals.is_empty() {
												block_row_text(&format!(
													"      options: {}",
													vals.join(", ").bright_black()
												));
											}
										}
										if let Some(default_val) = param_info.get("default") {
											block_row_text(&format!(
												"      default: {}",
												default_val.to_string().bright_black()
											));
										}
									}
								}
							} else if *params != serde_json::json!({}) {
								block_row_text(&format!("  schema: {}", params.to_string().dimmed()));
							}
						}
						total_tools += 1;
					}
				}
			}
			block_blank();
			block_line(
				&format!("Legend: {} required parameter", "*".bright_red())
					.dimmed()
					.to_string(),
			);
		}
	}

	block_close_ok(
		"/mcp full",
		Some(&format!("{} server(s) · {} tool(s)", server_count, total_tools)),
	);
	println!();
}

fn display_mcp_health(data: &serde_json::Value) {
	block_open("/mcp health", None);

	if let Some(msg) = data.get("message").and_then(|v| v.as_str()) {
		block_line(&msg.yellow().to_string());
		block_close_ok("/mcp health", None);
		println!();
		return;
	}

	let monitor_running = data.get("monitor_running").and_then(|v| v.as_bool()).unwrap_or(false);
	let kw = key_width(["monitor"]);
	block_row(
		"monitor",
		&if monitor_running {
			"running".bright_green().to_string()
		} else {
			"stopped".bright_red().to_string()
		},
		kw,
	);

	if let Some(error) = data.get("error").and_then(|v| v.as_str()) {
		block_close_err("/mcp health", error);
		println!();
		return;
	}

	let mut count = 0usize;
	if let Some(servers) = data.get("servers").and_then(|v| v.as_array()) {
		if !servers.is_empty() {
			block_section("servers");
			for server in servers {
				let name = server.get("name").and_then(|v| v.as_str()).unwrap_or("");
				let health = server.get("health").and_then(|v| v.as_str()).unwrap_or("");
				let restart_count = server.get("restart_count").and_then(|v| v.as_u64()).unwrap_or(0);
				let failures = server.get("consecutive_failures").and_then(|v| v.as_u64()).unwrap_or(0);
				let last = server.get("last_checked_secs_ago").and_then(|v| v.as_u64());

				let mut extras = Vec::new();
				if restart_count > 0 {
					extras.push(format!("restarts: {}", restart_count));
				}
				if failures > 0 {
					extras.push(format!("failures: {}", failures));
				}
				if let Some(secs) = last {
					extras.push(format!("checked {}s ago", secs));
				}
				let extras_str = if extras.is_empty() {
					String::new()
				} else {
					format!(" · {}", extras.join(" · ")).dimmed().to_string()
				};
				block_row_text(&format!(
					"{}  {}{}",
					name.bright_white().bold(),
					mcp_health_display(health),
					extras_str,
				));
				count += 1;
			}
		}
	}

	block_line(
		&"Dead servers will be automatically restarted by the monitor."
			.dimmed()
			.to_string(),
	);
	block_close_ok("/mcp health", Some(&format!("{} server(s)", count)));
	println!();
}

fn display_mcp_dump(data: &serde_json::Value) {
	block_open("/mcp dump", None);
	if let Some(tools) = data.get("tools").and_then(|v| v.as_array()) {
		if tools.is_empty() {
			block_line(&"No tools available.".yellow().to_string());
			block_close_ok("/mcp dump", Some("empty"));
		} else {
			for (i, tool) in tools.iter().enumerate() {
				let name = tool.get("name").and_then(|v| v.as_str()).unwrap_or("");
				block_section(&format!("{}. {}", i + 1, name));
				let json = serde_json::to_string_pretty(tool).unwrap_or_default();
				for line in json.lines() {
					block_row_text(line);
				}
			}
			block_close_ok("/mcp dump", Some(&format!("{} tool(s)", tools.len())));
		}
	} else {
		block_close_ok("/mcp dump", Some("empty"));
	}
	println!();
}

fn display_mcp_validate(data: &serde_json::Value) {
	block_open("/mcp validate", None);

	let tools = match data.get("tools").and_then(|v| v.as_array()) {
		Some(t) if !t.is_empty() => t,
		_ => {
			block_line(&"No tools available to validate.".yellow().to_string());
			block_close_ok("/mcp validate", Some("empty"));
			println!();
			return;
		}
	};

	let mut valid_count = 0usize;
	let mut invalid_count = 0usize;
	for tool in tools {
		let name = tool.get("name").and_then(|v| v.as_str()).unwrap_or("");
		let valid = tool.get("valid").and_then(|v| v.as_bool()).unwrap_or(false);
		if valid {
			block_row_text(&format!("{} {}", "✓".bright_green(), name.bright_white()));
			valid_count += 1;
		} else {
			block_row_text(&format!("{} {}", "✗".bright_red(), name.bright_red()));
			if let Some(issues) = tool.get("issues").and_then(|v| v.as_array()) {
				for issue in issues {
					if let Some(s) = issue.as_str() {
						block_row_text(&format!("    {} {}", "-".dimmed(), s.yellow()));
					}
				}
			}
			invalid_count += 1;
		}
	}

	let all_valid = data.get("all_valid").and_then(|v| v.as_bool()).unwrap_or(false);
	if all_valid {
		block_close_ok("/mcp validate", Some(&format!("all {} schema(s) valid", valid_count)));
	} else {
		block_close_err(
			"/mcp validate",
			&format!("{} invalid, {} valid", invalid_count, valid_count),
		);
	}
	println!();
}

fn display_mcp_invalid(_data: &serde_json::Value) {
	block_open("/mcp", None);
	block_line(&"Invalid subcommand.".bright_red().to_string());
	block_section("subcommands");
	let entries: &[(&str, &str)] = &[
		("list", "Show tool names only"),
		("info", "Show server status and tools (default)"),
		("full", "Show full details including parameters"),
		("health", "Check server health and attempt restart"),
		("dump", "Dump raw tool definitions in JSON"),
		("validate", "Validate tool schema definitions"),
	];
	let kw = key_width(entries.iter().map(|(k, _)| *k));
	for (name, desc) in entries {
		block_row(name, &desc.dimmed().to_string(), kw);
	}
	block_close_err("/mcp", "unknown subcommand");
	println!();
}

/// `15m`, `1h 15m`, `3h` — time the way people read it, not `0.4h`.
fn format_minutes(minutes: f64) -> String {
	let total = minutes.round() as u64;
	let per_hour = MIN_PER_HOUR as u64;
	match (total / per_hour, total % per_hour) {
		(0, minutes) => format!("{}m", minutes),
		(hours, 0) => format!("{}h", hours),
		(hours, minutes) => format!("{}h {}m", hours, minutes),
	}
}

fn number(value: &serde_json::Value, key: &str) -> f64 {
	value[key].as_f64().unwrap_or(0.0)
}

fn is_set(value: &serde_json::Value, key: &str) -> bool {
	value[key].as_bool() == Some(true)
}

fn timing_sessions(timing: &serde_json::Value) -> &[serde_json::Value] {
	timing["sessions"].as_array().map(Vec::as_slice).unwrap_or_default()
}

/// Share of the changed lines whose reading time was spent; `–` when nothing
/// changed.
fn read_cell(value: &serde_json::Value) -> String {
	let lines = number(value, "lines");
	if lines > 0.0 {
		format!("{:.0}%", 100.0 * number(value, "lines_read") / lines)
	} else {
		"–".to_string()
	}
}

fn lines_summary(lines: f64, lines_read: f64) -> String {
	if lines > 0.0 {
		format!("{} lines changed, {:.0}% read", lines, 100.0 * lines_read / lines)
	} else {
		"no code changed".to_string()
	}
}

fn rubber_stamps(timing: &serde_json::Value) -> usize {
	timing_sessions(timing)
		.iter()
		.filter_map(|session| session["turns"].as_array())
		.flatten()
		.filter(|turn| is_set(turn, "rubber_stamp"))
		.count()
}

fn rubber_stamp_flag(count: usize) -> String {
	format!(
		"{} large change(s) approved before even the agent's summary could be read",
		count
	)
}

fn display_flags(flags: Vec<String>) {
	for flag in flags {
		block_line(&format!("⚠ {}", flag).bright_red().to_string());
	}
}

/// Where the human time of one or more serialized `timing::Timing`s went.
fn display_time_split(timings: &[&serde_json::Value], suffix: &str) {
	let time: f64 = timings.iter().map(|t| number(t, "time_min")).sum();
	let code: f64 = timings.iter().map(|t| number(t, "code_min")).sum();
	let wait: f64 = timings
		.iter()
		.flat_map(|t| timing_sessions(t))
		.map(|session| number(session, "wait_min"))
		.sum();
	block_line(&format!(
		"{} {}{}  {}",
		"human ".bright_black(),
		format_minutes(time),
		suffix,
		format!(
			"code review {} · dialog/behavior {} · waiting {}",
			format_minutes(code),
			format_minutes(time - code - wait),
			format_minutes(wait)
		)
		.dimmed(),
	));
}

/// Timesheet lines and burnout flags under a single-session or single-day
/// table, from a serialized `timing::Timing`.
fn display_timing_summary(timing: &serde_json::Value) {
	display_time_split(&[timing], "");
	block_line(&format!(
		"{} {:.2} of {:.0} DHE · {}",
		"energy".bright_black(),
		number(timing, "energy_dhe"),
		number(timing, "budget_dhe"),
		lines_summary(number(timing, "lines"), number(timing, "lines_read")),
	));

	let mut flags = Vec::new();
	let stamps = rubber_stamps(timing);
	if stamps > 0 {
		flags.push(rubber_stamp_flag(stamps));
	}
	if is_set(timing, "long_block") {
		flags.push(format!(
			"{} deep block without a {:.0}m break",
			format_minutes(number(timing, "longest_block_min")),
			BREAK_MIN
		));
	}
	if is_set(timing, "over_budget") {
		flags.push("energy over the daily budget".to_string());
	}
	display_flags(flags);
}

/// Period totals and how many days tripped each flag, from the days of a
/// `ReportPeriod`.
fn display_period_summary(days: &[serde_json::Value]) {
	let timings: Vec<&serde_json::Value> = days.iter().map(|day| &day["timing"]).collect();
	display_time_split(&timings, &format!(" over {} day(s)", days.len()));
	let sum = |key: &str| timings.iter().map(|t| number(t, key)).sum::<f64>();
	let energy = sum("energy_dhe");
	block_line(&format!(
		"{} {:.2} DHE, {:.2} a day of {:.0} · {}",
		"energy".bright_black(),
		energy,
		energy / days.len() as f64,
		number(timings[0], "budget_dhe"),
		lines_summary(sum("lines"), sum("lines_read")),
	));

	let days_with = |key: &str| timings.iter().filter(|t| is_set(t, key)).count();
	let mut flags = Vec::new();
	let stamps: usize = timings.iter().map(|t| rubber_stamps(t)).sum();
	if stamps > 0 {
		flags.push(rubber_stamp_flag(stamps));
	}
	let long_blocks = days_with("long_block");
	if long_blocks > 0 {
		flags.push(format!(
			"deep block without a {:.0}m break on {} day(s)",
			BREAK_MIN, long_blocks
		));
	}
	let over_budget = days_with("over_budget");
	if over_budget > 0 {
		flags.push(format!("energy over the daily budget on {} day(s)", over_budget));
	}
	display_flags(flags);
}

const W_TIME: usize = 7;
const W_ENERGY: usize = 5;
const W_LINES: usize = 5;
const W_READ: usize = 6;

/// `human  code  DHE  lines  read` cells of an aggregated row: a session, a
/// day or a project.
fn time_cells(value: &serde_json::Value) -> String {
	format!(
		"{}  {:>W_TIME$}  {}  {:>W_LINES$}  {:>W_READ$}",
		format!("{:>W_TIME$}", format_minutes(number(value, "time_min"))).bright_cyan(),
		format_minutes(number(value, "code_min")),
		format!("{:>W_ENERGY$.2}", number(value, "energy_dhe")).bright_magenta(),
		number(value, "lines"),
		read_cell(value),
	)
}

fn time_headers() -> String {
	format!(
		"{:>W_TIME$}  {:>W_TIME$}  {:>W_ENERGY$}  {:>W_LINES$}  {:>W_READ$}",
		"human", "code", "DHE", "lines", "read"
	)
}

fn time_dividers() -> String {
	[W_TIME, W_TIME, W_ENERGY, W_LINES, W_READ]
		.map(|width| "─".repeat(width))
		.join("  ")
}

/// One row per session of a single day.
fn display_day_sessions(day: &serde_json::Value) {
	const W_NUM: usize = 3;
	const W_SESSION: usize = 40;
	const W_TURNS: usize = 5;

	block_line(
		&format!(
			"{:>W_NUM$}  {:<W_SESSION$}  {:>W_TURNS$}  {}",
			"#",
			"session",
			"turns",
			time_headers()
		)
		.bright_black()
		.to_string(),
	);
	let divider = format!(
		"{}  {}  {}  {}",
		"─".repeat(W_NUM),
		"─".repeat(W_SESSION),
		"─".repeat(W_TURNS),
		time_dividers()
	)
	.bright_black()
	.to_string();
	block_line(&divider);

	let names = day["sessions"].as_array().map(Vec::as_slice).unwrap_or_default();
	let timings = timing_sessions(&day["timing"]);
	for (i, (name, session)) in names.iter().zip(timings).enumerate() {
		let turns = session["turns"].as_array().map_or(0, Vec::len);
		let name: String = name.as_str().unwrap_or_default().chars().take(W_SESSION).collect();
		block_line(&format!(
			"{}  {:<W_SESSION$}  {:>W_TURNS$}  {}",
			format!("{:>W_NUM$}", i + 1).bright_white(),
			name,
			turns,
			time_cells(session),
		));
	}
	block_line(&divider);
}

/// One row per day, energy red over the daily budget, with the day's projects.
fn display_day_rows(days: &[serde_json::Value]) {
	const W_DATE: usize = 10;

	block_line(
		&format!("{:<W_DATE$}  {}  projects", "date", time_headers())
			.bright_black()
			.to_string(),
	);
	let divider = format!("{}  {}", "─".repeat(W_DATE), time_dividers())
		.bright_black()
		.to_string();
	block_line(&divider);

	for day in days {
		let timing = &day["timing"];
		let projects = day["projects"]
			.as_array()
			.map(Vec::as_slice)
			.unwrap_or_default()
			.iter()
			.map(|project| {
				format!(
					"{} {}",
					project["project"].as_str().unwrap_or_default(),
					format_minutes(number(project, "time_min"))
				)
			})
			.collect::<Vec<_>>()
			.join(", ");
		let date = day["date"].as_str().unwrap_or_default();
		let date = if is_set(timing, "over_budget") {
			format!("{:<W_DATE$}", date).bright_red()
		} else {
			format!("{:<W_DATE$}", date).normal()
		};
		block_line(&format!("{}  {}  {}", date, time_cells(timing), projects.dimmed(),));
	}
	block_line(&divider);
}

/// Period totals per project, most time first.
fn display_project_totals(projects: &serde_json::Value) {
	const W_PROJECT: usize = 24;

	block_line(
		&format!("{:<W_PROJECT$}  {}", "project", time_headers())
			.bright_black()
			.to_string(),
	);
	for project in projects.as_array().map(Vec::as_slice).unwrap_or_default() {
		let name: String = project["project"]
			.as_str()
			.unwrap_or_default()
			.chars()
			.take(W_PROJECT)
			.collect();
		block_line(&format!("{:<W_PROJECT$}  {}", name, time_cells(project)));
	}
}

pub fn display_report_period(output: &CommandOutput) {
	let CommandOutput::ReportPeriod {
		period,
		project,
		days,
		projects,
	} = output
	else {
		return;
	};
	let scope = match project {
		Some(project) => format!("{} · {}", period, project),
		None => period.clone(),
	};
	block_open("/report", Some(&scope));
	if days.is_empty() {
		block_line(
			&format!("No interactive turns recorded this {}.", period)
				.yellow()
				.to_string(),
		);
		block_close_ok("/report", Some("empty"));
		println!();
		return;
	}

	if period == "day" {
		display_day_sessions(&days[0]);
		display_project_totals(projects);
		display_timing_summary(&days[0]["timing"]);
	} else {
		display_day_rows(days);
		display_project_totals(projects);
		display_period_summary(days);
	}

	let minutes: f64 = days.iter().map(|day| number(&day["timing"], "time_min")).sum();
	block_close_ok("/report", Some(&format!("{} · {}", scope, format_minutes(minutes))));
	println!();
}

pub fn display_report(output: &CommandOutput, _config: &Config) {
	use crate::session::chat::formatting::format_duration;

	// Column widths — chosen to fit ~122 chars including the rail prefix.
	const W_NUM: usize = 3;
	const W_REQUEST: usize = crate::session::report::REQUEST_CELL_WIDTH;
	const W_COST: usize = 9;
	const W_TOOLS: usize = 5;
	const W_TASK: usize = 6;
	const W_AI: usize = 6;
	const W_PROC: usize = 6;

	// Truncate to a single line of `max` chars, collapsing newlines to spaces
	// so multi-line user prompts don't break the table layout.
	fn cell_text(s: &str, max: usize) -> String {
		let flat: String = s
			.chars()
			.map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c })
			.collect();
		// Collapse runs of whitespace.
		let mut compact = String::with_capacity(flat.len());
		let mut prev_space = false;
		for c in flat.chars() {
			let is_space = c == ' ';
			if is_space && prev_space {
				continue;
			}
			compact.push(c);
			prev_space = is_space;
		}
		let compact = compact.trim();
		if compact.chars().count() > max {
			format!("{}…", compact.chars().take(max - 1).collect::<String>())
		} else {
			compact.to_string()
		}
	}

	// Pad to width counting char count (not bytes) so non-ASCII titles align.
	fn pad_left(s: &str, w: usize) -> String {
		let n = s.chars().count();
		if n >= w {
			s.to_string()
		} else {
			format!("{}{}", s, " ".repeat(w - n))
		}
	}
	fn pad_right(s: &str, w: usize) -> String {
		let n = s.chars().count();
		if n >= w {
			s.to_string()
		} else {
			format!("{}{}", " ".repeat(w - n), s)
		}
	}

	if let CommandOutput::Report { entries, totals } = output {
		block_open("/report", None);

		if entries.is_empty() {
			block_line(&"No requests recorded yet.".yellow().to_string());
			block_close_ok("/report", Some("empty"));
			println!();
			return;
		}

		// Header row + divider — both on the rail.
		let header = format!(
			"{}  {}  {}  {}  {}  {}  {}  {}  {}  {}  {}",
			pad_right("#", W_NUM).bright_black(),
			pad_left("request", W_REQUEST).bright_black(),
			pad_right("cost", W_COST).bright_black(),
			pad_right("tools", W_TOOLS).bright_black(),
			pad_right("task", W_TASK).bright_black(),
			pad_right("ai", W_AI).bright_black(),
			pad_right("proc", W_PROC).bright_black(),
			pad_right("human", W_TIME).bright_black(),
			pad_right("DHE", W_ENERGY).bright_black(),
			pad_right("lines", W_LINES).bright_black(),
			pad_right("read", W_READ).bright_black(),
		);
		block_line(&header);
		let divider = format!(
			"{}  {}  {}  {}  {}  {}  {}  {}  {}  {}  {}",
			"─".repeat(W_NUM),
			"─".repeat(W_REQUEST),
			"─".repeat(W_COST),
			"─".repeat(W_TOOLS),
			"─".repeat(W_TASK),
			"─".repeat(W_AI),
			"─".repeat(W_PROC),
			"─".repeat(W_TIME),
			"─".repeat(W_ENERGY),
			"─".repeat(W_LINES),
			"─".repeat(W_READ),
		);
		block_line(&divider.bright_black().to_string());

		// Data rows.
		for (i, entry) in entries.iter().enumerate() {
			let user_request = entry.get("user_request").and_then(|v| v.as_str()).unwrap_or("");
			let cost = entry.get("cost").and_then(|v| v.as_str()).unwrap_or("$0");
			let tool_calls = entry.get("tool_calls").and_then(|v| v.as_u64()).unwrap_or(0);
			let task_time = entry.get("task_time").and_then(|v| v.as_str()).unwrap_or("0ms");
			let ai_time = entry.get("ai_time").and_then(|v| v.as_str()).unwrap_or("0ms");
			let processing_time = entry.get("processing_time").and_then(|v| v.as_str()).unwrap_or("0ms");

			let human = entry
				.get("human_time_min")
				.and_then(|v| v.as_f64())
				.map_or_else(|| "-".to_string(), format_minutes);
			let energy = entry
				.get("energy_dhe")
				.and_then(|v| v.as_f64())
				.map_or_else(|| "-".to_string(), |dhe| format!("{:.2}", dhe));
			let lines = entry.get("lines").and_then(|v| v.as_u64());
			// Lines are read before the next message; the last answer's are
			// unread until one follows.
			let read = match (lines, entry.get("read_share").and_then(|v| v.as_f64())) {
				(Some(0) | None, _) => "–".to_string(),
				(Some(_), None) => "unread".to_string(),
				(Some(_), Some(share)) => format!("{:.0}%", 100.0 * share),
			};

			let mut row = format!(
				"{}  {}  {}  {}  {}  {}  {}  {}  {}  {}  {}",
				pad_right(&(i + 1).to_string(), W_NUM).bright_white(),
				pad_left(&cell_text(user_request, W_REQUEST), W_REQUEST),
				pad_right(cost, W_COST).bright_yellow(),
				pad_right(&tool_calls.to_string(), W_TOOLS),
				pad_right(task_time, W_TASK),
				pad_right(ai_time, W_AI),
				pad_right(processing_time, W_PROC),
				pad_right(&human, W_TIME).bright_cyan(),
				pad_right(&energy, W_ENERGY).bright_magenta(),
				pad_right(&lines.map_or_else(|| "-".to_string(), |l| l.to_string()), W_LINES),
				pad_right(&read, W_READ),
			);
			if entry.get("rubber_stamp").and_then(|v| v.as_bool()) == Some(true) {
				row.push_str(&format!("  {}", "⚠ rubber-stamp".bright_red()));
			}
			block_line(&row);
		}

		// Footer divider + Σ row.
		block_line(&divider.bright_black().to_string());

		let total_cost = totals.get("total_cost").and_then(|v| v.as_f64()).unwrap_or(0.0);
		let total_tool_calls = totals.get("total_tool_calls").and_then(|v| v.as_u64()).unwrap_or(0);
		let total_task = totals.get("total_task_time_ms").and_then(|v| v.as_u64()).unwrap_or(0);
		let total_ai = totals.get("total_ai_time_ms").and_then(|v| v.as_u64()).unwrap_or(0);
		let total_proc = totals
			.get("total_processing_time_ms")
			.and_then(|v| v.as_u64())
			.unwrap_or(0);
		let timing = &totals["timing"];
		let totals_row = format!(
			"{}  {}  {}  {}  {}  {}  {}  {}  {}  {}  {}",
			pad_right("Σ", W_NUM).bright_cyan(),
			pad_left(&format!("{} request(s)", entries.len()), W_REQUEST).dimmed(),
			pad_right(&format!("${:.5}", total_cost), W_COST).bright_yellow(),
			pad_right(&total_tool_calls.to_string(), W_TOOLS),
			pad_right(&format_duration(total_task), W_TASK),
			pad_right(&format_duration(total_ai), W_AI),
			pad_right(&format_duration(total_proc), W_PROC),
			pad_right(&format_minutes(number(timing, "time_min")), W_TIME).bright_cyan(),
			pad_right(&format!("{:.2}", number(timing, "energy_dhe")), W_ENERGY).bright_magenta(),
			pad_right(&number(timing, "lines").to_string(), W_LINES),
			pad_right(&read_cell(timing), W_READ),
		);
		block_line(&totals_row);
		display_timing_summary(timing);

		block_close_ok(
			"/report",
			Some(&format!("{} request(s) · ${:.5}", entries.len(), total_cost)),
		);
		println!();
	}
}

pub fn display_list(output: &CommandOutput, _config: &Config) {
	// Column widths chosen to fit ~110 chars with rail prefix.
	const W_MARK: usize = 1;
	const W_NAME: usize = 28;
	const W_TITLE: usize = 24;
	const W_CREATED: usize = 16;
	const W_MODEL: usize = 20;
	const W_TOKENS: usize = 8;
	const W_COST: usize = 9;

	fn truncate_cell(s: &str, max: usize) -> String {
		if s.chars().count() > max {
			format!("{}…", s.chars().take(max - 1).collect::<String>())
		} else {
			s.to_string()
		}
	}
	fn pad_left(s: &str, w: usize) -> String {
		let n = s.chars().count();
		if n >= w {
			s.to_string()
		} else {
			format!("{}{}", s, " ".repeat(w - n))
		}
	}
	fn pad_right(s: &str, w: usize) -> String {
		let n = s.chars().count();
		if n >= w {
			s.to_string()
		} else {
			format!("{}{}", " ".repeat(w - n), s)
		}
	}

	if let CommandOutput::List {
		sessions,
		total_sessions,
		page,
		total_pages,
		plain_text,
	} = output
	{
		// plain_text was used by the legacy markdown renderer fallback; the
		// table replaces it but we still take ownership of the field.
		let _ = plain_text;

		block_open("/list", None);

		if sessions.is_empty() {
			block_line(&"No sessions found.".yellow().to_string());
			block_close_ok("/list", Some("empty"));
			println!();
			return;
		}

		// Header + divider.
		let header = format!(
			"{} {}  {}  {}  {}  {}  {}",
			pad_left("", W_MARK),
			pad_left("name", W_NAME).bright_black(),
			pad_left("title", W_TITLE).bright_black(),
			pad_left("created", W_CREATED).bright_black(),
			pad_left("model", W_MODEL).bright_black(),
			pad_right("tokens", W_TOKENS).bright_black(),
			pad_right("cost", W_COST).bright_black(),
		);
		block_line(&header);
		let divider = format!(
			"{} {}  {}  {}  {}  {}  {}",
			"─".repeat(W_MARK),
			"─".repeat(W_NAME),
			"─".repeat(W_TITLE),
			"─".repeat(W_CREATED),
			"─".repeat(W_MODEL),
			"─".repeat(W_TOKENS),
			"─".repeat(W_COST),
		);
		block_line(&divider.bright_black().to_string());

		for entry in sessions {
			let name = entry.get("name").and_then(|v| v.as_str()).unwrap_or("?");
			let created = entry.get("created").and_then(|v| v.as_str()).unwrap_or("");
			let model_full = entry.get("model").and_then(|v| v.as_str()).unwrap_or("");
			let tokens = entry.get("tokens").and_then(|v| v.as_u64()).unwrap_or(0);
			let cost = entry.get("cost").and_then(|v| v.as_f64()).unwrap_or(0.0);
			let is_current = entry.get("is_current").and_then(|v| v.as_bool()).unwrap_or(false);

			// Strip provider prefix from model name for display: openrouter:anthropic/claude-X → claude-X
			let model_short = model_full
				.split_once(':')
				.map(|(_, rest)| rest)
				.unwrap_or(model_full)
				.split('/')
				.next_back()
				.unwrap_or(model_full);

			let mark = if is_current {
				"→".bright_green().to_string()
			} else {
				" ".to_string()
			};
			let title = crate::session::titles::get_session_meta(name)
				.and_then(|m| m.title)
				.unwrap_or_default();
			let name_cell = pad_left(&truncate_cell(name, W_NAME), W_NAME);
			let name_colored = if is_current {
				name_cell.bright_green().bold().to_string()
			} else {
				name_cell.bright_white().to_string()
			};

			let row = format!(
				"{} {}  {}  {}  {}  {}  {}",
				mark,
				name_colored,
				pad_left(&truncate_cell(&title, W_TITLE), W_TITLE).dimmed(),
				pad_left(&truncate_cell(created, W_CREATED), W_CREATED).dimmed(),
				pad_left(&truncate_cell(model_short, W_MODEL), W_MODEL).dimmed(),
				pad_right(&crate::session::chat::format_number(tokens), W_TOKENS),
				pad_right(&format!("${:.5}", cost), W_COST).bright_yellow(),
			);
			block_line(&row);
		}

		// Pagination footer + close.
		if *total_pages > 1 {
			block_line(&divider.bright_black().to_string());
			let mut nav = Vec::new();
			if *page > 1 {
				nav.push(format!("/list {}", page - 1));
			}
			if *page < *total_pages {
				nav.push(format!("/list {}", page + 1));
			}
			block_line(
				&format!("Page {}/{}  {}", page, total_pages, nav.join("  "))
					.dimmed()
					.to_string(),
			);
		}

		block_close_ok(
			"/list",
			Some(&format!(
				"{} session(s) · page {}/{}",
				total_sessions, page, total_pages
			)),
		);
		println!();
	}
}

// ---------------------------------------------------------------------------
// /skill display
// ---------------------------------------------------------------------------

pub(super) fn display_schedule(output: &CommandOutput) {
	if let CommandOutput::Schedule { data } = output {
		let subcommand = data.get("subcommand").and_then(|v| v.as_str()).unwrap_or("");

		match subcommand {
			"error" => {
				block_open("/schedule", None);
				let msg = data.get("message").and_then(|v| v.as_str()).unwrap_or("unknown error");
				block_close_err("/schedule", msg);
				println!();
			}
			"help" => {
				block_open("/schedule", Some("inject a user message later"));
				block_section("usage");
				let entries: &[(&str, &str)] = &[
					("/schedule", "list pending entries"),
					("/schedule list", "list pending entries"),
					("/schedule remove <id>", "cancel an entry"),
					("/schedule add when=… message=…", "add a new entry"),
					("/schedule edit <id> [when=…] [message=…]", "update an entry"),
				];
				let cmd_width = entries.iter().map(|(c, _)| c.len()).max().unwrap_or(0).min(40);
				for (cmd, desc) in entries {
					block_row(cmd, &desc.dimmed().to_string(), cmd_width);
				}
				block_section("keys (add/edit)");
				let kws: &[(&str, &str)] = &[
					(
						"when",
						"\"now\"; \"in 5m\", \"in 1h30m\"; \"15:30\", \"9am\"; \"2026-03-22 15:30\"",
					),
					("message", "text injected verbatim when timer fires"),
					("every", "repeat interval — \"10m\", \"1h\", \"1h30m\"; \"none\" clears"),
					("description", "short label shown in list output"),
				];
				let key_w = key_width(kws.iter().map(|(k, _)| *k));
				for (k, v) in kws {
					block_row(k, &v.dimmed().to_string(), key_w);
				}
				block_line(
					&"Quote values with spaces: when=\"in 1h 30m\" message='hello world'"
						.dimmed()
						.to_string(),
				);
				block_close_ok("/schedule", Some("help"));
				println!();
			}
			"list" => {
				let is_error = data.get("is_error").and_then(|v| v.as_bool()).unwrap_or(false);
				let msg = data.get("message").and_then(|v| v.as_str()).unwrap_or("");
				if is_error {
					block_open("/schedule", None);
					for line in msg.lines() {
						block_row_text(line);
					}
					block_close_err("/schedule", "failed");
					println!();
				} else if msg.trim().is_empty() || msg.contains("No scheduled entries.") {
					// Empty state — explain what /schedule can do and how to drive it
					// from chat, so a bare `/schedule` isn't a dead end.
					block_open("/schedule", Some("nothing scheduled yet"));
					block_line("Schedule a message to be injected as a user message later.");
					block_blank();
					block_section("examples");
					let eg: &[(&str, &str)] = &[
						(
							"/schedule add when=\"in 5m\" message=\"check build\"",
							"one-shot in 5 minutes",
						),
						(
							"/schedule add when=\"9am\" message=\"run tests\" every=\"1h\" description=\"hourly\"",
							"repeating every hour",
						),
						(
							"/schedule add message=\"summarize when idle\"",
							"one-shot, fires next idle",
						),
					];
					let eg_w = eg.iter().map(|(c, _)| c.len()).max().unwrap_or(0).min(40);
					for (cmd, desc) in eg {
						block_row(cmd, &desc.dimmed().to_string(), eg_w);
					}
					block_section("manage");
					let mg: &[(&str, &str)] = &[
						("/schedule list", "show pending entries"),
						("/schedule remove <id>", "cancel an entry"),
						("/schedule edit <id> when=\"…\" message=\"…\"", "update an entry"),
						("/schedule help", "full reference"),
					];
					let mg_w = mg.iter().map(|(c, _)| c.len()).max().unwrap_or(0).min(40);
					for (cmd, desc) in mg {
						block_row(cmd, &desc.dimmed().to_string(), mg_w);
					}
					block_close_ok("/schedule", Some("0 scheduled"));
					println!();
				} else {
					// Entries present — show them, then a one-line footer on how to remove.
					let count = msg
						.lines()
						.next()
						.and_then(|l| l.split_whitespace().next())
						.and_then(|n| n.parse::<usize>().ok());
					block_open("/schedule", None);
					for line in msg.lines() {
						block_row_text(line);
					}
					block_blank();
					block_line(
						&"Manage: /schedule remove <id>  ·  /schedule edit <id> …  ·  /schedule help"
							.dimmed()
							.to_string(),
					);
					block_close_ok("/schedule", Some(&format!("{} scheduled", count.unwrap_or(0))));
					println!();
				}
			}
			_ => {
				let is_error = data.get("is_error").and_then(|v| v.as_bool()).unwrap_or(false);
				let msg = data.get("message").and_then(|v| v.as_str()).unwrap_or("");
				block_open("/schedule", None);
				for line in msg.lines() {
					block_row_text(line);
				}
				if is_error {
					block_close_err("/schedule", "failed");
				} else {
					block_close_ok("/schedule", None);
				}
				println!();
			}
		}
	}
}

// ---------------------------------------------------------------------------
// /status display
// ---------------------------------------------------------------------------

pub(super) fn display_status(output: &CommandOutput) {
	let CommandOutput::Status { data } = output else {
		return;
	};
	match data.get("view").and_then(|value| value.as_str()) {
		Some("agents") => display_agent_status(data),
		Some("jobs") => display_status_jobs(data),
		Some("monitors") => display_status_monitors(data),
		Some("overview") => display_status_overview(data),
		_ => {
			let message = data
				.get("message")
				.and_then(|value| value.as_str())
				.unwrap_or("status is unavailable");
			block_open("/status", None);
			block_close_err("/status", message);
			println!();
		}
	}
}

fn display_status_overview(data: &serde_json::Value) {
	use crate::utils::time::format_duration_short;
	let active = data.get("active").and_then(|value| value.as_u64()).unwrap_or(0);
	let agents = data.get("agents").and_then(|value| value.as_array());
	let jobs = data.get("jobs").and_then(|value| value.as_array());
	let monitors = data.get("monitors").and_then(|value| value.as_array());
	block_open("/status", Some(&format!("{} active", active)));
	if active == 0 {
		block_line(&"No active agents, MCP jobs, or command monitors.".dimmed().to_string());
	} else {
		if let Some(agents) = agents.filter(|items| !items.is_empty()) {
			block_section("agents");
			for agent in agents {
				let role = status_str(agent, "role", "agent");
				let id = status_str(agent, "id", "?");
				let elapsed = status_u64(agent, "elapsed_secs");
				let cost = agent.get("cost").and_then(|value| value.as_f64());
				let cost = cost.map(|value| format!(" · ${value:.4}")).unwrap_or_default();
				block_row_text(&format!(
					"{} {} · {}{}",
					agent_status_icon("running"),
					role.bright_white(),
					format_duration_short(elapsed).dimmed(),
					cost.bright_green(),
				));
				block_row_text(&format!("  {}", id.dimmed()));
				if let Some(last) = agent.get("last_action").and_then(|value| value.as_str()) {
					block_row_text(&format!("  ↳ {}", last.bright_yellow()));
				}
			}
		}
		if let Some(jobs) = jobs.filter(|items| !items.is_empty()) {
			block_section("mcp jobs");
			for job in jobs {
				block_row_text(&format!(
					"{} · {} · {}",
					status_str(job, "server", "mcp").bright_white(),
					status_str(job, "state", "running"),
					format_duration_short(status_u64(job, "elapsed_secs")).dimmed(),
				));
				block_row_text(&format!("  {}", status_str(job, "label", "job")));
			}
		}
		if let Some(monitors) = monitors.filter(|items| !items.is_empty()) {
			block_section("monitors");
			for monitor in monitors {
				block_row_text(&format!(
					"{} · {}",
					status_str(monitor, "description", "monitor").bright_white(),
					format_duration_short(status_u64(monitor, "elapsed_secs")).dimmed(),
				));
				block_row_text(&format!("  {}", status_str(monitor, "command", "")));
			}
		}
	}
	block_blank();
	block_line(
		&"Full views: /status agents · /status monitors · /status jobs"
			.dimmed()
			.to_string(),
	);
	block_close_ok("/status", Some(&format!("{} active", active)));
	println!();
}

fn display_status_jobs(data: &serde_json::Value) {
	use crate::utils::time::format_duration_short;
	let jobs = data
		.get("jobs")
		.and_then(|value| value.as_array())
		.map(Vec::as_slice)
		.unwrap_or(&[]);
	block_open("/status jobs", Some(&format!("{} active", jobs.len())));
	if jobs.is_empty() {
		block_line(&"No active MCP resource-backed jobs.".dimmed().to_string());
	}
	for job in jobs {
		block_section_with(
			status_str(job, "server", "mcp"),
			&format_duration_short(status_u64(job, "elapsed_secs")),
		);
		let kw = key_width(["resource", "task", "state"]);
		block_row("resource", status_str(job, "uri", "?"), kw);
		block_row("task", status_str(job, "label", "job"), kw);
		block_row("state", status_str(job, "state", "running"), kw);
		if let Some(status) = job.get("resource_status").and_then(|value| value.as_str()) {
			block_section("current output");
			for line in status.lines() {
				block_row_text(line);
			}
		}
	}
	block_close_ok("/status jobs", Some(&format!("{} active", jobs.len())));
	println!();
}

fn display_status_monitors(data: &serde_json::Value) {
	use crate::utils::time::format_duration_short;
	let monitors = data
		.get("monitors")
		.and_then(|value| value.as_array())
		.map(Vec::as_slice)
		.unwrap_or(&[]);
	block_open("/status monitors", Some(&format!("{} active", monitors.len())));
	if monitors.is_empty() {
		block_line(&"No active command monitors.".dimmed().to_string());
	}
	for monitor in monitors {
		block_section_with(
			status_str(monitor, "description", "monitor"),
			&format_duration_short(status_u64(monitor, "elapsed_secs")),
		);
		let kw = key_width(["id", "command", "workdir", "delivery", "lifetime"]);
		block_row("id", status_str(monitor, "id", "?"), kw);
		block_row("command", status_str(monitor, "command", ""), kw);
		block_row("workdir", status_str(monitor, "workdir", ""), kw);
		block_row(
			"delivery",
			&format!(
				"every {}s · max {} bytes",
				status_u64(monitor, "flush_interval_secs"),
				status_u64(monitor, "max_batch_bytes")
			),
			kw,
		);
		let lifetime = monitor
			.get("timeout_ms")
			.and_then(|value| value.as_u64())
			.map(|value| format!("{}ms", value))
			.unwrap_or_else(|| "persistent".to_string());
		block_row("lifetime", &lifetime, kw);
	}
	block_close_ok("/status monitors", Some(&format!("{} active", monitors.len())));
	println!();
}

fn status_str<'a>(value: &'a serde_json::Value, key: &str, default: &'a str) -> &'a str {
	value.get(key).and_then(|item| item.as_str()).unwrap_or(default)
}

fn status_u64(value: &serde_json::Value, key: &str) -> u64 {
	value.get(key).and_then(|item| item.as_u64()).unwrap_or(0)
}

pub(super) fn display_workflow(output: &CommandOutput) {
	let CommandOutput::Workflow { data } = output else {
		return;
	};
	let subcommand = data.get("subcommand").and_then(|v| v.as_str()).unwrap_or("");
	match subcommand {
		"list" => {
			let workflows = data
				.get("workflows")
				.and_then(|v| v.as_array())
				.cloned()
				.unwrap_or_default();
			block_open("/workflow", Some("tap workflows"));
			if workflows.is_empty() {
				block_line(
					&"No tap workflows installed. Add a tap with `octomind tap user/repo`."
						.dimmed()
						.to_string(),
				);
			} else {
				let names: Vec<&str> = workflows
					.iter()
					.filter_map(|w| w.get("name").and_then(|v| v.as_str()))
					.collect();
				let kw = key_width(names.iter().copied());
				for w in &workflows {
					let name = w.get("name").and_then(|v| v.as_str()).unwrap_or("");
					let desc = w.get("description").and_then(|v| v.as_str()).unwrap_or("");
					block_row(name, &desc.dimmed().to_string(), kw);
				}
			}
			block_close_ok("/workflow", Some(&format!("{} available", workflows.len())));
			println!();
		}
		"show" => {
			let name = data.get("name").and_then(|v| v.as_str()).unwrap_or("");
			let source = data.get("source_tap").and_then(|v| v.as_str()).unwrap_or("");
			block_open("/workflow", Some(name));
			if let Some(text) = data.get("definition").and_then(|v| v.as_str()) {
				for line in text.lines() {
					block_line(line);
				}
			}
			block_close_ok("/workflow", Some(&format!("from {source}, not run")));
			println!();
		}
		"run" => {
			let name = data.get("name").and_then(|v| v.as_str()).unwrap_or("");
			block_open("/workflow", Some(name));
			if let Some(text) = data.get("output").and_then(|v| v.as_str()) {
				for line in text.lines() {
					block_line(line);
				}
			}
			let cost = data.get("cost").and_then(|v| v.as_f64()).map(|c| format!("${c:.4}"));
			block_close_ok("/workflow", cost.as_deref());
			println!();
		}
		"error" => {
			block_open("/workflow", None);
			let msg = data.get("message").and_then(|v| v.as_str()).unwrap_or("unknown error");
			block_close_err("/workflow", msg);
			println!();
		}
		_ => {}
	}
}

pub(super) fn display_skill(output: &CommandOutput) {
	if let CommandOutput::Skill { data } = output {
		let subcommand = data.get("subcommand").and_then(|v| v.as_str()).unwrap_or("");

		match subcommand {
			"list" => display_skill_list(data),
			"use" => {
				if let Some(name) = data.get("name").and_then(|v| v.as_str()) {
					block_open("/skill", None);
					let kw = key_width(["enabled"]);
					block_row("enabled", &name.bright_green().to_string(), kw);
					block_close_ok("/skill", Some(name));
					println!();
				}
			}
			"forget" => {
				if let Some(name) = data.get("name").and_then(|v| v.as_str()) {
					block_open("/skill", None);
					let kw = key_width(["disabled"]);
					block_row("disabled", &name.bright_yellow().to_string(), kw);
					block_close_ok("/skill", Some(name));
					println!();
				}
			}
			"error" => {
				block_open("/skill", None);
				let msg = data.get("message").and_then(|v| v.as_str()).unwrap_or("unknown error");
				block_close_err("/skill", msg);
				println!();
			}
			_ => {}
		}
	}
}

fn display_skill_list(data: &serde_json::Value) {
	let total = data.get("total").and_then(|v| v.as_u64()).unwrap_or(0);
	let active_count = data.get("active_count").and_then(|v| v.as_u64()).unwrap_or(0);
	let page = data.get("page").and_then(|v| v.as_u64()).unwrap_or(1);
	let total_pages = data.get("total_pages").and_then(|v| v.as_u64()).unwrap_or(1);
	let pattern = data.get("pattern").and_then(|v| v.as_str()).unwrap_or("");

	let subtitle = if pattern.is_empty() {
		format!("{} available · {} active", total, active_count)
	} else {
		format!("filter '{}' · {} found · {} active", pattern, total, active_count)
	};
	block_open("/skill", Some(&subtitle));

	let skills = match data.get("skills").and_then(|v| v.as_array()) {
		Some(s) if !s.is_empty() => s,
		_ => {
			block_line(&"No skills found.".yellow().to_string());
			block_close_ok("/skill", Some("empty"));
			println!();
			return;
		}
	};

	for skill in skills {
		let name = skill.get("name").and_then(|v| v.as_str()).unwrap_or("?");
		let desc = skill.get("description").and_then(|v| v.as_str()).unwrap_or("");
		let is_active = skill.get("active").and_then(|v| v.as_bool()).unwrap_or(false);
		let capabilities = skill
			.get("capabilities")
			.and_then(|v| v.as_array())
			.map(|a| a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", "))
			.unwrap_or_default();
		let domains = skill
			.get("domains")
			.and_then(|v| v.as_array())
			.map(|a| a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", "))
			.unwrap_or_default();
		let scripts = skill
			.get("scripts")
			.and_then(|v| v.as_array())
			.map(|a| a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(" "))
			.unwrap_or_default();

		// Section header: `name` (with active marker as suffix value).
		if is_active {
			block_section_with(name, "active");
		} else {
			block_section(&name.bright_white().to_string());
		}

		// Description on indented line(s), truncated.
		let desc_display = if desc.chars().count() > 80 {
			format!("{}…", desc.chars().take(79).collect::<String>())
		} else {
			desc.to_string()
		};
		if !desc_display.is_empty() {
			block_row_text(&desc_display.dimmed().to_string());
		}

		let mut meta = Vec::new();
		if !capabilities.is_empty() {
			meta.push(format!("capabilities: {}", capabilities));
		}
		if !domains.is_empty() {
			meta.push(format!("domains: {}", domains));
		}
		if !scripts.is_empty() {
			meta.push(format!("scripts: {}", scripts));
		}
		// Another namespace's skill is listed by its reference and loads as instructions only.
		if let Some(namespace) = skill.get("namespace").and_then(|v| v.as_str()) {
			meta.push(format!("from {namespace} · instructions only"));
		}
		if !meta.is_empty() {
			block_row_text(&meta.join(" | ").dimmed().to_string());
		}
	}

	if total_pages > 1 {
		let page_command = |target: u64| {
			if pattern.is_empty() {
				format!("/skill {}", target)
			} else {
				format!("/skill {} {}", pattern, target)
			}
		};
		let mut nav = Vec::new();
		if page > 1 {
			nav.push(page_command(page - 1));
		}
		if page < total_pages {
			nav.push(page_command(page + 1));
		}
		block_line(
			&format!("Page {}/{}  {}", page, total_pages, nav.join("  "))
				.dimmed()
				.to_string(),
		);
	}
	block_line(
		&"Use '/skill <name>' to toggle, '/skill *pattern* [page]' to filter."
			.dimmed()
			.to_string(),
	);
	block_close_ok("/skill", Some(&format!("{} skill(s) · {} active", total, active_count)));
	println!();
}
/// Print a plugin's answer as one block. Besydr answers `/learning` with the
/// block to show as plain `text` plus the `data` it was laid out from: framing
/// that text nests a block in a block without the colours, so a known answer
/// is shown from its `data`. Anything else is the plugin's `text` in a frame.
pub fn display_plugin(output: &CommandOutput) {
	let CommandOutput::Plugin {
		plugin,
		command,
		text,
		data,
		..
	} = output
	else {
		return;
	};
	// Only Besydr answers `/learning` with this payload shape; another plugin's
	// answer keeps its own text, and so does an answer with no data to lay out.
	let laid_out = plugin == crate::config::plugins::DEFAULT_PLUGIN_NAME
		&& match command.as_str() {
			LEARNING_COMMAND => display_learning(command, data),
			BOARD_COMMAND => display_board(command, data),
			PROTOCOL_COMMAND => display_protocol(command, data),
			_ => false,
		};
	if laid_out {
		return;
	}
	block_open(command, Some(plugin));
	for line in text.lines() {
		block_line(line);
	}
	block_close_ok(command, None);
	println!();
}

/// The plugin command whose answers `display_learning` lays out.
const LEARNING_COMMAND: &str = "/learning";

/// The plugin command whose answers `display_board` lays out.
const BOARD_COMMAND: &str = "/board";

/// Who wrote or took a board entry, as `role/client`; empty for none.
fn board_author(author: Option<&serde_json::Value>) -> String {
	let Some(author) = author.filter(|value| value.is_object()) else {
		return String::new();
	};
	let field = |key| author.get(key).and_then(|v| v.as_str()).unwrap_or("");
	match (field("role"), field("client")) {
		(role, "") => role.to_string(),
		("", client) => client.to_string(),
		(role, client) => format!("{role}/{client}"),
	}
}

/// A board status in its colour: open yellow, taken cyan, done green.
fn board_status(status: &str) -> String {
	match status {
		"open" => status.yellow().to_string(),
		"taken" => status.bright_cyan().to_string(),
		"done" => status.bright_green().to_string(),
		_ => status.dimmed().to_string(),
	}
}

/// `1 entry`, `2 entries`: worded as Besydr's own text for the same answer.
fn board_count(count: u64, one: &str, many: &str) -> String {
	format!("{count} {}", if count == 1 { one } else { many })
}

/// `/board` as Besydr answers it, laid out like `/learning`. `false` (printing
/// nothing) for a subcommand not known here.
fn display_board(command: &str, data: &serde_json::Value) -> bool {
	let subcommand = data.get("subcommand").and_then(|v| v.as_str()).unwrap_or("");
	let project = data.get("project").and_then(|v| v.as_str()).unwrap_or("?");
	let board = data.get("board").and_then(|v| v.as_str()).unwrap_or("?");
	let entries = data
		.get("entries")
		.and_then(|v| v.as_array())
		.cloned()
		.unwrap_or_default();
	match subcommand {
		"boards" => {
			let boards = data
				.get("boards")
				.and_then(|v| v.as_array())
				.cloned()
				.unwrap_or_default();
			block_open(command, Some(project));
			if boards.is_empty() {
				block_line(&"No boards on this project.".yellow().to_string());
			}
			for summary in &boards {
				let name = summary.get("name").and_then(|v| v.as_str()).unwrap_or("?");
				block_section(name);
				if let Some(reason) = summary.get("unreadable").and_then(|v| v.as_str()) {
					block_row_text(&format!("unreadable: {reason}").yellow().to_string());
					continue;
				}
				let number = |key| summary.get(key).and_then(|v| v.as_u64()).unwrap_or(0);
				block_row_text(&format!(
					"{} · {} · {} · {} · {} taken · {} done",
					board_count(number("entries"), "entry", "entries"),
					board_count(number("open_tasks"), "open task", "open tasks"),
					board_count(number("open_questions"), "open question", "open questions"),
					board_count(number("open_notes"), "open note", "open notes"),
					number("taken"),
					number("done")
				));
				if let Some(updated) = summary.get("updated").and_then(|v| v.as_str()) {
					let date: String = updated.chars().take(10).collect();
					let by = board_author(summary.get("updated_by"));
					let last = if by.is_empty() {
						format!("last change: {date}")
					} else {
						format!("last change: {date} by {by}")
					};
					block_row_text(&last.dimmed().to_string());
				}
			}
			block_line(&"/board <board> · /board <board> <id>".dimmed().to_string());
			block_close_ok(command, Some(&format!("{} board(s)", boards.len())));
			println!();
		}
		"entries" => {
			let total = data.get("total").and_then(|v| v.as_u64()).unwrap_or(0);
			let removed = data.get("removed").and_then(|v| v.as_u64()).unwrap_or(0);
			let page = data.get("page").and_then(|v| v.as_u64()).unwrap_or(1);
			let total_pages = data.get("total_pages").and_then(|v| v.as_u64()).unwrap_or(0);
			block_open(command, Some(&format!("{project}/{board}")));
			for entry in &entries {
				let id = entry.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
				let text = |key| entry.get(key).and_then(|v| v.as_str()).unwrap_or("");
				let mut head = format!(
					"#{id} {} {} {}",
					text("kind"),
					board_status(text("status")),
					text("title")
				);
				let taken = board_author(entry.get("taken_by"));
				if !taken.is_empty() {
					head.push_str(&format!(" {}", format!("(taken by {taken})").dimmed()));
				}
				block_section(&head);
				let preview = text("preview");
				if !preview.is_empty() {
					block_row_text(&preview.replace('\n', " ").dimmed().to_string());
				}
			}
			if total_pages > 1 {
				let mut nav = Vec::new();
				if page > 1 {
					nav.push(format!("/board {board} page {}", page - 1));
				}
				if page < total_pages {
					nav.push(format!("/board {board} page {}", page + 1));
				}
				block_line(
					&format!("Page {}/{}  {}", page, total_pages, nav.join("  "))
						.dimmed()
						.to_string(),
				);
			}
			block_line(
				&format!("/board {board} <id> shows entries in full")
					.dimmed()
					.to_string(),
			);
			let mut summary = board_count(total, "entry", "entries");
			if removed > 0 {
				summary.push_str(&format!(" · {removed} removed"));
			}
			block_close_ok(command, Some(&summary));
			println!();
		}
		"show" => {
			block_open(command, Some(&format!("{project}/{board}")));
			for entry in &entries {
				let id = entry.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
				let text = |key| entry.get(key).and_then(|v| v.as_str()).unwrap_or("");
				block_section(&format!(
					"#{id} {} {} {}",
					text("kind"),
					board_status(text("status")),
					text("title")
				));
				for line in text("content").lines() {
					block_row_text(&line.bright_white().to_string());
				}
				let mut meta = vec![format!("posted by {}", board_author(entry.get("posted_by")))];
				let taken = board_author(entry.get("taken_by"));
				if !taken.is_empty() {
					meta.push(format!("taken by {taken}"));
				}
				let updated: String = text("updated").chars().take(10).collect();
				if !updated.is_empty() {
					meta.push(format!("updated {updated}"));
				}
				block_row_text(&meta.join(" | ").dimmed().to_string());
			}
			block_close_ok(command, Some(&format!("{} shown", entries.len())));
			println!();
		}
		"missing" => {
			block_open(command, Some(&format!("{project}/{board}")));
			block_line(&"No such board, or nothing on it.".yellow().to_string());
			block_close_ok(command, Some("empty"));
			println!();
		}
		"error" => {
			let message = data.get("message").and_then(|v| v.as_str()).unwrap_or("unknown error");
			block_open(command, None);
			block_close_err(command, message);
			println!();
		}
		_ => return false,
	}
	true
}

/// The plugin command whose answers `display_protocol` lays out.
const PROTOCOL_COMMAND: &str = "/protocol";

/// The line shown when the session has no protocol notes.
const NO_PROTOCOL_LINE: &str = "The session has no protocol yet.";

/// `/protocol` as Besydr answers it, laid out like `/board`. `false` (printing
/// nothing) for a subcommand not known here.
fn display_protocol(command: &str, data: &serde_json::Value) -> bool {
	let subcommand = data.get("subcommand").and_then(|v| v.as_str()).unwrap_or("");
	let count = |key| data.get(key).and_then(|v| v.as_u64()).unwrap_or(0);
	match subcommand {
		"show" => {
			let notes = data
				.get("notes")
				.and_then(|v| v.as_array())
				.cloned()
				.unwrap_or_default();
			block_open(
				command,
				Some(&format!("{} of {} characters", count("used"), count("budget"))),
			);
			if notes.is_empty() {
				block_line(&NO_PROTOCOL_LINE.yellow().to_string());
				block_line(&"/protocol load <file>".dimmed().to_string());
				block_close_ok(command, Some("empty"));
				println!();
				return true;
			}
			for note in &notes {
				let text = |key| note.get(key).and_then(|v| v.as_str()).unwrap_or("");
				let mark = if text("author") == "user" {
					"user".bright_cyan()
				} else {
					"you".bright_green()
				};
				block_section(&format!("[{mark}] {}", text("id").dimmed()));
				for line in text("content").lines() {
					block_row_text(&line.bright_white().to_string());
				}
			}
			block_line(&"/protocol remove <id> · /protocol load <file>".dimmed().to_string());
			block_close_ok(command, Some(&format!("{} note(s)", notes.len())));
			println!();
		}
		"remove" => {
			let results = data
				.get("results")
				.and_then(|v| v.as_array())
				.cloned()
				.unwrap_or_default();
			block_open(command, None);
			let mut removed = 0;
			for result in &results {
				let id = result.get("id").and_then(|v| v.as_str()).unwrap_or("?");
				if result.get("removed").and_then(|v| v.as_bool()).unwrap_or(false) {
					removed += 1;
					block_row_text(&format!("removed {id}"));
				} else {
					let error = result.get("error").and_then(|v| v.as_str()).unwrap_or("not removed");
					block_row_text(&format!("{id}: {error}").yellow().to_string());
				}
			}
			if removed == 0 {
				block_close_err(command, "nothing removed");
			} else {
				block_close_ok(command, Some(&format!("removed {removed}")));
			}
			println!();
		}
		"clear" => {
			let removed = count("removed");
			block_open(command, None);
			if removed == 0 {
				block_line(&NO_PROTOCOL_LINE.yellow().to_string());
				block_close_ok(command, Some("empty"));
			} else {
				block_row_text(&format!("removed {removed} note(s)"));
				block_close_ok(command, Some(&format!("cleared {removed}")));
			}
			println!();
		}
		"load" => {
			let loaded = count("loaded");
			let already_stored = count("already_stored");
			block_open(command, None);
			block_row_text(&format!("loaded {loaded} note(s)"));
			if already_stored > 0 {
				block_row_text(&format!("{already_stored} already there"));
			}
			block_close_ok(command, Some(&format!("loaded {loaded}")));
			println!();
		}
		"error" => {
			let message = data.get("message").and_then(|v| v.as_str()).unwrap_or("unknown error");
			block_open(command, None);
			block_close_err(command, message);
			println!();
		}
		_ => return false,
	}
	true
}

/// `/learning` as Besydr answers it, laid out and coloured as the built-in
/// command was. `false` (printing nothing) for a subcommand not known here.
fn display_learning(command: &str, data: &serde_json::Value) -> bool {
	let subcommand = data.get("subcommand").and_then(|v| v.as_str()).unwrap_or("");
	match subcommand {
		"list" => {
			let role = data.get("role").and_then(|v| v.as_str()).unwrap_or("?");
			let project = data.get("project").and_then(|v| v.as_str()).unwrap_or("?");
			let total = data.get("total").and_then(|v| v.as_u64()).unwrap_or(0);
			let page = data.get("page").and_then(|v| v.as_u64()).unwrap_or(1);
			let total_pages = data.get("total_pages").and_then(|v| v.as_u64()).unwrap_or(0);
			let pattern = data.get("pattern").and_then(|v| v.as_str());

			let subtitle = if let Some(pat) = pattern {
				format!("{}/{} · filter '{}'", role, project, pat)
			} else {
				format!("{}/{}", role, project)
			};
			block_open(command, Some(&subtitle));
			if let Some(storage) = data.get("storage") {
				let number = |key| storage.get(key).and_then(|value| value.as_u64()).unwrap_or(0);
				block_row_text(
					&format!(
						"hot: {} item(s) / {} tok · cold: {} item(s) / {} tok · scope: {} local + {} global",
						number("hot_items"),
						number("hot_tokens"),
						number("cold_items"),
						number("cold_tokens"),
						number("scoped_hot") + number("scoped_cold"),
						number("global_hot") + number("global_cold")
					)
					.dimmed()
					.to_string(),
				);
				if let Some(types) = storage.get("by_type").and_then(|value| value.as_object()) {
					let summary = types
						.iter()
						.map(|(name, counts)| {
							format!(
								"{} {}/{}",
								name,
								counts.get("hot").and_then(|value| value.as_u64()).unwrap_or(0),
								counts.get("cold").and_then(|value| value.as_u64()).unwrap_or(0)
							)
						})
						.collect::<Vec<_>>()
						.join(" · ");
					if !summary.is_empty() {
						block_row_text(&format!("types hot/cold: {summary}").dimmed().to_string());
					}
				}
			}

			let lessons = match data.get("lessons").and_then(|v| v.as_array()) {
				Some(l) if !l.is_empty() => l,
				_ => {
					block_line(&"No lessons found.".yellow().to_string());
					block_close_ok(command, Some("empty"));
					println!();
					return true;
				}
			};

			for lesson in lessons {
				let index = lesson.get("index").and_then(|v| v.as_u64()).unwrap_or(0);
				let content = lesson.get("content").and_then(|v| v.as_str()).unwrap_or("");
				let title = lesson.get("title").and_then(|v| v.as_str()).unwrap_or("");
				let memory_type = lesson.get("memory_type").and_then(|v| v.as_str()).unwrap_or("learning");
				let importance = lesson.get("importance").and_then(|v| v.as_f64()).unwrap_or(0.5);
				let confidence = lesson.get("confidence").and_then(|v| v.as_str()).unwrap_or("");
				let scope = lesson.get("scope").and_then(|v| v.as_str()).unwrap_or("scoped");
				let tags = lesson
					.get("tags")
					.and_then(|v| v.as_array())
					.map(|a| a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", "))
					.unwrap_or_default();
				let created = lesson.get("created").and_then(|v| v.as_str()).unwrap_or("");
				let outcome = lesson.get("outcome").and_then(|v| v.as_str()).unwrap_or("");
				let related = lesson.get("related").and_then(|v| v.as_array()).map_or(0, Vec::len);
				let evidence = lesson.get("evidence").and_then(|v| v.as_array()).map_or(0, Vec::len);

				let imp_indicator = if importance >= 0.7 {
					"[high]".bright_yellow().to_string()
				} else if importance >= 0.4 {
					"[med] ".dimmed().to_string()
				} else {
					"[low] ".dimmed().to_string()
				};

				let display_source = if memory_type == "experience" && !title.is_empty() {
					title
				} else {
					content
				};
				let content_display = if display_source.chars().count() > 80 {
					format!("{}…", display_source.chars().take(79).collect::<String>())
				} else {
					display_source.to_string()
				};

				let scope_tag = if scope == "global" {
					" (global)".bright_cyan().to_string()
				} else {
					String::new()
				};
				block_section(&format!("#{} {}{} ({})", index, imp_indicator, scope_tag, memory_type));
				block_row_text(&content_display.bright_white().to_string());

				let mut meta = Vec::new();
				if !confidence.is_empty() {
					meta.push(format!("confidence: {}", confidence));
				}
				if !tags.is_empty() {
					meta.push(format!("tags: {}", tags));
				}
				if !created.is_empty() {
					let date: String = created.chars().take(10).collect();
					meta.push(format!("created: {}", date));
				}
				if !outcome.is_empty() && outcome != "unknown" {
					meta.push(format!("outcome: {}", outcome));
				}
				if related > 0 {
					meta.push(format!("links: {}", related));
				}
				if evidence > 0 {
					meta.push(format!("evidence: {}", evidence));
				}
				if !meta.is_empty() {
					block_row_text(&meta.join(" | ").dimmed().to_string());
				}
			}

			if total_pages > 1 {
				let mut nav = Vec::new();
				if page > 1 {
					nav.push(format!("/learning list {}", page - 1));
				}
				if page < total_pages {
					nav.push(format!("/learning list {}", page + 1));
				}
				block_line(
					&format!("Page {}/{}  {}", page, total_pages, nav.join("  "))
						.dimmed()
						.to_string(),
				);
			}
			block_line(
				&"/learning show <n> · /learning delete <n> · /learning clear"
					.dimmed()
					.to_string(),
			);
			block_close_ok(command, Some(&format!("{} lesson(s)", total)));
			println!();
		}
		"show" => {
			let index = data.get("index").and_then(|v| v.as_u64()).unwrap_or(0);
			let memory_type = data.get("memory_type").and_then(|v| v.as_str()).unwrap_or("learning");
			let title = data.get("title").and_then(|v| v.as_str()).unwrap_or("");
			let content = data.get("content").and_then(|v| v.as_str()).unwrap_or("");
			block_open(command, Some(&format!("#{} · {} · {}", index, memory_type, title)));
			for line in content.lines() {
				block_row_text(line);
			}
			let mut meta = Vec::new();
			for (key, label) in [
				("outcome", "outcome"),
				("confidence", "confidence"),
				("scope", "scope"),
				("path", "file"),
			] {
				if let Some(value) = data.get(key).and_then(|v| v.as_str()) {
					if !value.is_empty() {
						meta.push(format!("{label}: {value}"));
					}
				}
			}
			let related = data
				.get("related")
				.and_then(|v| v.as_array())
				.map(|items| {
					items
						.iter()
						.filter_map(|item| item.as_str())
						.collect::<Vec<_>>()
						.join(", ")
				})
				.unwrap_or_default();
			if !related.is_empty() {
				meta.push(format!("related: {related}"));
			}
			let evidence = data
				.get("evidence")
				.and_then(|v| v.as_array())
				.map(|items| {
					items
						.iter()
						.filter_map(|item| item.as_str())
						.collect::<Vec<_>>()
						.join(", ")
				})
				.unwrap_or_default();
			if !evidence.is_empty() {
				meta.push(format!("evidence: {evidence}"));
			}
			if !meta.is_empty() {
				block_section("provenance");
				for line in meta {
					block_row_text(&line.dimmed().to_string());
				}
			}
			block_close_ok(command, Some("memory inspected"));
			println!();
		}
		"delete" => {
			let index = data.get("index").and_then(|v| v.as_u64()).unwrap_or(0);
			let preview = data.get("content_preview").and_then(|v| v.as_str()).unwrap_or("");
			block_open(command, None);
			let kw = key_width(["deleted"]);
			block_row(
				"deleted",
				&format!("#{}: {}…", index, preview).bright_green().to_string(),
				kw,
			);
			block_close_ok(command, Some(&format!("deleted #{}", index)));
			println!();
		}
		"clear" => {
			let deleted = data.get("deleted").and_then(|v| v.as_u64()).unwrap_or(0);
			let errors = data
				.get("errors")
				.and_then(|v| v.as_array())
				.map(|a| a.len())
				.unwrap_or(0);
			block_open(command, None);
			if deleted == 0 {
				block_line(&"No lessons to clear.".yellow().to_string());
				block_close_ok(command, Some("empty"));
			} else {
				let kw = key_width(["cleared", "warnings"]);
				block_row(
					"cleared",
					&format!("{} lesson(s)", deleted).bright_green().to_string(),
					kw,
				);
				if errors > 0 {
					block_row(
						"warnings",
						&format!("{} file(s) could not be removed", errors).yellow().to_string(),
						kw,
					);
				}
				block_close_ok(command, Some(&format!("cleared {}", deleted)));
			}
			println!();
		}
		"evolution_list" => {
			let records = data
				.get("records")
				.and_then(|value| value.as_array())
				.cloned()
				.unwrap_or_default();
			let project = data.get("project").and_then(|v| v.as_str()).unwrap_or("?");
			let domain = data.get("domain").and_then(|v| v.as_str()).unwrap_or("?");
			block_open("/learning evolution", Some(&format!("{project}/{domain}")));
			if records.is_empty() {
				block_line(&"No matching evolved behavior.".yellow().to_string());
			} else {
				for record in &records {
					let id = record.get("id").and_then(|v| v.as_str()).unwrap_or("?");
					let name = record.get("name").and_then(|v| v.as_str()).unwrap_or("?");
					let kind = record.get("kind").and_then(|v| v.as_str()).unwrap_or("?");
					let state = record.get("state").and_then(|v| v.as_str()).unwrap_or("?");
					block_section(&format!("{name} · {kind} · {state}"));
					block_row_text(&id.dimmed().to_string());
				}
			}
			block_line(
				&"/learning evolution show <id> · approve · reject · rollback"
					.dimmed()
					.to_string(),
			);
			block_close_ok("/learning evolution", Some(&format!("{} artifact(s)", records.len())));
			println!();
		}
		"evolution_show" => {
			let record = data.get("record").cloned().unwrap_or_default();
			let name = record.get("name").and_then(|v| v.as_str()).unwrap_or("?");
			let state = record.get("state").and_then(|v| v.as_str()).unwrap_or("?");
			block_open("/learning evolution", Some(&format!("{name} · {state}")));
			if let Some(native) = data.get("native_artifact").and_then(|v| v.as_str()) {
				for line in native.lines() {
					block_row_text(line);
				}
			}
			block_close_ok("/learning evolution", Some("artifact inspected"));
			println!();
		}
		"evolution_action" => {
			let action = data.get("action").and_then(|v| v.as_str()).unwrap_or("updated");
			let record = data.get("record").cloned().unwrap_or_default();
			let name = record.get("name").and_then(|v| v.as_str()).unwrap_or("?");
			let state = record.get("state").and_then(|v| v.as_str()).unwrap_or("?");
			block_open("/learning evolution", None);
			block_row_text(&format!("{action}: {name} -> {state}").bright_green().to_string());
			block_close_ok("/learning evolution", Some(action));
			println!();
		}
		"error" => {
			let msg = data.get("message").and_then(|v| v.as_str()).unwrap_or("unknown error");
			block_open(command, None);
			block_close_err(command, msg);
			println!();
		}
		_ => return false,
	}
	true
}

/// Width of the usage bars. Short enough to sit inside a narrow terminal.
const BAR_W: usize = 24;

/// Draw a proportion, coloured by how close it is to the limit — the point of
/// `/usage` is seeing "am I about to be cut off" without reading the numbers.
fn bar(used: f64, limit: f64, render: impl Fn(f64, f64) -> String) -> String {
	if limit <= 0.0 {
		return "unlimited".dimmed().to_string();
	}
	let frac = (used / limit).clamp(0.0, 1.0);
	let filled = (frac * BAR_W as f64).round() as usize;
	let drawn = "█".repeat(filled);
	let coloured = if frac >= 0.9 {
		drawn.bright_red()
	} else if frac >= 0.7 {
		drawn.bright_yellow()
	} else {
		drawn.bright_green()
	};
	format!(
		"{}{} {:>5.1}%  {}",
		coloured,
		"░".repeat(BAR_W - filled).dimmed(),
		frac * 100.0,
		render(used, limit)
	)
}

fn money_bar(used: f64, limit: f64) -> String {
	bar(used, limit, |u, l| format!("${u:.2} / ${l:.2}"))
}

fn gb_bar(used: f64, limit: f64) -> String {
	if limit <= 0.0 {
		return format!("{used:.2} GB").dimmed().to_string();
	}
	bar(used, limit, |u, l| format!("{u:.2} / {l:.0} GB"))
}

pub fn display_usage(output: &CommandOutput) {
	let CommandOutput::Usage {
		signed_in,
		account,
		windows,
		balance_usd,
		storage_gb,
		storage_quota_gb,
		network_used_gb,
		network_included_gb,
	} = output
	else {
		return;
	};

	block_open("/usage", None);
	if !signed_in {
		block_line(&"Not signed in to Octomind.".yellow().to_string());
		block_line(&"Run `octomind login` to see your allowances.".dimmed().to_string());
		block_close_ok("/usage", Some("signed out"));
		println!();
		return;
	}

	if let Some(a) = account {
		block_row("account", &a.bright_green().to_string(), key_width(["account"]));
	}

	block_section("spend");
	let kw = key_width(windows.iter().map(|w| w.label.as_str()));
	for w in windows {
		// Machines pre-claim their future burn from the caps — show the committed
		// part next to real spend so the free headroom reads honestly.
		let mut bar = money_bar(w.spent_usd, w.allowance_usd);
		if let Some(r) = w.reserved_usd.filter(|r| *r > 0.0) {
			bar.push_str(&format!(" +${r:.2} reserved").dimmed().to_string());
		}
		block_row(&w.label, &bar, kw);
	}
	block_section("resources");
	let kw = key_width(["balance", "storage", "network"]);
	block_row("balance", &format!("${balance_usd:.2}").bright_cyan().to_string(), kw);
	block_row("storage", &gb_bar(*storage_gb, *storage_quota_gb), kw);
	block_row("network", &gb_bar(*network_used_gb, *network_included_gb), kw);

	// Summarise on committed (spent + reserved) — what actually bounds new work.
	// Still a max over the list rather than windows[0]: one window today, but a
	// pre-v2 server sends several and the summary must not silently pick one.
	let peak = windows
		.iter()
		.filter(|w| w.allowance_usd > 0.0)
		.map(|w| (w.spent_usd + w.reserved_usd.unwrap_or(0.0)) / w.allowance_usd)
		.fold(0.0_f64, f64::max);
	block_close_ok("/usage", Some(&format!("{:.0}% of allowance", peak * 100.0)));
	println!();
}

pub fn display_login(output: &CommandOutput) {
	let CommandOutput::Login {
		already_signed_in,
		account,
		verification_url,
		user_code,
	} = output
	else {
		return;
	};

	block_open("/login", Some("octomind account"));
	if *already_signed_in {
		if let Some(a) = account {
			block_row("account", &a.bright_green().to_string(), key_width(["account"]));
		}
		block_close_ok("/login", Some("already signed in"));
		println!();
		return;
	}

	let kw = key_width(["code", "url"]);
	if let Some(code) = user_code {
		block_row("code", &code.bright_yellow().bold().to_string(), kw);
	}
	if let Some(url) = verification_url {
		block_row("url", &url.bright_cyan().to_string(), kw);
	}
	block_line("");
	block_line("Confirm the code in your browser to finish signing in.");
	block_close_ok("/login", Some("waiting…"));
	println!();
}

pub fn display_share(output: &CommandOutput) {
	if let CommandOutput::Share { id, url } = output {
		block_open("/share", None);
		let kw = key_width(["url", "id"]);
		block_row("url", &url.bright_cyan().underline().to_string(), kw);
		block_row("id", &id.dimmed().to_string(), kw);
		// Surface local-only shares clearly — the URL won't work for anyone else.
		if url.starts_with("http://localhost")
			|| url.starts_with("http://127.0.0.1")
			|| url.starts_with("http://0.0.0.0")
		{
			block_line(&"⚠  Local share — visible only from this machine.".yellow().to_string());
			block_line(
				&"   Unset OCTOMIND_SHARE_URL (or set to https://octomind.run) to share publicly."
					.dimmed()
					.to_string(),
			);
		}
		block_close_ok("/share", Some(id));
		println!();
	}
}

pub fn display_analyze(output: &CommandOutput) {
	if let CommandOutput::Analyze { url, port, .. } = output {
		block_open("/analyze", None);
		let kw = key_width(["url", "port"]);
		block_row("url", &url.bright_cyan().underline().to_string(), kw);
		block_row(
			"port",
			&format!("127.0.0.1:{} (loopback only)", port).dimmed().to_string(),
			kw,
		);
		block_close_ok("/analyze", Some(&format!(":{}", port)));
		println!();
	}
}

/// Colored status glyph for a tap-run state.
fn agent_status_icon(status: &str) -> colored::ColoredString {
	match status {
		"running" => "●".bright_green(),
		"done" => "✓".bright_green(),
		"failed" => "✗".bright_red(),
		"cancelled" => "⊘".bright_yellow(),
		_ => "•".dimmed(),
	}
}

/// Smallest count that one-decimal `k` would round up to `1000.0k`; from here on, show `M`.
const M_TOKENS_THRESHOLD: u64 = 999_950;

/// Compact token count: `"850"`, `"12.4k"`, `"3.0M"`.
fn fmt_tokens(n: u64) -> String {
	if n >= M_TOKENS_THRESHOLD {
		format!("{:.1}M", n as f64 / 1_000_000.0)
	} else if n >= 1_000 {
		format!("{:.1}k", n as f64 / 1_000.0)
	} else {
		n.to_string()
	}
}

fn display_agent_status(data: &serde_json::Value) {
	use crate::utils::time::{format_ago, format_duration_short};
	let running = data
		.get("running")
		.and_then(|value| value.as_array())
		.map(Vec::as_slice)
		.unwrap_or(&[]);
	let finished = data
		.get("finished")
		.and_then(|value| value.as_array())
		.map(Vec::as_slice)
		.unwrap_or(&[]);
	let detail = data.get("detail").filter(|value| !value.is_null());
	let total = data.get("total").and_then(|value| value.as_u64()).unwrap_or(0);

	// Detail card: /status agents <id>
	if let Some(d) = detail {
		let get_str = |k: &str| d.get(k).and_then(|v| v.as_str());
		let id = get_str("id").unwrap_or("agent");
		let status = get_str("status").unwrap_or("unknown");
		block_open("/status agents", Some(id));
		let kw = key_width(["source", "role", "status", "workdir", "model", "tokens", "cost", "last"]);
		if let Some(source) = get_str("source") {
			block_row("source", &source.dimmed().to_string(), kw);
		}
		block_row("role", &get_str("role").unwrap_or("?").bright_white().to_string(), kw);
		let elapsed = d.get("elapsed_secs").and_then(|v| v.as_u64()).unwrap_or(0);
		block_row(
			"status",
			&format!(
				"{} {} · {}",
				agent_status_icon(status),
				status.bright_white(),
				format_duration_short(elapsed).dimmed()
			),
			kw,
		);
		if let Some(wd) = get_str("workdir") {
			block_row("workdir", &wd.dimmed().to_string(), kw);
		}
		if let Some(model) = get_str("model") {
			block_row("model", &model.dimmed().to_string(), kw);
		}
		let ti = d.get("tokens_input").and_then(|v| v.as_u64());
		let to = d.get("tokens_output").and_then(|v| v.as_u64());
		if ti.is_some() || to.is_some() {
			block_row(
				"tokens",
				&format!(
					"{} in · {} out",
					fmt_tokens(ti.unwrap_or(0)),
					fmt_tokens(to.unwrap_or(0))
				)
				.bright_white()
				.to_string(),
				kw,
			);
		}
		if let Some(cost) = d.get("cost").and_then(|v| v.as_f64()) {
			block_row("cost", &format!("${:.4}", cost).bright_green().to_string(), kw);
		}
		match get_str("last_action") {
			Some(la) => block_row("last", &la.bright_yellow().to_string(), kw),
			None => block_row("last", &"(no activity yet)".dimmed().to_string(), kw),
		}
		block_close_ok("/status agents", Some(status));
		println!();
		return;
	}

	// List view
	let subtitle = format!("{} running · {} recent", running.len(), finished.len());
	block_open("/status agents", Some(&subtitle));

	if running.is_empty() && finished.is_empty() {
		block_line(&"No agents offloaded in this session.".dimmed().to_string());
		block_close_ok("/status agents", Some("0 agents"));
		println!();
		return;
	}

	if !running.is_empty() {
		block_section("running");
		for a in running {
			let role = a.get("role").and_then(|v| v.as_str()).unwrap_or("?");
			let id = a.get("id").and_then(|v| v.as_str()).unwrap_or("");
			let elapsed = a.get("elapsed_secs").and_then(|v| v.as_u64()).unwrap_or(0);
			let ti = a.get("tokens_input").and_then(|v| v.as_u64()).unwrap_or(0);
			let to = a.get("tokens_output").and_then(|v| v.as_u64()).unwrap_or(0);
			let cost = a.get("cost").and_then(|v| v.as_f64());
			let head = format!(
				"{} {}  {}",
				agent_status_icon("running"),
				role.bright_white(),
				format_duration_short(elapsed).dimmed()
			);
			block_row_text(&head);
			block_row_text(&format!("  {}", id.dimmed()));
			if ti > 0 || to > 0 || cost.is_some() {
				let cost_str = cost.map(|c| format!(" · ${:.4}", c)).unwrap_or_default();
				block_row_text(&format!(
					"  {} {} {} {}{}",
					fmt_tokens(ti).bright_blue(),
					"in".dimmed(),
					fmt_tokens(to).bright_green(),
					"out".dimmed(),
					cost_str.bright_yellow(),
				));
			}
			if let Some(la) = a.get("last_action").and_then(|v| v.as_str()) {
				block_row_text(&format!("  ↳ {}", la.bright_yellow()));
			}
		}
	}

	if !finished.is_empty() {
		block_section("recent");
		for a in finished {
			let role = a.get("role").and_then(|v| v.as_str()).unwrap_or("?");
			let id = a.get("id").and_then(|v| v.as_str()).unwrap_or("");
			let status = a.get("status").and_then(|v| v.as_str()).unwrap_or("?");
			let ago = a
				.get("ago_secs")
				.and_then(|v| v.as_u64())
				.map(format_ago)
				.unwrap_or_default();
			let ti = a.get("tokens_input").and_then(|v| v.as_u64()).unwrap_or(0);
			let to = a.get("tokens_output").and_then(|v| v.as_u64()).unwrap_or(0);
			let cost = a.get("cost").and_then(|v| v.as_f64());
			let head = format!(
				"{} {}  {} {}",
				agent_status_icon(status),
				role.dimmed(),
				status.dimmed(),
				if ago.is_empty() {
					String::new()
				} else {
					format!("· {}", ago).dimmed().to_string()
				}
			);
			block_row_text(&head);
			block_row_text(&format!("  {}", id.dimmed()));
			if ti > 0 || to > 0 || cost.is_some() {
				let cost_str = cost.map(|c| format!(" · ${:.4}", c)).unwrap_or_default();
				block_row_text(&format!(
					"  {} {} {} {}{}",
					fmt_tokens(ti).bright_blue(),
					"in".dimmed(),
					fmt_tokens(to).bright_green(),
					"out".dimmed(),
					cost_str.bright_yellow(),
				));
			}
		}
	}

	block_close_ok("/status agents", Some(&format!("{} total", total)));
	println!();
}

#[cfg(test)]
#[path = "display_render_tests.rs"]
mod render_tests;

#[cfg(test)]
#[path = "display_plugin_tests.rs"]
mod plugin_tests;
