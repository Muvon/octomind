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

//! Completion, hints and colours: the same behaviour the reedline adapter had.

use super::*;

fn completion_with(replies: Vec<Reply>) -> Completion {
	let config: Config = toml::from_str(include_str!("../../../../config-templates/default.toml"))
		.expect("parse default config template");
	Completion::new(Arc::new(config), "assistant", replies)
}

fn completion() -> Completion {
	completion_with(Vec::new())
}

fn text(painted: &[(Paint, String)]) -> String {
	painted.iter().map(|(_, s)| s.as_str()).collect()
}

/// Paint of the stretch whose text is exactly `text`.
fn paint_of(painted: &[(Paint, String)], text: &str) -> Paint {
	painted
		.iter()
		.find(|(_, segment)| segment == text)
		.unwrap_or_else(|| panic!("no segment {text:?} in {painted:?}"))
		.0
}

#[test]
fn command_arguments_complete_after_the_command() {
	let suggestions = completion().suggestions("/mcp li", 7);
	assert_eq!(suggestions.len(), 1);
	assert_eq!(suggestions[0].value, "list");
	assert_eq!((suggestions[0].start, suggestions[0].end), (5, 7));
}

#[test]
fn cli_shell_completion_operates_on_plain_words_only() {
	let completion = completion();
	for line in ["!cat $(pwd)", "!cat `pwd`", "!cat *"] {
		assert!(completion.suggestions(line, line.len()).is_empty());
	}
	let line = "!prin";
	let suggestions = completion.suggestions(line, line.len());
	// zsh is optional. Only macOS guarantees it; Windows and minimal Linux hosts need not have it.
	if std::path::Path::new("/bin/zsh").is_file() {
		let print = suggestions.iter().find(|s| s.value == "print").expect("zsh builtin");
		assert_eq!((print.start, print.end), (1, line.len()));
	} else {
		assert!(suggestions.is_empty());
	}
}

#[test]
fn cli_shell_status_and_tab_agree_without_changing_the_draft() {
	let completion = completion();
	completion
		.shell
		.commands
		.set(vec!["git".into(), "git-shell".into()])
		.unwrap();
	for (line, choices) in [("!", SHELL_STARTERS), ("!gi", &["git", "git-shell"][..])] {
		let status = completion.shell.status(line, line.len(), 80);
		assert!(status.starts_with("Shell · Tab: complete"));
		let rows = completion.suggestions(line, line.len());
		assert_eq!(rows.len(), choices.len());
		for (row, choice) in rows.iter().zip(choices) {
			assert!(status.contains(choice));
			assert_eq!(&row.value, choice);
			assert_eq!((row.start, row.end), (1, line.len()));
		}
	}
	assert!(completion.shell.status("!gi", 3, 80).contains("Enter: run"));
	for line in ["", "really!", "![image](path)", "!git\nnotes"] {
		assert!(completion.shell.status(line, line.len(), 80).is_empty());
	}
}

#[test]
fn highlighting_paints_commands_only() {
	let completion = completion();
	let plain = completion.highlight("just some text");
	assert_eq!(plain, [(Paint::Plain, "just some text".to_string())]);

	let styled = completion.highlight("/help me please");
	assert!(styled.len() >= 2);
	assert_eq!(text(&styled), "/help me please");
	assert_eq!(paint_of(&styled, "/help"), Paint::Green);

	let shell = completion.highlight("!ls -la");
	assert_eq!(text(&shell), "!ls -la");
	assert_eq!(paint_of(&shell, "!"), Paint::BoldGreen);
}

#[test]
fn highlighting_checks_the_first_argument() {
	let completion = completion();

	// A valid scope is green, an invalid one red; the text is preserved verbatim
	let valid = completion.highlight("/copy last");
	assert_eq!(text(&valid), "/copy last");
	assert_eq!(paint_of(&valid, "last"), Paint::Green);

	let invalid = completion.highlight("/copy bogus");
	assert_eq!(paint_of(&invalid, "bogus"), Paint::Red);

	// Everything after the first argument stays plain
	let with_rest = completion.highlight("/status agents abc");
	assert_eq!(text(&with_rest), "/status agents abc");
	assert_eq!(paint_of(&with_rest, "agents"), Paint::Green);
	assert_eq!(paint_of(&with_rest, " abc"), Paint::Plain);

	// Commands with free-form arguments are never validated
	let free_form = completion.highlight("/run whatever");
	assert_eq!(paint_of(&free_form, " whatever"), Paint::Plain);

	// A partial command name is not a known command — nothing is validated
	let partial = completion.highlight("/co last");
	assert_eq!(text(&partial), "/co last");
	assert_eq!(paint_of(&partial, " last"), Paint::Plain);

	// schedule bogus is not valid and should be in red
	let schedule_bogus = completion.highlight("/schedule bogus");
	assert_eq!(paint_of(&schedule_bogus, "bogus"), Paint::Red);

	// schedule with the first input having an equal sign is valid and should be green
	let schedule_when = completion.highlight("/schedule when=\"in 5m\" message=hi");
	assert_eq!(text(&schedule_when), "/schedule when=\"in 5m\" message=hi");
	assert_eq!(paint_of(&schedule_when, "when=\"in"), Paint::Green);

	// schedule with a valid word from the list should be green
	let schedule_list = completion.highlight("/schedule list");
	assert_eq!(text(&schedule_list), "/schedule list");
	assert_eq!(paint_of(&schedule_list, "list"), Paint::Green);
}

#[test]
fn highlighting_dims_quoted_lines() {
	let painted = completion().highlight("> quoted\nmy answer\n>");
	assert_eq!(
		painted,
		[
			(Paint::Dim, "> quoted\n".to_string()),
			(Paint::Plain, "my answer\n".to_string()),
			(Paint::Dim, ">".to_string()),
		]
	);
}

#[test]
fn hints_complete_commands_and_history_but_not_quotes() {
	let completion = completion();
	let history = vec!["> old quote\nanswer".to_string(), "hello world".to_string()];
	assert!(!completion.hint("/he", &history).is_empty());
	assert!(completion.hint(">", &history).is_empty());
	assert!(completion.hint("", &history).is_empty());
	assert_eq!(completion.hint("hello", &history), " world");
}

/// Newest first, as `assistant_replies` returns them: sent 2½ and 15
/// minutes ago, far enough from the minute marks that the test's own clock
/// tick cannot change the label.
fn replies() -> Vec<Reply> {
	let now = crate::utils::time::now_secs();
	vec![
		Reply {
			text: "Tests pass.\n\nThe parser fix holds.".to_string(),
			timestamp: now - 150,
		},
		Reply {
			text: "Done — parser fixed.\n```rust\nfn parse() {}\n```\nTests pass.".to_string(),
			timestamp: now - 930,
		},
	]
}

#[test]
fn reply_argument_lists_replies_as_readable_rows() {
	let completion = completion_with(replies());

	let all = completion.suggestions("/reply ", 7);
	let values: Vec<&str> = all.iter().map(|s| s.value.as_str()).collect();
	assert_eq!(values, ["1", "2"]);
	// Each row reads as age, length and the reply's opening prose; heading
	// marks, fences and blank lines drop out of the preview
	let rows: Vec<&str> = all.iter().map(|s| s.display.as_deref().expect("row text")).collect();
	assert_eq!(
		rows,
		[
			"2m ago     3 lines  Tests pass. The parser fix holds.",
			"15m ago    5 lines  Done — parser fixed. fn parse() {} Tests pass.",
		]
	);
	assert!(all[0].prose);
	assert_eq!((all[0].start, all[0].end), (7, 7));

	// Words select by content, a number by its prefix
	let by_word = completion.suggestions("/reply FIXED", 12);
	assert_eq!(by_word.len(), 1);
	assert_eq!(by_word[0].value, "2");
	assert_eq!((by_word[0].start, by_word[0].end), (7, 12));

	let by_number = completion.suggestions("/reply 2", 8);
	assert_eq!(by_number.len(), 1);
	assert_eq!(by_number[0].value, "2");
}

#[test]
fn quote_picker_lists_distinct_lines_newest_first() {
	let completion = completion_with(replies());

	// `>` on a later line of the buffer: the span covers only that line
	let buffer = "first line\n>";
	let lines = completion.suggestions(buffer, buffer.len());
	let values: Vec<&str> = lines.iter().map(|s| s.value.as_str()).collect();
	// Blank lines and lone fences are skipped; the repeated line appears once
	assert_eq!(
		values,
		[
			"> Tests pass.\n",
			"> The parser fix holds.\n",
			"> Done — parser fixed.\n",
			"> fn parse() {}\n",
		]
	);
	assert_eq!(lines[0].display.as_deref(), Some("2m ago    Tests pass."));
	assert_eq!(lines[2].display.as_deref(), Some("15m ago   Done — parser fixed."));
	assert_eq!((lines[0].start, lines[0].end), (11, buffer.len()));

	// Every typed word must appear in the line, in any case and order
	let filtered = completion.suggestions("> FIX parser", 12);
	let values: Vec<&str> = filtered.iter().map(|s| s.value.as_str()).collect();
	assert_eq!(values, ["> The parser fix holds.\n", "> Done — parser fixed.\n"]);
}

#[test]
fn quote_picker_needs_gt_at_line_start() {
	let completion = completion_with(replies());
	assert!(completion.suggestions("a > b", 5).is_empty());
	assert!(completion.suggestions("text\nx>", 7).is_empty());
}
