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

//! What the interactive session loop uses: start the live area, wait for the
//! next input, and print the user's messages into the transcript.

use super::completion::Completion;
use super::composer::Composer;
use super::screen::{self, Queued, Screen, Submission};
use super::{keys, shell_input, terminal, PendingClipboardItem};
use crate::config::Config;
use crate::session::cancellation::CancelHandle;
use crate::session::chat::session::commands::Reply;
use anyhow::Result;
use colored::Colorize;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use unicode_width::UnicodeWidthChar;

/// Last cost we displayed in the status line above the prompt. Used to
/// compute the `(+$delta)` segment on subsequent prompts. Stored as f64 bits.
static LAST_DISPLAYED_COST: AtomicU64 = AtomicU64::new(0);
/// Last context-tokens / max-threshold we showed. If nothing changed since the
/// previous prompt (e.g. user hit Enter on an empty input), we suppress the
/// status line — otherwise empty submits spam the screen with identical rows.
static LAST_DISPLAYED_CTX: AtomicU64 = AtomicU64::new(u64::MAX);
static LAST_DISPLAYED_MAX: AtomicU64 = AtomicU64::new(u64::MAX);

/// Cells taken by the `▍ ` marker in front of each echoed row.
const ECHO_PREFIX_WIDTH: usize = 2;

/// Result of waiting for the next input.
#[derive(Debug)]
pub enum InputResult {
	/// Text to send, plus any blobs attached via Ctrl+V.
	Text(String, Vec<PendingClipboardItem>),
	/// Only a submitted editor line can run a command; injected text never can.
	Shell(String),
	/// A line to reopen in the input box (an incomplete shell command).
	Draft(String),
	/// Ctrl+C at an idle prompt.
	Cancelled,
	/// Ctrl+D on an empty prompt.
	Exit,
	/// Add to the conversation without sending (Ctrl+G), plus any attached blobs.
	AddWithoutSending(String, Vec<PendingClipboardItem>),
}

/// Initial input box contents and replies available to quote.
pub struct ReplyInput {
	/// Assistant replies, newest first, listed by the `/reply` and `>` pickers.
	pub replies: Vec<Reply>,
	/// A quoted reply or an unsubmitted shell draft.
	pub prefill: Option<String>,
}

/// What the prompt shows and completes against this time.
pub struct NextInput<'a> {
	pub estimated_cost: f64,
	pub context_tokens: u64,
	pub config: &'a Config,
	pub role: &'a str,
	pub session_name: &'a str,
	pub reply: ReplyInput,
}

/// The live area of one interactive session. Dropping it gives the terminal back.
pub struct Tui {
	submissions: tokio::sync::mpsc::UnboundedReceiver<Submission>,
	changed: Arc<tokio::sync::Notify>,
	stop: Arc<AtomicBool>,
	input: Option<std::thread::JoinHandle<()>>,
}

/// Take over the terminal for the session: from here on the input box stays
/// at the bottom and everything printed goes above it.
pub fn start(config: &Config, role: &str, session_name: &str, cancel: CancelHandle) -> Result<Tui> {
	let history = crate::session::history::load_session_history_from_file(role).unwrap_or_default();
	let (submit, submissions) = tokio::sync::mpsc::unbounded_channel();
	let changed = Arc::new(tokio::sync::Notify::new());
	terminal::restore_on_panic();
	terminal::enter()?;
	screen::install(Screen::new(
		Composer::with_history(history),
		Completion::new(Arc::new(config.clone()), role, Vec::new()),
		cancel,
		submit,
		changed.clone(),
		session_name,
		role,
	));
	let stop = Arc::new(AtomicBool::new(false));
	let input = {
		let stop = stop.clone();
		std::thread::Builder::new()
			.name("octomind-input".to_string())
			.spawn(move || keys::input_loop(stop))?
	};
	Ok(Tui {
		submissions,
		changed,
		stop,
		input: Some(input),
	})
}

impl Drop for Tui {
	fn drop(&mut self) {
		self.stop.store(true, Ordering::SeqCst);
		if let Some(input) = self.input.take() {
			let _ = input.join();
		}
		screen::uninstall();
		terminal::leave();
	}
}

impl Tui {
	/// The loop finished handling an interrupt: the next one interrupts again
	/// instead of forcing exit.
	pub fn interrupt_handled(&self) {
		screen::with_screen(|screen| screen.interrupted = false);
	}

	/// Wait for the next thing to do: a message queued while the agent worked,
	/// a line typed now, or — when the box is empty — a waiting inbox message
	/// (returned as empty text, which the loop answers by draining the inbox).
	pub async fn next_input(
		&mut self,
		input: NextInput<'_>,
		mut inbox: tokio::sync::oneshot::Receiver<String>,
	) -> Result<InputResult> {
		print_status_line(&input);
		crate::session::chat_helper::clear_file_cache();

		let queued = screen::with_screen(|screen| {
			screen.completion = Completion::new(Arc::new(input.config.clone()), input.role, input.reply.replies);
			screen.role = input.role.to_string();
			screen.session = input.session_name.to_string();
			screen.interrupted = false;
			if let Some(prefill) = &input.reply.prefill {
				screen.composer.insert(prefill);
			}
			let next = screen.pop_next_turn();
			screen.busy = next.is_some();
			if next.is_none() {
				screen.mark_prompt_ready();
			}
			screen.redraw();
			next
		})
		.flatten();
		if let Some(queued) = queued {
			return Ok(self.accept(Submission::Line(queued), input.session_name));
		}

		let mut inbox_open = true;
		let mut inbox_waiting = false;
		loop {
			tokio::select! {
				submission = self.submissions.recv() => {
					let submission = submission.unwrap_or(Submission::Exit);
					if matches!(submission, Submission::Line(_)) {
						// A line typed before this prompt opened starts the turn too, so
						// Enter queues and Ctrl+C interrupts from here on.
						screen::with_screen(|screen| screen.busy = true);
					}
					return Ok(self.accept(submission, input.session_name));
				}
				preview = &mut inbox, if inbox_open => {
					inbox_open = false;
					if let Ok(preview) = preview {
						println!("{}", format!("📨 Inbox message received ({preview}) — processing...").yellow());
						inbox_waiting = true;
						if take_idle_turn() {
							return Ok(InputResult::Text(String::new(), Vec::new()));
						}
					}
				}
				_ = self.changed.notified(), if inbox_waiting => {
					// The user was typing when the message came; it runs once the box is clear.
					if take_idle_turn() {
						return Ok(InputResult::Text(String::new(), Vec::new()));
					}
				}
			}
		}
	}

	fn accept(&self, submission: Submission, session_name: &str) -> InputResult {
		match submission {
			Submission::Line(Queued {
				text,
				attachments,
				add_only,
			}) => {
				if add_only {
					echo_user_input(&text);
					return InputResult::AddWithoutSending(text, attachments);
				}
				let result = submitted_line(text, attachments);
				match &result {
					InputResult::Text(text, _) => echo_user_input(text),
					InputResult::Shell(command) => echo_user_input(&format!("!{command}")),
					// The loop hands a draft back as the next prompt's prefill.
					_ => {}
				}
				result
			}
			Submission::Cancelled => InputResult::Cancelled,
			Submission::Exit => {
				let resume_cmd = format!("octomind run --resume {}", session_name).bright_cyan();
				println!("\nTo continue this session, run: {}", resume_cmd);
				InputResult::Exit
			}
		}
	}
}

/// Claim the idle prompt for an inbox message, unless the user is typing.
fn take_idle_turn() -> bool {
	screen::with_screen(|screen| {
		let free = !screen.busy
			&& screen.composer.is_empty()
			&& screen.composer.search().is_none()
			&& screen.question.is_none();
		if free {
			screen.busy = true;
		}
		free
	})
	.unwrap_or(false)
}

fn submitted_line(line: String, clipboard: Vec<PendingClipboardItem>) -> InputResult {
	let Some(command) = shell_input(&line) else {
		return InputResult::Text(line, clipboard);
	};
	if command.trim().is_empty() {
		println!("Type a command after !");
		return InputResult::Draft(line);
	}
	if !clipboard.is_empty() {
		println!("Shell commands do not take media attachments; command not run.");
		return InputResult::Draft(line);
	}
	InputResult::Shell(command.to_owned())
}

/// The persistent status line above the prompt:
///   ▍ $0.48 (+$0.013) ▰▰▰▱▱ 54.2% · 260917-octomind-1432-a1b2
/// The `▍` is the session rail the input box carries on. It is printed into
/// the scrollback, and only when something changed since the last prompt.
fn print_status_line(input: &NextInput) {
	let last_cost_bits = LAST_DISPLAYED_COST.load(Ordering::Relaxed);
	let last_cost = f64::from_bits(last_cost_bits);
	let last_ctx = LAST_DISPLAYED_CTX.load(Ordering::Relaxed);
	let last_max = LAST_DISPLAYED_MAX.load(Ordering::Relaxed);
	let max_u64 = input.config.max_session_tokens_threshold as u64;
	let unchanged = last_ctx != u64::MAX
		&& input.estimated_cost.to_bits() == last_cost_bits
		&& input.context_tokens == last_ctx
		&& max_u64 == last_max;
	if unchanged {
		return;
	}
	let delta = (last_cost > 0.0 && input.estimated_cost > last_cost).then_some(input.estimated_cost - last_cost);
	// Title set via /rename or /new leads; the session id stays so it can
	// always be typed into /session or --resume.
	let session_label = match crate::session::titles::get_session_meta(input.session_name).and_then(|meta| meta.title) {
		Some(title) => format!("{title} ({})", input.session_name),
		None => input.session_name.to_string(),
	};
	let status_line = crate::session::chat::status_prefix::build_status_line(
		input.estimated_cost,
		input.context_tokens,
		max_u64,
		delta,
		&session_label,
	);
	if !status_line.is_empty() {
		println!("{}", status_line);
	}
	LAST_DISPLAYED_COST.store(input.estimated_cost.to_bits(), Ordering::Relaxed);
	LAST_DISPLAYED_CTX.store(input.context_tokens, Ordering::Relaxed);
	LAST_DISPLAYED_MAX.store(max_u64, Ordering::Relaxed);
}

/// Print a user message into the transcript: a bright-blue `▍` on every row
/// and italic text, quoted lines dim. No background, so it stays readable on
/// any theme and after a resize.
pub fn echo_user_input(text: &str) {
	if text.trim().is_empty() {
		return;
	}
	let (width, _) = screen::terminal_size();
	for row in echo_rows(text, width) {
		println!("{}", row);
	}
}

pub(super) fn echo_rows(text: &str, width: usize) -> Vec<String> {
	const MARKER: &str = "\x1b[94m▍\x1b[39m";
	const ITALIC: &str = "\x1b[3m";
	const QUOTE: &str = "\x1b[2m";
	const RESET: &str = "\x1b[0m";
	let wrap = width.saturating_sub(ECHO_PREFIX_WIDTH).max(1);
	let mut rows = Vec::new();
	for line in text.split('\n') {
		let style = if line.starts_with('>') { QUOTE } else { ITALIC };
		let mut row = String::new();
		let mut used = 0;
		for c in line.chars() {
			let w = c.width().unwrap_or(0);
			if used + w > wrap {
				rows.push(format!("{MARKER} {style}{row}{RESET}"));
				row.clear();
				used = 0;
			}
			row.push(c);
			used += w;
		}
		rows.push(format!("{MARKER} {style}{row}{RESET}"));
	}
	rows
}

pub(super) fn print_shortcuts_help() {
	const ROWS: &[&str] = &[
		"/           - Commands (type /help for list)",
		"!command    - Run in shell; keep output for next turn",
		"@           - Fuzzy file completion (e.g., @src/ma)",
		">           - At line start: quote a line from a reply",
		"Enter       - Send; while the agent works, queue it:",
		"              messages join at the agent's next step,",
		"              commands run after the turn",
		"Ctrl+Enter  - Send now: interrupt the agent and send the",
		"              queue at once (terminals with the kitty",
		"              keyboard protocol; elsewhere same as Enter)",
		"↑           - On an empty box: edit the last queued",
		"Esc         - Interrupt the agent / close the menu",
		"Ctrl+T      - Show or hide the list of jobs, agents and",
		"              monitors running in the background",
		"Ctrl+S      - Show or hide what the session spent, by",
		"              agent, subagent, helper and model",
		"Tab         - Complete command/file",
		"Shift+Tab   - Search history",
		"Ctrl+J      - Insert newline (also Alt+Enter)",
		"Ctrl+G      - Add message without sending (or retry on",
		"              empty input after a failed request)",
		"Ctrl+V      - Auto-attach clipboard image / video",
		"Ctrl+E      - Accept hint / Exit reverse search",
		"Ctrl+R      - Search command history",
		"Ctrl+C      - Clear input / cancel current operation",
		"Ctrl+D      - Exit session",
		"Ctrl+L      - Clear the screen",
		"Ctrl+P/N    - Navigate command history",
		"→           - Accept hint (when at end of line)",
	];
	const INNER: usize = 56;
	println!();
	println!(
		"{}",
		"╭─ Keyboard Shortcuts ─────────────────────────────────────╮".bright_cyan()
	);
	for row in ROWS {
		let pad = INNER.saturating_sub(row.chars().count());
		println!("{}", format!("│ {row}{} │", " ".repeat(pad)).bright_black());
	}
	println!(
		"{}",
		"╰──────────────────────────────────────────────────────────╯".bright_cyan()
	);
	println!();
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
