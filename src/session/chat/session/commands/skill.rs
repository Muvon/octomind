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

//! /skill command — list/filter skills or toggle by name.
//!
//! `/skill`              → list all skills (active first, then alphabetical), page 1
//! `/skill 2`            → list page 2
//! `/skill *pattern*`    → filter skills by glob pattern
//! `/skill *pattern* 2`  → page 2 of the filtered list
//! `/skill <name>`       → toggle: enable if inactive, disable if active
//! `/skill <namespace>/<name>` → toggle a skill another tap namespace owns, as listed:
//!                      loaded as instructions only, none of its capabilities or scripts

use super::super::core::ChatSession;
use super::{CommandOutput, CommandResult};
use crate::config::Config;
use anyhow::Result;
use serde_json::json;

const SKILLS_PER_PAGE: usize = 15;

pub async fn handle_skill(session: &mut ChatSession, config: &Config, params: &[&str]) -> Result<CommandResult> {
	if params.is_empty() {
		return handle_list(None, 1);
	}

	let arg = params[0];

	// Numeric argument → page number
	if let Ok(page) = arg.parse::<usize>() {
		return if page == 0 {
			page_error()
		} else {
			handle_list(None, page)
		};
	}

	// Contains `*` → glob pattern filter, with an optional page number
	if arg.contains('*') {
		let page = match params.get(1) {
			None => 1,
			Some(raw) => match raw.parse::<usize>() {
				Ok(page) if page > 0 => page,
				_ => return page_error(),
			},
		};
		return handle_list(Some(arg), page);
	}

	// Otherwise → toggle the skill this reference names: a bare name, the session's
	// own qualified alias, or another namespace's `<namespace>/<name>` as listed.
	let Some(key) = crate::mcp::runtime::skill::manual_toggle_key(arg) else {
		let data = json!({"subcommand": "error", "message": format!("Skill '{arg}' not found.")});
		return Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Skill {
			data,
		})));
	};

	let session_id = crate::session::context::current_session_id();
	let is_active = session_id
		.as_ref()
		.map(|sid| crate::session::context::get_active_skills(sid).contains(&key))
		.unwrap_or(false);

	if is_active {
		handle_forget(session, &key, config).await
	} else {
		handle_use(session, &key, config).await
	}
}

fn page_error() -> Result<CommandResult> {
	Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Error {
		error: "Page number must be a positive integer".to_string(),
		context: None,
	})))
}

fn handle_list(pattern: Option<&str>, page: usize) -> Result<CommandResult> {
	let all_skills = crate::mcp::runtime::skill::find_all_skills_with_details();
	let active_skills = crate::session::context::current_session_id()
		.map(|sid| crate::session::context::get_active_skills(&sid))
		.unwrap_or_default();

	// Build skill entries with active flag
	let mut entries: Vec<(serde_json::Value, bool)> = Vec::new();
	for entry in &all_skills {
		// Apply glob filter if present
		if let Some(pat) = pattern {
			// A pattern may name the bare part of a reference: `/skill notes*` finds `writer/notes`.
			if !glob_match(pat, &entry.reference)
				&& !glob_match(pat, &entry.meta.name)
				&& !glob_match(pat, &entry.meta.description)
			{
				continue;
			}
		}

		// Another namespace's skill loads as instructions only: its scripts are not offered.
		let namespace = entry.foreign_namespace();
		let has_scripts = namespace.is_none();
		let mut scripts = Vec::new();
		if has_scripts && crate::mcp::runtime::skill::has_activate_script(&entry.dir) {
			scripts.push("activate");
		}
		if has_scripts && crate::mcp::runtime::skill::has_validate_script(&entry.dir) {
			scripts.push("validate");
		}

		let is_active = active_skills.contains(&entry.reference);
		entries.push((
			json!({
				"name": entry.reference,
				"description": entry.meta.description,
				"active": is_active,
				"capabilities": entry.meta.capabilities,
				"domains": entry.meta.domains,
				"scripts": scripts,
				"namespace": namespace,
			}),
			is_active,
		));
	}

	// Sort: active first, then alphabetical by name within each group
	entries.sort_by(|(a, a_active), (b, b_active)| {
		b_active.cmp(a_active).then_with(|| {
			let a_name = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
			let b_name = b.get("name").and_then(|v| v.as_str()).unwrap_or("");
			a_name.cmp(b_name)
		})
	});

	let total = entries.len();
	let active_count = entries.iter().filter(|(_, active)| *active).count();
	let total_pages = if total == 0 { 0 } else { total.div_ceil(SKILLS_PER_PAGE) };

	if page > total_pages.max(1) {
		return Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Error {
			error: format!("Page {} not found. Total pages: {}", page, total_pages),
			context: Some(json!({"page": page, "total_pages": total_pages})),
		})));
	}

	// Paginate
	let start = (page - 1) * SKILLS_PER_PAGE;
	let end = std::cmp::min(start + SKILLS_PER_PAGE, total);
	let page_skills: Vec<serde_json::Value> = entries[start..end].iter().map(|(v, _)| v.clone()).collect();

	let data = json!({
		"subcommand": "list",
		"skills": page_skills,
		"total": total,
		"active_count": active_count,
		"page": page,
		"total_pages": total_pages,
		"pattern": pattern,
	});
	Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Skill {
		data,
	})))
}

/// Simple glob matching: `*` matches any sequence of characters.
/// Case-insensitive. Supports leading/trailing/middle wildcards.
fn glob_match(pattern: &str, text: &str) -> bool {
	let pattern = pattern.to_lowercase();
	let text = text.to_lowercase();

	let parts: Vec<&str> = pattern.split('*').collect();
	if parts.len() == 1 {
		// No wildcard — exact match
		return text == pattern;
	}

	let mut pos = 0;
	for (i, part) in parts.iter().enumerate() {
		if part.is_empty() {
			continue;
		}
		match text[pos..].find(part) {
			Some(idx) => {
				// First part must match at start if pattern doesn't start with *
				if i == 0 && idx != 0 {
					return false;
				}
				pos += idx + part.len();
			}
			None => return false,
		}
	}

	// Last part must match at end if pattern doesn't end with *
	if !pattern.ends_with('*') {
		if let Some(last) = parts.last() {
			if !last.is_empty() {
				return text.ends_with(last);
			}
		}
	}

	true
}

async fn handle_use(session: &mut ChatSession, name: &str, config: &Config) -> Result<CommandResult> {
	let call = crate::mcp::McpToolCall {
		tool_name: "skill".to_string(),
		tool_id: format!("cmd_skill_{}", name),
		parameters: json!({"action": "use_manual_silent", "name": name}),
	};

	match crate::mcp::runtime::skill::execute_skill_tool(&call, config).await {
		Ok(result) if !result.is_error() => {
			if let Some(content) = crate::mcp::runtime::skill::take_silent_skill_content() {
				// Injection failure means the skill's instructions never reached the
				// session — do not report success, surface it.
				if let Err(e) = session.add_system_managed_user_message(&content) {
					let data =
						json!({"subcommand": "error", "message": format!("Failed to inject skill '{name}': {e}")});
					return Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Skill {
						data,
					})));
				}
			}
			// Emit structured lifecycle event for JSONL/WebSocket consumers
			if let Some(sid) = crate::session::context::current_session_id() {
				crate::mcp::process::send_notification_message(crate::protocol::ServerMessage::skill(
					"use", name, None, sid,
				));
			}
		}
		Ok(result) => {
			let data = json!({"subcommand": "error", "message": result.extract_content()});
			return Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Skill {
				data,
			})));
		}
		Err(e) => {
			let data = json!({"subcommand": "error", "message": format!("Error: {}", e)});
			return Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Skill {
				data,
			})));
		}
	}

	let data = json!({"subcommand": "use", "name": name});
	Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Skill {
		data,
	})))
}

async fn handle_forget(session: &mut ChatSession, name: &str, config: &Config) -> Result<CommandResult> {
	let call = crate::mcp::McpToolCall {
		tool_name: "skill".to_string(),
		tool_id: format!("cmd_skill_{}", name),
		parameters: json!({"action": "forget", "name": name}),
	};

	// The model reads that the instructions no longer apply, and a resume reads that the
	// skill must not come back.
	let forgotten = match crate::mcp::runtime::skill::execute_skill_tool(&call, config).await {
		Ok(result) if !result.is_error() => session
			.add_system_managed_user_message(&result.extract_content())
			.map_err(|error| error.to_string()),
		Ok(result) => Err(result.extract_content()),
		Err(error) => Err(error.to_string()),
	};
	if let Err(error) = forgotten {
		let data = json!({"subcommand": "error", "message": format!("Error: {error}")});
		return Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Skill {
			data,
		})));
	}

	let data = json!({"subcommand": "forget", "name": name});
	Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Skill {
		data,
	})))
}

#[cfg(test)]
#[path = "skill_tests.rs"]
mod tests;
