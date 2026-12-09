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

//! What the terminal gets for a plugin's answer: its `view` drawn as one frame,
//! with a colour per tone when colour is on and none when it is off, or, with
//! no view, its text in one frame named after the plugin.

use super::*;
use crate::plugins::protocol::{RowKind, Span, Tone, View, ViewRow, ViewStatus};
use serde_json::{json, Value};
use std::process::Command;

/// Selects the case the child renders.
const CASE_ENV: &str = "OCTOMIND_RENDER_CASE";

/// Full path of the child test, as libtest names it.
const CHILD: &str = "session::chat::session::commands::display::plugin_tests::render_child";

fn plugin_output(plugin: &str, command: &str, text: &str, data: Value) -> CommandOutput {
	CommandOutput::Plugin {
		plugin: plugin.to_string(),
		command: command.to_string(),
		text: text.to_string(),
		data,
		view: None,
	}
}

fn span(text: &str, tone: Tone) -> Span {
	Span {
		text: text.to_string(),
		tone,
	}
}

fn row(kind: RowKind, key: Option<&str>, spans: Vec<Span>) -> ViewRow {
	ViewRow {
		kind,
		key: key.map(str::to_string),
		spans,
	}
}

/// A view with every row kind and every tone, shaped like a list of lessons.
fn list_view() -> View {
	View {
		title: Some("/learning".to_string()),
		subtitle: Some("developer/project".to_string()),
		rows: vec![
			row(
				RowKind::Section,
				None,
				vec![
					span("#1 ", Tone::Plain),
					span("[high]", Tone::Highlight),
					span(" (global)", Tone::Accent),
					span(" (learning)", Tone::Plain),
				],
			),
			row(
				RowKind::Text,
				None,
				vec![span("Reuse the captured answer", Tone::Strong)],
			),
			row(
				RowKind::Text,
				None,
				vec![span("confidence: high | tags: display", Tone::Muted)],
			),
			row(RowKind::Blank, None, Vec::new()),
			row(RowKind::Pair, Some("cleared"), vec![span("3 lesson(s)", Tone::Good)]),
			row(
				RowKind::Pair,
				Some("warnings"),
				vec![span("1 file(s) could not be removed", Tone::Warn)],
			),
			row(RowKind::Line, None, vec![span("/learning show <n>", Tone::Muted)]),
		],
		status: ViewStatus::Ok,
		summary: Some("1 lesson(s)".to_string()),
	}
}

fn view_output(plugin: &str, view: View) -> CommandOutput {
	CommandOutput::Plugin {
		plugin: plugin.to_string(),
		command: "/learning".to_string(),
		text: "the view drawn plain, for clients that draw no view".to_string(),
		data: json!({"subcommand": "list"}),
		view: Some(view),
	}
}

fn case_output(case: &str) -> CommandOutput {
	match case {
		"view" => view_output("besydr", list_view()),
		"view-other-plugin" => view_output("acme", list_view()),
		"view-error" => view_output(
			"besydr",
			View {
				status: ViewStatus::Error,
				summary: Some("no such lesson".to_string()),
				..View::default()
			},
		),
		"text-only" => plugin_output("besydr", "/learning", "one lesson", json!({"text": "one lesson"})),
		"with-data" => plugin_output(
			"acme",
			"/learning",
			"acme: 1 lesson\nrun /learning show 1",
			json!({"total": 1}),
		),
		_ => panic!("unknown render case: {case}"),
	}
}

/// The child side of `render`: prints one case and exits, so colours are forced
/// per process instead of toggled in the shared test process (`colored` decides
/// once per process). Markers keep libtest's own output out of the frame.
#[test]
fn render_child() {
	let Ok(case) = std::env::var(CASE_ENV) else {
		return;
	};
	crate::println!("@@begin@@");
	match case.as_str() {
		"other-variant" => display_plugin(&CommandOutput::Help { commands: Vec::new() }),
		other => display_plugin(&case_output(other)),
	}
	crate::println!("@@end@@");
}

fn render(case: &str, color: bool) -> String {
	let mut command = Command::new(std::env::current_exe().expect("test binary path"));
	command
		.args(["--exact", CHILD, "--nocapture", "--test-threads", "1"])
		.env(CASE_ENV, case)
		.env("CLICOLOR_FORCE", if color { "1" } else { "0" })
		.env("TERM", "xterm-256color");
	if color {
		// A stale `NO_COLOR` from the caller's shell would silence the frame.
		command.env_remove("NO_COLOR");
	} else {
		command.env("NO_COLOR", "1");
	}
	let out = command.output().expect("spawn the test binary");
	assert!(
		out.status.success(),
		"child failed for {case}: {}",
		String::from_utf8_lossy(&out.stderr)
	);
	let stdout = String::from_utf8(out.stdout).expect("utf-8 output");
	let (_, rest) = stdout
		.split_once("@@begin@@\n")
		.unwrap_or_else(|| panic!("child rendered nothing for {case}: {stdout:?}"));
	let (frame, _) = rest
		.split_once("@@end@@")
		.unwrap_or_else(|| panic!("child did not close the frame for {case}: {rest:?}"));
	frame.to_string()
}

/// The frame as a reader sees it: SGR sequences dropped, so glyph and text
/// checks do not depend on where the renderer places a reset.
fn visible(frame: &str) -> String {
	let mut out = String::with_capacity(frame.len());
	let mut chars = frame.chars();
	while let Some(ch) = chars.next() {
		if ch == '\x1b' {
			for next in chars.by_ref() {
				if next == 'm' {
					break;
				}
			}
		} else {
			out.push(ch);
		}
	}
	out
}

#[test]
fn a_view_is_one_frame_with_a_colour_per_tone() {
	let frame = render("view", true);
	let plain = visible(&frame);
	assert_eq!(plain.matches('╭').count(), 1, "{plain}");
	assert_eq!(plain.matches('╰').count(), 1, "{plain}");
	assert!(
		!plain.contains("the view drawn plain"),
		"the text is not shown beside the view: {plain}"
	);
	assert!(plain.contains("╭ /learning · developer/project"), "{plain}");
	assert!(plain.contains("│ #1 [high] (global) (learning)"), "{plain}");
	assert!(plain.contains("│   Reuse the captured answer"), "{plain}");
	assert!(plain.contains("│   cleared   3 lesson(s)"), "{plain}");
	assert!(
		plain.contains("│   warnings  1 file(s) could not be removed"),
		"{plain}"
	);
	assert!(plain.contains("│ /learning show <n>"), "{plain}");
	assert!(plain.contains("╰ ✓ /learning · 1 lesson(s)"), "{plain}");

	// Title cyan, separator dim, subtitle bright white.
	assert!(
		frame.contains("\x1b[96m╭\x1b[0m \x1b[96m/learning\x1b[0m \x1b[90m·\x1b[0m \x1b[97mdeveloper/project\x1b[0m"),
		"{frame:?}"
	);
	// Each tone keeps its own colour, inside the cyan section heading too.
	assert!(frame.contains("\x1b[93m[high]\x1b[0m"), "{frame:?}");
	assert!(frame.contains("\x1b[96m (global)\x1b[0m"), "{frame:?}");
	assert!(frame.contains("\x1b[97mReuse the captured answer\x1b[0m"), "{frame:?}");
	assert!(
		frame.contains("\x1b[2mconfidence: high | tags: display\x1b[0m"),
		"{frame:?}"
	);
	assert!(frame.contains("\x1b[92m3 lesson(s)\x1b[0m"), "{frame:?}");
	assert!(
		frame.contains("\x1b[33m1 file(s) could not be removed\x1b[0m"),
		"{frame:?}"
	);
	// Close line: cyan corner, green tick, cyan title, dim separator.
	assert!(
		frame.contains("\x1b[96m╰\x1b[0m \x1b[92m✓\x1b[0m \x1b[96m/learning\x1b[0m \x1b[90m·\x1b[0m 1 lesson(s)"),
		"{frame:?}"
	);
}

#[test]
fn a_view_without_colour_is_plain() {
	let frame = render("view", false);
	assert!(!frame.contains('\x1b'), "colour was suppressed but escaped: {frame:?}");
	assert!(frame.contains("│ #1 [high] (global) (learning)"), "{frame}");
	assert!(frame.contains("│\n"), "the blank row is a bare rail: {frame:?}");
}

/// A view is drawn whichever plugin sent it.
#[test]
fn a_view_of_any_plugin_is_drawn() {
	let frame = render("view-other-plugin", false);
	assert!(frame.contains("╭ /learning · developer/project"), "{frame}");
	assert!(!frame.contains("acme"), "{frame}");
}

/// With no title the command as typed names the block, and an error closes red.
#[test]
fn a_failed_view_closes_red_under_the_command() {
	let frame = render("view-error", true);
	let plain = visible(&frame);
	assert!(plain.contains("╭ /learning\n"), "{plain:?}");
	assert!(plain.contains("╰ ✗ /learning · no such lesson"), "{plain}");
	assert!(
		frame.contains("\x1b[91m✗\x1b[0m \x1b[91m/learning\x1b[0m \x1b[90m·\x1b[0m \x1b[97mno such lesson\x1b[0m"),
		"{frame:?}"
	);
}

/// An answer with no view shows its text once, in a frame that names the plugin.
#[test]
fn text_only_answer_is_the_plugin_text_in_one_frame() {
	let plain = visible(&render("text-only", true));
	assert_eq!(plain.matches('╭').count(), 1, "{plain}");
	assert_eq!(plain.matches('╰').count(), 1, "{plain}");
	assert!(plain.contains("╭ /learning · besydr"), "{plain}");
	assert!(plain.contains("│ one lesson"), "{plain}");
}

/// Only a plugin's answer is drawn: any other output is left to its own
/// renderer.
#[test]
fn another_output_is_not_drawn_as_a_plugin_answer() {
	assert_eq!(render("other-variant", false), "");
}

/// The payload in `data` is for clients that draw it themselves: the terminal
/// shows `text` whichever plugin sent it.
#[test]
fn data_is_not_laid_out_without_a_view() {
	let frame = render("with-data", false);
	assert!(frame.contains("╭ /learning · acme"), "{frame}");
	assert!(frame.contains("│ acme: 1 lesson"), "{frame}");
	assert!(frame.contains("│ run /learning show 1"), "{frame}");
}
