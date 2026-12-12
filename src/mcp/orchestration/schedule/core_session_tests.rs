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

//! Session-loop helper tests for the schedule core: idle detection, idle and
//! due flushing against the real session inbox, snapshot persistence/restore
//! through the zstd session log, every `next_schedule_sleep` arm, and the
//! add/edit validation arms the tool tests do not reach.

use super::*;
use crate::directories::test_support::SharedDataDir;
use serial_test::serial;

const WAIT: std::time::Duration = std::time::Duration::from_secs(2);

fn test_config() -> crate::config::Config {
	toml::from_str(include_str!("../../../../config-templates/default.toml")).expect("default config")
}

fn call(params: serde_json::Value) -> McpToolCall {
	McpToolCall {
		tool_name: "schedule".to_string(),
		parameters: params,
		tool_id: "sched-session-test".to_string(),
	}
}

fn extract_id(text: &str) -> String {
	let start = text.find('[').expect("id bracket in add response") + 1;
	let end = text[start..].find(']').expect("closing bracket") + start;
	text[start..end].to_string()
}

/// Drain every entry (time and idle mode) from the CLI-global store so
/// serial global-store tests cannot leak state into each other.
fn drain_global_store() {
	let store = get_store();
	loop {
		let popped = {
			let mut guard = store.lock().unwrap();
			guard.pop_due().or_else(|| guard.pop_idle())
		};
		if popped.is_none() {
			return;
		}
	}
}

fn register_running_tap_job(id: &str, running: bool) {
	let (cancel_tx, _keep_alive) = tokio::sync::watch::channel(false);
	crate::session::tap_runs::register_job(crate::session::tap_runs::TapJob {
		mode: Default::default(),
		id: id.to_string(),
		role: "developer:general".to_string(),
		workdir: "/tmp".to_string(),
		started_at: std::time::SystemTime::UNIX_EPOCH,
		error: None,
		status: Arc::new(std::sync::RwLock::new(if running {
			crate::session::tap_runs::TapJobStatus::Running
		} else {
			crate::session::tap_runs::TapJobStatus::Done
		})),
		cancel_tx,
		live: Arc::new(std::sync::RwLock::new(crate::session::tap_runs::TapLiveState::default())),
	});
}

// ---------------------------------------------------------------------------
// is_session_idle
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_is_session_idle_walks_every_busy_source() {
	crate::session::context::with_session_id("sched-idle-probe".to_string(), async {
		crate::session::inbox::init_inbox_for_session();
		crate::session::tap_runs::init_for_session();

		assert!(is_session_idle(), "fresh session must be idle");

		// Running tap-run keeps the session busy.
		register_running_tap_job("sched-idle-tap", true);
		assert!(!is_session_idle());
		crate::session::tap_runs::clear_for_session(&"sched-idle-probe".to_string());
		assert!(is_session_idle(), "clearing taps restores idle");

		// Pending watched shell job keeps the session busy.
		crate::session::background_jobs::register_for_session(
			"sched-idle-probe",
			"test-mcp",
			"file:///tmp/sched-idle-job",
			"job",
		);
		assert!(!is_session_idle());
		crate::session::background_jobs::clear_for_session("sched-idle-probe");
		assert!(is_session_idle(), "clearing watched jobs restores idle");

		crate::session::inbox::clear_inbox_for_session(&"sched-idle-probe".to_string());
		crate::session::context::clear_schedule_storage(&"sched-idle-probe".to_string());
	})
	.await;
}

// ---------------------------------------------------------------------------
// flush_idle_to_inbox / flush_due_to_inbox against the real inbox
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_flush_idle_waits_for_idle_then_consumes_and_reschedules() {
	crate::session::context::with_session_id("sched-idle-flush".to_string(), async {
		crate::session::inbox::init_inbox_for_session();
		crate::session::tap_runs::init_for_session();

		// One-shot idle entry + repeating idle entry.
		let one_shot = execute_schedule_tool(&call(serde_json::json!({
			"command": "add",
			"message": "one shot at idle"
		})))
		.await
		.expect("add one-shot idle");
		assert!(!one_shot.is_error());
		let repeating = execute_schedule_tool(&call(serde_json::json!({
			"command": "add",
			"message": "every idle",
			"every": "idle"
		})))
		.await
		.expect("add repeating idle");
		assert!(!repeating.is_error());
		assert!(repeating.extract_content().contains("Repeats: every idle"));

		// Busy session: flush is a no-op, entries stay queued, inbox stays empty.
		register_running_tap_job("sched-idle-flush-tap", true);
		flush_idle_to_inbox(&test_config());
		assert!(has_pending_idle_schedules(), "busy session must not flush");
		assert!(!crate::session::inbox::has_inbox_messages());
		crate::session::tap_runs::clear_for_session(&"sched-idle-flush".to_string());

		// Idle session: both entries fire; the repeating one is re-added.
		flush_idle_to_inbox(&test_config());
		assert!(
			has_pending_idle_schedules(),
			"repeating idle entry must be re-added after firing"
		);
		let first = crate::session::inbox::try_pop_inbox_message().expect("first message");
		assert!(matches!(
			first.source,
			crate::session::inbox::InboxSource::Schedule { .. }
		));
		assert_eq!(first.content, "one shot at idle");
		let second = crate::session::inbox::try_pop_inbox_message().expect("second message");
		assert_eq!(second.content, "every idle");

		// A later idle transition fires the surviving repeating entry again.
		flush_idle_to_inbox(&test_config());
		let repeated = crate::session::inbox::try_pop_inbox_message().expect("repeating idle message fires again");
		assert_eq!(repeated.content, "every idle");
		assert!(!crate::session::inbox::has_inbox_messages());

		// The surviving entry is the repeating one; remove it to clean up.
		let listing = render_pending_entries().expect("repeating entry listed");
		assert!(listing.contains("🔁 Repeats every idle"), "{listing}");
		let id = extract_id(&listing);
		let removed = execute_schedule_tool(&call(serde_json::json!({
			"command": "remove",
			"id": id
		})))
		.await
		.expect("remove");
		assert!(!removed.is_error());

		crate::session::inbox::clear_inbox_for_session(&"sched-idle-flush".to_string());
		crate::session::context::clear_schedule_storage(&"sched-idle-flush".to_string());
	})
	.await;
}

#[tokio::test]
async fn test_flush_due_pushes_into_session_inbox_and_persists_snapshot() {
	crate::session::context::with_session_id("sched-due-flush".to_string(), async {
		crate::session::inbox::init_inbox_for_session();

		let added = execute_schedule_tool(&call(serde_json::json!({
			"command": "add",
			"message": "due now",
			"when": "now"
		})))
		.await
		.expect("add due entry");
		assert!(!added.is_error());

		flush_due_to_inbox(&test_config());
		assert!(!has_pending_schedules(), "one-shot due entry is consumed");
		let msg = crate::session::inbox::try_pop_inbox_message().expect("due message injected");
		assert_eq!(msg.content, "due now");
		assert!(matches!(
			msg.source,
			crate::session::inbox::InboxSource::Schedule { .. }
		));

		crate::session::inbox::clear_inbox_for_session(&"sched-due-flush".to_string());
		crate::session::context::clear_schedule_storage(&"sched-due-flush".to_string());
	})
	.await;
}

/// Outside a session the global store is used; inbox pushes are dropped and
/// persistence is a no-op, but due entries are still consumed.
#[serial]
#[tokio::test]
async fn test_flush_due_to_inbox_outside_session_uses_global_store() {
	drain_global_store();
	let store = get_store();
	let entry = ScheduleEntry::new(
		"schedule1".into(),
		"global one-shot".to_string(),
		ScheduleAction::Message {
			message: "fire and forget".to_string(),
		},
		chrono::Local::now(),
		None,
	);
	store.lock().unwrap().add(entry);
	assert!(has_pending_schedules());

	flush_due_to_inbox(&test_config());
	assert!(!has_pending_schedules(), "global due entry must be consumed");
	drain_global_store();
}

// ---------------------------------------------------------------------------
// next_schedule_sleep — all four (duration, session) arms
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_next_schedule_sleep_timer_and_notify_arms_in_session() {
	crate::session::context::with_session_id("sched-sleep".to_string(), async {
		// (Some(d), Some(sid)): a due entry resolves via the timer arm.
		let store = crate::session::context::get_schedule_storage(&"sched-sleep".to_string());
		store.lock().unwrap().add(ScheduleEntry::new(
			"schedule2".into(),
			String::new(),
			ScheduleAction::Message {
				message: "due".to_string(),
			},
			chrono::Local::now(),
			None,
		));
		tokio::time::timeout(WAIT, next_schedule_sleep())
			.await
			.expect("due entry must resolve the sleep");

		// (None, Some(sid)): empty store waits for a schedule-change notify.
		// notify_one stores a permit, so the notified() future returns at once.
		crate::session::context::get_schedule_notify(&"sched-sleep".to_string()).notify_one();
		tokio::time::timeout(WAIT, next_schedule_sleep())
			.await
			.expect("stored notify permit must resolve the sleep");

		crate::session::context::clear_schedule_storage(&"sched-sleep".to_string());
		crate::session::context::clear_schedule_notify(&"sched-sleep".to_string());
	})
	.await;
}

#[tokio::test]
async fn test_next_due_in_reads_the_session_store() {
	crate::session::context::with_session_id("sched-next-due".to_string(), async {
		assert_eq!(next_due_in(), None, "an empty store has no known wake");

		let store = crate::session::context::get_schedule_storage(&"sched-next-due".to_string());
		store.lock().unwrap().add(ScheduleEntry::new(
			"schedule3".into(),
			String::new(),
			ScheduleAction::Message {
				message: "later".to_string(),
			},
			chrono::Local::now() + chrono::Duration::seconds(1_200),
			None,
		));
		let wake = next_due_in().expect("the entry is a known wake");
		assert!(
			wake > std::time::Duration::from_secs(1_100) && wake <= std::time::Duration::from_secs(1_200),
			"got {:?}",
			wake
		);

		crate::session::context::clear_schedule_storage(&"sched-next-due".to_string());
	})
	.await;
}

/// The two no-session arms share the process-global store, so they are serial
/// and drain it before and after.
#[serial]
#[tokio::test]
async fn test_next_schedule_sleep_no_session_arms() {
	drain_global_store();

	// (Some(d), None): a due global entry resolves via plain sleep.
	get_store().lock().unwrap().add(ScheduleEntry::new(
		"schedule4".into(),
		String::new(),
		ScheduleAction::Message {
			message: "global due".to_string(),
		},
		chrono::Local::now(),
		None,
	));
	tokio::time::timeout(WAIT, next_schedule_sleep())
		.await
		.expect("global due entry must resolve the sleep");
	drain_global_store();

	// (None, None): empty store + no session — the future must never resolve.
	let elapsed = tokio::time::timeout(std::time::Duration::from_millis(100), async {
		next_schedule_sleep().await;
	})
	.await;
	assert!(elapsed.is_err(), "empty global store must stay pending");
}

// ---------------------------------------------------------------------------
// Snapshot restore
// ---------------------------------------------------------------------------

#[serial]
#[tokio::test]
async fn test_restore_schedule_round_trip_through_session_log() {
	let _data_dir = SharedDataDir::new();
	let session = "sched-restore-roundtrip".to_string();

	let entries = vec![
		ScheduleEntry::new(
			"schedule5".into(),
			"poll ci".to_string(),
			ScheduleAction::Message {
				message: "check the build".to_string(),
			},
			chrono::Local::now() + chrono::Duration::seconds(300),
			Some(600),
		),
		ScheduleEntry::new_idle(
			"schedule6".into(),
			"wrap up".to_string(),
			ScheduleAction::Message {
				message: "finish the task".to_string(),
			},
			false,
		),
	];
	crate::session::logger::log_schedule_snapshot(&session, &entries).expect("write snapshot");

	let log = crate::session::logger::get_session_log_path(&session).expect("log path");
	let loaded = crate::session::persistence::load_session_with_runtime_state(&log).expect("load");
	restore_schedule(&session, loaded.schedule.expect("schedule in the log"));

	let storage = crate::session::context::get_schedule_storage(&session);
	let restored = storage.lock().unwrap().entries().to_vec();
	assert_eq!(restored.len(), 2, "both entries must be restored");
	assert!(restored
		.iter()
		.any(|e| e.description == "poll ci" && e.interval_secs == Some(600)));
	assert!(restored
		.iter()
		.any(|e| e.description == "wrap up" && e.trigger_mode == TriggerMode::Idle));

	crate::session::context::clear_schedule_storage(&session);
}

// ---------------------------------------------------------------------------
// add/edit validation arms and list rendering not covered by tool tests
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_add_rejects_idle_mix_zero_and_invalid_every() {
	crate::session::context::with_session_id("sched-add-validation".to_string(), async {
		for (params, expect) in [
			(
				serde_json::json!({"command": "add", "message": "x", "when": "in 5m", "every": "idle"}),
				"cannot combine a time-based 'when' with idle scheduling",
			),
			(
				serde_json::json!({"command": "add", "message": "x", "when": "idle", "every": "10m"}),
				"cannot combine time-based 'every' with idle scheduling",
			),
			(
				serde_json::json!({"command": "add", "message": "x", "every": "10m"}),
				"missing required parameter 'when'",
			),
			(
				serde_json::json!({"command": "add", "message": "x", "when": "in 5m", "every": "0s"}),
				"must be greater than zero",
			),
			(
				serde_json::json!({"command": "add", "message": "x", "when": "in 5m", "every": "5x"}),
				"invalid 'every' value",
			),
			(
				serde_json::json!({"command": 5}),
				"'command' must be a non-empty string",
			),
			(
				serde_json::json!({"command": "add", "message": "x", "when": 7}),
				"'when' must be a non-empty string",
			),
			(
				serde_json::json!({"command": "add", "message": "x", "when": "in 5m",
					"every": 600}),
				"'every' must be a string",
			),
		] {
			let result = execute_schedule_tool(&call(params.clone()))
				.await
				.expect("tool returns a result");
			assert!(result.is_error(), "expected error for {params}");
			assert!(
				result.extract_content().contains(expect),
				"error for {params} should mention '{expect}', got: {}",
				result.extract_content()
			);
		}
		assert!(!has_pending_schedules(), "no entry may be created by errors");

		crate::session::context::clear_schedule_storage(&"sched-add-validation".to_string());
	})
	.await;
}

#[tokio::test]
async fn test_edit_when_and_every_clearing_and_validation() {
	crate::session::context::with_session_id("sched-edit-validation".to_string(), async {
		let added = execute_schedule_tool(&call(serde_json::json!({
			"command": "add",
			"message": "original",
			"when": "in 10m",
			"every": "5m"
		})))
		.await
		.expect("add repeating");
		let id = extract_id(&added.extract_content());

		// Invalid `when` and invalid/zero `every` are rejected up front.
		for (params, expect) in [
			(
				serde_json::json!({"command": "edit", "id": id, "when": "in potato"}),
				"invalid 'when' value",
			),
			(
				serde_json::json!({"command": "edit", "id": id, "every": "0s"}),
				"must be greater than zero",
			),
			(
				serde_json::json!({"command": "edit", "id": id, "every": "nope"}),
				"invalid 'every' value",
			),
			(
				serde_json::json!({"command": "edit", "id": 3, "message": "x"}),
				"'id' must be a non-empty string",
			),
		] {
			let result = execute_schedule_tool(&call(params.clone()))
				.await
				.expect("tool returns a result");
			assert!(result.is_error(), "expected error for {params}");
			assert!(
				result.extract_content().contains(expect),
				"error for {params} should mention '{expect}', got: {}",
				result.extract_content()
			);
		}

		// Editing `when` moves the trigger time.
		let edited = execute_schedule_tool(&call(serde_json::json!({
			"command": "edit",
			"id": id,
			"when": "in 1h"
		})))
		.await
		.expect("edit when");
		assert!(!edited.is_error(), "{}", edited.extract_content());

		// `every=none` clears the repeat interval.
		let cleared = execute_schedule_tool(&call(serde_json::json!({
			"command": "edit",
			"id": id,
			"every": "none"
		})))
		.await
		.expect("edit every none");
		assert!(!cleared.is_error());
		let listing = render_pending_entries().expect("entry listed");
		assert!(!listing.contains("Repeats"), "interval cleared: {listing}");

		crate::session::context::clear_schedule_storage(&"sched-edit-validation".to_string());
	})
	.await;
}

#[tokio::test]
async fn test_render_pending_entries_formats_idle_truncation_and_repeats() {
	crate::session::context::with_session_id("sched-render".to_string(), async {
		// Idle entry without description, with an over-long message whose
		// 80-byte cut lands mid-multibyte-char (79 ASCII bytes + ééé).
		let long_message = "x".repeat(79) + "ééé";
		let added = execute_schedule_tool(&call(serde_json::json!({
			"command": "add",
			"message": long_message,
			"every": "idle"
		})))
		.await
		.expect("add idle repeating");
		assert!(!added.is_error());

		let listing = render_pending_entries().expect("entries rendered");
		assert!(listing.contains("(no description)"), "{listing}");
		assert!(listing.contains("idle (when idle)"), "idle trigger format: {listing}");
		assert!(listing.contains("…"), "long message preview truncated: {listing}");
		assert!(listing.contains("🔁 Repeats every idle"), "{listing}");
		// The preview must cut on a char boundary: no replacement bytes rendered.
		assert!(!listing.contains('\u{FFFD}'));

		// Time-mode repeat suffix.
		let time_entry = execute_schedule_tool(&call(serde_json::json!({
			"command": "add",
			"message": "tick",
			"when": "in 30m",
			"every": "1h 30m"
		})))
		.await
		.expect("add time repeating");
		assert!(
			time_entry.extract_content().contains("Repeats: every 1h 30m"),
			"{}",
			time_entry.extract_content()
		);
		let listing = render_pending_entries().expect("entries rendered");
		assert!(listing.contains("🔁 Repeats every 1h 30m"), "{listing}");

		crate::session::context::clear_schedule_storage(&"sched-render".to_string());
	})
	.await;
}

#[tokio::test]
async fn test_edit_transitions_between_idle_and_time_modes_and_rejects_mismatches() {
	let sid = "sched-edit-mode-transitions".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		// Start with a one-shot idle entry.
		let added = execute_schedule_tool(&call(serde_json::json!({
			"command": "add",
			"message": "check status"
		})))
		.await
		.expect("add one-shot idle");
		assert!(!added.is_error(), "{}", added.extract_content());
		let id = extract_id(&added.extract_content());
		assert!(has_pending_idle_schedules());
		assert_eq!(next_due_in(), None);

		// Reject time-based `every` on an idle entry without a time `when` (no mutation).
		let bad_every = execute_schedule_tool(&call(serde_json::json!({
			"command": "edit",
			"id": id,
			"description": "must not apply",
			"every": "10m"
		})))
		.await
		.expect("tool result");
		assert!(bad_every.is_error(), "{}", bad_every.extract_content());
		assert!(
			bad_every.extract_content().contains("idle entry"),
			"{}",
			bad_every.extract_content()
		);
		assert!(has_pending_idle_schedules());
		assert_eq!(get_store().lock().unwrap().entries()[0].interval_secs, None);
		assert!(get_store().lock().unwrap().entries()[0].description.is_empty());

		// Promote one-shot idle -> repeating idle via `every = "IDLE"` (case-insensitive).
		let repeat_idle = execute_schedule_tool(&call(serde_json::json!({
			"command": "edit",
			"id": id,
			"every": "IDLE"
		})))
		.await
		.expect("edit every=IDLE");
		assert!(!repeat_idle.is_error(), "{}", repeat_idle.extract_content());
		assert!(
			repeat_idle.extract_content().contains("repeats every idle"),
			"{}",
			repeat_idle.extract_content()
		);
		assert_eq!(get_store().lock().unwrap().entries()[0].trigger_mode, TriggerMode::Idle);
		assert_eq!(get_store().lock().unwrap().entries()[0].interval_secs, Some(0));

		// Reject switching repeating idle -> time without updating `every` (must not leak Some(0) sentinel).
		let bad_switch = execute_schedule_tool(&call(serde_json::json!({
			"command": "edit",
			"id": id,
			"when": "in 1h"
		})))
		.await
		.expect("tool result");
		assert!(bad_switch.is_error(), "{}", bad_switch.extract_content());
		assert!(
			bad_switch.extract_content().contains("repeating idle"),
			"{}",
			bad_switch.extract_content()
		);
		assert!(has_pending_idle_schedules());
		assert_eq!(next_due_in(), None);

		// Switch repeating idle -> repeating time with explicit `when` + `every`.
		let to_time = execute_schedule_tool(&call(serde_json::json!({
			"command": "edit",
			"id": id,
			"when": "in 1h",
			"every": "15m"
		})))
		.await
		.expect("edit idle to repeating time");
		assert!(!to_time.is_error(), "{}", to_time.extract_content());
		assert!(
			to_time.extract_content().contains("fires at") && to_time.extract_content().contains("repeats every 15m"),
			"{}",
			to_time.extract_content()
		);
		assert!(!has_pending_idle_schedules());
		assert!(next_due_in().is_some());

		// Reject `when = "idle"` alone on a time-repeating entry, and `every = "idle"` alone on a time entry.
		for (params, expect) in [
			(
				serde_json::json!({"command": "edit", "id": id, "when": "idle"}),
				"time-repeating",
			),
			(
				serde_json::json!({"command": "edit", "id": id, "every": "idle"}),
				"time-based entry",
			),
			(
				serde_json::json!({"command": "edit", "id": id, "when": "in 5m", "every": "idle"}),
				"cannot combine a time-based 'when' with idle scheduling",
			),
			(
				serde_json::json!({"command": "edit", "id": id, "when": "idle", "every": "5m"}),
				"cannot combine time-based 'every' with idle scheduling",
			),
			(
				serde_json::json!({"command": "edit", "id": id, "when": 123}),
				"'when' must be a string",
			),
			(
				serde_json::json!({"command": "edit", "id": id, "every": 600}),
				"'every' must be a string",
			),
		] {
			let res = execute_schedule_tool(&call(params.clone())).await.expect("tool result");
			assert!(res.is_error(), "expected error for {params}: {}", res.extract_content());
			assert!(
				res.extract_content().contains(expect),
				"expected '{expect}' for {params}, got: {}",
				res.extract_content()
			);
		}
		assert_eq!(get_store().lock().unwrap().entries()[0].trigger_mode, TriggerMode::Time);
		assert_eq!(get_store().lock().unwrap().entries()[0].interval_secs, Some(900));

		// Switch repeating time -> repeating idle using `when = "idle"` + `every = "idle"`.
		let to_repeating_idle = execute_schedule_tool(&call(serde_json::json!({
			"command": "edit",
			"id": id,
			"when": "idle",
			"every": "idle"
		})))
		.await
		.expect("edit repeating time to repeating idle");
		assert!(!to_repeating_idle.is_error(), "{}", to_repeating_idle.extract_content());
		assert!(
			to_repeating_idle.extract_content().contains("repeats every idle"),
			"{}",
			to_repeating_idle.extract_content()
		);
		assert!(has_pending_idle_schedules());
		assert_eq!(get_store().lock().unwrap().entries()[0].interval_secs, Some(0));

		// Switch repeating idle -> one-shot time using `when = "in 1h"` + `every = "NONE"`.
		let to_one_shot_time = execute_schedule_tool(&call(serde_json::json!({
			"command": "edit",
			"id": id,
			"when": "in 1h",
			"every": "NONE"
		})))
		.await
		.expect("edit repeating idle to one-shot time");
		assert!(!to_one_shot_time.is_error(), "{}", to_one_shot_time.extract_content());
		assert!(
			to_one_shot_time.extract_content().contains("fires at")
				&& !to_one_shot_time.extract_content().contains("repeats every"),
			"{}",
			to_one_shot_time.extract_content()
		);
		assert!(!has_pending_idle_schedules());
		assert_eq!(get_store().lock().unwrap().entries()[0].interval_secs, None);

		// Switch repeating time -> one-shot idle using `when = "IDLE"` + `every = "OFF"`.
		let add_rep = execute_schedule_tool(&call(serde_json::json!({
			"command": "edit",
			"id": id,
			"every": "15m"
		})))
		.await
		.expect("re-add interval");
		assert!(!add_rep.is_error(), "{}", add_rep.extract_content());
		let to_idle = execute_schedule_tool(&call(serde_json::json!({
			"command": "edit",
			"id": id,
			"when": "IDLE",
			"every": "OFF"
		})))
		.await
		.expect("edit repeating time to one-shot idle");
		assert!(!to_idle.is_error(), "{}", to_idle.extract_content());
		assert!(
			to_idle.extract_content().contains("fires when idle")
				&& !to_idle.extract_content().contains("repeats every"),
			"{}",
			to_idle.extract_content()
		);
		assert!(has_pending_idle_schedules());
		assert_eq!(next_due_in(), None);

		// One-shot idle -> one-shot time succeeds with `when` alone and does not fire via idle flush.
		crate::session::inbox::init_inbox_for_session();
		let to_due = execute_schedule_tool(&call(serde_json::json!({
			"command": "edit",
			"id": id,
			"when": "now"
		})))
		.await
		.expect("edit one-shot idle to due now");
		assert!(!to_due.is_error(), "{}", to_due.extract_content());
		assert!(
			to_due.extract_content().contains("fires at"),
			"{}",
			to_due.extract_content()
		);
		assert!(!has_pending_idle_schedules());
		assert_eq!(next_due_in(), Some(std::time::Duration::ZERO));
		flush_idle_to_inbox(&test_config());
		assert!(
			!crate::session::inbox::has_inbox_messages(),
			"entry switched to Time must not fire on idle flush"
		);

		// Switch one-shot time -> one-shot idle with `when = "idle"` alone and verify idle flush delivers it.
		let back_idle = execute_schedule_tool(&call(serde_json::json!({
			"command": "edit",
			"id": id,
			"when": "idle"
		})))
		.await
		.expect("edit one-shot time back to idle");
		assert!(!back_idle.is_error(), "{}", back_idle.extract_content());
		assert!(
			back_idle.extract_content().contains("fires when idle"),
			"{}",
			back_idle.extract_content()
		);
		assert!(has_pending_idle_schedules());
		assert_eq!(next_due_in(), None);
		flush_due_to_inbox(&test_config());
		assert!(
			!crate::session::inbox::has_inbox_messages(),
			"entry switched to Idle must not fire on due flush"
		);
		flush_idle_to_inbox(&test_config());
		let delivered = crate::session::inbox::try_pop_inbox_message().expect("idle flush delivers switched entry");
		assert_eq!(delivered.content, "check status");
		assert!(!has_pending_schedules());

		crate::session::inbox::clear_inbox_for_session(&sid);
		crate::session::context::clear_schedule_storage(&sid);
	})
	.await;
}
