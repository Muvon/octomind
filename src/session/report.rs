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

// Session report generation module

use crate::log_debug;
use crate::session::chat::formatting::format_duration;
use crate::session::chat::markdown::render_markdown;
use crate::session::persistence::{JournalVersion, SessionLog};
use crate::session::timing::{self, SessionTurns, Turn};
use anyhow::{Context, Result};
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

/// Width of the request column in the rendered table. Requests are truncated
/// to it once, here, so the renderer never has to clip a second time (two caps
/// meant every row ended in `...` well short of the column edge).
pub const REQUEST_CELL_WIDTH: usize = 42;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SessionReport {
	pub entries: Vec<ReportEntry>,
	pub totals: ReportTotals,
	/// Genuine user turns, for the human time and energy estimate.
	pub turns: Vec<Turn>,
	/// Unix seconds the session was created, from its first SUMMARY.
	pub opened_at: Option<u64>,
	/// A human drove the session from the interactive CLI.
	pub interactive: bool,
}

/// Project of a generated session name `YYMMDD-<project>-HHMM-<id>` (see
/// `generate_session_name`); a custom `--name` is its own project. The id is two words
/// (`red-door`), or one dash-free part in older names.
pub fn project_of(name: &str) -> &str {
	let digits = |part: &str, len: usize| part.len() == len && part.bytes().all(|b| b.is_ascii_digit());
	let parts = name.split_once('-').and_then(|(date, rest)| {
		let body =
			octolib::utils::scoped_id::strip_name(rest).or_else(|| rest.rsplit_once('-').map(|(body, _id)| body))?;
		body.rsplit_once('-').map(|(project, time)| (date, project, time))
	});
	match parts {
		Some((date, project, time)) if digits(date, 6) && digits(time, 4) && !project.is_empty() => project,
		_ => name,
	}
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ReportEntry {
	pub user_request: String,
	pub cost: String,
	pub tool_calls: u32,
	pub tools_used: String,
	pub task_time: String,
	pub ai_time: String,
	pub processing_time: String,
	/// Index into `SessionReport::turns`; `None` for slash commands.
	pub turn: Option<usize>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ReportTotals {
	pub total_cost: f64,
	pub total_tool_calls: u32,
	pub total_task_time_ms: u64,
	pub total_ai_time_ms: u64,
	pub total_processing_time_ms: u64,
	pub total_requests: u32,
}

#[derive(Debug, Clone)]
struct RequestContext {
	pub user_request: String,
	pub start_timestamp: u64,
	pub end_timestamp: u64, // Last activity timestamp for this request
	pub cost_before: f64,
	pub cost_after: f64,
	pub tools: HashMap<String, u32>,
	pub api_time_before: u64,  // Total API time before this request
	pub api_time_after: u64,   // Total API time after this request
	pub tool_time_before: u64, // Total tool time before this request
	pub tool_time_after: u64,  // Total tool time after this request
	pub turn: Option<usize>,
}

impl SessionReport {
	/// Generate a session report from the session log file
	pub fn generate_from_log(session_log_path: &str) -> Result<SessionReport> {
		let log = crate::session::persistence::SessionLog::open(Path::new(session_log_path))?;

		let mut contexts: Vec<RequestContext> = Vec::new();
		let mut current_context: Option<RequestContext> = None;
		let mut turns: Vec<Turn> = Vec::new();
		let mut opened_at = None;
		let mut interactive = false;
		let mut last_total_cost = 0.0;
		let mut last_total_api_time_ms = 0u64;
		let mut last_total_tool_time_ms = 0u64;

		// Read all log entries
		let mut all_entries: Vec<Value> = Vec::new();
		for line in log {
			let line = line?;
			if line.trim().is_empty() {
				continue;
			}
			if let Ok(log_entry) = serde_json::from_str::<Value>(&line) {
				all_entries.push(log_entry);
			}
		}

		// Compression snapshots re-append the surviving messages to the log
		// (see `log_compression_point`), so the same turn appears once per fold.
		// A re-logged message keeps its role, timestamp and content — dedupe on
		// those, or requests and their tool calls are counted many times over.
		let mut seen_messages: std::collections::HashSet<(&str, u64, &str)> = std::collections::HashSet::new();

		// Process entries and track cost/time
		for log_entry in all_entries.iter() {
			// User messages are persisted as `Message` structs with `role:"user"` (no
			// `type` field). Synthesize "USER" so the request-context machinery picks
			// them up alongside `{"type":"COMMAND",…}` entries. Without this, /report
			// only ever shows slash commands and skips real chat turns.
			let role = log_entry.get("role").and_then(|r| r.as_str()).unwrap_or("");
			let content = log_entry.get("content").and_then(|c| c.as_str()).unwrap_or("");
			let log_type = log_entry.get("type").and_then(|t| t.as_str()).unwrap_or_else(|| {
				// Only a genuine user turn opens a new row. Skills, `<system-note>`,
				// supervisor steers and continuation wrappers are injected with
				// `role:"user"` too; counting them fills the table with generated
				// requests and splits the real one's cost across dozens of rows.
				if role == "user"
					&& !content.trim().is_empty()
					&& !crate::session::is_system_managed_user_content(content)
				{
					"USER"
				} else {
					""
				}
			});
			let entry_timestamp = log_entry.get("timestamp").and_then(|t| t.as_u64()).unwrap_or(0);

			// Markers (SUMMARY, COMMAND, …) may legitimately repeat; only messages
			// are re-appended verbatim by compression snapshots.
			if !role.is_empty() && !seen_messages.insert((role, entry_timestamp, content)) {
				continue;
			}

			match log_type {
				"STATS" => {
					// Running totals checkpointed at a request boundary — this is what
					// closes the previous request's cost/time window.
					if let Some(total_cost) = log_entry.get("total_cost").and_then(|c| c.as_f64()) {
						last_total_cost = total_cost;
					}
					if let Some(total_api_time) = log_entry.get("total_api_time_ms").and_then(|t| t.as_u64()) {
						last_total_api_time_ms = total_api_time;
					}
					if let Some(total_tool_time) = log_entry.get("total_tool_time_ms").and_then(|t| t.as_u64()) {
						last_total_tool_time_ms = total_tool_time;
					}
				}
				"USER" | "COMMAND" => {
					// Save previous context if exists
					if let Some(mut ctx) = current_context.take() {
						ctx.cost_after = last_total_cost;
						ctx.api_time_after = last_total_api_time_ms;
						ctx.tool_time_after = last_total_tool_time_ms;
						contexts.push(ctx);
					}

					// Start new context
					let content = if log_type == "USER" {
						log_entry
							.get("content")
							.and_then(|c| c.as_str())
							.unwrap_or("")
							.to_string()
					} else {
						log_entry
							.get("command")
							.and_then(|c| c.as_str())
							.unwrap_or("")
							.to_string()
					};

					let turn = (log_type == "USER").then(|| {
						turns.push(Turn {
							input_at: entry_timestamp,
							done_at: entry_timestamp,
							words_in: content.split_whitespace().count(),
							..Default::default()
						});
						turns.len() - 1
					});
					current_context = Some(RequestContext {
						user_request: content,
						start_timestamp: entry_timestamp,
						end_timestamp: entry_timestamp,
						cost_before: last_total_cost,
						cost_after: last_total_cost,
						tools: HashMap::new(),
						api_time_before: last_total_api_time_ms,
						api_time_after: last_total_api_time_ms,
						tool_time_before: last_total_tool_time_ms,
						tool_time_after: last_total_tool_time_ms,
						turn,
					});
				}
				"TOOL_CALL" => {
					// Track tool usage (test-only log type)
					if let Some(ref mut ctx) = current_context {
						if let Some(tool_name) = log_entry.get("tool_name").and_then(|t| t.as_str()) {
							*ctx.tools.entry(tool_name.to_string()).or_insert(0) += 1;
						}
					}
				}
				_ => {
					// Assistant messages with tool_calls embedded (production format)
					if role == "assistant" {
						if let Some(ref mut ctx) = current_context {
							if let Some(tool_calls) = log_entry.get("tool_calls").and_then(|tc| tc.as_array()) {
								for tc in tool_calls {
									if let Some(tool_name) = tc.get("name").and_then(|n| n.as_str()) {
										*ctx.tools.entry(tool_name.to_string()).or_insert(0) += 1;
									}
								}
							}
						}
					}
					// Only agent activity ends a run: STATS/SUMMARY markers land at the
					// next input and would erase the gap the human spent reading.
					if role == "assistant" || role == "tool" {
						if let Some(turn) = turns.last_mut() {
							turn.done_at = turn.done_at.max(entry_timestamp);
							if role == "assistant" {
								turn.words_out += content.split_whitespace().count();
							} else {
								turn.diff_lines += timing::diff_lines(content);
							}
						}
					}
					// SUMMARY entries carry the running totals via `session_info`. They
					// land only on `save()`, which is coarser than one per request —
					// `log_stats_checkpoint` fills the gaps with STATS at every request
					// boundary. Pull cost AND time here; without the time pulls,
					// ai/processing read 0ms whenever a SUMMARY closes the window.
					if let Some(session_info) = log_entry.get("session_info") {
						if let Some(total_cost) = session_info.get("total_cost").and_then(|c| c.as_f64()) {
							last_total_cost = total_cost;
						}
						if let Some(api_ms) = session_info.get("total_api_time_ms").and_then(|t| t.as_u64()) {
							last_total_api_time_ms = api_ms;
						}
						if let Some(tool_ms) = session_info.get("total_tool_time_ms").and_then(|t| t.as_u64()) {
							last_total_tool_time_ms = tool_ms;
						}
						if session_info.get("interactive").and_then(|i| i.as_bool()) == Some(true) {
							interactive = true;
						}
						if opened_at.is_none() {
							opened_at = session_info.get("created_at").and_then(|c| c.as_u64());
						}
					}
				}
			}

			// Track end timestamp for task time: last activity during this request
			if log_type != "USER" && log_type != "COMMAND" {
				if let Some(ref mut ctx) = current_context {
					if entry_timestamp > ctx.end_timestamp {
						ctx.end_timestamp = entry_timestamp;
					}
				}
			}
		}

		// Save the last context if exists
		if let Some(mut ctx) = current_context {
			ctx.cost_after = last_total_cost;
			ctx.api_time_after = last_total_api_time_ms;
			ctx.tool_time_after = last_total_tool_time_ms;
			contexts.push(ctx);
		}

		// Convert contexts to report entries
		let mut entries = Vec::new();
		let mut totals = ReportTotals {
			total_cost: 0.0,
			total_tool_calls: 0,
			total_task_time_ms: 0,
			total_ai_time_ms: 0,
			total_processing_time_ms: 0,
			total_requests: 0,
		};

		for (i, ctx) in contexts.iter().enumerate() {
			let tool_calls: u32 = ctx.tools.values().sum();
			let tools_used = Self::format_tools_used(&ctx.tools);
			let cost_delta = clamp_non_negative(ctx.cost_after - ctx.cost_before);

			// AI Time = API latency delta from STATS entries
			let ai_time_ms = ctx.api_time_after.saturating_sub(ctx.api_time_before);

			// Processing Time = Tool execution time delta from STATS entries
			let processing_time_ms = ctx.tool_time_after.saturating_sub(ctx.tool_time_before);

			// Task time = wall-clock time from user input to last activity for this request
			let task_time_ms = if ctx.end_timestamp > ctx.start_timestamp {
				(ctx.end_timestamp - ctx.start_timestamp) * 1000 // Convert to ms
			} else if i + 1 < contexts.len() {
				// Fallback: no end_timestamp tracked (e.g. commands with no activity)
				0
			} else {
				// Last request still in progress — measure to now
				let current_timestamp = std::time::SystemTime::now()
					.duration_since(std::time::UNIX_EPOCH)
					.unwrap_or_default()
					.as_secs();

				if current_timestamp > ctx.start_timestamp {
					(current_timestamp - ctx.start_timestamp) * 1000 // Convert to ms
				} else {
					0
				}
			};

			totals.total_cost += cost_delta;
			totals.total_tool_calls += tool_calls;
			totals.total_task_time_ms += task_time_ms;
			totals.total_ai_time_ms += ai_time_ms;
			totals.total_processing_time_ms += processing_time_ms;
			totals.total_requests += 1;

			// Debug output to understand what we're getting
			log_debug!(
				"Request: '{}', Cost delta: {:.5}, AI time: {}ms, Processing time: {}ms",
				ctx.user_request,
				cost_delta,
				ai_time_ms,
				processing_time_ms
			);

			// Debug task time calculation
			log_debug!(
				"Task time calc: start={}, end={}, task_time_ms={}",
				ctx.start_timestamp,
				ctx.end_timestamp,
				task_time_ms
			);

			entries.push(ReportEntry {
				user_request: Self::truncate_request(&ctx.user_request, REQUEST_CELL_WIDTH),
				cost: format!("{:.5}", cost_delta),
				tool_calls,
				tools_used,
				task_time: format_duration(task_time_ms),
				ai_time: format_duration(ai_time_ms),
				processing_time: format_duration(processing_time_ms),
				turn: ctx.turn,
			});
		}

		Ok(SessionReport {
			entries,
			totals,
			turns,
			opened_at,
			interactive,
		})
	}

	/// Turns submitted since `since` (unix seconds) in every interactive session
	/// log under `sessions_dir`, oldest session first. Logs untouched since then
	/// are skipped unopened.
	pub fn turns_since(sessions_dir: &Path, since: u64) -> Result<Vec<SessionTurns>> {
		let since_time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(since);
		let mut sessions = Vec::new();
		for entry in std::fs::read_dir(sessions_dir)? {
			let path = entry?.path();
			let Some(name) = path
				.file_name()
				.and_then(|name| name.to_str())
				.and_then(|name| name.strip_suffix(".jsonl.zst"))
			else {
				continue;
			};
			if std::fs::metadata(&path)?.modified()? < since_time {
				continue;
			}
			let report = Self::generate_from_log(&path.to_string_lossy())
				.with_context(|| format!("reading session log {}", path.display()))?;
			if !report.interactive {
				continue;
			}
			let turns: Vec<Turn> = report.turns.into_iter().filter(|turn| turn.input_at >= since).collect();
			if !turns.is_empty() {
				sessions.push(SessionTurns {
					name: name.to_string(),
					opened_at: report.opened_at,
					turns,
				});
			}
		}
		// Session names start with their creation time.
		sessions.sort_by(|a, b| a.name.cmp(&b.name));
		Ok(sessions)
	}

	/// Format tools used as "tool_name(count), tool_name(count)"
	fn format_tools_used(tools: &HashMap<String, u32>) -> String {
		if tools.is_empty() {
			return "-".to_string();
		}

		let mut tool_list: Vec<String> = tools
			.iter()
			.map(|(name, count)| format!("{}({})", name, count))
			.collect();
		tool_list.sort();
		tool_list.join(", ")
	}

	/// Flatten a request to one line and truncate it for table display.
	/// Pasted input arrives indented and multi-line; without flattening the cap
	/// is spent on leading whitespace and the row shows nothing but "...".
	fn truncate_request(request: &str, max_len: usize) -> String {
		let mut flat = String::with_capacity(request.len());
		let mut prev_space = false;
		for c in request.chars() {
			let is_space = c.is_whitespace();
			if is_space && (prev_space || flat.is_empty()) {
				continue;
			}
			flat.push(if is_space { ' ' } else { c });
			prev_space = is_space;
		}
		let flat = flat.trim_end();
		if flat.chars().count() <= max_len {
			flat.to_string()
		} else {
			let truncated: String = flat.chars().take(max_len - 3).collect();
			format!("{}...", truncated)
		}
	}

	/// Generate markdown table for the report
	pub fn generate_markdown_table(&self) -> String {
		let mut markdown = String::new();

		// Table header
		markdown.push_str(
			"| User Request | Cost ($) | Tool Calls | Tools Used | Task Time | AI Time | Processing Time |\n",
		);
		markdown
			.push_str("|--------------|----------|------------|------------|-----------|---------|----------------|\n");

		// Table rows
		for entry in &self.entries {
			markdown.push_str(&format!(
				"| {} | {} | {} | {} | {} | {} | {} |\n",
				self.escape_markdown(&entry.user_request),
				entry.cost,
				entry.tool_calls,
				self.escape_markdown(&entry.tools_used),
				entry.task_time,
				entry.ai_time,
				entry.processing_time
			));
		}

		// Totals row
		markdown.push_str(&format!(
			"| **TOTAL** | **{:.5}** | **{}** | **{} total calls** | **{}** | **{}** | **{}** |\n",
			self.totals.total_cost,
			self.totals.total_tool_calls,
			self.totals.total_tool_calls,
			format_duration(self.totals.total_task_time_ms),
			format_duration(self.totals.total_ai_time_ms),
			format_duration(self.totals.total_processing_time_ms)
		));

		markdown
	}

	/// Escape markdown special characters in table cells
	fn escape_markdown(&self, text: &str) -> String {
		text.replace("|", "\\|").replace("\n", " ").replace("\r", "")
	}

	/// Display the report with summary information using markdown rendering
	pub fn display(&self, config: &crate::config::Config) {
		// Generate the full markdown report
		let markdown_report = self.to_markdown_string();

		let rendered = if config.enable_markdown_rendering {
			render_markdown(&markdown_report, &config.markdown_theme)
		} else {
			None
		};
		match rendered {
			Some(text) => print!("{}", text),
			None => self.display_plain(&markdown_report),
		}
	}

	/// Generate markdown report as string
	pub fn to_markdown_string(&self) -> String {
		let mut markdown_report = String::new();

		// Header
		markdown_report.push_str("# 📊 Session Usage Report\n\n");

		// Table
		markdown_report.push_str(&self.generate_markdown_table());
		markdown_report.push('\n');

		// Summary
		markdown_report.push_str(&format!(
			"## 📈 Summary\n\n**{}** requests • **${:.5}** total cost • **{}** tool calls • **{}** task time • **{}** AI time • **{}** processing time\n",
			self.totals.total_requests,
			self.totals.total_cost,
			self.totals.total_tool_calls,
			format_duration(self.totals.total_task_time_ms),
			format_duration(self.totals.total_ai_time_ms),
			format_duration(self.totals.total_processing_time_ms)
		));

		markdown_report
	}

	/// Generate plain text report (for WebSocket/API)
	pub fn to_plain_string(&self) -> String {
		let markdown = self.to_markdown_string();
		// Convert markdown to plain text
		markdown
			.replace("# ", "")
			.replace("## ", "")
			.replace("**", "")
			.replace("|", " ")
	}

	/// Generate structured JSON report (for WebSocket/API)
	pub fn to_json(&self) -> serde_json::Value {
		serde_json::json!({
			"entries": self.entries.iter().map(|e| serde_json::json!({
				"user_request": e.user_request,
				"cost": e.cost,
				"tool_calls": e.tool_calls,
				"tools_used": e.tools_used,
				"task_time": e.task_time,
				"ai_time": e.ai_time,
				"processing_time": e.processing_time
			})).collect::<Vec<_>>(),
			"totals": {
				"total_cost": self.totals.total_cost,
				"total_tool_calls": self.totals.total_tool_calls,
				"total_task_time_ms": self.totals.total_task_time_ms,
				"total_ai_time_ms": self.totals.total_ai_time_ms,
				"total_processing_time_ms": self.totals.total_processing_time_ms,
				"total_requests": self.totals.total_requests
			}
		})
	}

	/// Display report as plain text (fallback)
	fn display_plain(&self, markdown_report: &str) {
		// Convert markdown to plain text for fallback
		let plain_text = markdown_report
			.replace("# ", "")
			.replace("## ", "")
			.replace("**", "")
			.replace("*", "");
		// Use print! instead of println! to avoid extra newline since content may already have them
		print!("{}", plain_text);
	}
}

/// What a session used: its running totals at one moment, or what it used over
/// a period. The tokens are the main model's; `cost` also holds what
/// subagents, plugins and compression spent.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub struct UsageTotals {
	/// US dollars.
	pub cost: f64,
	/// The main model's share of `cost`. `None` when the session has a request
	/// whose cost was never recorded.
	pub main_cost: Option<f64>,
	pub input_tokens: u64,
	pub output_tokens: u64,
	pub cache_read_tokens: u64,
	pub cache_write_tokens: u64,
	pub reasoning_tokens: u64,
}

impl UsageTotals {
	pub fn of(info: &crate::session::SessionInfo) -> Self {
		Self {
			cost: info.total_cost,
			main_cost: info.main_cost,
			input_tokens: info.input_tokens,
			output_tokens: info.output_tokens,
			cache_read_tokens: info.cache_read_tokens,
			cache_write_tokens: info.cache_write_tokens,
			reasoning_tokens: info.reasoning_tokens,
		}
	}

	/// What was used after `earlier`. Saturating: a log without a SUMMARY is
	/// restored from its last checkpoint, which can hold less than an earlier one.
	fn since(&self, earlier: &Self) -> Self {
		let had_earlier_usage = earlier.cost > 0.0
			|| earlier.input_tokens > 0
			|| earlier.output_tokens > 0
			|| earlier.cache_read_tokens > 0
			|| earlier.cache_write_tokens > 0
			|| earlier.reasoning_tokens > 0;
		let main_cost = match (self.main_cost, earlier.main_cost) {
			(Some(main), Some(prev)) => Some(clamp_non_negative(main - prev)),
			// Without an earlier main_cost, subtracting 0 would attribute pre-window
			// spend to this window when an older snapshot already recorded usage.
			(Some(main), None) if !had_earlier_usage => Some(clamp_non_negative(main)),
			_ => None,
		};
		Self {
			cost: clamp_non_negative(self.cost - earlier.cost),
			main_cost,
			input_tokens: self.input_tokens.saturating_sub(earlier.input_tokens),
			output_tokens: self.output_tokens.saturating_sub(earlier.output_tokens),
			cache_read_tokens: self.cache_read_tokens.saturating_sub(earlier.cache_read_tokens),
			cache_write_tokens: self.cache_write_tokens.saturating_sub(earlier.cache_write_tokens),
			reasoning_tokens: self.reasoning_tokens.saturating_sub(earlier.reasoning_tokens),
		}
	}
}

fn clamp_non_negative(value: f64) -> f64 {
	if value > 0.0 {
		value
	} else {
		0.0
	}
}

/// The running totals as a log row holds them. A `STATS` checkpoint has these
/// keys itself and a `SUMMARY` has them inside `session_info`, under the same
/// names. Only a checkpoint has `timestamp` among them.
#[derive(serde::Deserialize)]
struct LoggedTotals {
	#[serde(default, deserialize_with = "crate::session::persistence::lenient")]
	timestamp: Option<u64>,
	#[serde(default)]
	total_cost: Option<f64>,
	#[serde(default)]
	main_cost: Option<f64>,
	#[serde(default, deserialize_with = "crate::session::persistence::lenient")]
	input_tokens: Option<u64>,
	#[serde(default, deserialize_with = "crate::session::persistence::lenient")]
	output_tokens: Option<u64>,
	#[serde(default, deserialize_with = "crate::session::persistence::lenient")]
	cache_read_tokens: Option<u64>,
	#[serde(default, deserialize_with = "crate::session::persistence::lenient")]
	cache_write_tokens: Option<u64>,
	#[serde(default, deserialize_with = "crate::session::persistence::lenient")]
	reasoning_tokens: Option<u64>,
}

impl LoggedTotals {
	/// Totals only grow, so each one is raised and never lowered: a request
	/// served from the cache alone logs zero input tokens.
	fn raise(&self, totals: &mut UsageTotals) {
		totals.cost = totals.cost.max(self.total_cost.unwrap_or(0.0));
		if let Some(main) = self.main_cost {
			totals.main_cost = Some(totals.main_cost.map_or(main, |known| known.max(main)));
		}
		totals.input_tokens = totals.input_tokens.max(self.input_tokens.unwrap_or(0));
		totals.output_tokens = totals.output_tokens.max(self.output_tokens.unwrap_or(0));
		totals.cache_read_tokens = totals.cache_read_tokens.max(self.cache_read_tokens.unwrap_or(0));
		totals.cache_write_tokens = totals.cache_write_tokens.max(self.cache_write_tokens.unwrap_or(0));
		totals.reasoning_tokens = totals.reasoning_tokens.max(self.reasoning_tokens.unwrap_or(0));
	}
}

#[derive(serde::Deserialize)]
struct LoggedSummary {
	#[serde(default, deserialize_with = "crate::session::persistence::lenient")]
	timestamp: Option<u64>,
	session_info: Option<LoggedTotals>,
}

/// What the session used since each moment of `since` (unix seconds), given
/// `now`, its running totals at this moment.
///
/// The log holds the running totals at every request boundary
/// (`log_stats_checkpoint`) and at every save, so the use since a moment is the
/// totals now minus the totals of the snapshots written before it. A moment
/// earlier than the first snapshot gets everything.
pub fn used_since<const N: usize>(session_log: &Path, now: UsageTotals, since: [u64; N]) -> Result<[UsageTotals; N]> {
	UsageHistory::default().used_since(session_log, now, since)
}

/// One aggregate per window and the range of cutoffs that give that aggregate.
/// No journal rows are retained, even for long-lived sessions.
#[derive(Clone, Copy, Default)]
struct UsageWindow {
	before: UsageTotals,
	last_included: Option<u64>,
	first_excluded: Option<u64>,
}

pub(crate) struct UsageHistory<const N: usize> {
	pub(crate) version: Option<JournalVersion>,
	offset: u64,
	windows: [UsageWindow; N],
}

impl<const N: usize> Default for UsageHistory<N> {
	fn default() -> Self {
		Self {
			version: None,
			offset: 0,
			windows: [UsageWindow::default(); N],
		}
	}
}

impl<const N: usize> UsageHistory<N> {
	pub(crate) fn used_since(
		&mut self,
		session_log: &Path,
		now: UsageTotals,
		since: [u64; N],
	) -> Result<[UsageTotals; N]> {
		let file = std::fs::File::open(session_log)
			.with_context(|| format!("failed to open session log {}", session_log.display()))?;
		// Never wait for a writer on the command path. The full reader can
		// still handle an append in progress, but cannot reuse or cache it.
		let version = file.try_lock_shared().ok().and_then(|()| JournalVersion::read(&file));
		let reuse = self.version.take().is_some_and(|old| Some(old) == version)
			&& self.windows.iter().zip(since).all(|(window, cutoff)| {
				window.last_included.is_none_or(|last| last < cutoff)
					&& window.first_excluded.is_none_or(|first| cutoff <= first)
			});
		let mut windows = if reuse {
			self.windows
		} else {
			[UsageWindow::default(); N]
		};
		let mut journal = SessionLog::new(std::io::BufReader::new(file));
		if reuse {
			journal = journal.at_frame(self.offset)?;
		}
		let malformed = || format!("usage snapshot malformed in {}", session_log.display());
		for line in journal.by_ref() {
			let line = line?;
			#[cfg(test)]
			USAGE_ROWS_READ.with(|rows| rows.set(rows.get() + 1));
			let (written_at, totals) = match crate::session::persistence::entry_kind(&line) {
				Some("STATS") => {
					let checkpoint: LoggedTotals = serde_json::from_str(&line).with_context(malformed)?;
					(checkpoint.timestamp, checkpoint)
				}
				Some("SUMMARY") => {
					let summary: LoggedSummary = serde_json::from_str(&line).with_context(malformed)?;
					let Some(totals) = summary.session_info else {
						continue;
					};
					(summary.timestamp, totals)
				}
				_ => continue,
			};
			let Some(written_at) = written_at else {
				continue;
			};
			for (window, cutoff) in windows.iter_mut().zip(since) {
				if written_at < cutoff {
					totals.raise(&mut window.before);
					window.last_included = Some(window.last_included.map_or(written_at, |last| last.max(written_at)));
				} else {
					window.first_excluded =
						Some(window.first_excluded.map_or(written_at, |first| first.min(written_at)));
				}
			}
		}
		if let (Some(version), Some(offset)) = (version, journal.restart_offset()) {
			if version.len == offset {
				self.version = Some(version);
				self.offset = offset;
				self.windows = windows;
			}
		}
		Ok(windows.map(|window| now.since(&window.before)))
	}
}

#[cfg(test)]
thread_local! {
	static USAGE_ROWS_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod tests;
