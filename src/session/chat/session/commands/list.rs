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

// List command handler

use super::super::core::ChatSession;
use super::utils::format_number;
use super::{CommandOutput, CommandResult};
use crate::config::Config;
use crate::session::persistence::{list_session_files, listed_session_info};
use anyhow::Result;
use chrono::{DateTime, Utc};

pub fn handle_list(session: &ChatSession, _config: &Config, params: &[&str]) -> Result<CommandResult> {
	// Parse optional page parameter
	let page = if !params.is_empty() {
		match params[0].parse::<usize>() {
			Ok(p) if p > 0 => p,
			_ => {
				return Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Error {
					error: "Page number must be a positive integer".to_string(),
					context: None,
				})));
			}
		}
	} else {
		1 // Default to page 1
	};

	match list_session_files() {
		Ok(sessions) => {
			if sessions.is_empty() {
				return Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::List {
					sessions: vec![],
					total_sessions: 0,
					page,
					total_pages: 0,
					plain_text: Some("No sessions found.".to_string()),
				})));
			}

			// Pagination settings
			const SESSIONS_PER_PAGE: usize = 15;
			let total_sessions = sessions.len();
			let total_pages = total_sessions.div_ceil(SESSIONS_PER_PAGE);

			if page > total_pages {
				return Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Error {
					error: format!("Page {} not found. Total pages: {}", page, total_pages),
					context: Some(serde_json::json!({
						"page": page,
						"total_pages": total_pages
					})),
				})));
			}

			// Calculate pagination bounds
			let start_idx = (page - 1) * SESSIONS_PER_PAGE;
			let end_idx = std::cmp::min(start_idx + SESSIONS_PER_PAGE, total_sessions);
			let page_sessions: Vec<_> = sessions[start_idx..end_idx]
				.iter()
				.map(|(name, info, path)| {
					let latest = listed_session_info(path);
					let usage = latest.as_ref().unwrap_or(info);
					(name, info, usage.total_tokens(), usage.total_cost)
				})
				.collect();

			let is_current = |name: &str| session.session.session_file.is_some() && session.session.info.name == name;

			// Build JSON output with session data
			let sessions_json: Vec<serde_json::Value> = page_sessions
				.iter()
				.map(|&(name, info, total_tokens, cost)| {
					let created_time = DateTime::<Utc>::from_timestamp(info.created_at as i64, 0)
						.map(|dt| dt.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
						.unwrap_or_default();

					serde_json::json!({
						"name": name,
						"title": crate::session::titles::get_session_meta(name)
							.and_then(|m| m.title),
						"created": created_time,
						"created_timestamp": info.created_at,
						"model": info.model,
						"tokens": total_tokens,
						"cost": cost,
						"is_current": is_current(name)
					})
				})
				.collect();

			// Create markdown table for CLI display
			let mut markdown_content = String::new();

			// Add header with pagination info
			markdown_content.push_str(&format!("# Available Sessions (Page {} of {})\n\n", page, total_pages));
			markdown_content.push_str(&format!(
				"Showing {} of {} sessions\n\n",
				page_sessions.len(),
				total_sessions
			));

			// Create table header
			markdown_content.push_str("| Name | Created | Model | Tokens | Cost |\n");
			markdown_content.push_str("|------|---------|-------|--------|------|\n");

			// Add table rows
			for (name, info, total_tokens, cost) in page_sessions {
				// Format date from timestamp
				let created_time = DateTime::<Utc>::from_timestamp(info.created_at as i64, 0)
					.map(|dt| dt.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
					.unwrap_or_default();

				let name_display = if is_current(name) {
					format!("**{}** *(current)*", name)
				} else {
					name.clone()
				};

				// Simplify model name - strip provider prefix if present
				let model_parts: Vec<&str> = info.model.split('/').collect();
				let model_name = if model_parts.len() > 1 {
					model_parts[1]
				} else {
					&info.model
				};

				markdown_content.push_str(&format!(
					"| {} | {} | {} | {} | ${:.5} |\n",
					name_display,
					created_time,
					model_name,
					format_number(total_tokens),
					cost
				));
			}

			// Add navigation info
			markdown_content.push_str("\n## Navigation\n\n");
			if total_pages > 1 {
				if page > 1 {
					markdown_content.push_str(&format!("- Previous: `/list {}`\n", page - 1));
				}
				if page < total_pages {
					markdown_content.push_str(&format!("- Next: `/list {}`\n", page + 1));
				}
				markdown_content.push_str(&format!("- Go to page: `/list <page>` (1-{})\n\n", total_pages));
			}

			markdown_content.push_str("## Session Management\n\n");
			markdown_content.push_str("- Switch to session: `/session <session_name>`\n");

			// Don't render here - let display_cli handle it to avoid double printing
			// The markdown_content is passed to CommandOutput::List for display_cli to render

			Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::List {
				sessions: sessions_json,
				total_sessions,
				page,
				total_pages,
				plain_text: Some(markdown_content),
			})))
		}
		Err(e) => Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Error {
			error: format!("Failed to list sessions: {}", e),
			context: None,
		}))),
	}
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
