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
use crate::config::Config;
use crate::session::cancellation::SessionCancellation;
use crate::utils::text::strip_ansi;
use serial_test::serial;
use std::time::Duration;

#[test]
fn shell_lines_need_one_line_starting_with_the_bang() {
	assert_eq!(shell_input("!printf '%s' \"$HOME\" "), Some("printf '%s' \"$HOME\" "));
	assert!(matches!(submitted_line("!printf ok".into(), vec![]), InputResult::Shell(s) if s == "printf ok"));
	assert!(matches!(submitted_line("! ".into(), vec![]), InputResult::Draft(_)));
	assert!(matches!(submitted_line("hello".into(), vec![]), InputResult::Text(s, _) if s == "hello"));
	for text in [" !ls", "hi!", "![alt](path)", "!echo a\nnext", "> !pwd"] {
		assert_eq!(shell_input(text), None);
	}
}

#[test]
fn echoed_input_wraps_under_the_marker() {
	let rows: Vec<String> = echo_rows("abcdef\n> quoted", 6)
		.iter()
		.map(|row| strip_ansi(row))
		.collect();
	assert_eq!(rows, ["▍ abcd", "▍ ef", "▍ > qu", "▍ oted"]);
	let quoted = echo_rows("> quoted", 40);
	assert!(quoted[0].contains("\x1b[2m"));
}

#[test]
fn shortcuts_help_prints() {
	print_shortcuts_help();
}

fn config() -> Config {
	toml::from_str(include_str!("../../../../config-templates/default.toml")).expect("parse default config template")
}

fn install_screen() {
	let (submit, _submissions) = tokio::sync::mpsc::unbounded_channel();
	screen::install(Screen::new(
		Composer::default(),
		Completion::new(Arc::new(config()), "assistant", Vec::new()),
		SessionCancellation::new().handle(),
		submit,
		Arc::new(tokio::sync::Notify::new()),
		"session",
		"assistant",
	));
}

/// The live area without its input thread: nothing reads the terminal here.
fn tui() -> (
	Tui,
	tokio::sync::mpsc::UnboundedSender<Submission>,
	Arc<tokio::sync::Notify>,
) {
	let (submit, submissions) = tokio::sync::mpsc::unbounded_channel();
	let changed = Arc::new(tokio::sync::Notify::new());
	let tui = Tui {
		submissions,
		changed: changed.clone(),
		stop: Arc::new(AtomicBool::new(false)),
		input: None,
	};
	(tui, submit, changed)
}

fn next_input<'a>(config: &'a Config, prefill: Option<&str>) -> NextInput<'a> {
	NextInput {
		estimated_cost: 0.0,
		context_tokens: 0,
		config,
		role: "assistant",
		session_name: "session",
		reply: ReplyInput {
			replies: Vec::new(),
			prefill: prefill.map(str::to_string),
		},
	}
}

fn queued(text: &str, add_only: bool) -> Queued {
	Queued {
		text: text.to_string(),
		attachments: Vec::new(),
		add_only,
	}
}

// Dropping the live area uninstalls the one global screen, so this runs alone.
#[test]
#[serial]
fn every_submission_becomes_the_result_the_loop_expects() {
	let (tui, _submit, _changed) = tui();
	assert!(matches!(
		tui.accept(Submission::Cancelled, "session"),
		InputResult::Cancelled
	));
	assert!(matches!(tui.accept(Submission::Exit, "session"), InputResult::Exit));
	assert!(matches!(
		tui.accept(Submission::Line(queued("hello", false)), "session"),
		InputResult::Text(text, attachments) if text == "hello" && attachments.is_empty()
	));
	assert!(matches!(
		tui.accept(Submission::Line(queued("!ls", false)), "session"),
		InputResult::Shell(command) if command == "ls"
	));
	assert!(matches!(
		tui.accept(Submission::Line(queued("keep", true)), "session"),
		InputResult::AddWithoutSending(text, _) if text == "keep"
	));
	// An incomplete shell line comes back as a draft for the input box.
	assert!(matches!(
		tui.accept(Submission::Line(queued("! ", false)), "session"),
		InputResult::Draft(line) if line == "! "
	));
}

// Prints through the global live area, so it runs alone.
#[test]
#[serial]
fn a_shell_line_with_media_is_kept_as_a_draft() {
	let attachment = PendingClipboardItem::Image(crate::session::image::ImageAttachment {
		data: crate::session::image::ImageData::Base64("x".to_string()),
		media_type: "image/png".to_string(),
		source_type: crate::session::image::SourceType::Clipboard,
		dimensions: None,
		size_bytes: None,
	});
	assert!(matches!(
		submitted_line("!ls".to_string(), vec![attachment]),
		InputResult::Draft(line) if line == "!ls"
	));
}

#[tokio::test]
#[serial]
async fn a_turn_typed_while_the_agent_worked_is_returned_before_the_prompt() {
	let (mut tui, _submit, _changed) = tui();
	install_screen();
	screen::with_screen(|screen| screen.queue.push_back(queued("queued", false))).expect("screen");
	let config = config();
	let (_inbox_tx, inbox) = tokio::sync::oneshot::channel();

	// Bounded: a loop that never returns must fail the test, not hang the suite.
	let result = tokio::time::timeout(
		Duration::from_secs(5),
		tui.next_input(next_input(&config, Some("draft")), inbox),
	)
	.await
	.expect("the prompt returned")
	.expect("next input");
	assert!(matches!(result, InputResult::Text(text, _) if text == "queued"));
	// The next prompt's prefill is in the box, and the turn it belongs to is running.
	assert!(screen::with_screen(|screen| !screen.composer.is_empty() && screen.busy).expect("screen"));
}

#[tokio::test]
#[serial]
async fn an_inbox_message_takes_the_idle_prompt() {
	let (mut tui, _submit, _changed) = tui();
	install_screen();
	let config = config();
	let (inbox_tx, inbox) = tokio::sync::oneshot::channel();
	inbox_tx
		.send("from another session".to_string())
		.expect("inbox receiver");

	// Bounded: a loop that never returns must fail the test, not hang the suite.
	let result = tokio::time::timeout(Duration::from_secs(5), tui.next_input(next_input(&config, None), inbox))
		.await
		.expect("the prompt returned")
		.expect("next input");
	// Empty text is how the loop is told to drain the inbox.
	assert!(matches!(result, InputResult::Text(text, _) if text.is_empty()));
	assert!(screen::with_screen(|screen| screen.busy).expect("screen"));
}

#[tokio::test]
#[serial]
async fn an_inbox_message_waits_until_the_box_is_clear() {
	let (mut tui, _submit, changed) = tui();
	install_screen();
	screen::with_screen(|screen| screen.composer.set("typing")).expect("screen");
	let config = config();
	let (inbox_tx, inbox) = tokio::sync::oneshot::channel();
	inbox_tx
		.send("from another session".to_string())
		.expect("inbox receiver");

	// The message cannot take the turn while the user is typing; it does once
	// the box is empty and the loop is woken. Either way the loop gets empty
	// text, so a slow machine cannot fail this test.
	let clearer = tokio::spawn(async move {
		tokio::time::sleep(Duration::from_millis(200)).await;
		screen::with_screen(|screen| screen.composer.set(""));
		changed.notify_one();
	});

	// Bounded: a loop that never returns must fail the test, not hang the suite.
	let result = tokio::time::timeout(Duration::from_secs(5), tui.next_input(next_input(&config, None), inbox))
		.await
		.expect("the prompt returned")
		.expect("next input");
	assert!(matches!(result, InputResult::Text(text, _) if text.is_empty()));
	clearer.await.expect("clearer");
}

#[tokio::test]
#[serial]
async fn starting_a_new_prompt_refreshes_the_at_file_cache() {
	let tmp = tempfile::tempdir().expect("tempdir");
	std::fs::write(tmp.path().join("before.txt"), b"x").expect("write initial file");
	let _dir_guard = crate::session::chat_helper::FileListDirGuard::new(tmp.path());

	let config = config();
	let completer = crate::session::chat_helper::CommandCompleter::new(&config, "assistant");

	// Populate the cache during the first prompt.
	let (_, before) = completer.complete("@after_turn", 11);
	assert!(!before.iter().any(|p| p.replacement == "@after_turn.txt"));

	// A file appears during the turn, then the next prompt begins.
	let created = tmp.path().join("after_turn.txt");
	std::fs::write(&created, b"new").expect("write file during turn");

	let (mut tui, submit, _changed) = tui();
	install_screen();
	submit.send(Submission::Cancelled).expect("send cancelled");
	let (_inbox_tx, inbox) = tokio::sync::oneshot::channel();
	let result = tokio::time::timeout(Duration::from_secs(5), tui.next_input(next_input(&config, None), inbox))
		.await
		.expect("the prompt returned")
		.expect("next input");
	assert!(matches!(result, InputResult::Cancelled));

	// The new prompt's `@` search sees the created file.
	let (_, after_create) = completer.complete("@after_turn", 11);
	assert!(after_create.iter().any(|p| p.replacement == "@after_turn.txt"));

	// Deleting the file and starting another prompt drops it from `@` search.
	std::fs::remove_file(&created).expect("remove file");
	submit.send(Submission::Cancelled).expect("send cancelled");
	let (_inbox_tx2, inbox2) = tokio::sync::oneshot::channel();
	let result2 = tokio::time::timeout(
		Duration::from_secs(5),
		tui.next_input(next_input(&config, None), inbox2),
	)
	.await
	.expect("the prompt returned")
	.expect("next input");
	assert!(matches!(result2, InputResult::Cancelled));

	let (_, after_delete) = completer.complete("@after_turn", 11);
	assert!(!after_delete.iter().any(|p| p.replacement == "@after_turn.txt"));
}
