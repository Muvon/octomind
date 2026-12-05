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

use super::*;

fn composer(text: &str) -> Composer {
	let mut composer = Composer::default();
	composer.set(text);
	composer
}

#[test]
fn editing_respects_multibyte_characters() {
	let mut c = composer("añ😀");
	c.backspace();
	assert_eq!(c.buffer(), "añ");
	c.left();
	c.insert("é");
	assert_eq!(c.buffer(), "aéñ");
	c.delete();
	assert_eq!(c.buffer(), "aé");
	assert!(c.at_end());
}

#[test]
fn terminal_line_endings_become_newlines() {
	let mut c = Composer::default();
	c.insert("one\r\ntwo\rthree");
	assert_eq!(c.buffer(), "one\ntwo\nthree");
}

#[test]
fn word_moves_and_cuts_stop_at_word_edges() {
	let mut c = composer("git commit --amend");
	c.word_left();
	assert_eq!(&c.buffer()[c.cursor()..], "amend");
	c.backspace_word();
	assert_eq!(c.buffer(), "git amend");
	c.yank();
	assert_eq!(c.buffer(), "git commit --amend");
	c.home();
	c.cut_word_right();
	assert_eq!(c.buffer(), " commit --amend");
	c.word_right();
	assert_eq!(&c.buffer()[..c.cursor()], " commit");
}

#[test]
fn ctrl_u_joins_a_continuation_line_at_its_start() {
	let mut c = composer("first\nsecond");
	c.home();
	c.cut_to_line_start();
	assert_eq!(c.buffer(), "firstsecond");

	let mut c = composer("first\nsecond");
	c.cut_to_line_start();
	assert_eq!(c.buffer(), "first\n");
}

#[test]
fn ctrl_k_takes_the_line_break_at_line_end() {
	let mut c = composer("one\ntwo");
	c.set_at("one\ntwo", 3);
	c.cut_to_line_end();
	assert_eq!(c.buffer(), "onetwo");
	c.cut_to_line_end();
	assert_eq!(c.buffer(), "one");
}

#[test]
fn line_moves_keep_the_column() {
	let mut c = composer("abcdef\nxy\nlonger line");
	assert!(c.on_last_line());
	c.line_up();
	assert_eq!(&c.buffer()[..c.cursor()], "abcdef\nxy");
	c.line_up();
	assert_eq!(&c.buffer()[..c.cursor()], "ab");
	assert!(c.on_first_line());
	c.line_down();
	c.line_down();
	assert_eq!(&c.buffer()[..c.cursor()], "abcdef\nxy\nlo");
}

#[test]
fn history_browsing_brings_back_the_draft() {
	let mut c = Composer::with_history(vec!["old".into(), "new".into()]);
	c.insert("draft");
	c.history_prev();
	assert_eq!(c.buffer(), "new");
	c.history_prev();
	assert_eq!(c.buffer(), "old");
	c.history_prev();
	assert_eq!(c.buffer(), "old");
	c.history_next();
	c.history_next();
	assert_eq!(c.buffer(), "draft");
}

#[test]
fn history_skips_an_immediate_repeat() {
	let mut c = Composer::default();
	c.push_history("same");
	c.push_history("same");
	c.push_history("other");
	assert_eq!(c.history(), ["same", "other"]);
}

#[test]
fn history_keeps_the_newest_lines() {
	let lines: Vec<String> = (0..HISTORY_LIMIT + 5).map(|n| n.to_string()).collect();
	let c = Composer::with_history(lines);
	assert_eq!(c.history().len(), HISTORY_LIMIT);
	assert_eq!(c.history()[0], "5");
}

#[test]
fn reverse_search_finds_newest_then_older_matches() {
	let mut c = Composer::with_history(vec!["cargo build".into(), "ls".into(), "cargo test".into()]);
	c.insert("typed");
	c.start_search();
	for ch in "cargo".chars() {
		c.search_type(ch);
	}
	assert_eq!(c.search_match(), Some("cargo test"));
	c.search_older();
	assert_eq!(c.search_match(), Some("cargo build"));
	// No older match keeps the current one.
	c.search_older();
	assert_eq!(c.search_match(), Some("cargo build"));
	c.accept_search();
	assert!(c.search().is_none());
	assert_eq!(c.buffer(), "cargo build");

	c.start_search();
	c.search_type('l');
	c.cancel_search();
	assert_eq!(c.buffer(), "cargo build");
}

#[test]
fn take_empties_the_box_and_hands_over_attachments() {
	let mut c = composer("hello");
	let (text, attachments) = c.take();
	assert_eq!(text, "hello");
	assert!(attachments.is_empty());
	assert!(c.is_empty());
	assert_eq!(c.cursor(), 0);
}
