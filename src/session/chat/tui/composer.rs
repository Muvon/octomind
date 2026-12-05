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

//! The text being typed: editing, history browsing and reverse search.
//! No terminal access, so every behaviour is testable on its own.

use super::PendingClipboardItem;

/// Most history lines kept in memory for browsing, hints and search.
const HISTORY_LIMIT: usize = 1000;

#[derive(Default)]
pub(super) struct Composer {
	buffer: String,
	/// Byte offset, always on a char boundary.
	cursor: usize,
	/// Text removed by the last cut, for Ctrl+Y.
	kill: String,
	history: Vec<String>,
	browse: Option<Browse>,
	search: Option<Search>,
	/// Clipboard blobs attached with Ctrl+V, sent with the next message.
	pub(super) attachments: Vec<PendingClipboardItem>,
}

/// Position while stepping through history with Up/Down.
struct Browse {
	index: usize,
	/// What was typed before browsing started; Down past the newest entry brings it back.
	draft: String,
}

/// Ctrl+R state.
pub(super) struct Search {
	pub(super) term: String,
	/// History index of the current match.
	pub(super) found: Option<usize>,
	draft: String,
}

fn is_word_char(c: char) -> bool {
	c.is_alphanumeric() || c == '_'
}

impl Composer {
	pub(super) fn with_history(mut history: Vec<String>) -> Self {
		if history.len() > HISTORY_LIMIT {
			history.drain(..history.len() - HISTORY_LIMIT);
		}
		Self {
			history,
			..Self::default()
		}
	}

	pub(super) fn buffer(&self) -> &str {
		&self.buffer
	}

	pub(super) fn cursor(&self) -> usize {
		self.cursor
	}

	pub(super) fn is_empty(&self) -> bool {
		self.buffer.is_empty()
	}

	pub(super) fn history(&self) -> &[String] {
		&self.history
	}

	/// Replace the text and put the cursor at its end.
	pub(super) fn set(&mut self, text: &str) {
		self.buffer = text.to_string();
		self.cursor = self.buffer.len();
		self.browse = None;
	}

	/// Replace the text and put the cursor at byte `cursor`.
	pub(super) fn set_at(&mut self, text: &str, cursor: usize) {
		self.buffer = text.to_string();
		self.cursor = crate::utils::truncation::floor_char_boundary(&self.buffer, cursor.min(self.buffer.len()));
		self.browse = None;
	}

	/// Hand over the typed text and its attachments, leaving the box empty.
	pub(super) fn take(&mut self) -> (String, Vec<PendingClipboardItem>) {
		self.cursor = 0;
		self.browse = None;
		(std::mem::take(&mut self.buffer), std::mem::take(&mut self.attachments))
	}

	/// Remember a sent line; an exact repeat of the newest entry is skipped.
	pub(super) fn push_history(&mut self, line: &str) {
		if self.history.last().is_some_and(|last| last == line) {
			return;
		}
		self.history.push(line.to_string());
		if self.history.len() > HISTORY_LIMIT {
			self.history.remove(0);
		}
	}

	fn edited(&mut self) {
		self.browse = None;
	}

	/// Insert text at the cursor. Terminal line endings become `\n`.
	pub(super) fn insert(&mut self, text: &str) {
		let text = text.replace("\r\n", "\n").replace('\r', "\n");
		self.buffer.insert_str(self.cursor, &text);
		self.cursor += text.len();
		self.edited();
	}

	fn prev_boundary(&self) -> Option<usize> {
		self.buffer[..self.cursor].char_indices().next_back().map(|(i, _)| i)
	}

	fn next_boundary(&self) -> Option<usize> {
		self.buffer[self.cursor..]
			.chars()
			.next()
			.map(|c| self.cursor + c.len_utf8())
	}

	pub(super) fn backspace(&mut self) {
		if let Some(start) = self.prev_boundary() {
			self.buffer.replace_range(start..self.cursor, "");
			self.cursor = start;
			self.edited();
		}
	}

	pub(super) fn delete(&mut self) {
		if let Some(end) = self.next_boundary() {
			self.buffer.replace_range(self.cursor..end, "");
			self.edited();
		}
	}

	pub(super) fn left(&mut self) {
		if let Some(start) = self.prev_boundary() {
			self.cursor = start;
		}
	}

	pub(super) fn right(&mut self) {
		if let Some(end) = self.next_boundary() {
			self.cursor = end;
		}
	}

	fn word_start_before(&self, from: usize) -> usize {
		let head = &self.buffer[..from];
		let mut chars = head.char_indices().rev().peekable();
		while chars.next_if(|(_, c)| !is_word_char(*c)).is_some() {}
		let mut start = chars.peek().map_or(0, |(i, c)| i + c.len_utf8());
		while let Some((i, _)) = chars.next_if(|(_, c)| is_word_char(*c)) {
			start = i;
		}
		start
	}

	fn word_end_after(&self, from: usize) -> usize {
		let tail = &self.buffer[from..];
		let mut chars = tail.char_indices().peekable();
		while chars.next_if(|(_, c)| !is_word_char(*c)).is_some() {}
		while chars.next_if(|(_, c)| is_word_char(*c)).is_some() {}
		from + chars.peek().map_or(tail.len(), |(i, _)| *i)
	}

	pub(super) fn word_left(&mut self) {
		self.cursor = self.word_start_before(self.cursor);
	}

	pub(super) fn word_right(&mut self) {
		self.cursor = self.word_end_after(self.cursor);
	}

	fn line_start(&self) -> usize {
		self.buffer[..self.cursor].rfind('\n').map_or(0, |i| i + 1)
	}

	fn line_end(&self) -> usize {
		self.buffer[self.cursor..]
			.find('\n')
			.map_or(self.buffer.len(), |i| self.cursor + i)
	}

	pub(super) fn home(&mut self) {
		self.cursor = self.line_start();
	}

	pub(super) fn end(&mut self) {
		self.cursor = self.line_end();
	}

	pub(super) fn at_end(&self) -> bool {
		self.cursor == self.buffer.len()
	}

	fn cut(&mut self, range: std::ops::Range<usize>) {
		if range.is_empty() {
			return;
		}
		self.kill = self.buffer[range.clone()].to_string();
		self.buffer.replace_range(range.clone(), "");
		self.cursor = range.start;
		self.edited();
	}

	pub(super) fn backspace_word(&mut self) {
		let start = self.word_start_before(self.cursor);
		self.cut(start..self.cursor);
	}

	pub(super) fn cut_word_right(&mut self) {
		let end = self.word_end_after(self.cursor);
		self.cut(self.cursor..end);
	}

	/// Ctrl+U: cut to the start of the line; at the start of a continuation
	/// line, join it with the line above instead.
	pub(super) fn cut_to_line_start(&mut self) {
		let start = self.line_start();
		if self.cursor == start && start > 0 {
			self.backspace();
		} else {
			self.cut(start..self.cursor);
		}
	}

	/// Ctrl+K: cut to the end of the line; at the end, take the line break.
	pub(super) fn cut_to_line_end(&mut self) {
		let end = self.line_end();
		if end == self.cursor {
			self.cut(self.cursor..self.next_boundary().unwrap_or(self.cursor));
		} else {
			self.cut(self.cursor..end);
		}
	}

	pub(super) fn yank(&mut self) {
		let kill = self.kill.clone();
		self.insert(&kill);
	}

	pub(super) fn on_first_line(&self) -> bool {
		!self.buffer[..self.cursor].contains('\n')
	}

	pub(super) fn on_last_line(&self) -> bool {
		!self.buffer[self.cursor..].contains('\n')
	}

	/// Column in chars on the current line.
	fn column(&self) -> usize {
		self.buffer[self.line_start()..self.cursor].chars().count()
	}

	fn move_to_column(&mut self, line_start: usize, column: usize) {
		let line = &self.buffer[line_start..];
		let line_len = line.find('\n').unwrap_or(line.len());
		self.cursor = line_start + line[..line_len].char_indices().nth(column).map_or(line_len, |(i, _)| i);
	}

	pub(super) fn line_up(&mut self) {
		let start = self.line_start();
		if start == 0 {
			return;
		}
		let column = self.column();
		let above = self.buffer[..start - 1].rfind('\n').map_or(0, |i| i + 1);
		self.move_to_column(above, column);
	}

	pub(super) fn line_down(&mut self) {
		let end = self.line_end();
		if end == self.buffer.len() {
			return;
		}
		let column = self.column();
		self.move_to_column(end + 1, column);
	}

	pub(super) fn history_prev(&mut self) {
		let index = match &self.browse {
			Some(browse) if browse.index == 0 => return,
			Some(browse) => browse.index - 1,
			None if self.history.is_empty() => return,
			None => {
				self.browse = Some(Browse {
					index: self.history.len(),
					draft: self.buffer.clone(),
				});
				self.history.len() - 1
			}
		};
		self.show_history(index);
	}

	pub(super) fn history_next(&mut self) {
		let Some(browse) = &self.browse else {
			return;
		};
		if browse.index + 1 < self.history.len() {
			self.show_history(browse.index + 1);
		} else {
			let draft = self.browse.take().map(|browse| browse.draft).unwrap_or_default();
			self.buffer = draft;
			self.cursor = self.buffer.len();
		}
	}

	fn show_history(&mut self, index: usize) {
		self.buffer = self.history[index].clone();
		self.cursor = self.buffer.len();
		if let Some(browse) = &mut self.browse {
			browse.index = index;
		}
	}

	pub(super) fn search(&self) -> Option<&Search> {
		self.search.as_ref()
	}

	/// The history line the search currently points at.
	pub(super) fn search_match(&self) -> Option<&str> {
		let found = self.search.as_ref()?.found?;
		self.history.get(found).map(String::as_str)
	}

	pub(super) fn start_search(&mut self) {
		self.search = Some(Search {
			term: String::new(),
			found: None,
			draft: self.buffer.clone(),
		});
	}

	fn find_before(&self, term: &str, before: usize) -> Option<usize> {
		self.history[..before.min(self.history.len())]
			.iter()
			.rposition(|line| !term.is_empty() && line.contains(term))
	}

	pub(super) fn search_type(&mut self, c: char) {
		if let Some(search) = &mut self.search {
			search.term.push(c);
		}
		self.refresh_search(self.history.len());
	}

	pub(super) fn search_erase(&mut self) {
		if let Some(search) = &mut self.search {
			search.term.pop();
		}
		self.refresh_search(self.history.len());
	}

	/// Ctrl+R again: the next older match.
	pub(super) fn search_older(&mut self) {
		let before = self
			.search
			.as_ref()
			.and_then(|search| search.found)
			.unwrap_or(self.history.len());
		self.refresh_search(before);
	}

	fn refresh_search(&mut self, before: usize) {
		let Some(term) = self.search.as_ref().map(|search| search.term.clone()) else {
			return;
		};
		let found = self.find_before(&term, before);
		if let Some(search) = &mut self.search {
			// No older match keeps the current one, as shells do.
			if found.is_some() || before == self.history.len() {
				search.found = found;
			}
		}
	}

	/// Leave search with the match in the box, ready to edit or send.
	pub(super) fn accept_search(&mut self) {
		if let Some(line) = self.search_match().map(str::to_string) {
			self.set(&line);
		}
		self.search = None;
	}

	/// Leave search and restore what was typed before it.
	pub(super) fn cancel_search(&mut self) {
		if let Some(search) = self.search.take() {
			self.set(&search.draft);
		}
	}
}

#[cfg(test)]
#[path = "composer_tests.rs"]
mod tests;
