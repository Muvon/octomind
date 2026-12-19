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

// Interactive session picker shown when `octomind` starts in a terminal
// without --resume/--name: a fuzzy-searchable list of recent sessions.
// Sessions of the current project come first, the rest follow dimmed, each
// group newest first. Enter resumes the highlighted session, Esc or Ctrl-C exits.

use anyhow::Result;
use colored::Colorize;
use indicatif::{ProgressBar, ProgressStyle};
use octolib::terminal::{pick_index, Picked};
use std::io::Write;
use std::time::Duration;

struct PickerEntry {
	name: String,
	title: Option<String>,
	role: Option<String>,
	model: Option<String>,
	created_at: u64,
	in_current_project: bool,
}

impl PickerEntry {
	/// One-line label used both for display and as the fuzzy-match target.
	fn label(&self) -> String {
		let created = chrono::DateTime::<chrono::Utc>::from_timestamp(self.created_at as i64, 0)
			.map(|dt| dt.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string())
			.unwrap_or_default();
		let title = self.title.as_deref().unwrap_or("");
		let role = self.role.as_deref().unwrap_or("");
		let model_short = self
			.model
			.as_deref()
			.and_then(|m| m.split('/').next_back())
			.unwrap_or("");
		if title.is_empty() {
			format!("{}  {}  {}  {}", created, self.name, role, model_short)
		} else {
			format!("{}  {} — {}  {}  {}", created, self.name, title, role, model_short)
		}
	}
}

/// Moves the current project's sessions to the top. The sort is stable, so each
/// group keeps the newest-first order it arrived in.
fn current_project_first(entries: &mut [PickerEntry]) {
	entries.sort_by_key(|entry| !entry.in_current_project);
}

/// Rows of other projects are dimmed so the current project's group stands out.
/// With no session in the current project nothing is dimmed: a fully dim list
/// would only be harder to read.
fn row_labels(entries: &[PickerEntry]) -> Vec<String> {
	let has_current_project = entries.iter().any(|entry| entry.in_current_project);
	entries
		.iter()
		.map(|entry| {
			if has_current_project && !entry.in_current_project {
				entry.label().dimmed().to_string()
			} else {
				entry.label()
			}
		})
		.collect()
}

/// How the picker ended.
pub enum SessionChoice {
	Resume(String),
	/// There was no saved session to offer, so the run starts a new one.
	StartNew,
	/// The user left the picker without choosing: the run stops here.
	Cancelled,
}

/// Show the picker and report what the user chose.
pub fn pick_session() -> Result<SessionChoice> {
	// Listing sessions reads every session's metadata — show a spinner so the
	// terminal isn't blank until the picker renders.
	let spinner = ProgressBar::new_spinner();
	spinner.set_style(
		ProgressStyle::default_spinner()
			.template(" {spinner:.cyan} {msg:.cyan}")
			.unwrap()
			.tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧"),
	);
	spinner.set_message("Loading sessions...");
	spinner.enable_steady_tick(Duration::from_millis(80));

	let current_dir = crate::mcp::get_thread_working_directory();
	let current_project = current_dir.file_name().and_then(|name| name.to_str());
	let entries = crate::session::list_available_sessions().map(|sessions| {
		sessions
			.into_iter()
			.map(|(name, info)| {
				let meta = crate::session::titles::get_session_meta(&name);
				let in_current_project = current_project.is_some()
					&& crate::session::persistence::transcript_project(&name) == current_project;
				PickerEntry {
					in_current_project,
					name,
					title: meta.as_ref().and_then(|m| m.title.clone()),
					role: meta.as_ref().and_then(|m| m.role.clone()).or(Some(info.role.clone())),
					model: meta.as_ref().and_then(|m| m.model.clone()).or(Some(info.model.clone())),
					created_at: info.created_at,
				}
			})
			.collect::<Vec<PickerEntry>>()
	});
	spinner.finish_and_clear();
	print!("\x1B[2K\r");
	std::io::stdout().flush().ok();

	let mut entries = entries?;
	if entries.is_empty() {
		return Ok(SessionChoice::StartNew);
	}

	current_project_first(&mut entries);
	let labels = row_labels(&entries);
	let picked = pick_index(
		"Resume session (type to filter, ↑/↓ to move, Enter to resume, Esc to exit)",
		&labels,
		0,
	)?;
	Ok(match picked {
		Picked::Index(i) => SessionChoice::Resume(entries[i].name.clone()),
		Picked::Back | Picked::Quit => SessionChoice::Cancelled,
	})
}

#[cfg(test)]
#[path = "picker_tests.rs"]
mod tests;
