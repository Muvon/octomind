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
use crate::mcp::{orchestration::execute_tap_command, McpToolCall};
use crate::session::{background_jobs, inbox, tap_runs};
use std::sync::{Arc, RwLock};
use std::time::SystemTime;

fn init(sid: &SessionId, timeout: Option<u64>) -> Config {
	let mut config: Config = toml::from_str(include_str!("../../config-templates/default.toml")).unwrap();
	if let Some(seconds) = timeout {
		config.jobs.timeout_seconds = seconds;
	}
	context::set_session_config(sid, &config);
	context::set_session_mode(sid, context::SessionMode::default());
	inbox::init_inbox_for_session();
	tap_runs::init_for_session();
	init_for_session(sid);
	config
}

fn register_tap(id: &str, role: &str) -> (Arc<RwLock<tap_runs::TapJobStatus>>, tokio::sync::watch::Receiver<bool>) {
	let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
	let status = Arc::new(RwLock::new(tap_runs::TapJobStatus::Running));
	tap_runs::register_job(tap_runs::TapJob {
		id: id.into(),
		role: role.into(),
		workdir: "/tmp".into(),
		started_at: SystemTime::now(),
		mode: context::SessionMode::default(),
		status: status.clone(),
		error: None,
		cancel_tx,
		live: Arc::default(),
	});
	(status, cancel_rx)
}

fn take_notice() -> InboxMessage {
	let mut messages = inbox::drain_inbox_batch();
	assert_eq!(messages.len(), 1, "{messages:?}");
	messages.remove(0)
}

fn hold_deadline(sid: &SessionId, id: &str, kind: Kind) -> Instant {
	SESSIONS.lock().unwrap()[sid].jobs[&(id.to_string(), kind)]
		.hold_deadline()
		.unwrap()
}

fn extend_call(id: &str) -> McpToolCall {
	McpToolCall {
		tool_name: "tap".into(),
		tool_id: "test-extend".into(),
		parameters: serde_json::json!({"action":"extend","session":id}),
	}
}

#[tokio::test]
async fn zero_disables_tracking_and_ticker() {
	let sid = "timeout-disabled".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid, Some(0));
		let (_, stop) = register_tap("run", "developer");
		check(&sid, Instant::now() + Duration::from_secs(1200));
		let sessions = SESSIONS.lock().unwrap();
		assert!(sessions[&sid].jobs.is_empty());
		assert!(sessions[&sid].ticker.is_none());
		assert!(!*stop.borrow());
		assert!(inbox::drain_inbox_batch().is_empty());
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn tap_run_warns_once_then_stops_and_records_timeout() {
	let sid = "timeout-tap-expiry".to_string();
	context::with_session_id(sid.clone(), async {
		let config = init(&sid, None);
		// A tap workflow has no child event stream even in a WebSocket session.
		#[cfg(feature = "server")]
		tap_runs::enable_run_events(None).unwrap();
		let (status, stop) = register_tap("run", "developer");
		let warning = Instant::now() + Duration::from_secs(900);
		check(&sid, warning);
		check(&sid, warning + Duration::from_secs(600));
		assert!(!*stop.borrow(), "an undelivered warning cannot stop a run");
		assert!(inbox::peek_inbox_preview(&sid).is_some());
		let before_delivery = Instant::now();
		let notice = take_notice();
		let deadline = hold_deadline(&sid, "run", Kind::TapRun);
		assert!(deadline >= before_delivery + Duration::from_secs(300));
		assert!(deadline <= Instant::now() + Duration::from_secs(300));
		assert!(
			matches!(notice.source, InboxSource::TapRun { ref id, ref role } if id == "run" && role == "developer")
		);
		assert_eq!(
			notice.content,
			r#"tap-run run (developer) reached its configured time limit of 15 minutes. To keep waiting, call the tap tool with {"action":"extend","session":"run"} for another full 15 minutes. If the job is still running then, this warning will return and you can extend it again. To stop now, call the tap tool with {"action":"stop","session":"run"}. If you do nothing, Octomind will stop the run in 5 minutes."#
		);
		check(&sid, deadline - Duration::from_nanos(1));
		assert!(!*stop.borrow());
		assert!(inbox::drain_inbox_batch().is_empty());

		check(&sid, deadline);
		assert!(*stop.borrow());
		assert_eq!(tap_runs::find_job("run").unwrap().error.as_deref(), Some(STOPPED));
		assert_eq!(
			take_notice().content,
			"Run run is being stopped because its time limit passed without an extension."
		);
		let error = execute_tap_command(&extend_call("run"), &config).await.unwrap();
		assert!(error.is_error());
		assert_eq!(
			error.extract_content(),
			"Cannot extend job run: its timeout hold period ended."
		);
		assert_eq!(
			tap_runs::resume_run("run").unwrap_err().to_string(),
			"Run run is still finishing its timeout stop. Retry once the stopped notice arrives."
		);
		tap_runs::finish_run_with_handback(
			"run",
			&status,
			tap_runs::TapJobStatus::Cancelled,
			None,
			Some("duplicate".into()),
		)
		.unwrap();
		let finished = tap_runs::find_job("run").unwrap();
		assert_eq!(finished.status, tap_runs::TapJobStatus::Cancelled);
		assert_eq!(finished.error.as_deref(), Some(STOPPED));
		assert_eq!(
			take_notice().content,
			r#"Run run stopped because its time limit passed without an extension. To continue, call the tap tool with {"action":"run","session":"run","prompt":"<your next instruction>"}. It reuses the run's saved conversation if one exists."#
		);
		tap_runs::finish_run("run", &status, tap_runs::TapJobStatus::Cancelled, None).unwrap();
		assert!(inbox::drain_inbox_batch().is_empty());

		let resumed = tap_runs::resume_run("run").unwrap();
		assert_eq!(*resumed.status.read().unwrap(), tap_runs::TapJobStatus::Running);
		assert!(!*resumed.cancel_rx.borrow());
		assert_eq!(tap_runs::find_job("run").unwrap().error, None);
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn extend_through_tool_resets_background_job_and_warns_again() {
	let sid = "timeout-extension".to_string();
	context::with_session_id(sid.clone(), async {
		let config = init(&sid, None);
		let uri = "job-extend";
		background_jobs::register_for_session(&sid, "test", uri, "work");
		let warn = Instant::now() + Duration::from_secs(900);
		check(&sid, warn);
		let warning = r#"job job-extend reached its configured time limit of 15 minutes. To keep waiting, call the tap tool with {"action":"extend","session":"job-extend"} for another full 15 minutes. If the job is still running then, this warning will return and you can extend it again. If you do nothing, Octomind will stop following this job in 5 minutes. The job may still be running on its server."#;
		assert_eq!(take_notice().content, warning);
		let original_hold = hold_deadline(&sid, uri, Kind::BackgroundJob);

		let call = extend_call(uri);
		let result = execute_tap_command(&call, &config).await.unwrap();
		assert!(!result.is_error());
		assert_eq!(
			result.extract_content(),
			"Extended job job-extend for another 15 minutes starting now. If the job is still running then, the timeout warning will return and you can extend it again."
		);
		check(&sid, original_hold);
		assert!(background_jobs::has_pending_for_session(&sid));
		assert!(inbox::drain_inbox_batch().is_empty());
		let deadline = match SESSIONS.lock().unwrap()[&sid].jobs[&(uri.to_string(), Kind::BackgroundJob)].phase {
			Phase::Running(Some(deadline)) => deadline,
			_ => panic!("extension should set a new running deadline"),
		};
		check(&sid, deadline - Duration::from_nanos(1));
		assert!(inbox::drain_inbox_batch().is_empty());
		check(&sid, deadline);
		assert_eq!(take_notice().content, warning);
		let hold = hold_deadline(&sid, uri, Kind::BackgroundJob);
		assert_eq!(
			extend_at(&sid, uri, hold).unwrap_err().to_string(),
			"Cannot extend job job-extend: its hold period ended and it can no longer be extended."
		);
		check(&sid, hold);
		assert!(!background_jobs::has_pending_for_session(&sid));
		assert!(take_notice().content.contains(
			"Octomind stopped following this job because its time limit passed without an extension; it may still be running on its server."
		));
		let error = execute_tap_command(&call, &config).await.unwrap();
		assert!(error.is_error());
		assert_eq!(
			error.extract_content(),
			"Cannot extend job job-extend: Octomind stopped following it after its timeout."
		);
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn background_task_result_wins_when_timeout_signals_stop() {
	let sid = "timeout-task-expiry".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid, None);
		let id = "job-async";
		let (stop, claim) = background_jobs::register_async_call_for_session(&sid, "test", id, "work", "test", "call");
		let warn = Instant::now() + Duration::from_secs(900);
		check(&sid, warn);
		let warning = inbox::try_pop_system_managed_message().unwrap();
		assert_eq!(
			warning.content,
			r#"job job-async reached its configured time limit of 15 minutes. To keep waiting, call the tap tool with {"action":"extend","session":"job-async"} for another full 15 minutes. If the job is still running then, this warning will return and you can extend it again. To request cancellation now, call the monitor tool with {"action":"stop","id":"job-async"}. If you do nothing, Octomind will request cancellation of this job in 5 minutes."#
		);
		check(&sid, hold_deadline(&sid, id, Kind::BackgroundJob));
		assert!(*stop.borrow());
		assert!(extend(&sid, id).is_err());
		let result = rmcp::model::CallToolResult::success(vec![rmcp::model::ContentBlock::text("finished work")]);
		assert!(background_jobs::deliver_async_call_for_session(
			&sid,
			id,
			"finished work",
			claim,
			"<background_job task=\"job-async\">",
			&result,
		));
		let notice = take_notice().content;
		assert!(notice.contains("finished work"));
		assert!(!notice.contains("is_error"));
		let result = background_jobs::take_async_result_for_session(&sid, id).unwrap();
		assert!(!result.is_error());
		assert_eq!(result.extract_content(), "finished work");
		assert!(!background_jobs::has_pending_for_session(&sid));
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn completion_forgets_job_and_resume_restarts_clock() {
	let sid = "timeout-tap-resume".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid, None);
		let (status, _) = register_tap("run", "developer");
		tap_runs::finish_run("run", &status, tap_runs::TapJobStatus::Done, None).unwrap();
		check(&sid, Instant::now() + Duration::from_secs(1200));
		assert!(inbox::drain_inbox_batch().is_empty());
		assert_eq!(
			extend(&sid, "run").unwrap_err().to_string(),
			"Cannot extend job run: it is no longer running."
		);
		assert_eq!(
			extend(&sid, "unknown").unwrap_err().to_string(),
			"Cannot extend job unknown: this session has no timeout record for that job ID."
		);

		let before_resume = Instant::now();
		let claim = tap_runs::resume_run("run").unwrap();
		let after_resume = Instant::now();
		tap_runs::finish_run("run", &status, tap_runs::TapJobStatus::Done, None).unwrap();
		let deadline = match SESSIONS.lock().unwrap()[&sid].jobs[&("run".to_string(), Kind::TapRun)].phase {
			Phase::Running(Some(deadline)) => deadline,
			_ => panic!("resume should set a new running deadline"),
		};
		let timeout = Duration::from_secs(900);
		assert!((before_resume + timeout..=after_resume + timeout).contains(&deadline));
		check(&sid, deadline - Duration::from_nanos(1));
		assert!(inbox::drain_inbox_batch().is_empty());
		check(&sid, deadline);
		assert!(take_notice().content.contains(r#"{"action":"extend","session":"run"}"#));
		assert!(!*claim.cancel_rx.borrow());
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn extending_an_undelivered_warning_invalidates_it() {
	let sid = "timeout-undelivered-extension".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid, None);
		let (_, stop) = register_tap("run", "developer");
		check(&sid, Instant::now() + Duration::from_secs(900));
		assert!(inbox::has_inbox_messages());
		assert!(extend(&sid, "run").is_ok());
		assert!(inbox::try_pop_inbox_message().is_none());
		assert!(!*stop.borrow());
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn workflow_timeout_does_not_offer_resume() {
	let sid = "timeout-workflow".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid, None);
		let (status, stop) = register_tap("run", "workflow:test");
		check(&sid, Instant::now() + Duration::from_secs(900));
		assert!(inbox::try_pop_inbox_message().is_some());
		check(&sid, hold_deadline(&sid, "run", Kind::TapRun));
		assert!(*stop.borrow());
		assert_eq!(
			take_notice().content,
			"Run run is being stopped because its time limit passed without an extension."
		);
		tap_runs::finish_run("run", &status, tap_runs::TapJobStatus::Cancelled, None).unwrap();
		assert_eq!(
			take_notice().content,
			"Run run stopped because its time limit passed without an extension."
		);
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn timeout_warning_without_orchestration_tools_explains_what_happens() {
	let sid = "timeout-no-orchestration".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid, None);
		context::set_session_mode(&sid, context::SessionMode { readonly: true, copy: false });
		let (_stop, _claim) =
			background_jobs::register_async_call_for_session(&sid, "test", "task", "work", "test", "call");
		check(&sid, Instant::now() + Duration::from_secs(900));
		assert_eq!(
			take_notice().content,
			"job task reached its configured time limit of 15 minutes. If you do nothing, Octomind will request cancellation of this job in 5 minutes."
		);
		background_jobs::register_for_session(&sid, "test", "watch", "work");
		check(&sid, Instant::now() + Duration::from_secs(900));
		assert_eq!(
			take_notice().content,
			"job watch reached its configured time limit of 15 minutes. If you do nothing, Octomind will stop following this job in 5 minutes. The job may still be running on its server."
		);
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn timeout_warning_ignores_an_external_tool_named_tap() {
	let sid = "timeout-external-tap".to_string();
	context::with_session_id(sid.clone(), async {
		let mut config = init(&sid, None);
		config.mcp.servers.retain(|server| server.name() == "core");
		context::set_session_config(&sid, &config);
		let server = crate::config::McpServerConfig::Stdin {
			name: "fixture".into(),
			command: "unused".into(),
			args: Vec::new(),
			timeout_seconds: 1,
			tools: Vec::new(),
			env: Default::default(),
			cwd: None,
			auto_bind: None,
		};
		context::register_dynamic_server_for_session(&sid, server);
		assert!(context::enable_dynamic_server_for_session(&sid, "fixture", vec![crate::mcp::McpFunction {
			name: "tap".into(),
			description: "Fixture tool, unrelated to orchestration".into(),
			parameters: serde_json::json!({"type": "object"}),
			freeform: None,
			annotations: None,
		}]));
		assert!(crate::mcp::get_available_functions(&config).await.iter().any(|f| f.name == "tap"));

		background_jobs::register_for_session(&sid, "fixture", "watch", "work");
		check(&sid, Instant::now() + Duration::from_secs(900));
		assert_eq!(
			take_notice().content,
			"job watch reached its configured time limit of 15 minutes. If you do nothing, Octomind will stop following this job in 5 minutes. The job may still be running on its server."
		);
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn job_timeout_scan_expires_one_hold_while_warning_about_another_job() {
	let sid = "timeout-mixed-scan".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid, None);
		let (stop_a, _) = background_jobs::register_async_call_for_session(&sid, "test", "a", "work", "test", "a-call");
		check(&sid, Instant::now() + Duration::from_secs(900));
		take_notice();
		let (_, stop_b) = register_tap("b", "developer");

		let scan_at = (Instant::now() + Duration::from_secs(900)).max(hold_deadline(&sid, "a", Kind::BackgroundJob));
		let () = check(&sid, scan_at);
		assert!(*stop_a.borrow(), "elapsed hold must be handled in this scan");
		assert!(!*stop_b.borrow(), "newly warned run has not exhausted its hold");
		assert!(take_notice().content.contains(r#"{"action":"extend","session":"b"}"#));
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn background_jobs_timeout_when_cancel_is_rejected() {
	check_unconfirmed_task_cancellation("rejected").await;
}

#[tokio::test]
async fn background_jobs_timeout_when_cancel_goes_unanswered() {
	check_unconfirmed_task_cancellation("unanswered").await;
}

async fn check_unconfirmed_task_cancellation(mode: &str) {
	use crate::mcp::client;
	use rmcp::model::{CreateTaskResult, Task, TaskStatus};

	let sid = format!("timeout-cancel-{mode}");
	let files = tempfile::tempdir().unwrap();
	let cancel_log = files.path().join("cancels");
	let task = CreateTaskResult::new(
		Task::new(
			"task",
			TaskStatus::Working,
			"2026-01-01T00:00:00Z",
			"2026-01-01T00:00:00Z",
		)
		.with_poll_interval_ms(60_000),
	);
	let server = crate::config::McpServerConfig::Stdin {
		name: sid.clone(),
		command: "python3".into(),
		args: vec![
			"-u".into(),
			"-c".into(),
			r#"
import json, sys

for line in sys.stdin:
    request = json.loads(line)
    method = request["method"]
    if "id" not in request:
        continue
    reply = {"jsonrpc": "2.0", "id": request["id"]}
    if method == "server/discover":
        reply["result"] = {"resultType": "complete", "supportedVersions": ["2026-07-28"],
                           "capabilities": {}, "ttlMs": 0, "cacheScope": "private"}
    elif method == "tools/call":
        reply["result"] = json.loads(sys.argv[1])
    elif method == "tasks/cancel":
        with open(sys.argv[2], "a", newline="\n") as log:
            log.write("cancel\n")
        if sys.argv[3] == "unanswered":
            continue
        reply["error"] = {"code": -32601, "message": "cancel rejected"}
    else:
        reply["error"] = {"code": -32601, "message": "method not found"}
    print(json.dumps(reply))
"#
			.into(),
			serde_json::to_string(&task).unwrap(),
			cancel_log.to_string_lossy().into_owned(),
			mode.into(),
		],
		timeout_seconds: 1,
		tools: Vec::new(),
		env: Default::default(),
		cwd: None,
		auto_bind: None,
	};

	context::with_session_id(sid.clone(), async {
		init(&sid, None);
		let call = McpToolCall {
			tool_name: "test".into(),
			tool_id: "call".into(),
			parameters: serde_json::json!({}),
		};
		client::call_tool(&server, &call, None).await.unwrap();
		let jobs = background_jobs::pending_resources_for_session(&sid);
		assert_eq!(jobs.len(), 1);
		let id = &jobs[0].uri;
		check(&sid, Instant::now() + Duration::from_secs(900));
		take_notice();
		check(&sid, hold_deadline(&sid, id, Kind::BackgroundJob));

		let result = tokio::time::timeout(Duration::from_secs(5), async {
			loop {
				if let Some(result) = background_jobs::take_async_result_for_session(&sid, id) {
					break result;
				}
				tokio::time::sleep(Duration::from_millis(10)).await;
			}
		})
		.await
		.expect("poller should report an unconfirmed cancellation");
		let expected = "Octomind requested cancellation because the job's time limit passed without an extension. Octomind did not confirm that the server stopped the job.";
		assert_eq!(std::fs::read_to_string(&cancel_log).unwrap(), "cancel\n");
		assert!(take_notice().content.contains(expected));
		assert!(result.is_error());
		assert_eq!(result.extract_content(), expected);
	})
	.await;
	client::disconnect(&sid);
	context::cleanup_session(&sid);
}
