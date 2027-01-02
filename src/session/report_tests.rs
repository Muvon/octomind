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

fn entry(user_request: &str, tools_used: &str) -> ReportEntry {
	ReportEntry {
		user_request: user_request.to_string(),
		cost: "0.01000".to_string(),
		tool_calls: 2,
		tools_used: tools_used.to_string(),
		task_time: "1.0s".to_string(),
		ai_time: "0.5s".to_string(),
		processing_time: "0.5s".to_string(),
		turn: None,
	}
}

fn report(entries: Vec<ReportEntry>) -> SessionReport {
	let total_requests = entries.len() as u32;
	SessionReport {
		entries,
		totals: ReportTotals {
			total_cost: 0.02,
			total_tool_calls: 4,
			total_task_time_ms: 2_000,
			total_ai_time_ms: 1_000,
			total_processing_time_ms: 1_000,
			total_requests,
		},
		turns: Vec::new(),
		opened_at: None,
		interactive: false,
	}
}

#[test]
fn tools_used_is_sorted_and_dash_when_empty() {
	assert_eq!(SessionReport::format_tools_used(&HashMap::new()), "-");

	let tools = HashMap::from([
		("shell".to_string(), 3u32),
		("read".to_string(), 1u32),
		("write".to_string(), 2u32),
	]);
	// Sorted so the same tool set always renders identically.
	assert_eq!(SessionReport::format_tools_used(&tools), "read(1), shell(3), write(2)");
}

#[test]
fn truncate_request_respects_the_cap_in_chars() {
	assert_eq!(SessionReport::truncate_request("short", 35), "short");
	// Exactly at the cap is untouched.
	let exact = "x".repeat(35);
	assert_eq!(SessionReport::truncate_request(&exact, 35), exact);

	let long = "y".repeat(100);
	let out = SessionReport::truncate_request(&long, 35);
	assert_eq!(out.chars().count(), 35);
	assert!(out.ends_with("..."));
}

#[test]
fn truncate_request_does_not_split_multibyte_chars() {
	// A byte-based slice would panic here.
	let long = "日".repeat(100);
	let out = SessionReport::truncate_request(&long, 35);
	assert_eq!(out.chars().count(), 35);
	assert!(out.starts_with('日'));
}

#[test]
fn escape_markdown_protects_table_cells() {
	let r = report(vec![]);
	// A raw pipe or newline in a cell would break the table layout.
	assert_eq!(r.escape_markdown("a|b"), "a\\|b");
	assert_eq!(r.escape_markdown("line1\nline2"), "line1 line2");
	assert_eq!(r.escape_markdown("crlf\r\n"), "crlf ");
}

#[test]
fn markdown_table_escapes_every_cell_it_renders() {
	let r = report(vec![entry("fix a|b bug", "shell|read(1)")]);
	let table = r.generate_markdown_table();
	let row = table.lines().find(|l| l.contains("fix a")).expect("entry row present");
	// The row keeps exactly the 8 pipes of a 7-column table — the two
	// pipes coming from the data are escaped, not counted as separators.
	assert_eq!(row.matches("\\|").count(), 2);
	assert_eq!(row.replace("\\|", "").matches('|').count(), 8);
	assert!(table.contains("**TOTAL**"));
}

#[test]
fn markdown_table_has_header_separator_and_one_row_per_entry() {
	let r = report(vec![entry("first", "read(1)"), entry("second", "-")]);
	let table = r.generate_markdown_table();
	let lines: Vec<&str> = table.lines().collect();
	// header + separator + 2 entries + totals
	assert_eq!(lines.len(), 5);
	assert!(lines[1].starts_with("|---"));
	assert!(lines[2].contains("first"));
	assert!(lines[3].contains("second"));
	assert!(lines[4].contains("**TOTAL**"));
}

#[test]
fn json_report_mirrors_entries_and_totals() {
	let r = report(vec![entry("do a thing", "read(1)")]);
	let json = r.to_json();
	assert_eq!(json["entries"].as_array().unwrap().len(), 1);
	assert_eq!(json["entries"][0]["user_request"], "do a thing");
	assert_eq!(json["totals"]["total_requests"], 1);
	assert_eq!(json["totals"]["total_tool_calls"], 4);
}

#[test]
fn plain_string_drops_markdown_markers() {
	let r = report(vec![entry("do a thing", "read(1)")]);
	let plain = r.to_plain_string();
	assert!(!plain.contains("**"));
	assert!(!plain.contains('|'));
	assert!(plain.contains("Session Usage Report"));
	assert!(plain.contains("do a thing"));
}

#[test]
fn empty_report_still_renders_a_table_and_summary() {
	let mut r = report(vec![]);
	r.totals.total_requests = 0;
	let md = r.to_markdown_string();
	assert!(md.contains("| **TOTAL** |"));
	assert!(md.contains("**0** requests"));
}

#[test]
fn generate_from_log_tracks_messages_commands_tools_cost_and_time() {
	let dir = tempfile::tempdir().expect("temp dir");
	let path = dir.path().join("report.jsonl.zst");
	let entries = [
		serde_json::json!({"role":"user","content":"build the report","timestamp":100}),
		serde_json::json!({
			"role":"assistant",
			"content":"working",
			"timestamp":102,
			"tool_calls":[{"name":"shell"},{"name":"view"}]
		}),
		serde_json::json!({
			"type":"STATS","timestamp":103,"total_cost":0.5,
			"total_api_time_ms":100,"total_tool_time_ms":30
		}),
		serde_json::json!({"type":"COMMAND","command":"/info","timestamp":110}),
		serde_json::json!({"type":"TOOL_CALL","tool_name":"schedule","timestamp":111}),
		serde_json::json!({
			"type":"SUMMARY","timestamp":112,
			"session_info":{
				"total_cost":1.0,"total_api_time_ms":160,"total_tool_time_ms":50
			}
		}),
		serde_json::json!({"role":"assistant","content":"done","timestamp":114}),
	];
	for entry in entries {
		crate::session::append_to_session_file(&path, &entry.to_string()).expect("append report frame");
	}

	let report = SessionReport::generate_from_log(path.to_str().unwrap()).expect("report");
	assert_eq!(report.entries.len(), 2);
	assert_eq!(report.entries[0].user_request, "build the report");
	assert_eq!(report.entries[0].tool_calls, 2);
	assert_eq!(report.entries[0].tools_used, "shell(1), view(1)");
	assert_eq!(report.entries[0].cost, "0.50000");
	assert_eq!(report.entries[1].user_request, "/info");
	assert_eq!(report.entries[1].tools_used, "schedule(1)");
	assert_eq!(report.totals.total_requests, 2);
	assert_eq!(report.totals.total_tool_calls, 3);
	assert!((report.totals.total_cost - 1.0).abs() < f64::EPSILON);
	assert_eq!(report.totals.total_ai_time_ms, 160);
	assert_eq!(report.totals.total_processing_time_ms, 50);
	assert_eq!(report.totals.total_task_time_ms, 7_000);
}

#[test]
fn generate_from_log_rejects_missing_or_invalid_zstd_files() {
	let dir = tempfile::tempdir().expect("temp dir");
	let missing = dir.path().join("missing.zst");
	assert!(SessionReport::generate_from_log(missing.to_str().unwrap()).is_err());

	let invalid = dir.path().join("invalid.zst");
	std::fs::write(&invalid, b"not zstd").unwrap();
	assert!(SessionReport::generate_from_log(invalid.to_str().unwrap()).is_err());
}

#[test]
fn generate_from_log_ignores_injected_user_turns_and_relogged_messages() {
	let dir = tempfile::tempdir().expect("temp dir");
	let path = dir.path().join("report.jsonl.zst");
	let real_turn = serde_json::json!({"role":"user","content":"fix the parser","timestamp":100});
	let assistant = serde_json::json!({
		"role":"assistant",
		"content":"on it",
		"timestamp":101,
		"tool_calls":[{"name":"shell"}]
	});
	let entries = [
		serde_json::json!({"role":"user","content":"<skill name=\"git\">body</skill>","timestamp":90}),
		real_turn.clone(),
		assistant.clone(),
		serde_json::json!({"role":"user","content":"<pay-attention>steer</pay-attention>","timestamp":102}),
		serde_json::json!({"role":"user","content":"<system-note>job done</system-note>","timestamp":103}),
		serde_json::json!({"role":"user","content":"<continuation>resume</continuation>","timestamp":104}),
		serde_json::json!({"type":"COMPRESSION_POINT","timestamp":105}),
		// Compression re-appends the surviving messages verbatim.
		real_turn,
		assistant,
	];
	for entry in entries {
		crate::session::append_to_session_file(&path, &entry.to_string()).expect("append report frame");
	}

	let report = SessionReport::generate_from_log(path.to_str().unwrap()).expect("report");
	assert_eq!(report.entries.len(), 1);
	assert_eq!(report.entries[0].user_request, "fix the parser");
	assert_eq!(report.entries[0].tool_calls, 1);
	assert_eq!(report.totals.total_requests, 1);
}

#[test]
fn truncate_request_flattens_indented_multiline_input() {
	let pasted = "        new file:   tests/integration.rs\n        modified:  src/lib.rs";
	assert_eq!(
		SessionReport::truncate_request(pasted, 30),
		"new file: tests/integration..."
	);
	assert_eq!(SessionReport::truncate_request("  spaced\n\nout  ", 30), "spaced out");
}

#[test]
fn generate_from_log_attributes_cost_per_request_via_stats_checkpoints() {
	let dir = tempfile::tempdir().expect("temp dir");
	let path = dir.path().join("report.jsonl.zst");
	let entries = [
		serde_json::json!({"role":"user","content":"first","timestamp":100}),
		serde_json::json!({"role":"assistant","content":"a","timestamp":101}),
		// Checkpoint written just before the next genuine user turn.
		serde_json::json!({
			"type":"STATS","timestamp":109,"total_cost":2.0,
			"total_api_time_ms":400,"total_tool_time_ms":100
		}),
		serde_json::json!({"role":"user","content":"second","timestamp":110}),
		serde_json::json!({"role":"assistant","content":"b","timestamp":111}),
		// Checkpoint written by `/report` itself, closing the in-flight request.
		serde_json::json!({
			"type":"STATS","timestamp":119,"total_cost":5.0,
			"total_api_time_ms":700,"total_tool_time_ms":250
		}),
	];
	for entry in entries {
		crate::session::append_to_session_file(&path, &entry.to_string()).expect("append report frame");
	}

	let report = SessionReport::generate_from_log(path.to_str().unwrap()).expect("report");
	assert_eq!(report.entries.len(), 2);
	assert_eq!(report.entries[0].cost, "2.00000");
	assert_eq!(report.entries[0].ai_time, format_duration(400));
	assert_eq!(report.entries[1].cost, "3.00000");
	assert_eq!(report.entries[1].ai_time, format_duration(300));
	assert_eq!(report.entries[1].processing_time, format_duration(150));
}

fn write_log(path: &std::path::Path, entries: &[serde_json::Value]) {
	for entry in entries {
		crate::session::append_to_session_file(path, &entry.to_string()).expect("append report frame");
	}
}

#[test]
fn generate_from_log_collects_turns_from_agent_activity_only() {
	let dir = tempfile::tempdir().expect("temp dir");
	let path = dir.path().join("report.jsonl.zst");
	write_log(
		&path,
		&[
			serde_json::json!({"role":"user","content":"fix the parser now","timestamp":100}),
			serde_json::json!({"role":"assistant","content":"on it","timestamp":110}),
			serde_json::json!({
				"role":"tool","timestamp":120,
				"content":"...\n-3:ab..4:cd (2 lines)\n+3:cT let a = 1;\n+4:Fd let b = 2;\n+5:HX let c = 3;"
			}),
			serde_json::json!({"role":"assistant","content":"done, three lines","timestamp":130}),
			serde_json::json!({"type":"COMMAND","command":"/info","timestamp":200}),
			// Checkpoint written at the next input: not agent activity.
			serde_json::json!({"type":"STATS","timestamp":300,"total_cost":0.1}),
			serde_json::json!({"role":"user","content":"thanks","timestamp":300}),
		],
	);

	let report = SessionReport::generate_from_log(path.to_str().unwrap()).expect("report");
	assert_eq!(
		report.turns,
		vec![
			Turn {
				input_at: 100,
				done_at: 130,
				words_in: 4,
				words_out: 5,
				diff_lines: 4,
			},
			Turn {
				input_at: 300,
				done_at: 300,
				words_in: 1,
				..Default::default()
			},
		]
	);
	let rows: Vec<Option<usize>> = report.entries.iter().map(|entry| entry.turn).collect();
	assert_eq!(rows, vec![Some(0), None, Some(1)]);
}

#[test]
fn turns_since_keeps_only_interactive_sessions_and_turns_after_the_cutoff() {
	let dir = tempfile::tempdir().expect("temp dir");
	let interactive = serde_json::json!({
		"type":"SUMMARY","timestamp":40,"session_info":{"interactive":true,"created_at":40}
	});
	write_log(
		&dir.path().join("b-today.jsonl.zst"),
		&[
			interactive.clone(),
			serde_json::json!({"role":"user","content":"yesterday","timestamp":50}),
			serde_json::json!({"role":"user","content":"today","timestamp":150}),
		],
	);
	write_log(
		&dir.path().join("a-old.jsonl.zst"),
		&[
			interactive,
			serde_json::json!({"role":"user","content":"old","timestamp":60}),
		],
	);
	// A tap run or one-shot `octomind run`: an agent wrote its prompt.
	write_log(
		&dir.path().join("c-agent.jsonl.zst"),
		&[serde_json::json!({"role":"user","content":"brief","timestamp":160})],
	);
	std::fs::write(dir.path().join("titles.json"), "{}").unwrap();

	let sessions = SessionReport::turns_since(dir.path(), 100).expect("scan");
	assert_eq!(sessions.len(), 1);
	assert_eq!(sessions[0].name, "b-today");
	assert_eq!(sessions[0].opened_at, Some(40));
	assert_eq!(sessions[0].turns.len(), 1);
	assert_eq!(sessions[0].turns[0].input_at, 150);
}

#[test]
fn project_of_reads_generated_names_and_keeps_custom_ones_whole() {
	assert_eq!(project_of("260926-backend-1407-29c0"), "backend");
	assert_eq!(project_of("260926-octomind-web-1345-ba55"), "octomind-web");
	assert_eq!(project_of("261206-octomind-web-1345-red-door"), "octomind-web");
	assert_eq!(project_of("261206-octomind-web-1345-red-door-2"), "octomind-web");
	assert_eq!(project_of("261206-backend-1407-session311"), "backend");
	assert_eq!(project_of("tap-content-social-326a0b"), "tap-content-social-326a0b");
	assert_eq!(project_of("release-notes"), "release-notes");
}

#[test]
fn used_since_subtracts_the_totals_of_the_snapshots_before_each_moment() {
	let dir = tempfile::tempdir().unwrap();
	let log = dir.path().join("long.jsonl.zst");
	let summary = crate::session::SessionInfo {
		total_cost: 0.25,
		main_cost: Some(0.25),
		input_tokens: 10,
		..Default::default()
	};
	let rows = [
		serde_json::json!({"type": "SUMMARY", "timestamp": 100, "session_info": summary}),
		serde_json::json!({
			"type": "STATS", "timestamp": 1_000, "total_cost": 1.0, "main_cost": 0.5,
			"input_tokens": 100, "output_tokens": 20,
		}),
		// A message row and a snapshot without a time say nothing about use.
		serde_json::json!({"role": "user", "content": "hi", "timestamp": 1_200}),
		serde_json::json!({"type": "STATS", "timestamp": "soon", "total_cost": 9.0, "input_tokens": 9_000}),
		serde_json::json!({
			"type": "STATS", "timestamp": 2_000, "total_cost": 3.0, "main_cost": 2.0,
			"input_tokens": 300, "output_tokens": 50, "cache_read_tokens": 1_000,
		}),
	];
	for row in rows {
		crate::session::append_to_session_file(&log, &row.to_string()).unwrap();
	}
	let now = UsageTotals {
		cost: 4.5,
		main_cost: Some(3.0),
		input_tokens: 400,
		output_tokens: 70,
		cache_read_tokens: 1_500,
		cache_write_tokens: 5,
		reasoning_tokens: 7,
	};

	let [whole, after_summary, after_first_stats, after_last_stats] =
		used_since(&log, now, [50, 500, 1_500, 2_500]).unwrap();
	// A moment before the first snapshot gets everything.
	assert_eq!(whole, now);
	assert_eq!(
		after_summary,
		UsageTotals {
			cost: 4.25,
			main_cost: Some(2.75),
			input_tokens: 390,
			..now
		}
	);
	assert_eq!(
		after_first_stats,
		UsageTotals {
			cost: 3.5,
			main_cost: Some(2.5),
			input_tokens: 300,
			output_tokens: 50,
			..now
		}
	);
	assert_eq!(
		after_last_stats,
		UsageTotals {
			cost: 1.5,
			main_cost: Some(1.0),
			input_tokens: 100,
			output_tokens: 20,
			cache_read_tokens: 500,
			..now
		}
	);

	// A session whose main-model cost is unknown has no main share in any period.
	let unknown_main = UsageTotals { main_cost: None, ..now };
	let [recent] = used_since(&log, unknown_main, [2_500]).unwrap();
	assert_eq!(recent.main_cost, None);
	assert_eq!(recent.cost, 1.5);
}

#[cfg(unix)]
#[test]
fn used_since_reuses_history_and_reads_only_appended_rows() {
	let dir = tempfile::tempdir().unwrap();
	let log = dir.path().join("long-lived.jsonl.zst");
	write_log(
		&log,
		&(1..=128)
			.map(|timestamp| serde_json::json!({"type": "STATS", "timestamp": timestamp, "input_tokens": timestamp}))
			.collect::<Vec<_>>(),
	);
	let now = UsageTotals {
		input_tokens: 300,
		main_cost: Some(3.0),
		..Default::default()
	};
	let mut history = UsageHistory::default();
	let check = |history: &mut UsageHistory<3>, since, expected| {
		let result = history.used_since(&log, now, since).unwrap();
		assert_eq!(result.map(|usage| usage.input_tokens), expected);
		result
	};
	check(&mut history, [1, 100, 200], [300, 201, 172]);
	USAGE_ROWS_READ.with(|rows| rows.set(0));
	for row in [
		serde_json::json!({"type": "STATS", "timestamp": 200, "input_tokens": 240}),
		serde_json::json!({"type": "SUMMARY", "timestamp": 180, "session_info": {"input_tokens": 220}}),
	] {
		crate::session::persistence::append_session_frame(&log, &row.to_string(), Some(&mut history.version)).unwrap();
	}
	let result = check(&mut history, [1, 100, 200], [300, 201, 80]);
	assert_eq!(result[2].main_cost, None);
	assert_eq!(USAGE_ROWS_READ.with(|rows| rows.get()), 2);
	check(&mut history, [0, 100, 199], [300, 201, 80]);
	assert_eq!(USAGE_ROWS_READ.with(|rows| rows.get()), 2);
	check(&mut history, [1, 100, 201], [300, 201, 60]);
	check(&mut history, [0, 100, 180], [300, 201, 172]);

	// A second writer is authoritative; the intervening change invalidates
	// the stamp even when our writer immediately follows it under the lock.
	write_log(
		&log,
		&[serde_json::json!({"type":"STATS", "timestamp":171,"input_tokens":260})],
	);
	crate::session::persistence::append_session_frame(&log, r#"{"type":"INFO"}"#, Some(&mut history.version)).unwrap();
	assert!(history.version.is_none());
	check(&mut history, [1, 100, 200], [300, 201, 40]);
	check(&mut UsageHistory::default(), [1, 100, 200], [300, 201, 40]);
}

#[cfg(unix)]
#[test]
fn usage_history_checks_same_size_rewrites_before_read_and_append() {
	use std::io::Write;
	use std::os::unix::fs::MetadataExt;

	let dir = tempfile::tempdir().unwrap();
	let log = dir.path().join("same-size-rewrite.jsonl.zst");
	let frame = |cost, tokens| {
		let row = serde_json::json!({"type":"STATS", "timestamp":1, "total_cost":cost, "input_tokens":tokens});
		zstd::encode_all(format!("{row}\n").as_bytes(), 1).unwrap()
	};
	let initial = frame(1, 100);
	let replacement = frame(2, 200);
	assert_eq!(initial.len(), replacement.len());
	std::fs::write(&log, &initial).unwrap();
	let now = UsageTotals {
		cost: 3.0,
		input_tokens: 300,
		..Default::default()
	};
	let read = |history: &mut UsageHistory<1>| {
		let [usage] = history.used_since(&log, now, [2]).unwrap();
		(usage.cost, usage.input_tokens)
	};
	let mut direct = UsageHistory::default();
	let mut tracked = UsageHistory::default();
	assert_eq!(read(&mut direct), (2.0, 200));
	assert_eq!(read(&mut tracked), (2.0, 200));

	let mut file = std::fs::OpenOptions::new().write(true).open(&log).unwrap();
	let before = file.metadata().unwrap();
	file.write_all(&replacement).unwrap();
	file.sync_data().unwrap();
	// Change times advance in kernel clock ticks: a rewrite within the tick of
	// the first write keeps its stamp, so touch the file until the tick passes.
	let after = loop {
		file.set_modified(before.modified().unwrap()).unwrap();
		let after = file.metadata().unwrap();
		if (after.ctime(), after.ctime_nsec()) != (before.ctime(), before.ctime_nsec()) {
			break after;
		}
	};
	assert_eq!(after.modified().unwrap(), before.modified().unwrap());
	assert_eq!(
		(after.dev(), after.ino(), after.len()),
		(before.dev(), before.ino(), before.len())
	);
	drop(file);

	let direct_usage = read(&mut direct);
	crate::session::persistence::append_session_frame(&log, r#"{"type":"INFO"}"#, Some(&mut tracked.version)).unwrap();
	assert_eq!((direct_usage, read(&mut tracked)), ((1.0, 100), (1.0, 100)));
}

#[test]
fn used_since_waits_for_the_locked_usage_snapshot() {
	use std::io::{Seek, SeekFrom, Write};
	use std::sync::mpsc::{self, RecvTimeoutError};
	use std::time::Duration;

	let dir = tempfile::tempdir().unwrap();
	let log = dir.path().join("usage.jsonl.zst");
	write_log(
		&log,
		&[serde_json::json!({"type":"STATS", "timestamp":0, "input_tokens":30})],
	);
	let frame = zstd::encode_all(
		b"{\"type\":\"STATS\",\"timestamp\":1,\"input_tokens\":40}\n".as_slice(),
		1,
	)
	.unwrap();
	let mut writer = std::fs::OpenOptions::new().write(true).open(&log).unwrap();
	writer.lock().unwrap();
	writer.seek(SeekFrom::End(0)).unwrap();
	let (started, start) = mpsc::sync_channel(0);
	let (finished, finish) = mpsc::channel();
	std::thread::scope(|scope| {
		let log = &log;
		scope.spawn(move || {
			started.send(()).unwrap();
			let now = UsageTotals {
				input_tokens: 100,
				..Default::default()
			};
			finished.send(used_since(log, now, [0, 1, 2])).unwrap();
		});
		start.recv().unwrap();
		let while_locked = finish.recv_timeout(Duration::from_millis(250));
		writer.write_all(&frame).unwrap();
		drop(writer);
		assert!(
			matches!(while_locked, Err(RecvTimeoutError::Timeout)),
			"usage returned while the writer held the lock: {while_locked:?}"
		);
		assert_eq!(
			finish.recv().unwrap().unwrap().map(|usage| usage.input_tokens),
			[100, 70, 60]
		);
	});
}

#[cfg(unix)]
#[test]
fn usage_history_handles_replacement_truncation_and_incomplete_rows() {
	use std::io::Write;
	let dir = tempfile::tempdir().unwrap();
	let log = dir.path().join("usage.jsonl.zst");
	let now = UsageTotals {
		input_tokens: 300,
		..Default::default()
	};
	let check = |history: &mut UsageHistory<1>, expected| {
		assert_eq!(
			history.used_since(&log, now, [u64::MAX]).unwrap()[0].input_tokens,
			expected
		);
	};
	let row = |input_tokens| serde_json::json!({"type":"STATS", "timestamp":0,"input_tokens":input_tokens});
	let mut history = UsageHistory::default();
	write_log(&log, &[row(200)]);
	check(&mut history, 100);
	let replacement = dir.path().join("replacement");
	write_log(&replacement, &[row(7), row(10)]);
	std::fs::rename(&replacement, &log).unwrap();
	check(&mut history, 290);

	std::fs::write(&log, []).unwrap();
	// Regrow past the old offset on the same inode, without a read in between.
	write_log(&log, &[row(9), row(20), row(30)]);
	check(&mut history, 270);
	std::fs::write(&log, []).unwrap();
	check(&mut history, 300);
	assert_eq!(history.offset, 0);
	write_log(&log, &[row(30)]);
	let bytes = zstd::encode_all(format!("{}\n", row(40)).as_bytes(), 1).unwrap();
	let mut file = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
	file.lock().unwrap();
	let split = bytes.len() - 3;
	file.write_all(&bytes[..split]).unwrap();
	// An interrupted writer leaves a torn frame but no lock.
	file.unlock().unwrap();
	check(&mut history, 270);
	assert!(history.version.is_none());
	file.write_all(&bytes[split..]).unwrap();
	drop(file);
	check(&mut history, 260);

	// A legacy last row is emitted at EOF but can later be continued by a frame.
	let legacy = zstd::encode_all(row(50).to_string().as_bytes(), 1).unwrap();
	let mut file = std::fs::OpenOptions::new().append(true).open(&log).unwrap();
	file.write_all(&legacy).unwrap();
	check(&mut history, 250);
	assert!(history.version.is_none());
	let same_row = zstd::encode_all(&b"junk\n"[..], 1).unwrap();
	file.write_all(&same_row).unwrap();
	check(&mut history, 260);
	file.write_all(b"not a zstd frame").unwrap();
	assert!(history.used_since(&log, now, [u64::MAX]).is_err());
}

#[test]
fn used_since_saturates_cost_when_resumed_totals_are_lower_than_snapshot() {
	let dir = tempfile::tempdir().unwrap();
	let log = dir.path().join("resumed.jsonl.zst");
	write_log(
		&log,
		&[serde_json::json!({
			"type": "STATS", "timestamp": 1_000, "total_cost": 5.0, "main_cost": 4.0,
			"input_tokens": 500, "output_tokens": 100
		})],
	);
	let now = UsageTotals {
		cost: 2.0,
		main_cost: Some(1.5),
		input_tokens: 200,
		output_tokens: 50,
		..Default::default()
	};

	let [recent] = used_since(&log, now, [2_000]).unwrap();
	assert_eq!(recent.cost, 0.0);
	assert_eq!(recent.main_cost, Some(0.0));
	assert_eq!(recent.input_tokens, 0);
	assert_eq!(recent.output_tokens, 0);
}

#[test]
fn used_since_returns_none_main_cost_when_earlier_spend_lacks_main_cost() {
	let dir = tempfile::tempdir().unwrap();
	let log = dir.path().join("legacy.jsonl.zst");
	// Pre-main_cost snapshot recorded spend without a main_cost field.
	write_log(
		&log,
		&[serde_json::json!({
			"type": "STATS", "timestamp": 1_000, "total_cost": 5.0,
			"input_tokens": 500, "output_tokens": 100
		})],
	);
	let now = UsageTotals {
		cost: 6.0,
		main_cost: Some(6.0),
		input_tokens: 600,
		output_tokens: 120,
		..Default::default()
	};

	let [recent] = used_since(&log, now, [2_000]).unwrap();
	assert!((recent.cost - 1.0).abs() < f64::EPSILON);
	assert_eq!(recent.main_cost, None);
	assert_eq!(recent.input_tokens, 100);
	assert_eq!(recent.output_tokens, 20);
}
