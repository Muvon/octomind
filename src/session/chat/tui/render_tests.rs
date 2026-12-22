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

fn view(text: &str, cursor: usize, width: usize) -> View<'static> {
	View {
		width,
		height: 24,
		partial: "",
		activity: None,
		background: &[],
		jobs_open: false,
		spend: &[],
		now: SystemTime::UNIX_EPOCH,
		queued: Vec::new(),
		prompt: Prompt::Rail,
		painted: vec![(Paint::Plain, text.to_string())],
		cursor,
		hint: "",
		menu: None,
		status: "",
	}
}

fn plain(frame: &Frame) -> Vec<String> {
	frame.lines.iter().map(|line| strip_ansi(line)).collect()
}

#[test]
fn an_empty_box_is_one_row_with_the_cursor_after_the_rail() {
	let frame = frame(&view("", 0, 40));
	assert_eq!(plain(&frame), ["▍ 〉"]);
	assert_eq!((frame.rows, frame.cursor_row, frame.cursor_col), (1, 0, PROMPT_WIDTH));
}

#[test]
fn long_text_wraps_under_the_rail() {
	// 10 columns leave 6 for text after the 4-cell prompt.
	let frame = frame(&view("abcdefghij", 10, 10));
	assert_eq!(plain(&frame), ["▍ 〉abcdef", "▍   ghij"]);
	assert_eq!((frame.cursor_row, frame.cursor_col), (1, 8));
}

#[test]
fn a_cursor_after_a_full_row_moves_to_the_next_row() {
	let frame = frame(&view("abcdef", 6, 10));
	assert_eq!(frame.rows, 2);
	assert_eq!((frame.cursor_row, frame.cursor_col), (1, PROMPT_WIDTH));
}

#[test]
fn a_cursor_before_a_line_break_stays_on_its_line() {
	let frame = frame(&view("a\nb", 1, 40));
	assert_eq!(plain(&frame), ["▍ 〉a", "▍   b"]);
	assert_eq!((frame.cursor_row, frame.cursor_col), (0, 5));
}

#[test]
fn the_hint_follows_the_cursor_without_moving_it() {
	let mut v = view("hel", 3, 40);
	v.hint = "lo";
	let frame = frame(&v);
	assert_eq!(plain(&frame), ["▍ 〉hello"]);
	assert!(frame.lines[0].contains("\x1b[2mlo"));
	assert_eq!(frame.cursor_col, 7);
}

#[test]
fn tabs_and_control_characters_take_known_widths() {
	let frame = frame(&view("a\tb\x1bc", 5, 40));
	assert_eq!(plain(&frame), ["▍ 〉a    b·c"]);
	assert_eq!(frame.cursor_col, PROMPT_WIDTH + 8);
}

#[test]
fn activity_and_queued_messages_sit_above_the_box() {
	let mut v = view("", 0, 60);
	v.activity = Some(Activity {
		message: "Working …",
		elapsed: Duration::from_secs(3),
	});
	v.queued = vec![("fix the docs\nand the tests", true), ("/info", false)];
	let frame = frame(&v);
	let rows = plain(&frame);
	assert_eq!(rows.len(), 5);
	assert!(rows[0].contains("Working …") && rows[0].contains("Esc to interrupt"));
	assert_eq!(rows[1], "  ↳ fix the docs");
	assert_eq!(rows[2], "  ↳ /info");
	assert!(rows[3].starts_with("    first 1 sent at the agent's next step, the rest"));
	assert_eq!(rows[4], "▍ 〉");
	assert_eq!(frame.cursor_row, 4);
}

#[test]
fn the_activity_row_never_wraps() {
	for width in PROMPT_WIDTH + 1..=80 {
		for secs in [0, 2, 3_725] {
			let mut v = view("", 0, width);
			v.activity = Some(Activity {
				message: "Reading a file with a long name …",
				elapsed: Duration::from_secs(secs),
			});
			let row = &frame(&v).lines[0];
			assert!(output_width(row) < width, "{width} columns, {secs}s: {row:?}");
		}
	}
}

#[test]
fn a_narrow_activity_row_drops_the_key_hints_before_the_timer() {
	let row_at = |width| {
		let mut v = view("", 0, width);
		v.activity = Some(Activity {
			message: "Working …",
			elapsed: Duration::from_secs(2),
		});
		plain(&frame(&v)).remove(0)
	};
	assert_eq!(row_at(60), " ⠼ Working … (2s • Esc to interrupt • Ctrl+S cost)");
	assert_eq!(row_at(39), " ⠼ Working … (2s • Esc to interrupt)");
	assert_eq!(row_at(20), " ⠼ Working … (2s)");
}

#[test]
fn many_queued_messages_are_counted() {
	let mut v = view("", 0, 60);
	v.queued = vec![
		("one", true),
		("two", true),
		("three", true),
		("four", true),
		("five", true),
	];
	let rows = plain(&frame(&v));
	assert_eq!(rows[3], "  ↳ … 2 more");
}

#[test]
fn queue_timing_is_said_once_for_the_list() {
	let mut v = view("", 0, 120);
	v.queued = vec![("one", true), ("two", true)];
	assert!(plain(&frame(&v))[2].starts_with("    sent at the agent's next step · "));
	v.queued = vec![("/help", false), ("two", false)];
	assert!(plain(&frame(&v))[2].starts_with("    sent after this turn · "));
}

fn background_job(kind: &'static str, label: &str, detail: Option<&str>, running_secs: u64) -> BackgroundJob {
	BackgroundJob {
		kind,
		label: label.to_string(),
		detail: detail.map(str::to_string),
		started_at: SystemTime::UNIX_EPOCH - Duration::from_secs(running_secs),
	}
}

#[test]
fn background_jobs_show_in_one_row_under_the_activity() {
	let jobs = [
		background_job("job", "cargo test", None, 192),
		background_job("agent", "developer", Some("editing src/x.rs"), 45),
	];
	let mut v = view("", 0, 120);
	v.activity = Some(Activity {
		message: "Working …",
		elapsed: Duration::from_secs(3),
	});
	v.background = &jobs;
	let rows = plain(&frame(&v));
	assert_eq!(rows.len(), 3);
	assert!(rows[0].contains("Working …"));
	assert_eq!(
		rows[1],
		"  ◦ 2 in background · Ctrl+T to list · cargo test 3m 12s · developer 45s"
	);
	assert_eq!(rows[2], "▍ 〉");
}

fn spender(kind: &'static str, name: &str, model: Option<&str>, cost: f64, tokens: [u64; 3]) -> UsageRow {
	UsageRow {
		kind,
		name: name.to_string(),
		model: model.map(str::to_string),
		cost: Some(cost),
		input_tokens: tokens[0],
		output_tokens: tokens[1],
		cache_read_tokens: tokens[2],
		cache_write_tokens: 0,
	}
}

#[test]
fn the_spend_list_ranks_spenders_and_sums_spend_by_model() {
	let mut spend = [
		spender("helper", "compaction", None, 0.07, [5_000, 1_000, 0]),
		spender("main", "developer", Some("opus"), 0.52, [1_200_000, 18_000, 940_000]),
		spender("agent", "writer", Some("sonnet"), 0.21, [310_000, 9_000, 0]),
	];
	spend[1].cache_write_tokens = 50_000;
	let mut v = view("", 0, 120);
	v.spend = &spend;
	let rows = plain(&frame(&v));
	assert_eq!(
		rows,
		[
			"  ◦ $0.80 spent · 2.5M tokens · Ctrl+S to hide",
			"    main   · developer  · opus   · $0.52  65% · 1.2M in · 18K out · 940K cached · 50K cache write",
			"    agent  · writer     · sonnet · $0.21  26% · 310K in · 9K out",
			"    helper · compaction ·        · $0.07   9% · 5K in · 1K out",
			"    by model · opus $0.52 · sonnet $0.21 · other $0.07",
			"▍ 〉",
		]
	);
}

#[test]
fn the_spend_list_sums_spenders_past_its_rows() {
	let spend: Vec<UsageRow> = (1..=10)
		.map(|n| spender("agent", &format!("tester {n}"), None, n as f64, [n, 0, 0]))
		.collect();
	let mut v = view("", 0, 120);
	v.spend = &spend;
	let rows = plain(&frame(&v));
	assert_eq!(rows[1], "    agent · tester 10 · $10.00  18% · 10 in · 0 out");
	assert_eq!(rows[9], "    … 2 more · $3.00");
	assert_eq!(rows[10], "▍ 〉");
}

#[test]
fn the_open_job_list_has_a_row_per_job_and_counts_the_rest() {
	let jobs: Vec<BackgroundJob> = (0..7)
		.map(|n| background_job("job", &format!("task {n}"), Some("running"), 10))
		.collect();
	let mut v = view("", 0, 80);
	v.background = &jobs;
	v.jobs_open = true;
	let rows = plain(&frame(&v));
	assert_eq!(rows[0], "  ◦ 7 in background · Ctrl+T to hide");
	assert_eq!(rows[1], "    job · 10s · task 0 · running");
	assert_eq!(rows[5], "    job · 10s · task 4 · running");
	assert_eq!(rows[6], "    … 2 more");
	assert_eq!(rows[7], "▍ 〉");
}

#[test]
fn no_background_jobs_add_no_rows() {
	let mut v = view("", 0, 80);
	v.jobs_open = true;
	assert_eq!(plain(&frame(&v)), ["▍ 〉"]);
}

#[test]
fn the_menu_marks_the_selected_row() {
	let items = vec![
		Suggestion {
			value: "list".to_string(),
			display: None,
			description: Some("show servers".to_string()),
			start: 5,
			end: 7,
			append_whitespace: false,
			prose: false,
		},
		Suggestion {
			value: "info".to_string(),
			display: None,
			description: None,
			start: 5,
			end: 7,
			append_whitespace: false,
			prose: false,
		},
	];
	let mut v = view("/mcp li", 7, 40);
	v.menu = Some((&items, 1));
	let frame = frame(&v);
	let rows = plain(&frame);
	assert_eq!(rows[1].trim_end(), "  list  show servers");
	assert_eq!(rows[2].trim_end(), "  info");
	assert!(frame.lines[2].starts_with(REVERSE));
	assert_eq!(frame.cursor_row, 0);
}

#[test]
fn a_short_terminal_keeps_the_rows_around_the_cursor() {
	let text = "1\n2\n3\n4\n5\n6";
	let mut v = view(text, text.len(), 40);
	v.height = 4;
	let frame = frame(&v);
	assert_eq!(frame.rows, 3);
	assert_eq!(plain(&frame), ["▍   4", "▍   5", "▍   6"]);
	assert_eq!(frame.cursor_row, 2);
}

#[test]
fn pending_output_takes_the_rows_it_wraps_to() {
	let mut v = view("", 0, 10);
	v.partial = "0123456789abc";
	let wrapped = frame(&v);
	assert_eq!(wrapped.lines.len(), 2);
	assert_eq!(wrapped.rows, 3);
	assert_eq!(wrapped.cursor_row, 2);

	// Escape sequences alone take no row.
	v.partial = "\x1b[2K\r";
	assert_eq!(frame(&v).rows, 1);
}

#[test]
fn a_question_replaces_the_rail() {
	let mut v = view("y", 1, 40);
	v.prompt = Prompt::Question("Send? [Y/n]");
	let frame = frame(&v);
	assert_eq!(plain(&frame), ["Send? [Y/n] y"]);
	assert_eq!(frame.cursor_col, 13);
}

#[test]
fn truncation_marks_the_cut() {
	assert_eq!(truncate("hello world", 6), "hello…");
	assert_eq!(truncate("short", 6), "short");
	assert_eq!(truncate("日本語テキスト", 7), "日本語…");
	assert_eq!(output_rows("\x1b[31mabcdef\x1b[0m", 4), 2);
}

#[test]
fn the_cursor_row_matches_the_frame_at_the_drawing_width() {
	let mut v = view("hello", 5, 20);
	v.partial = "0123456789012345678901234";
	v.queued = vec![("queued", true)];
	let drawn = frame(&v);
	let widths: Vec<usize> = drawn.lines.iter().map(|line| output_width(line)).collect();
	assert_eq!(
		cursor_row_at(&widths, drawn.cursor_line, drawn.cursor_col, 20),
		drawn.cursor_row
	);
}

#[test]
fn a_narrower_window_pushes_the_cursor_down_by_the_rewrapped_rows() {
	// Two full 20-cell lines above the cursor line; at 10 columns each takes two rows.
	let widths = [20, 20, 9];
	assert_eq!(cursor_row_at(&widths, 2, 9, 20), 2);
	assert_eq!(cursor_row_at(&widths, 2, 9, 10), 4);
	// The cursor's own line wraps too once its column passes the new width.
	assert_eq!(cursor_row_at(&widths, 2, 9, 5), 9);
	// A wider window unwraps a long pending line.
	assert_eq!(cursor_row_at(&[30, 4], 1, 4, 40), 1);
}
