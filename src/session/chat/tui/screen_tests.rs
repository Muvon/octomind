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

//! The live area against a terminal that is never there: frames go into a
//! sink, and the one global screen is installed only by the tests that need it.

use super::*;
use crate::config::Config;
use crate::session::accounting::Usage;
use crate::session::cancellation::SessionCancellation;
use crate::session::chat::tui::completion::Completion;
use crate::session::chat::tui::composer::Composer;
use crate::session::context::with_session_id_sync;
use crate::session::tap_runs::{TapJobStatus, TapLiveState, TapLiveUsage};
use crate::session::{LayerStats, SessionInfo};
use serial_test::serial;

fn config() -> Config {
	toml::from_str(include_str!("../../../../config-templates/default.toml")).expect("parse default config template")
}

fn screen() -> Screen {
	let (submit, _submissions) = tokio::sync::mpsc::unbounded_channel();
	Screen::new(
		Composer::default(),
		Completion::new(Arc::new(config()), "assistant", Vec::new()),
		SessionCancellation::new().handle(),
		submit,
		Arc::new(tokio::sync::Notify::new()),
		"session",
		"assistant",
	)
}

fn image() -> PendingClipboardItem {
	PendingClipboardItem::Image(crate::session::image::ImageAttachment {
		data: crate::session::image::ImageData::Base64("x".to_string()),
		media_type: "image/png".to_string(),
		source_type: crate::session::image::SourceType::Clipboard,
		dimensions: None,
		size_bytes: None,
	})
}

fn video() -> PendingClipboardItem {
	PendingClipboardItem::Video(crate::session::video::VideoAttachment {
		data: crate::session::video::VideoData::Base64("x".to_string()),
		media_type: "video/mp4".to_string(),
		source_type: crate::session::video::SourceType::Clipboard,
		dimensions: None,
		size_bytes: None,
		duration_secs: None,
	})
}

fn run(id: &str, status: TapJobStatus, usage: Option<TapLiveUsage>) -> TapJobInfo {
	TapJobInfo {
		mode: Default::default(),
		id: id.to_string(),
		role: "developer:rust".to_string(),
		workdir: "/tmp".to_string(),
		started_at: SystemTime::now(),
		status,
		error: None,
		live: TapLiveState {
			last_action: Some("read file\nsecond line".to_string()),
			usage,
			model: Some("sonnet".to_string()),
		},
	}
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

fn usage_row(kind: &'static str, name: &str, cost: f64, input_tokens: u64, output_tokens: u64) -> UsageRow {
	UsageRow {
		kind,
		name: name.to_string(),
		model: None,
		cost: Some(cost),
		input_tokens,
		output_tokens,
		cache_read_tokens: 0,
		cache_write_tokens: 0,
	}
}

fn layer(layer_type: &str, model: &str, input_tokens: u64, output_tokens: u64, cost: f64) -> LayerStats {
	LayerStats {
		layer_type: layer_type.to_string(),
		model: model.to_string(),
		input_tokens,
		output_tokens,
		cost,
		timestamp: 0,
		api_time_ms: 0,
		tool_time_ms: 0,
		total_time_ms: 0,
	}
}

/// Uninstalls the one global screen when the test ends, including when an
/// assertion panics: a screen left installed would start the next test from a
/// state it never set up.
struct Installed;

impl Drop for Installed {
	fn drop(&mut self) {
		uninstall();
	}
}

#[test]
#[serial]
fn the_area_takes_output_until_it_is_uninstalled() {
	assert!(!is_active());
	assert!(!write_output(Stream::Stdout, "no area yet\n"));
	assert_eq!(ask_line("anything"), None);

	let mut screen = screen();
	screen.write(Stream::Stdout, "half a line");
	install(screen);
	let _installed = Installed;
	assert!(is_active());
	assert!(write_output(Stream::Stdout, " and the rest\n"));

	// The rest of this test needs no area; the guard covers a failure above.
	uninstall();
	assert!(!is_active());
	assert!(!write_output(Stream::Stdout, "plain again\n"));
}

#[test]
#[serial]
fn a_hidden_area_runs_the_closure_and_is_drawn_again() {
	// With no area there is nothing to hide: the closure still runs.
	assert_eq!(with_live_area_hidden(|| 7), 7);

	let mut screen = screen();
	screen.write(Stream::Stdout, "held line");
	install(screen);
	let _installed = Installed;
	assert_eq!(with_live_area_hidden(|| 9), 9);

	// The held line went out above, and the area is drawn again below it. Another
	// test's unterminated print may land meanwhile, so only "held line" must be gone.
	let (held_is_gone, drawn_rows) = with_screen(|screen| {
		(
			screen
				.partial
				.as_ref()
				.is_none_or(|(_, text)| !text.contains("held line")),
			screen.drawn_rows,
		)
	})
	.expect("a screen is installed");
	assert!(held_is_gone);
	assert!(drawn_rows > 0);
}

#[test]
#[serial]
fn ask_line_answers_from_another_thread_and_strips_the_label() {
	let mut screen = screen();
	screen.composer.set("draft");
	install(screen);
	let _installed = Installed;

	let (seen, labels) = std::sync::mpsc::channel();
	let answerer = std::thread::spawn(move || {
		let deadline = Instant::now() + Duration::from_secs(10);
		loop {
			let taken = with_screen(|screen| {
				let question = screen.question.take()?;
				let label = question.label.clone();
				let _ = question.reply.send(Some("yes".to_string()));
				Some(label)
			})
			.flatten();
			if let Some(label) = taken {
				let _ = seen.send(label);
				return;
			}
			if Instant::now() >= deadline {
				// Unblock the asker before failing, so the test cannot hang.
				with_screen(|screen| {
					if let Some(question) = screen.question.take() {
						let _ = question.reply.send(None);
					}
				});
				panic!("the question never reached the screen");
			}
			std::thread::sleep(Duration::from_millis(5));
		}
	});

	let answer = ask_line("\x1b[1mHow many?\x1b[0m  ");
	// The answerer is done once it has answered: join it before asserting, so
	// a failed assertion cannot leave it polling for its deadline.
	answerer.join().expect("answerer thread");
	let label = labels.recv().expect("the answerer saw the question");
	assert_eq!(answer, Some(Some("yes".to_string())));
	assert_eq!(label, "How many?");
}

#[test]
#[serial]
fn typed_messages_take_only_the_front_of_the_queue() {
	let mut screen = screen();
	screen.queue.push_back(Queued {
		text: "first".to_string(),
		attachments: vec![image()],
		add_only: false,
	});
	screen.queue.push_back(Queued {
		text: "second".to_string(),
		attachments: vec![video()],
		add_only: false,
	});
	screen.queue.push_back(Queued {
		text: "/info".to_string(),
		attachments: Vec::new(),
		add_only: false,
	});
	screen.queue.push_back(Queued {
		text: "third".to_string(),
		attachments: Vec::new(),
		add_only: false,
	});
	install(screen);
	let _installed = Installed;

	let taken = with_session_id_sync("session".to_string(), take_typed_messages);
	assert_eq!(taken.len(), 2);
	assert_eq!(taken[0].text, "first");
	assert_eq!(taken[0].images.len(), 1);
	assert!(taken[0].videos.is_empty());
	assert_eq!(taken[1].text, "second");
	assert_eq!(taken[1].videos.len(), 1);

	let left: Vec<String> = with_screen(|screen| screen.queue.iter().map(|queued| queued.text.clone()).collect())
		.expect("a screen is installed");
	assert_eq!(left, ["/info", "third"]);

	// Another session's turn takes nothing.
	assert!(with_session_id_sync("other".to_string(), take_typed_messages).is_empty());
}

#[test]
#[serial]
fn the_activity_row_keeps_its_timer_while_the_message_changes() {
	install(screen());
	let _installed = Installed;
	set_activity(Some("first".to_string()));
	let started = with_screen(|screen| screen.activity.as_ref().map(|(_, started)| *started)).flatten();
	set_activity(Some("second".to_string()));
	let again = with_screen(|screen| screen.activity.as_ref().map(|(_, started)| *started)).flatten();
	assert!(started.is_some(), "the first activity message starts the timer");
	assert_eq!(started, again);
	set_activity(None);
	assert!(with_screen(|screen| screen.activity.is_none()).expect("a screen is installed"));
}

#[test]
#[serial]
fn the_spend_list_counts_cache_writes_and_reasoning() {
	let info = SessionInfo {
		name: "session".to_string(),
		input_tokens: 100,
		output_tokens: 50,
		cache_read_tokens: 7,
		cache_write_tokens: 1000,
		reasoning_tokens: 200,
		..Default::default()
	};
	let usage: TapLiveUsage = serde_json::from_value(serde_json::json!({
		"input_tokens": 30,
		"output_tokens": 12,
		"cache_read_tokens": 3,
		"cache_write_tokens": 40,
		"reasoning_tokens": 5,
		"cost": 0.25,
	}))
	.expect("live usage");

	let mut screen = screen();
	screen.spend_open = true;
	install(screen);
	let _installed = Installed;
	set_usage(&info, &config());
	let rows = with_screen(|screen| {
		screen.live_runs = vec![run("r1", TapJobStatus::Running, Some(usage))];
		screen.spenders()
	})
	.expect("a screen is installed");

	let tokens = |kind: &str| rows.iter().find(|row| row.kind == kind).map(UsageRow::tokens);
	assert_eq!(tokens("main"), Some(100 + 50 + 7 + 1000 + 200));
	assert_eq!(tokens("agent"), Some(30 + 12 + 3 + 40 + 5));
}

#[test]
#[serial]
fn published_usage_splits_layers_helpers_and_plugins() {
	let config = config();
	let mut info = SessionInfo {
		name: "session".to_string(),
		role: "developer".to_string(),
		model: "opus".to_string(),
		input_tokens: 100,
		output_tokens: 50,
		cache_read_tokens: 7,
		main_cost: Some(1.0),
		layer_stats: vec![
			layer("guard", "haiku", 10, 5, 0.5),
			layer("guard", "haiku", 5, 2, 0.25),
			layer("plan", "sonnet", 3, 1, 0.1),
		],
		..Default::default()
	};
	info.compression_stats.input_tokens = 20;
	info.compression_stats.output_tokens = 10;
	info.compression_stats.reasoning_tokens = 2;
	info.compression_stats.cost = 0.4;
	info.supervisor_accounting.plugin_usage.insert(
		"besydr".to_string(),
		Usage {
			input_tokens: 3,
			output_tokens: 4,
			cost: 0.75,
			..Default::default()
		},
	);

	let mut screen = screen();
	screen.spend_open = true;
	install(screen);
	let _installed = Installed;
	set_usage(&info, &config);
	let rows = with_screen(|screen| screen.spend.rows.clone()).expect("a screen is installed");

	assert_eq!(rows[0].kind, "main");
	assert_eq!(rows[0].name, "developer");
	assert_eq!(rows[0].model.as_deref(), Some("opus"));
	assert_eq!(rows[0].cost, Some(1.0));
	// The layers' own tokens are taken out of the main agent's.
	assert_eq!(rows[0].input_tokens, 100 - 18);
	assert_eq!(rows[0].output_tokens, 50 - 8);
	assert_eq!(rows[0].cache_read_tokens, 7);

	// Two calls of the same layer and model are one row.
	let guard: Vec<&UsageRow> = rows.iter().filter(|row| row.name == "guard").collect();
	assert_eq!(guard.len(), 1);
	assert_eq!(guard[0].kind, "layer");
	assert_eq!(guard[0].cost, Some(0.75));
	assert_eq!(guard[0].input_tokens, 15);
	assert_eq!(guard[0].output_tokens, 7);
	assert_eq!(rows.iter().filter(|row| row.name == "plan").count(), 1);

	let compaction = rows
		.iter()
		.find(|row| row.name == "compaction")
		.expect("a compaction row");
	assert_eq!(compaction.kind, "helper");
	assert_eq!(
		compaction.model.as_deref(),
		Some(config.get_compression_model_profile().model.as_str())
	);
	assert_eq!(compaction.cost, Some(0.4));
	assert_eq!(compaction.input_tokens, 20);
	assert_eq!(compaction.output_tokens, 12);

	// The report knows the plugin's usage and nothing else, so what is left for
	// the built-ins after the plugin is taken out is nothing.
	let totals = crate::session::accounting::report::SupervisorReport::for_session(&info).totals;
	assert_eq!(totals.cost, 0.75);
	assert_eq!(totals.input_tokens, 3);
	assert_eq!(totals.output_tokens, 4);
	let built_in = rows.iter().find(|row| row.name == "built-in").expect("a built-in row");
	assert_eq!(built_in.cost, Some(0.0));
	assert_eq!(built_in.tokens(), 0);

	let plugin = rows.iter().find(|row| row.name == "besydr").expect("a plugin row");
	assert_eq!(plugin.kind, "plugin");
	assert_eq!(plugin.cost, Some(0.75));
	assert_eq!(plugin.input_tokens, 3);
	assert_eq!(plugin.output_tokens, 4);
}

#[test]
#[serial]
fn a_plugin_report_replaces_the_usage_it_was_summed_from() {
	let mut info = SessionInfo {
		name: "session".to_string(),
		role: "developer".to_string(),
		model: "opus".to_string(),
		..Default::default()
	};
	info.supervisor_accounting.plugin_usage.insert(
		"besydr".to_string(),
		Usage {
			input_tokens: 3,
			output_tokens: 4,
			cost: 0.75,
			..Default::default()
		},
	);
	info.supervisor_accounting.plugin_reports.insert(
		"besydr".to_string(),
		crate::plugins::protocol::Report {
			mechanics: std::collections::BTreeMap::new(),
			totals: crate::plugins::protocol::ReportTotals {
				input_tokens: 10,
				output_tokens: 20,
				reasoning_tokens: 2,
				cost: 1.5,
				..Default::default()
			},
		},
	);

	let mut screen = screen();
	screen.spend_open = true;
	install(screen);
	let _installed = Installed;
	set_usage(&info, &config());
	let rows = with_screen(|screen| screen.spend.rows.clone()).expect("a screen is installed");

	// A record of another session is not published here.
	let mut other = info.clone();
	other.name = "elsewhere".to_string();
	set_usage(&other, &config());
	let unchanged = with_screen(|screen| screen.spend.rows.clone()).expect("a screen is installed");

	assert_eq!(rows, unchanged);
	let plugin = rows.iter().find(|row| row.name == "besydr").expect("a plugin row");
	assert_eq!(plugin.cost, Some(1.5));
	assert_eq!(plugin.input_tokens, 10);
	assert_eq!(plugin.output_tokens, 22);

	// The report replaced the usage it was summed from: it holds the report's
	// totals, not the two added together, so nothing is left for the built-ins.
	let totals = crate::session::accounting::report::SupervisorReport::for_session(&info).totals;
	assert_eq!(totals.cost, 1.5);
	assert_eq!(totals.input_tokens, 10);
	assert_eq!(totals.output_tokens, 20);
	assert_eq!(totals.reasoning_tokens, 2);
	assert_eq!(
		rows.iter()
			.find(|row| row.name == "built-in")
			.expect("a built-in row")
			.cost,
		Some(0.0)
	);
}

#[test]
fn tick_follows_the_background_and_the_live_runs() {
	let mut screen = screen();
	screen.jobs_open = true;
	let job = BackgroundJob {
		kind: "job",
		label: "cargo test".to_string(),
		detail: None,
		started_at: SystemTime::now(),
	};
	screen.tick(vec![job], Vec::new());
	assert_eq!(screen.background.len(), 1);
	assert!(screen.jobs_open);

	// Nothing runs any more: the list closes itself.
	screen.tick(Vec::new(), Vec::new());
	assert!(screen.background.is_empty());
	assert!(!screen.jobs_open);

	let runs = vec![run("r1", TapJobStatus::Running, None)];
	screen.tick(Vec::new(), runs.clone());
	assert_eq!(screen.live_runs.len(), 1);
}

#[test]
fn spenders_list_published_rows_and_live_runs() {
	let mut screen = screen();
	screen.spend.rows = vec![
		usage_row("main", "developer", 0.5, 10, 5),
		// Nothing spent and nothing said: not shown.
		usage_row("helper", "quiet", 0.0, 0, 0),
	];
	screen.live_runs = vec![
		run(
			"r1",
			TapJobStatus::Running,
			Some(TapLiveUsage {
				input_tokens: 30,
				output_tokens: 12,
				cache_read_tokens: 3,
				cache_write_tokens: 0,
				reasoning_tokens: 0,
				cost: 0.25,
			}),
		),
		// A run that has not reported usage yet has no row.
		run("r2", TapJobStatus::Running, None),
	];

	let rows = screen.spenders();
	assert_eq!(rows.len(), 2);
	assert_eq!(rows[0].kind, "main");
	assert_eq!(rows[1].kind, "agent");
	assert_eq!(rows[1].name, "developer:rust");
	assert_eq!(rows[1].model.as_deref(), Some("sonnet"));
	assert_eq!(rows[1].cost, Some(0.25));
	assert_eq!(rows[1].input_tokens, 30);
	assert_eq!(rows[1].output_tokens, 12);
	assert_eq!(rows[1].cache_read_tokens, 3);
}

#[test]
fn background_jobs_list_only_the_running_agents() {
	// Nothing is registered for this session: registering and then clearing
	// jobs would send an event on the process-wide watch channel, which
	// unrelated tests read as their own.
	let runs = vec![
		run("r1", TapJobStatus::Running, None),
		run("r2", TapJobStatus::Done, None),
	];
	let jobs = background_jobs("screen-tests-jobs", &runs);

	assert_eq!(jobs.len(), 1);
	assert_eq!(jobs[0].kind, "agent");
	assert_eq!(jobs[0].label, "developer:rust");
	assert_eq!(jobs[0].detail.as_deref(), Some("read file"));
}

#[test]
fn output_without_its_break_is_held_until_the_next_one() {
	let mut screen = screen();
	screen.write(Stream::Stdout, "half");
	assert_eq!(screen.partial.as_ref().map(|(_, text)| text.as_str()), Some("half"));
	screen.write(Stream::Stdout, " a line\ndone\n");
	assert!(screen.partial.is_none());

	// A held line of another stream is printed before the new one.
	screen.write(Stream::Stderr, "on stderr");
	assert_eq!(screen.partial.as_ref().map(|(stream, _)| *stream), Some(Stream::Stderr));
	screen.write(Stream::Stdout, "next\n");
	assert!(screen.partial.is_none());
}

#[test]
fn a_held_line_is_printed_before_something_that_needs_a_fresh_line() {
	let mut screen = screen();
	screen.write(Stream::Stdout, "no break");
	let mut out = Vec::new();
	screen.commit_partial(&mut out);
	assert_eq!(String::from_utf8(out).expect("utf-8"), "no break\n");
	assert!(screen.partial.is_none());
}

#[test]
fn the_area_is_drawn_into_a_sink_and_erased_from_it() {
	let mut screen = screen();
	let mut out = Vec::new();
	screen.draw(&mut out);
	assert!(!out.is_empty());
	let drawn_rows = screen.drawn_rows;
	assert!(drawn_rows > 0);

	let mut erase = Vec::new();
	screen.erase(&mut erase);
	assert!(!erase.is_empty());
	assert_eq!(screen.drawn_rows, 0);
	assert_eq!(screen.cursor_row, 0);

	// Nothing drawn: nothing to erase.
	let mut again = Vec::new();
	screen.erase(&mut again);
	assert!(again.is_empty());

	// Clearing wipes the terminal and draws the same area again from the top.
	screen.erase_now();
	screen.clear_screen();
	assert_eq!(screen.drawn_rows, drawn_rows);
}

#[test]
fn the_area_shows_the_search_prompt_the_question_and_the_spend_list() {
	let mut screen = screen();
	screen.composer.push_history("cargo test");
	screen.composer.set("car");
	screen.composer.start_search();
	screen.composer.search_type('g');
	screen.spend_open = true;
	screen.spend.rows = vec![usage_row("main", "developer", 0.5, 10, 5)];
	screen.activity = Some(("working".to_string(), Instant::now()));
	let mut out = Vec::new();
	screen.draw(&mut out);
	let drawn = String::from_utf8(out).expect("utf-8");
	assert!(drawn.contains("(search: g)"), "{drawn:?}");
	assert!(drawn.contains("cargo test"), "{drawn:?}");
	assert!(drawn.contains("working"), "{drawn:?}");
	assert!(drawn.contains("developer"), "{drawn:?}");

	// A search outranks a question in the box, so the search has to end first.
	screen.composer.cancel_search();
	let (reply, _answers) = std::sync::mpsc::channel();
	screen.question = Some(Question {
		label: "How many?".to_string(),
		reply,
		draft: String::new(),
		draft_attachments: Vec::new(),
	});
	let mut out = Vec::new();
	screen.draw(&mut out);
	let drawn = String::from_utf8(out).expect("utf-8");
	assert!(drawn.contains("How many?"), "{drawn:?}");
}

#[test]
fn reflow_finds_the_cursor_row_again_after_the_terminal_re_wrapped_it() {
	let mut screen = screen();
	// Never drawn: there is no row to find.
	screen.reflow(20);
	assert_eq!(screen.cursor_row, 0);

	// The width a draw would use is the terminal's, which a test cannot know, so
	// the drawn area is set by hand: three lines, the cursor on the last one at
	// column 30.
	screen.drawn_rows = 3;
	screen.drawn_widths = vec![10, 60, 30];
	screen.cursor_line = 2;
	screen.cursor_col = 30;

	// A wide window: each line above the cursor takes one row, and column 30 is
	// still on the cursor's own row.
	screen.reflow(200);
	assert_eq!(screen.cursor_row, 2);
	// A narrow window: the 60 cells above take three rows and the 10 take one,
	// and column 30 wraps onto a second row of the cursor's line.
	screen.reflow(20);
	assert_eq!(screen.cursor_row, 5);
}

#[test]
fn an_erase_reaches_the_top_of_an_area_the_terminal_re_wrapped() {
	let mut screen = screen();
	// Drawn as two rows in a wider window; at the width now, the first line
	// takes two rows and the cursor sits one row lower than it was drawn.
	screen.drawn_rows = 2;
	screen.drawn_widths = vec![terminal_size().0 * 2, 4];
	screen.cursor_line = 1;
	screen.cursor_col = 4;
	screen.cursor_row = 1;

	let mut erased = Vec::new();
	screen.erase(&mut erased);
	let mut expected = Vec::new();
	queue!(expected, cursor::MoveUp(2)).expect("a buffer takes the sequence");
	assert!(erased.starts_with(&expected), "{erased:?}");
}

#[test]
fn a_printed_line_ends_the_held_output() {
	let mut screen = screen();
	screen.write(Stream::Stdout, "held");
	screen.print_line("above the area");
	assert!(screen.partial.is_none());
}

#[test]
fn the_menu_puts_the_selected_suggestion_into_the_text() {
	let mut screen = screen();
	// No menu, and a menu without a row for the selection: nothing to accept.
	screen.accept_menu();
	screen.menu = Some(Menu {
		items: Vec::new(),
		selected: 0,
	});
	screen.accept_menu();
	assert_eq!(screen.composer.buffer(), "");

	screen.composer.set("al");
	let mut item = suggestion("alpha", 0, 2);
	item.append_whitespace = true;
	screen.menu = Some(Menu {
		items: vec![item],
		selected: 0,
	});
	screen.accept_menu();
	assert!(screen.menu.is_none());
	assert_eq!(screen.composer.buffer(), "alpha ");

	// A directory keeps the menu open on what it holds.
	screen.composer.set("sr");
	screen.menu = Some(Menu {
		items: vec![suggestion("src/", 0, 2)],
		selected: 0,
	});
	screen.accept_menu();
	assert_eq!(screen.composer.buffer(), "src/");
	assert!(screen.menu.is_some());
}

#[test]
fn the_menu_is_only_refreshed_while_it_is_open() {
	let mut screen = screen();
	screen.refresh_menu();
	assert!(screen.menu.is_none());

	screen.composer.set("/mcp li");
	screen.open_menu();
	assert_eq!(screen.menu.as_ref().map(|menu| menu.items.len()), Some(1));
	// Typing refilters the open menu against the new text.
	screen.composer.set("/zzz");
	screen.refresh_menu();
	assert_eq!(screen.menu.as_ref().map(|menu| menu.items.len()), Some(0));
}

#[test]
fn there_is_no_hint_away_from_the_end_of_the_box() {
	let mut screen = screen();
	screen.composer.push_history("hello world");
	screen.composer.set("hello");
	assert_eq!(screen.hint(), " world");
	screen.composer.home();
	assert_eq!(screen.hint(), "");
}
