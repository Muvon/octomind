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

//! What the terminal gets for `/report day|week|month`: the day's sessions and
//! its flags, the period's days with their projects, and the period totals.
//! Rendered in a child process so the frame can be asserted on.

use super::*;
use serde_json::{json, Value};
use std::process::Command;

/// Selects the case the child renders.
const CASE_ENV: &str = "OCTOMIND_REPORT_RENDER_CASE";

/// Full path of the child test, as libtest names it.
const CHILD: &str = "session::chat::session::commands::display::report_tests::render_child";

/// One day of a period: its session names, its projects and its own timing.
fn day(date: &str, sessions: Value, projects: Value, timing: Value) -> Value {
	json!({"date": date, "sessions": sessions, "projects": projects, "timing": timing})
}

/// One row of the period totals per project.
fn project(name: &str, time_min: f64, code_min: f64, energy: f64, lines: f64, lines_read: f64) -> Value {
	json!({
		"project": name,
		"time_min": time_min,
		"code_min": code_min,
		"energy_dhe": energy,
		"lines": lines,
		"lines_read": lines_read
	})
}

fn case_output(case: &str) -> CommandOutput {
	match case {
		// A day with every flag tripped, two sessions and three names (the
		// third has no timing of its own, so it is not listed).
		"day" => CommandOutput::ReportPeriod {
			period: "day".to_string(),
			project: None,
			days: vec![day(
				"2026-12-08",
				json!([
					"260108-octomind-0900-red-door-longer-than-forty",
					"sessión-ünïcode-名前",
					"260108-octomind-1100-without-timing"
				]),
				json!([project("octomind", 98.0, 30.0, 1.3, 120.0, 50.0)]),
				json!({
					"sessions": [
						{
							"turns": [
								{"active_min": 40.0, "code_min": 12.0, "wait_min": 3.0, "rubber_stamp": true},
								{"active_min": 55.0, "code_min": 18.0, "wait_min": 0.0, "rubber_stamp": true}
							],
							"code_min": 30.0,
							"wait_min": 3.0,
							"time_min": 98.0,
							"energy_dhe": 1.3,
							"lines": 120.0,
							"lines_read": 50.0
						},
						{
							"turns": [{"active_min": 20.0, "code_min": 5.0, "wait_min": 1.0}],
							"code_min": 5.0,
							"wait_min": 1.0,
							"time_min": 22.0,
							"energy_dhe": 0.3,
							"lines": 0.0,
							"lines_read": 0.0
						}
					],
					"time_min": 120.0,
					"code_min": 35.0,
					"energy_dhe": 1.6,
					"budget_dhe": 3.0,
					"lines": 120.0,
					"lines_read": 50.0,
					"longest_block_min": 95.0,
					"long_block": true,
					"over_budget": true
				}),
			)],
			projects: json!([
				project("octomind", 98.0, 30.0, 1.3, 120.0, 50.0),
				project("besydr", 22.0, 5.0, 0.3, 0.0, 0.0)
			]),
		},
		// Nothing changed, nothing flagged, one name that is not a string and
		// project totals that are not an array.
		"day-quiet" => CommandOutput::ReportPeriod {
			period: "day".to_string(),
			project: None,
			days: vec![day(
				"2026-12-09",
				json!([7, "260109-octomind-0900-quiet"]),
				json!([]),
				json!({
					"sessions": [
						{"code_min": 0.0, "wait_min": 0.0, "time_min": 0.0, "energy_dhe": 0.0, "lines": 0.0},
						{
							"turns": [],
							"code_min": 0.0,
							"wait_min": 0.0,
							"time_min": 0.0,
							"energy_dhe": 0.0,
							"lines": 0.0,
							"lines_read": 0.0
						}
					],
					"time_min": 0.0,
					"code_min": 0.0,
					"energy_dhe": 0.0,
					"budget_dhe": 3.0,
					"lines": 0.0,
					"lines_read": 0.0,
					"longest_block_min": 0.0,
					"long_block": false,
					"over_budget": false
				}),
			)],
			projects: json!({}),
		},
		// Two days for one project: the first over budget and deep-blocked, the
		// second clean.
		"week" => CommandOutput::ReportPeriod {
			period: "week".to_string(),
			project: Some("octomind".to_string()),
			days: vec![
				day(
					"2026-12-08",
					json!(["260108-octomind-0900-red-door"]),
					json!([project("octomind", 98.0, 30.0, 1.3, 120.0, 50.0)]),
					json!({
						"sessions": [{
							"turns": [{"active_min": 95.0, "code_min": 30.0, "wait_min": 3.0, "rubber_stamp": true}],
							"code_min": 30.0,
							"wait_min": 3.0,
							"time_min": 98.0,
							"energy_dhe": 1.3,
							"lines": 120.0,
							"lines_read": 50.0
						}],
						"time_min": 98.0,
						"code_min": 30.0,
						"energy_dhe": 1.3,
						"budget_dhe": 3.0,
						"lines": 120.0,
						"lines_read": 50.0,
						"longest_block_min": 95.0,
						"long_block": true,
						"over_budget": true
					}),
				),
				day(
					"2026-12-09",
					json!(["260109-besydr-0900-green-door"]),
					json!([project("besydr", 44.0, 10.0, 0.3, 0.0, 0.0)]),
					json!({
						"sessions": [{
							"turns": [{"active_min": 44.0, "code_min": 10.0, "wait_min": 0.0}],
							"code_min": 10.0,
							"wait_min": 0.0,
							"time_min": 44.0,
							"energy_dhe": 0.3,
							"lines": 0.0,
							"lines_read": 0.0
						}],
						"time_min": 44.0,
						"code_min": 10.0,
						"energy_dhe": 0.3,
						"budget_dhe": 3.0,
						"lines": 0.0,
						"lines_read": 0.0,
						"longest_block_min": 20.0,
						"long_block": false,
						"over_budget": false
					}),
				),
			],
			projects: json!([
				project("octomind", 98.0, 30.0, 1.3, 120.0, 50.0),
				project("besydr", 44.0, 10.0, 0.3, 0.0, 0.0)
			]),
		},
		// No interactive turns at all.
		"empty" => CommandOutput::ReportPeriod {
			period: "month".to_string(),
			project: None,
			days: Vec::new(),
			projects: json!([]),
		},
		_ => panic!("unknown render case: {case}"),
	}
}

/// The child side of `render`: prints one case and exits, so the frame can be
/// read. Markers keep libtest's own output out of it.
#[test]
fn render_child() {
	let Ok(case) = std::env::var(CASE_ENV) else {
		return;
	};
	crate::println!("@@begin@@");
	match case.as_str() {
		"other-variant" => display_report_period(&CommandOutput::Help { commands: Vec::new() }),
		other => display_report_period(&case_output(other)),
	}
	crate::println!("@@end@@");
}

fn render(case: &str) -> String {
	let mut command = Command::new(std::env::current_exe().expect("test binary path"));
	command
		.args(["--exact", CHILD, "--nocapture", "--test-threads", "1"])
		.env(CASE_ENV, case)
		.env("CLICOLOR_FORCE", "0")
		.env("TERM", "xterm-256color")
		.env("NO_COLOR", "1");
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

#[test]
fn a_day_lists_its_sessions_and_trips_every_flag() {
	let frame = render("day");
	assert!(!frame.contains('\x1b'), "colour was suppressed but escaped: {frame:?}");
	assert!(frame.contains("╭ /report · day"), "{frame}");
	// The session name is cut to the column width; the unicode one is not.
	assert!(frame.contains("260108-octomind-0900-red-door-longer-tha"), "{frame}");
	assert!(frame.contains("sessión-ünïcode-名前"), "{frame}");
	assert!(!frame.contains("260108-octomind-1100-without-timing"), "{frame}");
	// The first session's own cells: 1h 38m of human time, 42% of its lines read.
	assert!(frame.contains("1h 38m"), "{frame}");
	assert!(frame.contains("42%"), "{frame}");
	// Timesheet of the day and its flags.
	assert!(
		frame.contains("human  2h  code review 35m · dialog/behavior 1h 21m · waiting 4m"),
		"{frame}"
	);
	assert!(
		frame.contains("energy 1.60 of 3 DHE · 120 lines changed, 42% read"),
		"{frame}"
	);
	assert!(
		frame.contains("⚠ 2 large change(s) approved before even the agent's summary could be read"),
		"{frame}"
	);
	assert!(frame.contains("1h 35m deep block without a 10m break"), "{frame}");
	assert!(frame.contains("energy over the daily budget"), "{frame}");
	assert!(frame.contains("╰ ✓ /report · day · 2h"), "{frame}");
}

#[test]
fn a_day_without_changes_or_flags_shows_placeholders() {
	let frame = render("day-quiet");
	assert!(frame.contains("╭ /report · day"), "{frame}");
	assert!(frame.contains("260109-octomind-0900-quiet"), "{frame}");
	assert!(
		frame.contains("human  0m  code review 0m · dialog/behavior 0m · waiting 0m"),
		"{frame}"
	);
	assert!(frame.contains("energy 0.00 of 3 DHE · no code changed"), "{frame}");
	assert!(!frame.contains('⚠'), "nothing was flagged: {frame}");
	// Both sessions of the day carry zero cells and no read share to show.
	let rows: Vec<String> = frame
		.lines()
		.map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
		.filter(|line| line.ends_with("0m 0m 0.00 0 –"))
		.collect();
	assert_eq!(rows.len(), 2, "both sessions of the day: {frame}");
	// The first name is not a string, so its row has none.
	assert_eq!(rows[0], "│ 1 0 0m 0m 0.00 0 –", "{frame}");
	assert_eq!(rows[1], "│ 2 260109-octomind-0900-quiet 0 0m 0m 0.00 0 –", "{frame}");
	// Project totals that are not an array leave the header without rows.
	let header = frame
		.lines()
		.position(|line| line.contains("project"))
		.unwrap_or_else(|| panic!("no project header: {frame}"));
	assert!(
		frame
			.lines()
			.nth(header + 1)
			.is_some_and(|line| line.contains("code review")),
		"a project row followed the header: {frame}"
	);
	assert!(frame.contains("╰ ✓ /report · day · 0m"), "{frame}");
}

#[test]
fn a_period_lists_its_days_and_counts_the_days_that_tripped_each_flag() {
	let frame = render("week");
	assert!(frame.contains("╭ /report · week · octomind"), "{frame}");
	assert!(frame.contains("2026-12-08"), "{frame}");
	assert!(frame.contains("2026-12-09"), "{frame}");
	// Each day carries its own projects.
	assert!(frame.contains("octomind 1h 38m"), "{frame}");
	assert!(frame.contains("besydr 44m"), "{frame}");
	// Period totals over both days.
	assert!(
		frame.contains("human  2h 22m over 2 day(s)  code review 40m · dialog/behavior 1h 39m · waiting 3m"),
		"{frame}"
	);
	assert!(
		frame.contains("energy 1.60 DHE, 0.80 a day of 3 · 120 lines changed, 42% read"),
		"{frame}"
	);
	assert!(
		frame.contains("⚠ 1 large change(s) approved before even the agent's summary could be read"),
		"{frame}"
	);
	assert!(frame.contains("deep block without a 10m break on 1 day(s)"), "{frame}");
	assert!(frame.contains("energy over the daily budget on 1 day(s)"), "{frame}");
	assert!(frame.contains("╰ ✓ /report · week · octomind · 2h 22m"), "{frame}");
}

#[test]
fn a_period_without_turns_says_so_and_closes_empty() {
	let frame = render("empty");
	assert!(frame.contains("╭ /report · month"), "{frame}");
	assert!(frame.contains("No interactive turns recorded this month."), "{frame}");
	assert!(!frame.contains("project"), "{frame}");
	assert!(frame.contains("╰ ✓ /report · empty"), "{frame}");
}

/// Only a period report is drawn: any other output is left to its own renderer.
#[test]
fn another_output_is_not_drawn_as_a_period() {
	assert_eq!(render("other-variant"), "");
}
