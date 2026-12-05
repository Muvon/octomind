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

//! What the input box suggests while typing: the completion menu, the grey
//! hint after the cursor, the colours of the typed text and the shell-mode
//! status line. Built on `CommandCompleter`, shared with every other client.

use super::shell_input;
use crate::config::Config;
use crate::session::chat::session::commands::{age, matches_words, quote, Reply};
use crate::session::chat_helper::CommandCompleter;
use std::sync::Arc;

/// Most lines the `>` picker lists at once; typing filters older lines in.
const QUOTE_PICKER_LIMIT: usize = 50;

/// Examples for a fresh shell draft, not commands to run automatically.
pub(super) const SHELL_STARTERS: &[&str] = &["pwd", "git status", "ls"];

/// One completion menu row. Accepting it replaces `start..end` of the buffer.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Suggestion {
	pub(super) value: String,
	/// Row text when it differs from `value` (reply pickers show prose).
	pub(super) display: Option<String>,
	/// Dimmed text after the row.
	pub(super) description: Option<String>,
	pub(super) start: usize,
	pub(super) end: usize,
	pub(super) append_whitespace: bool,
	/// Prose rows (the reply pickers) read in the default colour, command rows dim.
	pub(super) prose: bool,
}

impl Suggestion {
	fn new(value: String, start: usize, end: usize) -> Self {
		Self {
			value,
			display: None,
			description: None,
			start,
			end,
			append_whitespace: false,
			prose: false,
		}
	}

	fn picker_row(value: String, display: String, start: usize, end: usize) -> Self {
		Self {
			display: Some(display),
			prose: true,
			..Self::new(value, start, end)
		}
	}
}

/// Colour of a stretch of typed text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Paint {
	Plain,
	Dim,
	Green,
	BoldGreen,
	Red,
}

pub(super) struct Completion {
	config: Arc<Config>,
	role: String,
	/// Assistant replies, newest first, listed by the `/reply` and `>` pickers.
	replies: Vec<Reply>,
	pub(super) shell: ShellPicker,
}

impl Completion {
	pub(super) fn new(config: Arc<Config>, role: &str, replies: Vec<Reply>) -> Self {
		Self {
			config,
			role: role.to_string(),
			replies,
			shell: ShellPicker::default(),
		}
	}

	pub(super) fn suggestions(&self, line: &str, pos: usize) -> Vec<Suggestion> {
		if shell_input(line).is_some() {
			return self.shell.suggestions(line, pos);
		}
		if let Some(suggestions) = self.reply_suggestions(line, pos) {
			return suggestions;
		}
		let (start, candidates) = CommandCompleter::new(&self.config, &self.role).complete(line, pos);
		let start = start.min(pos);
		candidates
			.into_iter()
			.map(|pair| {
				let description =
					(!pair.display.is_empty() && pair.display != pair.replacement).then_some(pair.display);
				Suggestion {
					description,
					..Suggestion::new(pair.replacement, start, pos)
				}
			})
			.collect()
	}

	/// Suggestions for the reply pickers, or `None` when the cursor is in
	/// neither: `/reply <query>` lists replies by number, and a line starting
	/// with `>` lists reply lines to quote.
	fn reply_suggestions(&self, line: &str, pos: usize) -> Option<Vec<Suggestion>> {
		let pos = crate::utils::truncation::floor_char_boundary(line, pos.min(line.len()));
		if let Some(query) = line[..pos].strip_prefix("/reply ") {
			return Some(self.reply_number_suggestions(query, pos));
		}
		let line_start = line[..pos].rfind('\n').map_or(0, |index| index + 1);
		let query = line[line_start..pos].strip_prefix('>')?;
		Some(self.quote_line_suggestions(query, line_start, pos))
	}

	/// Replies matching `query` by words, or by number prefix when it is a
	/// number. Each row reads like the reply itself — when it was sent, how
	/// long it is, how it opens — so a person picks by content; the number
	/// only travels in the buffer as `/reply N`.
	fn reply_number_suggestions(&self, query: &str, pos: usize) -> Vec<Suggestion> {
		let numeric = query.trim().parse::<usize>().is_ok();
		let now = crate::utils::time::now_secs();
		self.replies
			.iter()
			.zip(1usize..)
			.filter(|(reply, number)| {
				if numeric {
					number.to_string().starts_with(query.trim())
				} else {
					matches_words(&reply.text, query)
				}
			})
			.map(|(reply, number)| {
				let row = format!(
					"{:<8} {:>9}  {}",
					age(reply.timestamp, now),
					reply.size(),
					reply.preview()
				);
				Suggestion::picker_row(number.to_string(), row, pos - query.len(), pos)
			})
			.collect()
	}

	/// Distinct reply lines containing every word of `query`, newest first,
	/// each led by its reply's age. Selecting one replaces the `>` line with
	/// the quoted line and moves to a fresh line, ready for another `>` or the
	/// user's answer.
	fn quote_line_suggestions(&self, query: &str, start: usize, end: usize) -> Vec<Suggestion> {
		let now = crate::utils::time::now_secs();
		let mut seen = std::collections::HashSet::new();
		self.replies
			.iter()
			.flat_map(|reply| {
				let sent = age(reply.timestamp, now);
				reply.text.lines().map(move |text| (text.trim(), sent.clone()))
			})
			// A lone code fence carries nothing worth quoting.
			.filter(|(text, _)| !text.is_empty() && !text.starts_with("```"))
			.filter(|(text, _)| matches_words(text, query) && seen.insert(*text))
			.take(QUOTE_PICKER_LIMIT)
			.map(|(text, sent)| {
				Suggestion::picker_row(
					format!("{}\n", quote(text)),
					format!("{:<8}  {}", sent, text),
					start,
					end,
				)
			})
			.collect()
	}

	/// Grey text shown after the cursor; accepted with → or Ctrl+E.
	pub(super) fn hint(&self, line: &str, history: &[String]) -> String {
		if line.starts_with('/') {
			CommandCompleter::new(&self.config, &self.role)
				.hint(line)
				.unwrap_or_default()
		} else if line.starts_with('>') || line.is_empty() {
			// A quote buffer: a past quoted message's tail would only cover the `>` picker.
			String::new()
		} else {
			history
				.iter()
				.rev()
				.find_map(|entry| entry.strip_prefix(line))
				.unwrap_or_default()
				.to_string()
		}
	}

	/// Colour stretches covering the whole line, in order.
	pub(super) fn highlight(&self, line: &str) -> Vec<(Paint, String)> {
		if let Some(command) = shell_input(line) {
			return vec![(Paint::BoldGreen, "!".to_string()), (Paint::Green, command.to_string())];
		}
		if !line.starts_with('/') {
			// Quoted lines render dim so the user's own answer stands out.
			return line
				.split_inclusive('\n')
				.map(|segment| {
					let paint = if segment.starts_with('>') {
						Paint::Dim
					} else {
						Paint::Plain
					};
					(paint, segment.to_string())
				})
				.collect();
		}

		let command_end = line.find(char::is_whitespace).unwrap_or(line.len());
		let (command, remainder) = line.split_at(command_end);
		let is_valid_command = crate::session::chat::COMMANDS
			.iter()
			.any(|cmd| *cmd == command || cmd.starts_with(command))
			|| crate::session::chat::plugin_command_names()
				.iter()
				.any(|cmd| cmd == command || cmd.starts_with(command));
		let command_paint = if is_valid_command { Paint::Green } else { Paint::Plain };
		let mut painted = vec![(command_paint, command.to_string())];
		push_remainder(&mut painted, command, remainder);
		painted
	}
}

/// Paint `remainder` — the text after the command token. The first argument
/// is validated against the command's accepted set: green when it matches,
/// red when it does not. The rest of the line stays plain.
fn push_remainder(painted: &mut Vec<(Paint, String)>, command: &str, remainder: &str) {
	let Some(accepted) = CommandCompleter::argument_candidates(command) else {
		painted.push((Paint::Plain, remainder.to_string()));
		return;
	};

	let trimmed = remainder.trim_start();
	let argument_end = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
	let (argument, rest) = trimmed.split_at(argument_end);
	let leading = &remainder[..remainder.len() - trimmed.len()];

	if !leading.is_empty() {
		painted.push((Paint::Plain, leading.to_string()));
	}
	if !argument.is_empty() {
		let argument_lower = argument.to_lowercase();
		let paint = if accepted.iter().any(|candidate| candidate.starts_with(&argument_lower))
			|| command == "/schedule" && argument.contains('=')
		{
			Paint::Green
		} else {
			Paint::Red
		};
		painted.push((paint, argument.to_string()));
	}
	if !rest.is_empty() {
		painted.push((Paint::Plain, rest.to_string()));
	}
}

#[derive(Clone, Default)]
pub(super) struct ShellPicker {
	// Listed once per session, on first use.
	pub(super) commands: Arc<std::sync::OnceLock<Vec<String>>>,
}

fn plain_word(s: &str) -> bool {
	s.bytes().all(|b| b.is_ascii_alphanumeric() || b"_./-+".contains(&b))
}

impl ShellPicker {
	fn command_names<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = &'a str> {
		let names = self.commands.get_or_init(|| {
			let output = std::process::Command::new("/bin/zsh")
				.args(["-fc", r#"print -rNC1 -- ${(k)commands} ${(k)builtins}"#])
				.current_dir(crate::mcp::get_thread_working_directory())
				.output();
			let mut names = Vec::new();
			if let Ok(output) = output {
				if output.status.success() {
					names.extend(
						String::from_utf8_lossy(&output.stdout)
							.split('\0')
							.filter(|name| !name.is_empty() && plain_word(name))
							.map(str::to_owned),
					);
				}
			}
			names.sort_unstable();
			names.dedup();
			names
		});
		names[names.partition_point(|s| s.as_str() < prefix)..]
			.iter()
			.take_while(move |s| s.starts_with(prefix))
			.map(String::as_str)
	}

	pub(super) fn suggestions(&self, line: &str, pos: usize) -> Vec<Suggestion> {
		let Some(prefix) = line.get(1..pos) else {
			return Vec::new();
		};
		let word = prefix.rsplit(char::is_whitespace).next().unwrap_or_default();
		if !plain_word(word) || line[pos..].starts_with(|c: char| !c.is_whitespace()) {
			return Vec::new();
		}
		let names: Vec<String> = if prefix.trim().is_empty() {
			SHELL_STARTERS.iter().map(|s| (*s).to_string()).collect()
		} else if word.is_empty() {
			return Vec::new();
		} else if prefix.trim_start() == word && !word.contains('/') {
			self.command_names(word).map(str::to_owned).collect()
		} else {
			let (dir, leaf) = word.split_at(word.rfind('/').map_or(0, |i| i + 1));
			let Ok(entries) = std::fs::read_dir(crate::mcp::get_thread_working_directory().join(dir)) else {
				return Vec::new();
			};
			let mut paths = Vec::new();
			for entry in entries.flatten() {
				let Ok(name) = entry.file_name().into_string() else {
					continue;
				};
				if name.starts_with(leaf) && plain_word(&name) && (!name.starts_with('.') || leaf.starts_with('.')) {
					let slash = if entry.path().is_dir() { "/" } else { "" };
					paths.push(format!("{dir}{name}{slash}"));
				}
			}
			paths.sort_unstable();
			paths
		};
		names
			.into_iter()
			.map(|value| Suggestion {
				append_whitespace: !value.ends_with('/'),
				..Suggestion::new(value, pos - word.len(), pos)
			})
			.collect()
	}

	/// The line under a shell draft: what Tab and Enter do, and the first
	/// matching command names.
	pub(super) fn status(&self, line: &str, pos: usize, columns: usize) -> String {
		let Some(command) = shell_input(line) else {
			return String::new();
		};
		let mut label = String::from("Shell · Tab: complete");
		let word = command.trim_start();
		if !word.is_empty() {
			label.push_str(" · Enter: run");
		}
		// Preview only command names. Opening the Tab menu opts into filesystem completion.
		if pos == line.len() && plain_word(word) && !word.contains('/') {
			let choices: Vec<_> = if word.is_empty() {
				SHELL_STARTERS.to_vec()
			} else {
				self.command_names(word).take(SHELL_STARTERS.len()).collect()
			};
			for name in choices {
				if label.chars().count() + 3 + name.len() > columns {
					break;
				}
				label.push_str(" · ");
				label.push_str(name);
			}
		}
		label
	}
}

#[cfg(test)]
#[path = "completion_tests.rs"]
mod tests;
