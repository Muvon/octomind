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

//! Tests for the `/report` session command: its error paths (a bad period,
//! extra arguments, the file-less session explanation) and period aggregation
//! over a sandboxed sessions directory — per-day grouping, project totals, the
//! `here` filter, and an unreadable log reported with a hint.

use super::*;

fn template_config() -> Config {
	let mut config: Config = toml::from_str(include_str!("../../../../../config-templates/default.toml"))
		.expect("parse default config template");
	config.build_role_map();
	config
}

/// Unwrap a handled error output into its message and hint context.
fn error_output(result: CommandResult) -> (String, serde_json::Value) {
	let CommandResult::HandledWithOutput(output) = result else {
		panic!("expected typed output");
	};
	let CommandOutput::Error { error, context } = *output else {
		panic!("expected an error output");
	};
	(error, context.expect("hint context attached"))
}

#[test]
fn unknown_period_reports_usage() {
	let session = ChatSession::for_tests(Vec::new());
	let (error, context) = error_output(handle_report(&session, &template_config(), &["fortnight"]).unwrap());
	assert!(error.contains("fortnight"), "{error}");
	assert!(
		context["hint"].as_str().expect("hint").contains("Usage: /report"),
		"{context}"
	);
}

#[test]
fn extra_arguments_report_usage() {
	let session = ChatSession::for_tests(Vec::new());
	let (error, _) = error_output(handle_report(&session, &template_config(), &["day", "here", "extra"]).unwrap());
	assert!(error.contains("day here extra"), "{error}");
}

#[test]
fn session_report_without_a_session_file_explains_auto_save() {
	let session = ChatSession::for_tests(Vec::new());
	let (error, context) = error_output(handle_report(&session, &template_config(), &[]).unwrap());
	assert!(error.contains("No session file"), "{error}");
	assert!(
		context["hint"].as_str().expect("hint").contains("auto-saved"),
		"{context}"
	);
}

/// Write one interactive session log into the sandboxed sessions directory.
fn write_session_log(dir: &std::path::Path, name: &str, lines: &[serde_json::Value]) {
	let jsonl: String = lines.iter().map(|line| format!("{line}\n")).collect();
	let compressed = zstd::stream::encode_all(jsonl.as_bytes(), 3).expect("compress a session log");
	std::fs::write(dir.join(format!("{name}.jsonl.zst")), compressed).expect("write a session log");
}

/// One session with a single turn: a user input, the agent's run, an optional
/// tool result naming `changed_lines` edited lines, and the SUMMARY a real log
/// carries (which is where `interactive` and the running totals come from).
fn session_log(at: u64, request: &str, changed_lines: usize, interactive: bool) -> Vec<serde_json::Value> {
	let mut lines = vec![
		serde_json::json!({ "role": "user", "content": request, "timestamp": at }),
		serde_json::json!({ "role": "assistant", "content": "done", "timestamp": at }),
	];
	if changed_lines > 0 {
		let body: Vec<String> = (1..=changed_lines).map(|n| format!("+{n}:ab written {n}")).collect();
		lines.push(serde_json::json!({ "role": "tool", "content": body.join("\n"), "timestamp": at }));
	}
	lines.push(serde_json::json!({
		"type": "SUMMARY",
		"timestamp": at,
		"session_info": { "interactive": interactive, "created_at": at, "total_cost": 0.25 }
	}));
	lines
}

/// Unwrap a period report into its parts.
fn period_output(result: CommandResult) -> (String, Option<String>, Vec<serde_json::Value>, Vec<serde_json::Value>) {
	let CommandResult::HandledWithOutput(output) = result else {
		panic!("expected typed output");
	};
	let CommandOutput::ReportPeriod {
		period,
		project,
		days,
		projects,
	} = *output
	else {
		panic!("expected a period report");
	};
	(
		period,
		project,
		days,
		projects.as_array().expect("projects serialize to an array").clone(),
	)
}

#[test]
#[serial_test::serial]
fn day_report_groups_turns_by_project_and_lists_the_days_sessions() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	let sessions_dir = crate::directories::get_sessions_dir().expect("sessions dir");
	let now = Local::now().timestamp() as u64;
	write_session_log(
		&sessions_dir,
		"260108-octomind-0900-red-door",
		&session_log(now, "first", 2, true),
	);
	write_session_log(
		&sessions_dir,
		"260108-octomind-1000-green-door",
		&session_log(now, "second", 3, true),
	);
	write_session_log(
		&sessions_dir,
		"260108-besydr-1100-red-door",
		&session_log(now, "third", 1, true),
	);
	// A piped session is not human time: /report counts what a person drove.
	write_session_log(
		&sessions_dir,
		"260108-octomind-1200-quiet-door",
		&session_log(now, "piped", 7, false),
	);

	let (period, project, days, projects) =
		period_output(handle_report(&ChatSession::for_tests(Vec::new()), &template_config(), &["day"]).unwrap());

	assert_eq!(period, "day");
	assert!(project.is_none(), "without `here` no project filters the report");
	assert_eq!(days.len(), 1, "only today has turns");
	assert_eq!(days[0]["date"], Local::now().date_naive().to_string());
	let names: Vec<&str> = days[0]["sessions"]
		.as_array()
		.expect("session list")
		.iter()
		.map(|name| name.as_str().expect("session name"))
		.collect();
	assert_eq!(
		names,
		vec![
			"260108-besydr-1100-red-door",
			"260108-octomind-0900-red-door",
			"260108-octomind-1000-green-door"
		],
		"the day lists its interactive sessions only, in session-name order"
	);
	let mut project_names: Vec<&str> = projects
		.iter()
		.map(|project| project["project"].as_str().expect("project name"))
		.collect();
	project_names.sort_unstable();
	assert_eq!(
		project_names,
		["besydr", "octomind"],
		"turns are grouped by the project the session name carries"
	);
}

#[test]
#[serial_test::serial]
fn day_report_here_keeps_only_the_working_directorys_project() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	let sessions_dir = crate::directories::get_sessions_dir().expect("sessions dir");
	let now = Local::now().timestamp() as u64;
	write_session_log(
		&sessions_dir,
		"260108-book-power-0900-red-door",
		&session_log(now, "here", 2, true),
	);
	write_session_log(
		&sessions_dir,
		"260108-other-1000-green-door",
		&session_log(now, "elsewhere", 4, true),
	);

	// Session names carry the project's directory name, so the project is the basename of the working directory.
	let workdir = tempfile::tempdir().expect("temp working directory");
	let project_dir = workdir.path().join("book-power");
	std::fs::create_dir(&project_dir).expect("project directory");
	crate::mcp::set_session_working_directory(project_dir);
	let (_, project, days, projects) = period_output(
		handle_report(
			&ChatSession::for_tests(Vec::new()),
			&template_config(),
			&["day", "here"],
		)
		.unwrap(),
	);
	// The thread-local outlives this test and is shared by every later test on the thread.
	crate::mcp::set_session_working_directory(std::env::current_dir().expect("current dir"));

	assert_eq!(project.as_deref(), Some("book-power"));
	assert_eq!(
		days[0]["sessions"],
		serde_json::json!(["260108-book-power-0900-red-door"])
	);
	assert_eq!(projects.len(), 1);
	assert_eq!(projects[0]["project"], "book-power");
}

#[test]
#[serial_test::serial]
fn month_report_covers_only_the_days_that_have_turns() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	let sessions_dir = crate::directories::get_sessions_dir().expect("sessions dir");
	let now = Local::now().timestamp() as u64;
	write_session_log(
		&sessions_dir,
		"260108-octomind-0900-red-door",
		&session_log(now, "first", 1, true),
	);

	let (period, _, days, projects) =
		period_output(handle_report(&ChatSession::for_tests(Vec::new()), &template_config(), &["month"]).unwrap());

	assert_eq!(period, "month");
	assert_eq!(
		days.len(),
		1,
		"the month's empty days are skipped, not listed as zero rows"
	);
	assert_eq!(days[0]["date"], Local::now().date_naive().to_string());
	assert_eq!(days[0]["timing"]["sessions"].as_array().expect("timing").len(), 1);
	assert_eq!(projects.len(), 1);
	assert_eq!(projects[0]["project"], "octomind");
}

#[test]
#[serial_test::serial]
fn an_unreadable_log_is_reported_with_a_hint_and_the_checkpoint_failure_is_survived() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	let mut session = ChatSession::for_tests(Vec::new());
	// A directory opens for appending as little as a corrupt log reads: both steps report, none panics.
	let unreadable = crate::directories::get_sessions_dir().expect("sessions dir");
	session.session.session_file = Some(unreadable);

	let (error, context) = error_output(handle_report(&session, &template_config(), &[]).unwrap());
	assert!(error.contains("Failed to generate report"), "{error}");
	assert!(
		context["hint"]
			.as_str()
			.expect("hint")
			.contains("exists and is readable"),
		"{context}"
	);
}
