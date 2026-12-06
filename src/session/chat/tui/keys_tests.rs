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
use crate::session::chat::tui::completion::Completion;
use crate::session::chat::tui::composer::Composer;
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

#[test]
fn key_releases_are_ignored() {
	let (mut screen, _submissions) = screen();
	let mut release = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE);
	release.kind = KeyEventKind::Release;
	handle(&mut screen, Event::Key(release));
	assert!(screen.composer.is_empty());
}
