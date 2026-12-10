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

//! What the terminal gets for `/status` and `/workflow`: the overview's agents,
//! jobs and monitors, the jobs and agents views, and every workflow answer.
//! Rendered in a child process so the frame can be asserted on.

use super::render_support;
use super::*;
use serde_json::json;

/// Selects the case the child renders.
const CASE_ENV: &str = "OCTOMIND_STATUS_RENDER_CASE";

/// Full path of the child test, as libtest names it.
const CHILD: &str = "session::chat::session::commands::display::status_tests::render_child";

fn status_output(case: &str) -> CommandOutput {
	let data = match case {
		"overview-busy" => json!({
			"view": "overview",
			"active": 3,
			"agents": [
				{
					"role": "developer",
					"id": "tap-developer-red-door",
					"elapsed_secs": 192,
					"cost": 0.0421,
					"last_action": "editing src/main.rs"
				},
				{}
			],
			"jobs": [{"server": "github", "state": "running", "elapsed_secs": 75, "label": "list issues"}],
			"monitors": [{"description": "cargo test", "elapsed_secs": 3725, "command": "cargo test --lib"}]
		}),
		// Something is active, but none of the three lists came back.
		"overview-active-only" => json!({"view": "overview", "active": 1}),
		"jobs" => json!({
			"view": "jobs",
			"jobs": [
				{
					"server": "github",
					"uri": "repo://octomind",
					"label": "list issues",
					"state": "running",
					"elapsed_secs": 75,
					"resource_status": "line one\nline two"
				},
				{}
			]
		}),
		"jobs-empty" => json!({"view": "jobs"}),
		"monitors-empty" => json!({"view": "monitors"}),
		// One monitor that ends with its timeout and one that runs until stopped.
		"monitors" => json!({
			"view": "monitors",
			"monitors": [
				{
					"id": "mon-timeout",
					"description": "watching the build log",
					"command": "tail -f build.log",
					"workdir": "/srv/project",
					"elapsed_secs": 3725,
					"flush_interval_secs": 5,
					"max_batch_bytes": 4096,
					"timeout_ms": 600000
				},
				{
					"id": "mon-persistent",
					"description": "watching the test log",
					"command": "cargo test --lib",
					"workdir": "/srv/project",
					"elapsed_secs": 45,
					"flush_interval_secs": 30,
					"max_batch_bytes": 65536
				}
			]
		}),
		"agents-list" => json!({
			"view": "agents",
			"total": 2,
			"running": [{
				"role": "developer",
				"id": "tap-developer-red-door",
				"elapsed_secs": 192,
				"tokens_input": 1200,
				"tokens_output": 340,
				"cost": 0.0421,
				"last_action": "editing src/main.rs"
			}],
			"finished": [{
				"role": "developer",
				"id": "tap-developer-old",
				"status": "queued",
				"ago_secs": 45,
				"tokens_input": 800,
				"tokens_output": 120
			}]
		}),
		"agents-detail" => json!({
			"view": "agents",
			"detail": {
				"id": "tap-developer-red-door",
				"source": "acme/taps",
				"role": "developer",
				"status": "queued",
				"elapsed_secs": 192,
				"workdir": "/tmp/work",
				"model": "openai:gpt-4o",
				"tokens_input": 1200,
				"tokens_output": 340,
				"cost": 0.0421,
				"last_action": "editing src/main.rs"
			}
		}),
		_ => panic!("unknown render case: {case}"),
	};
	CommandOutput::Status { data }
}

fn workflow_output(case: &str) -> CommandOutput {
	let data = match case {
		"workflow-list" => json!({
			"subcommand": "list",
			"workflows": [
				{"name": "review", "description": "review a diff"},
				{"name": "bare"}
			]
		}),
		"workflow-list-empty" => json!({"subcommand": "list", "workflows": []}),
		"workflow-show" => json!({
			"subcommand": "show",
			"name": "review",
			"source_tap": "acme/taps",
			"definition": "name = \"review\"\nsteps = []"
		}),
		// No definition and no source tap: both rows stay empty.
		"workflow-show-bare" => json!({"subcommand": "show", "name": "bare"}),
		"workflow-run" => json!({
			"subcommand": "run",
			"name": "review",
			"output": "step one done\nstep two done",
			"cost": 0.0123
		}),
		"workflow-run-bare" => json!({"subcommand": "run", "name": "review"}),
		"workflow-error" => json!({"subcommand": "error", "message": "no such workflow"}),
		// A subcommand the renderer does not know draws nothing.
		"workflow-unknown" => json!({"subcommand": "bogus"}),
		_ => panic!("unknown render case: {case}"),
	};
	CommandOutput::Workflow { data }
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
		"other-variant" => display_status(&CommandOutput::Help { commands: Vec::new() }),
		"workflow-other-variant" => display_workflow(&CommandOutput::Help { commands: Vec::new() }),
		other if other.starts_with("workflow-") => display_workflow(&workflow_output(other)),
		other => display_status(&status_output(other)),
	}
	crate::println!("@@end@@");
}

/// The frame of one case, drawn in a child process.
fn render(case: &str) -> String {
	render_support::render(CASE_ENV, CHILD, case, false)
}

#[test]
fn the_overview_names_every_agent_job_and_monitor() {
	let frame = render("overview-busy");
	assert!(!frame.contains('\x1b'), "colour was suppressed but escaped: {frame:?}");
	assert!(frame.contains("╭ /status · 3 active"), "{frame}");
	assert!(frame.contains("│ agents"), "{frame}");
	assert!(frame.contains("│   ● developer · 3m12s · $0.0421"), "{frame}");
	assert!(frame.contains("│     tap-developer-red-door"), "{frame}");
	assert!(frame.contains("│     ↳ editing src/main.rs"), "{frame}");
	// An agent that reports nothing falls back to the defaults.
	assert!(frame.contains("│   ● agent · 0m00s"), "{frame}");
	assert!(frame.contains("│     ?"), "{frame}");
	assert!(frame.contains("│ mcp jobs"), "{frame}");
	assert!(frame.contains("│   github · running · 1m15s"), "{frame}");
	assert!(frame.contains("│     list issues"), "{frame}");
	assert!(frame.contains("│ monitors"), "{frame}");
	assert!(frame.contains("│   cargo test · 1h02m"), "{frame}");
	assert!(frame.contains("│     cargo test --lib"), "{frame}");
	assert!(
		frame.contains("│ Full views: /status agents · /status monitors · /status jobs"),
		"{frame}"
	);
	assert!(frame.contains("╰ ✓ /status · 3 active"), "{frame}");
}

#[test]
fn an_active_overview_without_lists_has_no_sections() {
	let frame = render("overview-active-only");
	assert!(frame.contains("╭ /status · 1 active"), "{frame}");
	assert!(!frame.contains("│ agents"), "{frame}");
	assert!(!frame.contains("│ mcp jobs"), "{frame}");
	assert!(!frame.contains("│ monitors"), "{frame}");
	assert!(frame.contains("╰ ✓ /status · 1 active"), "{frame}");
}

#[test]
fn the_jobs_view_shows_each_jobs_resource_and_current_output() {
	let frame = render("jobs");
	assert!(frame.contains("╭ /status jobs · 2 active"), "{frame}");
	assert!(frame.contains("│ github · 1m15s"), "{frame}");
	assert!(frame.contains("│   resource  repo://octomind"), "{frame}");
	assert!(frame.contains("│   task      list issues"), "{frame}");
	assert!(frame.contains("│   state     running"), "{frame}");
	assert!(frame.contains("│ current output"), "{frame}");
	assert!(frame.contains("│   line one"), "{frame}");
	assert!(frame.contains("│   line two"), "{frame}");
	// A job that reports nothing keeps the row defaults.
	assert!(frame.contains("│ mcp · 0m00s"), "{frame}");
	assert!(frame.contains("│   resource  ?"), "{frame}");
	assert!(frame.contains("│   task      job"), "{frame}");
	assert!(frame.contains("╰ ✓ /status jobs · 2 active"), "{frame}");
}

#[test]
fn the_jobs_and_monitors_views_say_when_nothing_is_active() {
	let jobs = render("jobs-empty");
	assert!(jobs.contains("╭ /status jobs · 0 active"), "{jobs}");
	assert!(jobs.contains("│ No active MCP resource-backed jobs."), "{jobs}");
	assert!(jobs.contains("╰ ✓ /status jobs · 0 active"), "{jobs}");

	let monitors = render("monitors-empty");
	assert!(monitors.contains("╭ /status monitors · 0 active"), "{monitors}");
	assert!(monitors.contains("│ No active command monitors."), "{monitors}");
	assert!(monitors.contains("╰ ✓ /status monitors · 0 active"), "{monitors}");
}

#[test]
fn the_monitors_view_shows_each_monitors_settings_and_its_lifetime() {
	let frame = render("monitors");
	assert!(frame.contains("╭ /status monitors · 2 active"), "{frame}");
	// Each monitor draws its own settings rows under its section.
	assert!(frame.lines().any(|line| line == "│   id        mon-timeout"), "{frame}");
	assert!(
		frame.lines().any(|line| line == "│   id        mon-persistent"),
		"{frame}"
	);
	// The monitor that ends with its timeout says how long it lives; the other
	// one runs until it is stopped.
	assert!(frame.lines().any(|line| line == "│   lifetime  600000ms"), "{frame}");
	assert!(frame.lines().any(|line| line == "│   lifetime  persistent"), "{frame}");
	assert!(frame.contains("╰ ✓ /status monitors · 2 active"), "{frame}");
}

#[test]
fn the_agents_view_lists_running_and_recent_runs() {
	let frame = render("agents-list");
	assert!(frame.contains("╭ /status agents · 1 running · 1 recent"), "{frame}");
	assert!(frame.contains("│ running"), "{frame}");
	assert!(frame.contains("│   ● developer  3m12s"), "{frame}");
	assert!(frame.contains("│     tap-developer-red-door"), "{frame}");
	assert!(frame.contains("│     1.2k in 340 out · $0.0421"), "{frame}");
	assert!(frame.contains("│     ↳ editing src/main.rs"), "{frame}");
	assert!(frame.contains("│ recent"), "{frame}");
	// A state the renderer does not know still gets a glyph, and a run without
	// a cost leaves the cost off.
	assert!(frame.contains("│   • developer  queued · 45s ago"), "{frame}");
	assert!(frame.contains("│     tap-developer-old"), "{frame}");
	assert!(frame.contains("│     800 in 120 out"), "{frame}");
	assert!(frame.contains("╰ ✓ /status agents · 2 total"), "{frame}");
}

#[test]
fn the_agents_detail_card_shows_what_the_run_reports() {
	let frame = render("agents-detail");
	assert!(frame.contains("╭ /status agents · tap-developer-red-door"), "{frame}");
	assert!(frame.contains("source   acme/taps"), "{frame}");
	assert!(frame.contains("• queued · 3m12s"), "{frame}");
	assert!(frame.contains("workdir  /tmp/work"), "{frame}");
	assert!(frame.contains("model    openai:gpt-4o"), "{frame}");
	assert!(frame.contains("tokens   1.2k in · 340 out"), "{frame}");
	assert!(frame.contains("cost     $0.0421"), "{frame}");
	assert!(frame.contains("last     editing src/main.rs"), "{frame}");
	assert!(frame.contains("╰ ✓ /status agents · queued"), "{frame}");
}

#[test]
fn the_workflow_list_names_every_installed_workflow() {
	let frame = render("workflow-list");
	assert!(frame.contains("╭ /workflow · tap workflows"), "{frame}");
	assert!(frame.contains("│   review  review a diff"), "{frame}");
	// A workflow without a description still gets its padded row.
	assert!(frame.contains("│   bare    "), "{frame}");
	assert!(frame.contains("╰ ✓ /workflow · 2 available"), "{frame}");

	let empty = render("workflow-list-empty");
	assert!(empty.contains("╭ /workflow · tap workflows"), "{empty}");
	assert!(
		empty.contains("│ No tap workflows installed. Add a tap with `octomind tap user/repo`."),
		"{empty}"
	);
	assert!(empty.contains("╰ ✓ /workflow · 0 available"), "{empty}");
}

#[test]
fn a_workflow_definition_is_printed_line_by_line() {
	let frame = render("workflow-show");
	assert!(frame.contains("╭ /workflow · review"), "{frame}");
	assert!(frame.contains("│ name = \"review\""), "{frame}");
	assert!(frame.contains("│ steps = []"), "{frame}");
	assert!(frame.contains("╰ ✓ /workflow · from acme/taps, not run"), "{frame}");

	// Without a definition and without a source tap both stay empty.
	let bare = render("workflow-show-bare");
	assert!(bare.contains("╭ /workflow · bare"), "{bare}");
	// The source tap is empty here, so only the stable part of the close is pinned.
	let close = bare
		.lines()
		.find(|line| line.starts_with("╰ ✓ /workflow"))
		.unwrap_or_else(|| panic!("no close line: {bare}"));
	assert!(close.ends_with(", not run"), "{bare}");
}

#[test]
fn a_workflow_run_prints_its_output_and_what_it_cost() {
	let frame = render("workflow-run");
	assert!(frame.contains("╭ /workflow · review"), "{frame}");
	assert!(frame.contains("│ step one done"), "{frame}");
	assert!(frame.contains("│ step two done"), "{frame}");
	assert!(frame.contains("╰ ✓ /workflow · $0.0123"), "{frame}");

	// Without output and without a cost the block is only opened and closed.
	let bare = render("workflow-run-bare");
	assert!(bare.contains("╭ /workflow · review"), "{bare}");
	assert!(bare.contains("╰ ✓ /workflow"), "{bare}");
}

#[test]
fn a_failed_workflow_closes_with_its_message() {
	let frame = render("workflow-error");
	assert!(frame.contains("╭ /workflow"), "{frame}");
	assert!(frame.contains("╰ ✗ /workflow · no such workflow"), "{frame}");
}

/// Only a status and only a workflow answer are drawn by these two: any other
/// output is left to its own renderer, and an unknown subcommand draws nothing.
#[test]
fn nothing_is_drawn_for_another_output_or_an_unknown_subcommand() {
	assert_eq!(render("other-variant"), "");
	assert_eq!(render("workflow-other-variant"), "");
	assert_eq!(render("workflow-unknown"), "");
}
