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

//! Lays out the live area as terminal rows. Every row is at most the terminal
//! width, so the number of rows on screen is always known: erasing the area
//! needs no cursor-position query.

use super::completion::{Paint, Suggestion};
use crate::utils::text::strip_ansi;
use std::time::{Duration, SystemTime};
use unicode_width::UnicodeWidthChar;

/// Session rail: bright blue `▍`, then `〉` on the first row of the input box.
const RAIL: &str = "\x1b[94m▍\x1b[39m";
const FIRST_PROMPT: &str = "\x1b[94m▍\x1b[39m \x1b[94m〉\x1b[39m";
/// `▍` + space + the double-width `〉`.
const PROMPT_WIDTH: usize = 4;
const RESET: &str = "\x1b[0m";
const DIM: &str = "\x1b[2m";
const REVERSE: &str = "\x1b[7m";
const CYAN: &str = "\x1b[36m";
/// Completion menu rows shown at once.
pub(super) const MENU_ROWS: usize = 8;
/// Queued messages listed by name; the rest are counted.
const QUEUE_ROWS: usize = 3;
/// Start of each queued-message row.
const QUEUED_MARK: &str = "  ↳ ";
const TAB_WIDTH: usize = 4;
/// Start of the background-jobs row.
const BACKGROUND_MARK: &str = "  ◦ ";
/// Background jobs listed when the list is open; the rest are counted.
const JOB_ROWS: usize = 5;
/// Room one job's name gets in the closed list's single row.
const SUMMARY_LABEL_WIDTH: usize = 24;
const SPINNER_FRAMES: [char; 8] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧'];
/// One spinner frame, as indicatif drew it before.
pub(super) const SPINNER_FRAME: Duration = Duration::from_millis(100);

/// The live area as rows, top first, with the cursor inside the input box.
#[derive(Debug, PartialEq)]
pub(super) struct Frame {
	pub(super) lines: Vec<String>,
	/// Terminal rows the lines take: pending output may wrap over several.
	pub(super) rows: usize,
	pub(super) cursor_row: usize,
	pub(super) cursor_col: usize,
	/// Index into `lines` of the line holding the cursor.
	pub(super) cursor_line: usize,
}

/// What the input box starts its first row with.
pub(super) enum Prompt<'a> {
	/// `▍ 〉`, the normal input box.
	Rail,
	/// A question asked by a tool or a confirmation.
	Question(&'a str),
	/// Ctrl+R history search.
	Search(&'a str),
}

pub(super) struct Activity<'a> {
	pub(super) message: &'a str,
	pub(super) elapsed: Duration,
}

/// Work the session keeps running in the background: a detached shell job,
/// a delegated agent, a command monitor.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct BackgroundJob {
	/// What runs it, in plain words: "job", "agent", "monitor".
	pub(super) kind: &'static str,
	pub(super) label: String,
	/// Its latest step or status, when it reports one.
	pub(super) detail: Option<String>,
	pub(super) started_at: SystemTime,
}

pub(super) struct View<'a> {
	pub(super) width: usize,
	pub(super) height: usize,
	/// Output printed without a line break yet; shown above everything else.
	pub(super) partial: &'a str,
	pub(super) activity: Option<Activity<'a>>,
	/// Background work, oldest first, and whether its list is open (Ctrl+T).
	pub(super) background: &'a [BackgroundJob],
	pub(super) jobs_open: bool,
	/// The clock the background jobs' running times are read against.
	pub(super) now: SystemTime,
	/// Queued messages, oldest first, each with whether it joins the running
	/// turn at its next step (else it waits for the turn to end).
	pub(super) queued: Vec<(&'a str, bool)>,
	pub(super) prompt: Prompt<'a>,
	pub(super) painted: Vec<(Paint, String)>,
	/// Byte offset into the painted text.
	pub(super) cursor: usize,
	/// Grey suggestion after the cursor.
	pub(super) hint: &'a str,
	pub(super) menu: Option<(&'a [Suggestion], usize)>,
	/// Shell-mode status line shown when no menu is open.
	pub(super) status: &'a str,
}

/// Cells a character takes; control characters show as one placeholder.
fn cell(c: char) -> (String, usize) {
	match c {
		'\t' => (" ".repeat(TAB_WIDTH), TAB_WIDTH),
		c if c.is_control() => ("·".to_string(), 1),
		c => (c.to_string(), c.width().unwrap_or(0)),
	}
}

pub(super) fn text_width(text: &str) -> usize {
	text.chars().map(|c| cell(c).1).sum()
}

/// Width of printed output, escape sequences excluded.
pub(super) fn output_width(text: &str) -> usize {
	strip_ansi(text).chars().map(|c| c.width().unwrap_or(0)).sum()
}

/// Rows a piece of output takes once the terminal wraps it.
pub(super) fn output_rows(text: &str, width: usize) -> usize {
	output_width(text).div_ceil(width.max(1))
}

/// Cut plain text to `width` cells, marking the cut with `…`.
pub(super) fn truncate(text: &str, width: usize) -> String {
	if text_width(text) <= width {
		return text.to_string();
	}
	let mut out = String::new();
	let mut used = 0;
	for c in text.chars() {
		let (glyph, w) = cell(c);
		if used + w + 1 > width {
			break;
		}
		out.push_str(&glyph);
		used += w;
	}
	out.push('…');
	out
}

fn sgr(paint: Paint) -> &'static str {
	match paint {
		Paint::Plain => "",
		Paint::Dim => "\x1b[2m",
		Paint::Green => "\x1b[32m",
		Paint::BoldGreen => "\x1b[1;32m",
		Paint::Red => "\x1b[31m",
	}
}

/// Rows of the input box being built, with the cursor once it is placed.
struct BoxRows {
	rows: Vec<Vec<(String, Paint)>>,
	col: usize,
	avail: usize,
	cursor: Option<(usize, usize)>,
}

impl BoxRows {
	fn new_row(&mut self) {
		self.rows.push(Vec::new());
		self.col = 0;
	}

	/// The cursor never sits past the last column: it moves to a new row.
	fn place_cursor(&mut self) {
		if self.col >= self.avail {
			self.new_row();
		}
		self.cursor = Some((self.rows.len() - 1, self.col));
	}

	fn push(&mut self, c: char, paint: Paint) {
		if c == '\n' {
			self.new_row();
			return;
		}
		let (glyph, w) = cell(c);
		if self.col + w > self.avail {
			self.new_row();
		}
		self.rows.last_mut().expect("a row exists").push((glyph, paint));
		self.col += w;
	}
}

fn paint_row(cells: &[(String, Paint)]) -> String {
	let mut line = String::new();
	let mut current = Paint::Plain;
	for (glyph, paint) in cells {
		if *paint != current {
			line.push_str(RESET);
			line.push_str(sgr(*paint));
			current = *paint;
		}
		line.push_str(glyph);
	}
	line.push_str(RESET);
	line
}

fn activity_row(activity: &Activity, width: usize) -> String {
	let frame = (activity.elapsed.as_millis() / SPINNER_FRAME.as_millis()) as usize % SPINNER_FRAMES.len();
	let elapsed = if activity.elapsed.as_secs() > 0 {
		format!(
			"({} • Esc to interrupt)",
			crate::session::chat::animation::format_elapsed_time(activity.elapsed)
		)
	} else {
		"(Esc to interrupt)".to_string()
	};
	let lead = format!(" {} ", SPINNER_FRAMES[frame]);
	let room = width.saturating_sub(text_width(&lead) + text_width(&elapsed) + 1);
	let message = truncate(activity.message, room);
	format!("{CYAN}{lead}{message} {DIM}{elapsed}{RESET}")
}

/// One dim row naming every background job with its running time, or, with
/// the list open, a row per job. Nothing when no job runs.
fn background_rows(view: &View, width: usize) -> Vec<String> {
	let jobs = view.background;
	if jobs.is_empty() {
		return Vec::new();
	}
	let running_for = |job: &BackgroundJob| {
		crate::session::chat::animation::format_elapsed_time(
			view.now.duration_since(job.started_at).unwrap_or_default(),
		)
	};
	let dim_row = |text: &str| format!("{DIM}{}{RESET}", truncate(text, width - 1));
	let count = format!("{BACKGROUND_MARK}{} in background", jobs.len());
	if !view.jobs_open {
		let names: Vec<String> = jobs
			.iter()
			.map(|job| format!("{} {}", truncate(&job.label, SUMMARY_LABEL_WIDTH), running_for(job)))
			.collect();
		return vec![dim_row(&format!("{count} · Ctrl+T to list · {}", names.join(" · ")))];
	}
	let mut rows = vec![dim_row(&format!("{count} · Ctrl+T to hide"))];
	for job in jobs.iter().take(JOB_ROWS) {
		let mut row = format!("    {} · {} · {}", job.kind, running_for(job), job.label);
		if let Some(detail) = &job.detail {
			row.push_str(" · ");
			row.push_str(detail);
		}
		rows.push(dim_row(&row));
	}
	if jobs.len() > JOB_ROWS {
		rows.push(dim_row(&format!("    … {} more", jobs.len() - JOB_ROWS)));
	}
	rows
}

fn menu_rows(items: &[Suggestion], selected: usize, width: usize) -> Vec<String> {
	let first = selected.saturating_sub(MENU_ROWS - 1);
	items
		.iter()
		.enumerate()
		.skip(first)
		.take(MENU_ROWS)
		.map(|(index, item)| {
			let label = item.display.as_deref().unwrap_or(&item.value);
			let text = match &item.description {
				Some(description) => format!("  {}  {}", label.trim_end(), description),
				None => format!("  {}", label.trim_end()),
			};
			let text = truncate(&text.replace('\n', " "), width.saturating_sub(1));
			if index == selected {
				let pad = width.saturating_sub(1).saturating_sub(text_width(&text));
				format!("{REVERSE}{text}{}{RESET}", " ".repeat(pad))
			} else if item.prose {
				text
			} else {
				format!("{DIM}{text}{RESET}")
			}
		})
		.collect()
}

pub(super) fn frame(view: &View) -> Frame {
	let width = view.width.max(1);
	let max_rows = view.height.saturating_sub(1).max(1);

	let (first_prefix, rest_prefix, prefix_width) = match view.prompt {
		Prompt::Rail => (FIRST_PROMPT.to_string(), format!("{RAIL}   "), PROMPT_WIDTH),
		Prompt::Question(label) => {
			let label = truncate(label, width / 2);
			let w = text_width(&label) + 1;
			(format!("\x1b[1m{label}{RESET} "), " ".repeat(w), w)
		}
		Prompt::Search(term) => {
			let label = truncate(&format!("(search: {term})"), width / 2);
			let w = text_width(&label) + 1;
			(format!("{DIM}{label}{RESET} "), " ".repeat(w), w)
		}
	};

	let mut input = BoxRows {
		rows: vec![Vec::new()],
		col: 0,
		avail: width.saturating_sub(prefix_width).max(1),
		cursor: None,
	};
	let mut offset = 0;
	for (paint, text) in &view.painted {
		for c in text.chars() {
			if offset == view.cursor {
				input.place_cursor();
			}
			input.push(c, *paint);
			offset += c.len_utf8();
		}
	}
	if input.cursor.is_none() {
		input.place_cursor();
	}
	for c in view.hint.chars() {
		input.push(c, Paint::Dim);
	}
	let (cursor_line, cursor_col) = input.cursor.expect("cursor placed");

	let mut above = Vec::new();
	if output_width(view.partial) > 0 {
		above.push(view.partial.to_string());
	}
	if let Some(activity) = &view.activity {
		above.push(activity_row(activity, width));
	}
	above.extend(background_rows(view, width));
	for (text, _) in view.queued.iter().take(QUEUE_ROWS) {
		let first_line = text.lines().next().unwrap_or_default();
		let room = (width - 1).saturating_sub(text_width(QUEUED_MARK));
		above.push(format!("{DIM}{QUEUED_MARK}{}{RESET}", truncate(first_line, room)));
	}
	if view.queued.len() > QUEUE_ROWS {
		above.push(format!(
			"{DIM}{QUEUED_MARK}… {} more{RESET}",
			view.queued.len() - QUEUE_ROWS
		));
	}
	if !view.queued.is_empty() {
		above.push(format!(
			"{DIM}{}{RESET}",
			truncate(
				&format!("    {} · ↑ on an empty box edits the last", queue_timing(&view.queued)),
				width - 1
			)
		));
	}

	let mut below = match view.menu {
		Some((items, selected)) if !items.is_empty() => menu_rows(items, selected, width),
		_ if !view.status.is_empty() => vec![format!("{DIM}{}{RESET}", truncate(view.status, width - 1))],
		_ => Vec::new(),
	};

	// Too tall for the terminal: the input rows around the cursor come first,
	// then the menu, then what sits above.
	let partial_rows = if output_width(view.partial) > 0 {
		output_rows(view.partial, width).max(1)
	} else {
		0
	};
	let input_rows = input.rows.len().min(max_rows);
	let first_input = (cursor_line + 1).saturating_sub(input_rows);
	below.truncate(max_rows - input_rows);
	let room_above = max_rows - input_rows - below.len();
	let mut above_rows = partial_rows + above.len().saturating_sub(usize::from(partial_rows > 0));
	while above_rows > room_above && above.len() > usize::from(partial_rows > 0) {
		above.pop();
		above_rows -= 1;
	}

	let mut lines = above;
	let input_start = lines.len();
	let top_rows = if partial_rows > 0 {
		partial_rows + lines.len() - 1
	} else {
		lines.len()
	};
	for (index, cells) in input.rows.iter().enumerate().skip(first_input).take(input_rows) {
		let prefix = if index == 0 { &first_prefix } else { &rest_prefix };
		lines.push(format!("{prefix}{}", paint_row(cells)));
	}
	let below_rows = below.len();
	lines.extend(below);

	Frame {
		lines,
		rows: top_rows + input_rows + below_rows,
		cursor_row: top_rows + cursor_line - first_input,
		cursor_col: prefix_width + cursor_col,
		cursor_line: input_start + cursor_line - first_input,
	}
}

/// When the queued messages go, said once for the whole list. Plain messages
/// at the front join the running turn together; anything from the first
/// command on waits for the turn to end.
fn queue_timing(queued: &[(&str, bool)]) -> String {
	let joining = queued.iter().take_while(|(_, joins_turn)| *joins_turn).count();
	if joining == queued.len() {
		"sent at the agent's next step".to_string()
	} else if joining == 0 {
		"sent after this turn".to_string()
	} else {
		format!("first {joining} sent at the agent's next step, the rest after this turn")
	}
}
/// The cursor's row in the live area once the terminal shows its lines at
/// `width` columns. Terminals re-wrap printed lines when the window changes
/// width, so a line `widths[i]` cells wide takes `widths[i] / width` rows,
/// rounded up, and the cursor moves with its cell.
pub(super) fn cursor_row_at(widths: &[usize], cursor_line: usize, cursor_col: usize, width: usize) -> usize {
	let width = width.max(1);
	let rows_above: usize = widths[..cursor_line].iter().map(|w| w.div_ceil(width).max(1)).sum();
	rows_above + cursor_col / width
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
