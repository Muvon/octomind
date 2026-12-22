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

//! Key handling against a screen that is never drawn.

use super::*;
use crate::config::Config;
use crate::session::cancellation::SessionCancellation;
use crate::session::chat::tui::completion::{Completion, Suggestion};
use crate::session::chat::tui::composer::Composer;
use crate::session::chat::tui::screen::{Menu, Question};
use tokio::sync::mpsc::UnboundedReceiver;

fn screen() -> (Screen, UnboundedReceiver<Submission>) {
	let config: Config = toml::from_str(include_str!("../../../../config-templates/default.toml"))
		.expect("parse default config template");
	let (submit, submissions) = tokio::sync::mpsc::unbounded_channel();
	let screen = Screen::new(
		Composer::default(),
		Completion::new(Arc::new(config), "assistant", Vec::new()),
		SessionCancellation::new().handle(),
		submit,
		Arc::new(tokio::sync::Notify::new()),
		"session",
		"assistant",
	);
	(screen, submissions)
}

fn press(screen: &mut Screen, code: KeyCode, modifiers: KeyModifiers) -> Vec<Effect> {
	handle(screen, Event::Key(KeyEvent::new(code, modifiers)))
}

fn type_text(screen: &mut Screen, text: &str) {
	for c in text.chars() {
		press(screen, KeyCode::Char(c), KeyModifiers::NONE);
	}
}

fn sent_line(submissions: &mut UnboundedReceiver<Submission>) -> Queued {
	match submissions.try_recv() {
		Ok(Submission::Line(queued)) => queued,
		_ => panic!("expected a submitted line"),
	}
}

#[test]
fn enter_sends_at_an_idle_prompt_and_marks_the_agent_busy() {
	let (mut screen, mut submissions) = screen();
	type_text(&mut screen, "hello");
	let effects = press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);
	assert_eq!(sent_line(&mut submissions).text, "hello");
	assert!(screen.busy);
	assert!(screen.composer.is_empty());
	assert!(matches!(effects.as_slice(), [Effect::SaveHistory { line, .. }] if line == "hello"));
}

#[test]
fn enter_while_busy_queues_and_up_pulls_the_last_back() {
	let (mut screen, mut submissions) = screen();
	screen.busy = true;
	type_text(&mut screen, "first");
	press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);
	type_text(&mut screen, "second");
	press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);
	assert!(submissions.try_recv().is_err());
	let queued: Vec<&str> = screen.queue.iter().map(|q| q.text.as_str()).collect();
	assert_eq!(queued, ["first", "second"]);

	press(&mut screen, KeyCode::Up, KeyModifiers::NONE);
	assert_eq!(screen.composer.buffer(), "second");
	assert_eq!(screen.queue.len(), 1);
}

#[test]
fn queued_plain_messages_merge_into_one_turn_and_commands_go_alone() {
	let (mut screen, _submissions) = screen();
	screen.busy = true;
	for line in ["/help", "what is it about?", "are you good?", "/info", "last"] {
		type_text(&mut screen, line);
		press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);
	}
	let turns: Vec<String> = std::iter::from_fn(|| screen.pop_next_turn().map(|q| q.text)).collect();
	assert_eq!(turns, ["/help", "what is it about?\n\nare you good?", "/info", "last"]);
}

#[test]
fn ctrl_enter_while_busy_queues_and_interrupts_once() {
	let (mut screen, mut submissions) = screen();
	screen.busy = true;
	type_text(&mut screen, "stop, do this instead");
	let effects = press(&mut screen, KeyCode::Enter, KeyModifiers::CONTROL);
	assert!(effects.iter().any(|effect| matches!(effect, Effect::Interrupt(_))));
	assert_eq!(screen.queue.len(), 1);
	assert!(submissions.try_recv().is_err());

	type_text(&mut screen, "and this");
	let effects = press(&mut screen, KeyCode::Enter, KeyModifiers::CONTROL);
	assert!(!effects.iter().any(|effect| matches!(effect, Effect::Interrupt(_))));
	assert_eq!(screen.queue.len(), 2);
}

#[test]
fn ctrl_enter_at_an_idle_prompt_sends_like_enter() {
	let (mut screen, mut submissions) = screen();
	type_text(&mut screen, "hello");
	let effects = press(&mut screen, KeyCode::Enter, KeyModifiers::CONTROL);
	assert!(!effects.iter().any(|effect| matches!(effect, Effect::Interrupt(_))));
	assert_eq!(sent_line(&mut submissions).text, "hello");
}

#[test]
fn an_empty_enter_while_busy_queues_nothing() {
	let (mut screen, _submissions) = screen();
	screen.busy = true;
	press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);
	assert!(screen.queue.is_empty());
}

#[test]
fn ctrl_c_clears_text_first_then_interrupts_then_forces_exit() {
	let (mut screen, _submissions) = screen();
	screen.busy = true;
	type_text(&mut screen, "draft");
	assert!(press(&mut screen, KeyCode::Char('c'), KeyModifiers::CONTROL).is_empty());
	assert!(screen.composer.is_empty());
	assert!(!screen.interrupted);

	let first = press(&mut screen, KeyCode::Char('c'), KeyModifiers::CONTROL);
	assert!(matches!(first.as_slice(), [Effect::Interrupt(_)]));
	assert!(screen.interrupted);

	let second = press(&mut screen, KeyCode::Char('c'), KeyModifiers::CONTROL);
	assert!(matches!(second.as_slice(), [Effect::ForceExit]));
}

#[test]
fn esc_interrupts_a_working_agent_once() {
	let (mut screen, _submissions) = screen();
	assert!(press(&mut screen, KeyCode::Esc, KeyModifiers::NONE).is_empty());
	screen.busy = true;
	assert!(matches!(
		press(&mut screen, KeyCode::Esc, KeyModifiers::NONE).as_slice(),
		[Effect::Interrupt(_)]
	));
	assert!(press(&mut screen, KeyCode::Esc, KeyModifiers::NONE).is_empty());
}

#[test]
fn ctrl_c_and_ctrl_d_at_an_idle_prompt() {
	let (mut screen, mut submissions) = screen();
	press(&mut screen, KeyCode::Char('c'), KeyModifiers::CONTROL);
	assert!(matches!(submissions.try_recv(), Ok(Submission::Cancelled)));

	type_text(&mut screen, "ab");
	press(&mut screen, KeyCode::Home, KeyModifiers::NONE);
	press(&mut screen, KeyCode::Char('d'), KeyModifiers::CONTROL);
	assert_eq!(screen.composer.buffer(), "b");
	assert!(submissions.try_recv().is_err());

	press(&mut screen, KeyCode::Char('d'), KeyModifiers::CONTROL);
	press(&mut screen, KeyCode::Char('d'), KeyModifiers::CONTROL);
	assert!(matches!(submissions.try_recv(), Ok(Submission::Exit)));
}

#[test]
fn ctrl_g_sends_without_asking_for_a_reply() {
	let (mut screen, mut submissions) = screen();
	type_text(&mut screen, "note");
	press(&mut screen, KeyCode::Char('g'), KeyModifiers::CONTROL);
	let queued = sent_line(&mut submissions);
	assert!(queued.add_only);
	assert_eq!(queued.text, "note");
}

#[test]
fn newline_keys_insert_a_line_break() {
	let (mut screen, mut submissions) = screen();
	type_text(&mut screen, "a");
	press(&mut screen, KeyCode::Char('j'), KeyModifiers::CONTROL);
	type_text(&mut screen, "b");
	press(&mut screen, KeyCode::Enter, KeyModifiers::ALT);
	assert_eq!(screen.composer.buffer(), "a\nb\n");
	assert!(submissions.try_recv().is_err());
}

#[test]
fn question_mark_on_an_empty_box_shows_help() {
	let (mut screen, _submissions) = screen();
	let effects = press(&mut screen, KeyCode::Char('?'), KeyModifiers::NONE);
	assert!(matches!(effects.as_slice(), [Effect::Help]));
	assert!(screen.composer.is_empty());
	type_text(&mut screen, "why?");
	assert_eq!(screen.composer.buffer(), "why?");
}

#[test]
fn gt_opens_the_reply_picker_only_at_line_start() {
	let (mut screen, _submissions) = screen();
	type_text(&mut screen, "a >");
	assert!(screen.menu.is_none());
	screen.composer.take();
	type_text(&mut screen, ">");
	assert!(screen.menu.is_some());
}

#[test]
fn at_sign_stays_literal_in_a_shell_draft() {
	let (mut screen, _submissions) = screen();
	type_text(&mut screen, "!ssh me@");
	assert!(screen.menu.is_none());
	assert_eq!(screen.composer.buffer(), "!ssh me@");
}

#[test]
fn tab_accepts_a_single_completion() {
	let (mut screen, _submissions) = screen();
	type_text(&mut screen, "/mcp li");
	press(&mut screen, KeyCode::Tab, KeyModifiers::NONE);
	assert_eq!(screen.composer.buffer().trim_end(), "/mcp list");
	assert!(screen.menu.is_none());
}

#[test]
fn esc_closes_an_open_menu_without_interrupting() {
	let (mut screen, _submissions) = screen();
	screen.busy = true;
	type_text(&mut screen, ">");
	assert!(screen.menu.is_some());
	assert!(press(&mut screen, KeyCode::Esc, KeyModifiers::NONE).is_empty());
	assert!(screen.menu.is_none());
	assert!(!screen.interrupted);
}

#[test]
fn ctrl_t_opens_the_job_list_only_while_jobs_run() {
	let (mut screen, _submissions) = screen();
	press(&mut screen, KeyCode::Char('t'), KeyModifiers::CONTROL);
	assert!(!screen.jobs_open);

	screen.background = vec![crate::session::chat::tui::render::BackgroundJob {
		kind: "job",
		label: "cargo test".to_string(),
		detail: None,
		started_at: std::time::SystemTime::now(),
	}];
	press(&mut screen, KeyCode::Char('t'), KeyModifiers::CONTROL);
	assert!(screen.jobs_open);
	press(&mut screen, KeyCode::Char('t'), KeyModifiers::CONTROL);
	assert!(!screen.jobs_open);
	assert!(screen.composer.is_empty());
}

#[test]
fn ctrl_s_opens_the_spend_list_only_once_something_was_spent() {
	let (mut screen, _submissions) = screen();
	press(&mut screen, KeyCode::Char('s'), KeyModifiers::CONTROL);
	assert!(!screen.spend_open);

	screen.spend.rows = vec![crate::session::chat::tui::render::UsageRow {
		kind: "main",
		name: "developer".to_string(),
		model: Some("opus".to_string()),
		cost: Some(0.5),
		input_tokens: 10,
		output_tokens: 5,
		cache_read_tokens: 0,
		cache_write_tokens: 0,
	}];
	press(&mut screen, KeyCode::Char('s'), KeyModifiers::CONTROL);
	assert!(screen.spend_open);
	press(&mut screen, KeyCode::Char('s'), KeyModifiers::CONTROL);
	assert!(!screen.spend_open);
	assert!(screen.composer.is_empty());
}

#[test]
fn a_leading_space_keeps_the_line_out_of_history() {
	let (mut screen, _submissions) = screen();
	type_text(&mut screen, " secret");
	let effects = press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);
	assert!(effects.is_empty());
	assert!(screen.composer.history().is_empty());
}

#[test]
fn right_arrow_at_the_end_accepts_the_history_hint() {
	let (mut screen, _submissions) = screen();
	screen.composer.push_history("hello world");
	type_text(&mut screen, "hello");
	press(&mut screen, KeyCode::Right, KeyModifiers::NONE);
	assert_eq!(screen.composer.buffer(), "hello world");
}

#[test]
fn a_paste_is_left_to_the_clipboard_effect() {
	let (mut screen, _submissions) = screen();
	let effects = handle(&mut screen, Event::Paste("text".to_string()));
	assert!(matches!(effects.as_slice(), [Effect::Clipboard(Some(text))] if text == "text"));
}

fn ask_question(screen: &mut Screen, label: &str, draft: &str) -> std::sync::mpsc::Receiver<Option<String>> {
	let (reply, answers) = std::sync::mpsc::channel();
	screen.question = Some(Question {
		label: label.to_string(),
		reply,
		draft: draft.to_string(),
		draft_attachments: Vec::new(),
	});
	answers
}

fn suggestion(value: &str, start: usize, end: usize) -> Suggestion {
	Suggestion {
		value: value.to_string(),
		display: None,
		description: None,
		start,
		end,
		append_whitespace: false,
		prose: false,
	}
}

#[test]
fn a_question_edits_like_a_line_and_answers_on_enter() {
	let (mut screen, mut submissions) = screen();
	let answers = ask_question(&mut screen, "How many?", "draft");

	type_text(&mut screen, "hello world");
	press(&mut screen, KeyCode::Home, KeyModifiers::NONE);
	// Ctrl+D dismisses only an empty answer box; with text it is just another key.
	press(&mut screen, KeyCode::Char('d'), KeyModifiers::CONTROL);
	assert_eq!(screen.composer.buffer(), "hello world");
	press(&mut screen, KeyCode::Delete, KeyModifiers::NONE);
	assert_eq!(screen.composer.buffer(), "ello world");
	press(&mut screen, KeyCode::End, KeyModifiers::NONE);
	press(&mut screen, KeyCode::Backspace, KeyModifiers::NONE);
	press(&mut screen, KeyCode::Left, KeyModifiers::NONE);
	press(&mut screen, KeyCode::Right, KeyModifiers::NONE);
	press(&mut screen, KeyCode::Char('a'), KeyModifiers::CONTROL);
	press(&mut screen, KeyCode::Char('e'), KeyModifiers::CONTROL);
	press(&mut screen, KeyCode::Char('u'), KeyModifiers::CONTROL);
	assert_eq!(screen.composer.buffer(), "");
	press(&mut screen, KeyCode::Char('k'), KeyModifiers::CONTROL);
	press(&mut screen, KeyCode::Char('w'), KeyModifiers::CONTROL);
	// No completion menu and no history inside an answer.
	press(&mut screen, KeyCode::Tab, KeyModifiers::NONE);
	press(&mut screen, KeyCode::Up, KeyModifiers::NONE);
	press(&mut screen, KeyCode::Enter, KeyModifiers::SHIFT);
	assert!(screen.menu.is_none());
	assert!(screen.question.is_some());
	type_text(&mut screen, "42");
	press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);

	assert_eq!(answers.recv().expect("an answer"), Some("42".to_string()));
	assert!(screen.question.is_none());
	assert_eq!(screen.composer.buffer(), "draft");
	assert!(submissions.try_recv().is_err());
}

#[test]
fn a_question_is_dismissed_by_esc_ctrl_c_and_ctrl_d_on_an_empty_box() {
	for (code, modifiers) in [
		(KeyCode::Esc, KeyModifiers::NONE),
		(KeyCode::Char('c'), KeyModifiers::CONTROL),
		(KeyCode::Char('d'), KeyModifiers::CONTROL),
	] {
		let (mut screen, mut submissions) = screen();
		let answers = ask_question(&mut screen, "How many?", "draft");
		press(&mut screen, code, modifiers);
		assert_eq!(answers.recv().expect("a dismissal"), None, "{code:?}");
		assert!(screen.question.is_none());
		assert_eq!(screen.composer.buffer(), "draft");
		assert!(submissions.try_recv().is_err());
	}
}

#[test]
fn reverse_search_walks_history_and_esc_restores_the_draft() {
	let (mut screen, _submissions) = screen();
	screen.composer.push_history("cargo test");
	screen.composer.push_history("cargo build");
	type_text(&mut screen, "car");
	press(&mut screen, KeyCode::BackTab, KeyModifiers::NONE);
	assert!(screen.composer.search().is_some());
	type_text(&mut screen, "go");
	assert_eq!(screen.composer.search_match(), Some("cargo build"));
	press(&mut screen, KeyCode::Char('r'), KeyModifiers::CONTROL);
	assert_eq!(screen.composer.search_match(), Some("cargo test"));
	press(&mut screen, KeyCode::Backspace, KeyModifiers::NONE);
	assert_eq!(screen.composer.search().map(|search| search.term.as_str()), Some("g"));
	press(&mut screen, KeyCode::Esc, KeyModifiers::NONE);
	assert!(screen.composer.search().is_none());
	assert_eq!(screen.composer.buffer(), "car");
}

#[test]
fn search_enter_sends_the_match_and_ctrl_c_or_ctrl_g_abandons_it() {
	let (mut screen, mut submissions) = screen();
	screen.composer.push_history("deploy");
	type_text(&mut screen, "dep");
	press(&mut screen, KeyCode::Char('r'), KeyModifiers::CONTROL);
	type_text(&mut screen, "loy");
	press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);
	assert_eq!(sent_line(&mut submissions).text, "deploy");
	assert!(screen.composer.search().is_none());

	for code in ['c', 'g'] {
		// The outer `screen` binding shadows the helper, so call it by path.
		let (mut screen, mut submissions) = self::screen();
		screen.composer.push_history("deploy");
		type_text(&mut screen, "dep");
		press(&mut screen, KeyCode::Char('r'), KeyModifiers::CONTROL);
		type_text(&mut screen, "loy");
		let effects = press(&mut screen, KeyCode::Char(code), KeyModifiers::CONTROL);
		assert!(effects.is_empty(), "ctrl+{code}");
		assert!(screen.composer.search().is_none());
		assert_eq!(screen.composer.buffer(), "dep");
		assert!(submissions.try_recv().is_err());
	}
}

#[test]
fn a_key_search_does_not_know_leaves_the_match_ready_to_edit() {
	let (mut screen, mut submissions) = screen();
	screen.composer.push_history("deploy");
	type_text(&mut screen, "dep");
	press(&mut screen, KeyCode::Char('r'), KeyModifiers::CONTROL);
	type_text(&mut screen, "loy");
	press(&mut screen, KeyCode::Right, KeyModifiers::NONE);
	assert!(screen.composer.search().is_none());
	assert_eq!(screen.composer.buffer(), "deploy");
	assert!(submissions.try_recv().is_err());
}

#[test]
fn an_open_menu_takes_navigation_keys_and_accepts_on_enter() {
	let (mut screen, _submissions) = screen();
	screen.composer.set("al");
	let items = vec![suggestion("alpha", 0, 2), suggestion("album", 0, 2)];
	screen.menu = Some(Menu { items, selected: 0 });
	let selected = |screen: &Screen| screen.menu.as_ref().map(|menu| menu.selected);

	press(&mut screen, KeyCode::Tab, KeyModifiers::NONE);
	assert_eq!(selected(&screen), Some(1));
	press(&mut screen, KeyCode::Down, KeyModifiers::NONE);
	assert_eq!(selected(&screen), Some(0));
	press(&mut screen, KeyCode::BackTab, KeyModifiers::NONE);
	assert_eq!(selected(&screen), Some(1));
	press(&mut screen, KeyCode::Up, KeyModifiers::NONE);
	assert_eq!(selected(&screen), Some(0));
	press(&mut screen, KeyCode::Char('n'), KeyModifiers::CONTROL);
	assert_eq!(selected(&screen), Some(1));
	press(&mut screen, KeyCode::Char('p'), KeyModifiers::CONTROL);
	assert_eq!(selected(&screen), Some(0));

	press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);
	assert!(screen.menu.is_none());
	assert_eq!(screen.composer.buffer(), "alpha");
}

#[test]
fn an_open_menu_closes_on_cursor_keys_but_keeps_typing() {
	let (mut screen, _submissions) = screen();
	let items = vec![suggestion("alpha", 0, 0)];
	screen.menu = Some(Menu { items, selected: 0 });
	// A key the menu does not take edits the text and refilters the menu.
	press(&mut screen, KeyCode::Char('x'), KeyModifiers::NONE);
	assert_eq!(screen.composer.buffer(), "x");
	assert!(screen.menu.is_some());

	press(&mut screen, KeyCode::Left, KeyModifiers::NONE);
	assert!(screen.menu.is_none());

	let items = vec![suggestion("alpha", 0, 0)];
	screen.menu = Some(Menu { items, selected: 0 });
	press(&mut screen, KeyCode::Home, KeyModifiers::NONE);
	assert!(screen.menu.is_none());
}

#[test]
fn enter_with_an_empty_menu_sends_the_line() {
	let (mut screen, mut submissions) = screen();
	screen.menu = Some(Menu {
		items: Vec::new(),
		selected: 0,
	});
	type_text(&mut screen, "hello");
	press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);
	assert_eq!(sent_line(&mut submissions).text, "hello");
}

#[test]
fn editing_keys_move_and_cut_like_a_shell() {
	let (mut screen, _submissions) = screen();
	type_text(&mut screen, "hello world");
	press(&mut screen, KeyCode::Left, KeyModifiers::CONTROL);
	press(&mut screen, KeyCode::Right, KeyModifiers::ALT);
	press(&mut screen, KeyCode::Char('b'), KeyModifiers::ALT);
	press(&mut screen, KeyCode::Char('f'), KeyModifiers::ALT);
	// Shift turns the word motions back into ordinary keys.
	press(&mut screen, KeyCode::Char('b'), KeyModifiers::ALT | KeyModifiers::SHIFT);
	press(&mut screen, KeyCode::Left, KeyModifiers::NONE);
	press(&mut screen, KeyCode::Char('b'), KeyModifiers::CONTROL);
	press(&mut screen, KeyCode::Right, KeyModifiers::NONE);
	press(&mut screen, KeyCode::Char('f'), KeyModifiers::CONTROL);
	press(&mut screen, KeyCode::Home, KeyModifiers::NONE);
	press(&mut screen, KeyCode::End, KeyModifiers::NONE);
	press(&mut screen, KeyCode::Char('a'), KeyModifiers::CONTROL);
	// No hint to accept away from the end of the box: Ctrl+E just goes to the end.
	press(&mut screen, KeyCode::Char('e'), KeyModifiers::CONTROL);
	assert_eq!(screen.composer.cursor(), 11);

	press(&mut screen, KeyCode::Backspace, KeyModifiers::ALT);
	assert_eq!(screen.composer.buffer(), "hello ");
	press(&mut screen, KeyCode::Backspace, KeyModifiers::NONE);
	assert_eq!(screen.composer.buffer(), "hello");
	press(
		&mut screen,
		KeyCode::Char('h'),
		KeyModifiers::CONTROL | KeyModifiers::ALT,
	);
	assert_eq!(screen.composer.buffer(), "");
	// Nothing left to delete or cut at the start of an empty box.
	press(&mut screen, KeyCode::Char('h'), KeyModifiers::CONTROL);
	press(&mut screen, KeyCode::Delete, KeyModifiers::NONE);
	press(&mut screen, KeyCode::Char('d'), KeyModifiers::ALT);
	press(&mut screen, KeyCode::Char('u'), KeyModifiers::CONTROL);
	press(&mut screen, KeyCode::Char('k'), KeyModifiers::CONTROL);
	assert_eq!(screen.composer.buffer(), "");

	// The last cut is still on the kill ring.
	press(&mut screen, KeyCode::Char('y'), KeyModifiers::CONTROL);
	assert_eq!(screen.composer.buffer(), "hello");
}

#[test]
fn up_and_down_browse_history_and_restore_the_draft() {
	let (mut screen, _submissions) = screen();
	screen.composer.push_history("one");
	screen.composer.push_history("two");
	type_text(&mut screen, "x");
	press(&mut screen, KeyCode::Up, KeyModifiers::NONE);
	assert_eq!(screen.composer.buffer(), "two");
	press(&mut screen, KeyCode::Down, KeyModifiers::NONE);
	assert_eq!(screen.composer.buffer(), "x");
}

#[test]
fn a_question_mark_after_whitespace_is_help_too() {
	let (mut screen, mut submissions) = screen();
	type_text(&mut screen, " ?");
	let effects = press(&mut screen, KeyCode::Enter, KeyModifiers::NONE);
	assert!(matches!(effects.as_slice(), [Effect::Help]));
	assert!(screen.composer.is_empty());
	assert!(!screen.busy);
	assert!(submissions.try_recv().is_err());
}

#[test]
fn a_resize_and_a_focus_change_leave_the_text_alone() {
	let (mut screen, _submissions) = screen();
	type_text(&mut screen, "hello");
	handle(&mut screen, Event::Resize(40, 20));
	handle(&mut screen, Event::FocusGained);
	assert_eq!(screen.composer.buffer(), "hello");
}

#[test]
fn key_releases_are_ignored() {
	let (mut screen, _submissions) = screen();
	let mut release = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE);
	release.kind = KeyEventKind::Release;
	handle(&mut screen, Event::Key(release));
	assert!(screen.composer.is_empty());
}
