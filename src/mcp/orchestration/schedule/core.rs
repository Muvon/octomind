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

//! Core schedule tool: global store, MCP handler, and session-loop helpers.

use super::storage::{
	parse_duration_secs, parse_when, EveryUpdate, ScheduleAction, ScheduleEntry, ScheduleStore, ScheduledToolCall,
	TriggerMode, WhenUpdate,
};
use crate::mcp::{McpFunction, McpToolCall, McpToolResult};
use anyhow::Result;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, OnceLock};

// ---------------------------------------------------------------------------
// Global store
// ---------------------------------------------------------------------------

static SCHEDULE_STORE: OnceLock<Arc<Mutex<ScheduleStore>>> = OnceLock::new();

/// Get schedule storage for the current context.
/// Returns session-scoped storage if in a session, otherwise CLI global.
fn get_store() -> Arc<Mutex<ScheduleStore>> {
	if let Some(session_id) = crate::session::context::current_session_id() {
		crate::session::context::get_schedule_storage(&session_id)
	} else {
		SCHEDULE_STORE
			.get_or_init(|| Arc::new(Mutex::new(ScheduleStore::new())))
			.clone()
	}
}

// ---------------------------------------------------------------------------
// Session-loop helpers (called from main_loop.rs)
// ---------------------------------------------------------------------------

/// Flush all due entries into the session inbox.  Call once per loop iteration
/// so the inbox is the single source of truth for all injected messages.
pub fn flush_due_to_inbox(config: &crate::config::Config) {
	let store = get_store();
	let mut mutated = false;
	// NOTE: must NOT use `while let Some(entry) = store.lock().unwrap().pop_due()`.
	// The MutexGuard temporary in a `while let` scrutinee lives for the entire
	// loop body, so re-locking inside the body (to reschedule) deadlocks.
	loop {
		let entry = match store.lock().unwrap().pop_due() {
			Some(e) => e,
			None => break,
		};
		mutated = true;

		// If this is a repeating entry, re-add it before pushing to inbox.
		if entry.interval_secs.is_some() {
			let next = entry.reschedule();
			store.lock().unwrap().add(next);
			// Wake the monitor so it recalculates the next sleep duration.
			if let Some(sid) = crate::session::context::current_session_id() {
				crate::session::context::notify_schedule_change(&sid);
			}
		}
		dispatch_entry(entry, config);
	}
	if mutated {
		persist_schedule_snapshot();
	}
}

/// True when no tap, scheduled tool call or detached shell job is running.
pub fn is_session_idle() -> bool {
	!crate::session::tap_runs::has_running_jobs()
		&& !super::execution::has_running()
		&& !crate::session::background_jobs::has_pending()
}

/// Flush all idle-mode entries into the session inbox iff the session is
/// idle (no running taps, no running background jobs). One-shot entries are
/// consumed; repeating entries (`interval_secs = Some(_)`) are re-added.
pub fn flush_idle_to_inbox(config: &crate::config::Config) {
	if !is_session_idle() {
		return;
	}
	let store = get_store();
	if !store.lock().unwrap().has_idle() {
		return;
	}
	// Drain ALL idle entries first, then process: pop_idle pops unconditionally
	// (unlike pop_due there is no trigger_at gate), so re-adding a repeating
	// entry inside the drain loop would pop it right back — an infinite loop
	// that hangs the session and grows the inbox unboundedly.
	let mut drained = Vec::new();
	while let Some(entry) = store.lock().unwrap().pop_idle() {
		drained.push(entry);
	}
	let mutated = !drained.is_empty();
	for entry in drained {
		if entry.interval_secs.is_some() {
			let next = entry.reschedule();
			store.lock().unwrap().add(next);
		}
		dispatch_entry(entry, config);
	}
	if mutated {
		persist_schedule_snapshot();
	}
}

fn dispatch_entry(entry: ScheduleEntry, config: &crate::config::Config) {
	match &entry.action {
		ScheduleAction::Message { message } => {
			crate::session::inbox::push_inbox_message(crate::session::inbox::InboxMessage {
				source: crate::session::inbox::InboxSource::Schedule { id: entry.id.clone() },
				content: message.clone(),
			});
		}
		ScheduleAction::ToolCall { .. } => super::execution::dispatch(entry, config),
	}
}

/// Returns true if there are any pending idle-mode entries.
pub fn has_pending_idle_schedules() -> bool {
	get_store().lock().unwrap().has_idle()
}

// ---------------------------------------------------------------------------
// Persistence: write snapshot after every mutation, replay last on resume
// ---------------------------------------------------------------------------

/// Append the current schedule store to the session log (best-effort, no-op outside a session).
/// Lock is held only long enough to clone the entries; file I/O happens after release.
fn persist_schedule_snapshot() {
	let Some(session_id) = crate::session::context::current_session_id() else {
		return;
	};
	let entries_snapshot: Vec<ScheduleEntry> = {
		let store = get_store();
		let guard = store.lock().unwrap();
		guard.entries().to_vec()
	};
	if let Err(e) = crate::session::logger::log_schedule_snapshot(&session_id, &entries_snapshot) {
		crate::log_debug!("Failed to log schedule snapshot: {}", e);
	}
}

/// Put schedule entries read back from the session log into session-scoped storage.
/// Called once, by the session load from disk.
pub fn restore_schedule(session_id: &crate::session::context::SessionId, entries: Vec<ScheduleEntry>) {
	let count = entries.len();
	let storage = crate::session::context::get_schedule_storage(session_id);
	storage.lock().unwrap().seed_entries(entries);
	crate::log_debug!("Restored {} scheduled entries for session '{}'", count, session_id);
}

/// Returns true if there are any pending scheduled entries.
pub fn has_pending_schedules() -> bool {
	!get_store().lock().unwrap().is_empty() || super::execution::has_running()
}

/// Time until the next scheduled entry is due, if any — a wake the session
/// knows about in advance (the cache keepalive bridges it exactly).
pub fn next_due_in() -> Option<std::time::Duration> {
	get_store().lock().unwrap().next_due_duration()
}

/// Longest single timer wait before the wall clock is read again. Tokio timers
/// count monotonic time, which stops while the machine sleeps (macOS sleep, Linux
/// suspend), so one long wait would fire late by however long the machine slept.
/// Entry times are wall-clock times, so the wait is cut into steps this long.
const WALL_CLOCK_RECHECK: std::time::Duration = std::time::Duration::from_secs(30);

/// Returns a future that resolves when the next scheduled entry is due.
/// Never resolves when the store is empty and there is no session — so the
/// select! arm is a no-op when nothing is scheduled.
///
/// Also wakes up when schedules change (new/edited/removed) via schedule notify.
pub async fn next_schedule_sleep() {
	let session_id = crate::session::context::current_session_id();
	loop {
		let due_in = get_store().lock().unwrap().next_due_duration();
		match (due_in, session_id.as_ref()) {
			(Some(d), _) if d.is_zero() => return,
			(Some(d), Some(sid)) => {
				// Wait for the next step OR a schedule change notification
				let notify = crate::session::context::get_schedule_notify(sid);
				tokio::select! {
					_ = tokio::time::sleep(d.min(WALL_CLOCK_RECHECK)) => {}
					_ = notify.notified() => return,
				}
			}
			(Some(d), None) => tokio::time::sleep(d.min(WALL_CLOCK_RECHECK)).await,
			(None, Some(sid)) => {
				// No schedules - wait for notification that one was added
				let notify = crate::session::context::get_schedule_notify(sid);
				notify.notified().await;
				return;
			}
			(None, None) => futures::future::pending::<()>().await,
		}
	}
}

// ---------------------------------------------------------------------------
// MCP tool definition
// ---------------------------------------------------------------------------

pub fn get_schedule_function() -> McpFunction {
	McpFunction {
		name: "schedule".to_string(),
		freeform: None,
		annotations: None,
		description: r#"Schedule either a message to yourself or a direct MCP tool call in the current session — once at a future time, on next idle, or repeatedly. The session stays alive while schedules or their tool executions remain pending; this is session-bound scheduling, not system cron.

Choose exactly one payload when adding:
- message: remind yourself or start a parent-agent turn when judgment or conversation context is needed.
- tool_call: execute a known tool directly, without a parent-model turn to interpret a reminder. Supply {"name":"tool_name","arguments":{...}}. The tool must be available in this session both when scheduled and when fired; normal authorization and guardrails still apply. Results and errors arrive in the session inbox.

One-shot entries fire once and are removed. Repeating entries (every) keep their ID until removed; give each loop an explicit stop condition. A tool execution never overlaps another execution of the same schedule; ticks while it is busy are skipped, not queued. Removing an entry cancels future firings, not work already launched. The working directory is captured when scheduling. Timers run when the session's scheduler is serviced, not as hard real-time deadlines.

Commands:
- add: schedule a message or tool_call ('when' optional only for idle entries — see below)
- list: show pending entries with payloads, IDs, trigger times, and countdown
- remove: cancel future firings by 'id'
- edit: update when, description, every, or replace the payload with message or tool_call

'when' format (local timezone):
- 'idle' — fires the next time the session is idle (no running taps, no background jobs)
- 'now' — fires on the next scheduler tick (immediately)
- Relative: 'in 5m', 'in 2h', 'in 1h30m', 'in 90s', 'in 2h 30m'
- Time today: '15:30', '3:30pm', '9am' (if already past, fires tomorrow)
- Exact datetime: '2026-03-22 15:30'

'every' format (optional, omit for one-shot):
- 'idle' — fires every time the session becomes idle (pairs with when="idle" or no 'when', never with a time)
- '10m', '1h', '30s', '1h30m' fires first at 'when' (required, time-based, e.g. 'now' or 'in 10m'), then every interval after
- To stop a repeating entry use remove, or clear interval with edit every='none'

If neither 'when' nor 'every' is provided, the entry defaults to when="idle" (one-shot at next idle). A time interval in 'every' without a time-based 'when' is rejected.

'description' is what this task is about (shown in list, helps track intent).
'message' is the EXACT text injected verbatim as a user message when the entry fires. Write it as if a human typed it: include all context the AI will need to act on it, because the AI will see only this message at trigger time with no other hint about why it arrived."#.to_string(),
		parameters: json!({
			"type": "object",
			"properties": {
				"command": {
					"type": "string",
					"enum": ["add", "list", "remove", "edit"],
					"description": "Action to perform."
				},
				"when": {
					"type": "string",
					"description": "When to fire. 'idle' fires on the next session idle (no running taps/jobs). 'now' fires immediately. Relative: 'in 5m', 'in 1h30m'. Time today: '15:30', '3:30pm'. Exact: '2026-03-22 15:30'. Omit for add only when the entry is idle (every omitted or 'idle'); required when 'every' is a time interval."
				},
				"message": {
					"type": "string",
					"description": "Exact text injected as a user message when fired. Include all context needed then. Mutually exclusive with tool_call; add requires exactly one payload."
				},
				"tool_call": {
					"type": "object",
					"description": "Direct MCP tool invocation, without a parent-model turn. Mutually exclusive with message. The tool must be enabled; normal authorization and guardrails apply. Results/errors return to the inbox. Replaces the whole payload on edit.",
					"properties": {
						"name": { "type": "string", "minLength": 1, "description": "An available MCP tool name." },
						"arguments": { "type": "object", "description": "The tool's arguments, exactly as for an immediate call." }
					},
					"required": ["name", "arguments"],
					"additionalProperties": false
				},
				"description": {
					"type": "string",
					"description": "Human-readable description of what this scheduled task is about. Shown in list output. Recommended for add; optional for edit."
				},
				"id": {
					"type": "string",
					"description": "Entry ID (from list output). Required for remove and edit."
				},
				"every": {
					"type": "string",
					"description": "Repeat interval. 'idle' fires on every session idle. Time formats: '10m', '1h', '30s', '1h30m'. Omit for one-shot. Use 'none' or 'off' in edit to clear an existing interval."
				}
			},
			"required": ["command"]
		}),
	}
}

// ---------------------------------------------------------------------------
// MCP tool handler
// ---------------------------------------------------------------------------

pub async fn execute_schedule_tool(call: &McpToolCall) -> Result<McpToolResult> {
	let command = match call.parameters.get("command") {
		Some(Value::String(s)) if !s.trim().is_empty() => s.clone(),
		Some(_) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"'command' must be a non-empty string".to_string(),
			))
		}
		None => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"missing required parameter 'command'".to_string(),
			))
		}
	};

	match command.as_str() {
		"add" => handle_add(call),
		"list" => handle_list(call),
		"remove" => handle_remove(call),
		"edit" => handle_edit(call),
		other => Ok(McpToolResult::error(
			call.tool_name.clone(),
			call.tool_id.clone(),
			format!("unknown command '{}' — use: add, list, remove, edit", other),
		)),
	}
}

// ---------------------------------------------------------------------------
// Command handlers
// ---------------------------------------------------------------------------

/// Format interval_secs as a human-readable string, e.g. "1h 30m", "10m", "45s".
fn format_interval(secs: i64) -> String {
	let parts: Vec<String> = [(secs / 3600, 'h'), ((secs % 3600) / 60, 'm'), (secs % 60, 's')]
		.into_iter()
		.filter(|(v, _)| *v > 0)
		.map(|(v, unit)| format!("{v}{unit}"))
		.collect();
	if parts.is_empty() {
		return format!("{}s", secs);
	}
	parts.join(" ")
}

fn parse_action(call: &McpToolCall) -> std::result::Result<Option<ScheduleAction>, String> {
	match (call.parameters.get("message"), call.parameters.get("tool_call")) {
		(Some(_), Some(_)) => Err("supply exactly one of 'message' or 'tool_call'".to_string()),
		(Some(Value::String(message)), None) if !message.trim().is_empty() => Ok(Some(ScheduleAction::Message {
			message: message.clone(),
		})),
		(Some(_), None) => Err("'message' must be a non-empty string".to_string()),
		(None, Some(value)) => {
			if !value.is_object() {
				return Err("'tool_call' must be an object".to_string());
			}
			let tool_call: ScheduledToolCall =
				serde_json::from_value(value.clone()).map_err(|error| format!("invalid 'tool_call': {error}"))?;
			if tool_call.name.trim().is_empty() || !tool_call.arguments.is_object() {
				return Err("'tool_call' requires a non-empty name and object arguments".to_string());
			}
			if crate::session::context::current_session_id().is_none() {
				return Err("scheduled tool calls require an active session".to_string());
			}
			if crate::mcp::tool_map::get_server_for_tool(&tool_call.name).is_none() {
				return Err(format!("tool '{}' is not available in this session", tool_call.name));
			}
			Ok(Some(ScheduleAction::ToolCall {
				tool_call,
				workdir: crate::mcp::get_thread_working_directory(),
			}))
		}
		(None, None) => Ok(None),
	}
}

fn handle_add(call: &McpToolCall) -> Result<McpToolResult> {
	let action = match parse_action(call) {
		Ok(Some(action)) => action,
		Ok(None) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"add requires exactly one of 'message' or 'tool_call'".to_string(),
			))
		}
		Err(error) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				error,
			))
		}
	};
	let delivery = match &action {
		ScheduleAction::Message { .. } => "The message will be injected as a user message.",
		ScheduleAction::ToolCall { .. } => {
			"The tool will run directly; its result or error will arrive in the session inbox."
		}
	};

	let description = match call.parameters.get("description") {
		Some(Value::String(s)) if !s.trim().is_empty() => s.clone(),
		_ => String::new(),
	};

	// Raw `when` / `every` strings — both optional. Empty/omitted `when` defaults to "idle".
	let when_raw = match call.parameters.get("when") {
		Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
		Some(_) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"'when' must be a non-empty string".to_string(),
			))
		}
		None => None,
	};
	let every_raw = match call.parameters.get("every") {
		Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
		None | Some(Value::Null) | Some(Value::String(_)) => None,
		Some(_) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"'every' must be a string".to_string(),
			))
		}
	};

	let when_is_idle = when_raw.as_deref().map(str::to_lowercase).as_deref() == Some("idle");
	let every_is_idle = every_raw.as_deref().map(str::to_lowercase).as_deref() == Some("idle");

	// Idle mode: `when="idle"`, `every="idle"`, or neither specified (default).
	let idle_mode = when_is_idle || every_is_idle || (when_raw.is_none() && every_raw.is_none());

	if idle_mode {
		// Reject inconsistent mixes: a real time alongside "idle" makes no sense.
		if when_raw.is_some() && !when_is_idle {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"cannot combine a time-based 'when' with idle scheduling — use when=\"idle\" or omit when".to_string(),
			));
		}
		if every_raw.is_some() && !every_is_idle {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"cannot combine time-based 'every' with idle scheduling — use every=\"idle\" or omit every".to_string(),
			));
		}

		let repeating = every_is_idle;
		let id = match get_store().lock().unwrap().next_id() {
			Ok(id) => id,
			Err(e) => {
				return Ok(McpToolResult::error(
					call.tool_name.clone(),
					call.tool_id.clone(),
					format!("Cannot allocate schedule ID: {e:#}"),
				))
			}
		};
		let entry = ScheduleEntry::new_idle(id.clone(), description.clone(), action, repeating);
		get_store().lock().unwrap().add(entry);
		persist_schedule_snapshot();
		if let Some(sid) = crate::session::context::current_session_id() {
			crate::session::context::notify_schedule_change(&sid);
		}
		let desc_line = if description.is_empty() {
			String::new()
		} else {
			format!("\nDescription: {}", description)
		};
		let repeat_line = if repeating {
			"\nRepeats: every idle".to_string()
		} else {
			String::new()
		};
		return Ok(McpToolResult::success(
			call.tool_name.clone(),
			call.tool_id.clone(),
			format!(
				"✅ Scheduled [{}] for next idle{}{}\n\n{}",
				id, desc_line, repeat_line, delivery
			),
		));
	}

	// Time mode — `when` is required at this point.
	let when_str = match when_raw {
		Some(s) => s,
		None => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"missing required parameter 'when' for add".to_string(),
			))
		}
	};

	let trigger_at = match parse_when(&when_str) {
		Ok(t) => t,
		Err(e) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				format!("invalid 'when' value: {}", e),
			))
		}
	};

	let interval_secs = match every_raw.as_deref() {
		Some(s) => match parse_duration_secs(s) {
			Ok(secs) if secs > 0 => Some(secs),
			Ok(_) => {
				return Ok(McpToolResult::error(
					call.tool_name.clone(),
					call.tool_id.clone(),
					"'every' duration must be greater than zero".to_string(),
				))
			}
			Err(e) => {
				return Ok(McpToolResult::error(
					call.tool_name.clone(),
					call.tool_id.clone(),
					format!("invalid 'every' value: {}", e),
				))
			}
		},
		None => None,
	};

	let id = match get_store().lock().unwrap().next_id() {
		Ok(id) => id,
		Err(e) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				format!("Cannot allocate schedule ID: {e:#}"),
			))
		}
	};
	let entry = ScheduleEntry::new(id.clone(), description.clone(), action, trigger_at, interval_secs);
	let countdown = entry.countdown();
	let trigger_fmt = entry.trigger_at.format("%Y-%m-%d %H:%M:%S").to_string();

	get_store().lock().unwrap().add(entry);
	persist_schedule_snapshot();

	// Wake up the schedule monitor so it recalculates the next due time
	if let Some(sid) = crate::session::context::current_session_id() {
		crate::session::context::notify_schedule_change(&sid);
	}
	let desc_line = if description.is_empty() {
		String::new()
	} else {
		format!("\nDescription: {}", description)
	};
	let repeat_line = match interval_secs {
		Some(secs) => format!("\nRepeats: every {}", format_interval(secs)),
		None => String::new(),
	};

	Ok(McpToolResult::success(
		call.tool_name.clone(),
		call.tool_id.clone(),
		format!(
			"✅ Scheduled [{}] at {} ({}){}{}\n\n{}",
			id, trigger_fmt, countdown, desc_line, repeat_line, delivery
		),
	))
}

fn handle_list(call: &McpToolCall) -> Result<McpToolResult> {
	let listing = render_pending_entries().unwrap_or_else(|| "No scheduled entries.".to_string());
	Ok(McpToolResult::success(
		call.tool_name.clone(),
		call.tool_id.clone(),
		listing,
	))
}

/// Render all pending schedule entries for the current context in the same
/// format `schedule(list)` shows them. Returns None when nothing is scheduled,
/// so callers (e.g. conversation compression) can skip the section entirely.
pub fn render_pending_entries() -> Option<String> {
	let store = get_store();
	let guard = store.lock().unwrap();
	let entries = guard.entries();

	if entries.is_empty() {
		return None;
	}

	let mut lines = vec![format!("{} scheduled entries:\n", entries.len())];
	for entry in entries {
		let trigger_fmt = if entry.trigger_mode == TriggerMode::Idle {
			"idle".to_string()
		} else {
			entry.trigger_at.format("%Y-%m-%d %H:%M:%S").to_string()
		};
		let desc = if entry.description.is_empty() {
			"(no description)".to_string()
		} else {
			entry.description.clone()
		};
		let (label, payload) = match &entry.action {
			ScheduleAction::Message { message } => ("Message", message.clone()),
			ScheduleAction::ToolCall { tool_call, workdir } => (
				"Tool call",
				format!(
					"{} {} (workdir: {})",
					tool_call.name,
					tool_call.arguments,
					workdir.display()
				),
			),
		};
		let preview = if payload.len() > 80 {
			let mut end = 80;
			while !payload.is_char_boundary(end) {
				end -= 1;
			}
			format!("{}…", &payload[..end])
		} else {
			payload
		};
		let repeat_suffix = match (entry.trigger_mode, entry.interval_secs) {
			(TriggerMode::Idle, Some(_)) => "\n  🔁 Repeats every idle".to_string(),
			(TriggerMode::Time, Some(secs)) => {
				format!("\n  🔁 Repeats every {}", format_interval(secs))
			}
			_ => String::new(),
		};
		lines.push(format!(
			"[{}] {} ({}) — {}\n  {}: {}{}",
			entry.id,
			trigger_fmt,
			entry.countdown(),
			desc,
			label,
			preview,
			repeat_suffix,
		));
	}

	Some(lines.join("\n"))
}

fn handle_remove(call: &McpToolCall) -> Result<McpToolResult> {
	let id = match call.parameters.get("id") {
		Some(Value::String(s)) if !s.trim().is_empty() => s.clone(),
		Some(_) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"'id' must be a non-empty string".to_string(),
			))
		}
		None => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"missing required parameter 'id' for remove".to_string(),
			))
		}
	};

	let removed = get_store().lock().unwrap().remove(&id);
	if removed {
		persist_schedule_snapshot();
		// Wake up the schedule monitor so it recalculates the next due time
		if let Some(sid) = crate::session::context::current_session_id() {
			crate::session::context::notify_schedule_change(&sid);
		}
		Ok(McpToolResult::success(
			call.tool_name.clone(),
			call.tool_id.clone(),
			format!("✅ Removed scheduled entry [{}].", id),
		))
	} else {
		Ok(McpToolResult::error(
			call.tool_name.clone(),
			call.tool_id.clone(),
			format!("No scheduled entry found with id '{}'.", id),
		))
	}
}

fn handle_edit(call: &McpToolCall) -> Result<McpToolResult> {
	let id = match call.parameters.get("id") {
		Some(Value::String(s)) if !s.trim().is_empty() => s.clone(),
		Some(_) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"'id' must be a non-empty string".to_string(),
			))
		}
		None => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"missing required parameter 'id' for edit".to_string(),
			))
		}
	};

	let new_when = match call.parameters.get("when") {
		None | Some(Value::Null) => None,
		Some(Value::String(s)) if s.trim().is_empty() => None,
		Some(Value::String(s)) if s.trim().eq_ignore_ascii_case("idle") => Some(WhenUpdate::Idle),
		Some(Value::String(s)) => match parse_when(s.trim()) {
			Ok(t) => Some(WhenUpdate::Time(t)),
			Err(e) => {
				return Ok(McpToolResult::error(
					call.tool_name.clone(),
					call.tool_id.clone(),
					format!("invalid 'when' value: {}", e),
				))
			}
		},
		Some(_) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"'when' must be a string".to_string(),
			))
		}
	};

	let new_action = match parse_action(call) {
		Ok(action) => action,
		Err(error) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				error,
			))
		}
	};

	let new_description = match call.parameters.get("description") {
		Some(Value::String(s)) if !s.trim().is_empty() => Some(s.clone()),
		_ => None,
	};

	// Pass `every = ""` or omit to leave unchanged; `every = "0s"` is rejected.
	let new_every = match call.parameters.get("every") {
		None | Some(Value::Null) => None,
		Some(Value::String(s)) if s.trim().is_empty() => None,
		Some(Value::String(s)) if s.trim().eq_ignore_ascii_case("none") || s.trim().eq_ignore_ascii_case("off") => {
			Some(EveryUpdate::Clear)
		}
		Some(Value::String(s)) if s.trim().eq_ignore_ascii_case("idle") => Some(EveryUpdate::Idle),
		Some(Value::String(s)) => match parse_duration_secs(s.trim()) {
			Ok(secs) if secs > 0 => Some(EveryUpdate::Seconds(secs)),
			Ok(_) => {
				return Ok(McpToolResult::error(
					call.tool_name.clone(),
					call.tool_id.clone(),
					"'every' duration must be greater than zero (use 'none' to clear)".to_string(),
				))
			}
			Err(e) => {
				return Ok(McpToolResult::error(
					call.tool_name.clone(),
					call.tool_id.clone(),
					format!("invalid 'every' value: {}", e),
				))
			}
		},
		Some(_) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"'every' must be a string".to_string(),
			))
		}
	};

	if new_when.is_none() && new_action.is_none() && new_description.is_none() && new_every.is_none() {
		return Ok(McpToolResult::error(
			call.tool_name.clone(),
			call.tool_id.clone(),
			"edit requires at least one of: when, message, tool_call, description, every".to_string(),
		));
	}

	let edited = get_store()
		.lock()
		.unwrap()
		.edit(&id, new_description, new_action, new_when, new_every);

	match edited {
		Ok(Some(entry)) => {
			persist_schedule_snapshot();
			// Wake up the schedule monitor so it recalculates the next due time
			if let Some(sid) = crate::session::context::current_session_id() {
				crate::session::context::notify_schedule_change(&sid);
			}

			let summary = match (entry.trigger_mode, entry.interval_secs) {
				// Idle entries have no trigger time; their interval is a 0s sentinel.
				(TriggerMode::Idle, Some(_)) => " → fires when idle, repeats every idle".to_string(),
				(TriggerMode::Idle, None) => " → fires when idle".to_string(),
				(TriggerMode::Time, interval) => {
					let repeat = match interval {
						Some(secs) => format!(", repeats every {}", format_interval(secs)),
						None => String::new(),
					};
					format!(
						" → fires at {} ({}){}",
						entry.trigger_at.format("%Y-%m-%d %H:%M:%S"),
						entry.countdown(),
						repeat,
					)
				}
			};

			Ok(McpToolResult::success(
				call.tool_name.clone(),
				call.tool_id.clone(),
				format!("✅ Updated scheduled entry [{}]{}.", id, summary),
			))
		}
		Ok(None) => Ok(McpToolResult::error(
			call.tool_name.clone(),
			call.tool_id.clone(),
			format!("No scheduled entry found with id '{}'.", id),
		)),
		Err(error) => Ok(McpToolResult::error(
			call.tool_name.clone(),
			call.tool_id.clone(),
			error,
		)),
	}
}

#[cfg(test)]
#[path = "core_action_tests.rs"]
mod action_tests;

#[cfg(test)]
#[path = "core_inline_tests.rs"]
mod inline_tests;

#[cfg(test)]
#[path = "core_tool_tests.rs"]
mod tool_tests;

#[cfg(test)]
#[path = "core_session_tests.rs"]
mod session_tests;
