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

//! Post-result hook execution.
//!
//! Runs after a batch of tool calls completes. For each (call, result) pair
//! and each matching `[[hook]]` rule, spawns the configured script with the
//! tool context piped on stdin. Non-zero exit → script stdout is injected
//! into the session inbox as a user message; zero exit → no-op.
//!
//! Skips guardrail-blocked tools — their synthetic `[guardrail]` result is
//! not a real result and should not trigger validators.

use crate::config::guardrails::{
	role_matches, run_script, target_matches, CompiledHook, CompiledValidator, EvolutionBinding, HookOn,
	ScriptRunError, ScriptSnapshot,
};
use crate::mcp::{McpToolCall, McpToolResult};
use crate::session::context::SessionId;
use crate::session::inbox::{InboxMessage, InboxSource};
use serde_json::json;
use std::path::PathBuf;
use std::time::Duration;

const HOOK_TIMEOUT_SECS: u64 = 300;

/// Evaluate hooks for a batch of (call, result) pairs and inject any
/// non-zero-exit script stdouts into the session inbox.
///
/// `blocked` is parallel to `calls`/`results`; `true` entries are skipped
/// (those results were synthesized by guardrails, not produced by a tool).
pub async fn run_hooks(
	session_id: &SessionId,
	config: &crate::config::Config,
	calls: &[McpToolCall],
	results: &[McpToolResult],
	blocked: &[bool],
) {
	let Some(rules) = crate::session::guardrails::get_rules(session_id) else {
		return;
	};
	if rules.hooks.is_empty() {
		return;
	}

	let workdir = crate::mcp::workdir::working_directory_override()
		.or_else(|| crate::session::context::get_current_workdir(session_id))
		.or_else(|| std::env::current_dir().ok())
		.unwrap_or_default();

	let mut tasks: Vec<tokio::task::JoinHandle<Option<InboxMessage>>> = Vec::new();

	for (i, call) in calls.iter().enumerate() {
		if blocked.get(i).copied().unwrap_or(false) {
			continue;
		}
		let Some(result) = results.get(i) else {
			continue;
		};

		let server = crate::mcp::tool_map::get_server_for_tool(&call.tool_name).map(|s| s.name().to_string());
		let capability =
			crate::session::guardrails::resolve_capability(session_id, config, server.as_deref(), &call.tool_name);
		let result_text = result.extract_content();
		let success = !result.is_error();

		for hook in &rules.hooks {
			if !hook_matches(hook, capability.as_deref(), &call.parameters, &result_text, success) {
				continue;
			}
			if let Some(binding) = &hook.evolution {
				if skip_as_shadow(session_id, binding) {
					continue;
				}
			}
			let script = hook.script.clone();
			let snapshot = hook.snapshot.clone();
			let workdir = workdir.clone();
			let call_clone = call.clone();
			let result_text_clone = result_text.clone();
			let capability_clone = capability.clone();

			// Under the session's id, so what the task prints goes where the session's output goes.
			tasks.push(tokio::spawn(crate::session::context::with_session_id(
				session_id.clone(),
				run_one_hook(
					script,
					snapshot,
					workdir,
					call_clone,
					capability_clone,
					result_text_clone,
					success,
				),
			)));
		}
	}

	let outputs = futures::future::join_all(tasks).await;
	for out in outputs.into_iter().flatten().flatten() {
		crate::telemetry::record_count(crate::telemetry::Count::HookNote);
		crate::session::inbox::push_inbox_message_for_session(session_id, out);
	}
}

/// A shadow rule only records that it matched and must not run; any other rule
/// records that its behavior was used.
fn skip_as_shadow(session_id: &SessionId, binding: &EvolutionBinding) -> bool {
	if binding.shadow {
		crate::session::guardrails::mark_shadow_match(session_id, &binding.id);
		return true;
	}
	crate::session::guardrails::mark_behavior_used(session_id, &binding.id);
	false
}

/// What a finished script asks to inject: its trimmed stdout, on a non-zero
/// exit only. `label` names the script in the stderr log.
fn script_note(output: &std::process::Output, label: &str) -> Option<String> {
	if output.status.success() {
		return None;
	}
	let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
	if !output.stderr.is_empty() {
		crate::log_debug!("{} stderr: {}", label, String::from_utf8_lossy(&output.stderr).trim());
	}
	(!stdout.is_empty()).then_some(stdout)
}

fn hook_matches(
	hook: &CompiledHook,
	capability: Option<&str>,
	params: &serde_json::Value,
	result_text: &str,
	success: bool,
) -> bool {
	match hook.on {
		HookOn::Success if !success => return false,
		HookOn::Error if success => return false,
		_ => {}
	}
	if let Some(trigger) = &hook.trigger {
		if !target_matches(trigger, capability, params) {
			return false;
		}
	}
	if let Some(re) = &hook.result_regex {
		if !re.is_match(result_text) {
			return false;
		}
	}
	true
}

/// Spawn one hook script, wait up to the timeout, return an inbox message
/// when the script exits non-zero with non-empty stdout. `None` otherwise.
async fn run_one_hook(
	script: PathBuf,
	snapshot: ScriptSnapshot,
	workdir: std::path::PathBuf,
	call: McpToolCall,
	capability: Option<String>,
	result_text: String,
	success: bool,
) -> Option<InboxMessage> {
	let script_display = script.display().to_string();

	let payload = json!({
		"capability": capability,
		"tool": call.tool_name,
		"tool_id": call.tool_id,
		"params": call.parameters,
		"result": result_text,
		"success": success,
	});
	let payload_bytes = match serde_json::to_vec(&payload) {
		Ok(b) => b,
		Err(e) => {
			crate::log_debug!("guardrail hook: serialize payload failed: {}", e);
			return None;
		}
	};

	let mut cmd = match snapshot.command(&workdir) {
		Ok(cmd) => cmd,
		Err(e) => {
			eprintln!("guardrail hook `{}`: {}", script_display, e);
			return None;
		}
	};
	cmd.env("OCTOMIND_CAPABILITY", capability.as_deref().unwrap_or(""));
	cmd.env("OCTOMIND_TOOL", &call.tool_name);
	cmd.env("OCTOMIND_SUCCESS", if success { "1" } else { "0" });

	let output = match run_script(&mut cmd, payload_bytes, Duration::from_secs(HOOK_TIMEOUT_SECS)).await {
		Ok(o) => o,
		Err(ScriptRunError::Spawn(e)) => {
			eprintln!("guardrail hook: spawn `{}` failed: {}", script_display, e);
			return None;
		}
		Err(ScriptRunError::Wait(e)) => {
			eprintln!("guardrail hook `{}` wait failed: {}", script_display, e);
			return None;
		}
		Err(ScriptRunError::TimedOut) => {
			eprintln!(
				"guardrail hook `{}` timed out after {}s",
				script_display, HOOK_TIMEOUT_SECS
			);
			return None;
		}
	};

	let stdout = script_note(&output, &format!("guardrail hook `{}`", script_display))?;
	Some(InboxMessage {
		source: InboxSource::GuardrailHook { script: script_display },
		content: stdout,
	})
}

// ---------------------------------------------------------------------------
// Post-turn validators
// ---------------------------------------------------------------------------

/// Evaluate `[[validator]]` rules at end of assistant turn and inject any
/// non-zero-exit script stdouts (wrapped in `<validation validator="…">…
/// </validation>`) into the session inbox. Performant short-circuit order:
///
///   1. role filter (cheap string match) — skip cold validators first
///   2. `when` filter against `call_log[cursor..]` — skip when no history match
///   3. `match` regex against assistant message text — skip when content miss
///
/// Only validators that pass all filters spawn their script and advance
/// their cursor to `call_log.len()`.
pub async fn run_turn_validators(session_id: &SessionId, role: &str, assistant_text: &str) {
	let Some(rules) = crate::session::guardrails::get_rules(session_id) else {
		return;
	};
	if rules.validators.is_empty() {
		return;
	}

	// Snapshot call log once — read-locked briefly, cloned for evaluation
	// outside any lock so spawned scripts can't deadlock the session.
	let call_log = crate::session::guardrails::get_call_log(session_id);
	let call_log_len = call_log.len();
	let workdir = crate::session::context::get_current_workdir(session_id)
		.or_else(|| std::env::current_dir().ok())
		.unwrap_or_default();

	let mut tasks: Vec<tokio::task::JoinHandle<Option<InboxMessage>>> = Vec::new();
	let mut advanced: Vec<String> = Vec::new();

	for v in &rules.validators {
		// 1. Role filter (cheapest)
		if !role_matches(&v.roles, role) {
			continue;
		}

		// 2. `when` over call_log slice since this validator's last run
		let cursor = crate::session::guardrails::validator_cursor(session_id, &v.name);
		let slice_start = cursor.min(call_log_len);
		if !when_satisfied(v, &call_log[slice_start..]) {
			continue;
		}

		// 3. `match` regex on assistant message text
		let matched = match &v.match_regex {
			Some(re) => {
				if !re.is_match(assistant_text) {
					continue;
				}
				true
			}
			None => false,
		};
		// Evolution's rules are gated only after a `match` hit, as before plugins
		// existed; a plugin's rule without a `match` is a trigger on every message.
		if let Some(binding) = &v.evolution {
			if (matched || crate::session::guardrails::plugin_of_rule(session_id, &binding.id).is_some())
				&& skip_as_shadow(session_id, binding)
			{
				continue;
			}
		}

		// Build triggered_by list once per validator: calls in the slice that
		// satisfied any `+used` target. When `when_used` is empty the validator
		// fires on absence/always, so triggered_by includes everything in the
		// slice (useful context: "what did happen since last run").
		let triggered_by: Vec<serde_json::Value> = call_log[slice_start..]
			.iter()
			.filter(|(cap, params)| {
				v.when_used.is_empty() || v.when_used.iter().any(|t| target_matches(t, cap.as_deref(), params))
			})
			.map(|(cap, params)| json!({ "capability": cap, "params": params }))
			.collect();

		let name = v.name.clone();
		let snapshot = v.snapshot.clone();
		let workdir = workdir.clone();
		let role = role.to_string();
		let assistant_text = assistant_text.to_string();

		// Under the session's id, as a hook's task is.
		tasks.push(tokio::spawn(crate::session::context::with_session_id(
			session_id.clone(),
			run_one_validator(name, snapshot, workdir, role, assistant_text, triggered_by),
		)));
		advanced.push(v.name.clone());
	}

	// Advance cursors immediately (don't wait for script to finish — the
	// validator "ran" once it spawned; exit code only affects whether we
	// inject, not whether the cursor moves).
	for name in &advanced {
		crate::session::guardrails::set_validator_cursor(session_id, name, call_log_len);
	}

	let outputs = futures::future::join_all(tasks).await;
	for out in outputs.into_iter().flatten().flatten() {
		crate::telemetry::record_count(crate::telemetry::Count::ValidatorNote);
		crate::session::inbox::push_inbox_message_for_session(session_id, out);
	}
}

/// Evaluate `+used / -unused` against a slice of the call log.
fn when_satisfied(v: &CompiledValidator, slice: &[(Option<String>, serde_json::Value)]) -> bool {
	let used_ok = v.when_used.iter().all(|t| {
		slice
			.iter()
			.any(|(cap, params)| target_matches(t, cap.as_deref(), params))
	});
	if !used_ok {
		return false;
	}
	let unused_ok = v.when_unused.iter().all(|t| {
		!slice
			.iter()
			.any(|(cap, params)| target_matches(t, cap.as_deref(), params))
	});
	unused_ok
}

async fn run_one_validator(
	name: String,
	snapshot: ScriptSnapshot,
	workdir: std::path::PathBuf,
	role: String,
	assistant_text: String,
	triggered_by: Vec<serde_json::Value>,
) -> Option<InboxMessage> {
	let payload = json!({
		"validator": name,
		"role": role,
		"assistant_text": assistant_text,
		"triggered_by": triggered_by,
	});
	let payload_bytes = match serde_json::to_vec(&payload) {
		Ok(b) => b,
		Err(e) => {
			crate::log_debug!("validator `{}`: serialize payload failed: {}", name, e);
			return None;
		}
	};

	let mut cmd = match snapshot.command(&workdir) {
		Ok(cmd) => cmd,
		Err(e) => {
			eprintln!("validator `{}`: {}", name, e);
			return None;
		}
	};
	cmd.env("OCTOMIND_VALIDATOR", &name);
	cmd.env("OCTOMIND_ROLE", &role);

	let output = match run_script(&mut cmd, payload_bytes, Duration::from_secs(HOOK_TIMEOUT_SECS)).await {
		Ok(o) => o,
		Err(ScriptRunError::Spawn(e)) => {
			eprintln!("validator `{}`: spawn failed: {}", name, e);
			return None;
		}
		Err(ScriptRunError::Wait(e)) => {
			eprintln!("validator `{}` wait failed: {}", name, e);
			return None;
		}
		Err(ScriptRunError::TimedOut) => {
			eprintln!("validator `{}` timed out after {}s", name, HOOK_TIMEOUT_SECS);
			return None;
		}
	};

	let stdout = script_note(&output, &format!("validator `{}`", name))?;
	let wrapped = format!("<validation validator=\"{}\">\n{}\n</validation>", name, stdout);
	Some(InboxMessage {
		source: InboxSource::GuardValidator { name },
		content: wrapped,
	})
}

#[cfg(test)]
#[path = "hooks_inline_tests.rs"]
mod inline_tests;

#[cfg(test)]
#[path = "hooks_tests.rs"]
mod run_tests;
