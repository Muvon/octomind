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
	inbox::init_inbox_for_session();
	tap_runs::init_for_session();
	init_for_session(sid);
	config
}

fn register_tap(id: &str) -> (Arc<RwLock<tap_runs::TapJobStatus>>, tokio::sync::watch::Receiver<bool>) {
	let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
	let status = Arc::new(RwLock::new(tap_runs::TapJobStatus::Running));
	tap_runs::register_job(tap_runs::TapJob {
		id: id.into(),
		role: "developer".into(),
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

#[tokio::test]
async fn zero_disables_tracking_and_ticker() {
	let sid = "timeout-disabled".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid, Some(0));
		let (_, stop) = register_tap("run");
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
		init(&sid, None);
		// A tap workflow has no child event stream even in a WebSocket session.
		#[cfg(feature = "server")]
		tap_runs::enable_run_events(None).unwrap();
		let (status, stop) = register_tap("run");
		let warning = Instant::now() + Duration::from_secs(900);
		check(&sid, warning);
		let notice = take_notice();
		assert!(
			matches!(notice.source, InboxSource::TapRun { ref id, ref role } if id == "run" && role == "developer")
		);
		assert!(notice.content.contains("15m"));
		assert!(notice.content.contains("tap extend (session: run)"));
		assert!(notice.content.contains("stopped in 5m"));
		check(&sid, warning + Duration::from_secs(299));
		assert!(!*stop.borrow());
		assert!(inbox::drain_inbox_batch().is_empty());

		check(&sid, warning + Duration::from_secs(300));
		assert!(*stop.borrow());
		assert_eq!(tap_runs::find_job("run").unwrap().error.as_deref(), Some(STOPPED));
		assert!(take_notice().content.contains(STOPPED));
		assert!(extend(&sid, "run").is_err());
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
		assert!(inbox::drain_inbox_batch().is_empty());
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
		assert!(take_notice().content.contains("released (no longer tracked) in 5m"));

		let call = McpToolCall {
			tool_name: "tap".into(),
			tool_id: "test-extend".into(),
			parameters: serde_json::json!({"action":"extend","session":uri}),
		};
		assert!(!execute_tap_command(&call, &config).await.unwrap().is_error());
		let deadline = SESSIONS.lock().unwrap()[&sid].jobs[&(uri.to_string(), Kind::BackgroundJob)]
			.deadline
			.unwrap();
		check(&sid, deadline - Duration::from_secs(1));
		assert!(inbox::drain_inbox_batch().is_empty());
		check(&sid, deadline);
		assert!(take_notice().content.contains("tap extend (session: job-extend)"));
		assert!(extend_at(&sid, uri, deadline + Duration::from_secs(300)).is_err());
		check(&sid, deadline + Duration::from_secs(300));
		assert!(!background_jobs::has_pending_for_session(&sid));
		assert!(take_notice().content.contains(RELEASED));
		assert!(execute_tap_command(&call, &config).await.unwrap().is_error());
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn background_task_is_signalled_and_its_late_result_records_timeout() {
	let sid = "timeout-task-expiry".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid, None);
		let id = "job-async";
		let (stop, claim) = background_jobs::register_async_call_for_session(&sid, "test", id, "work", "test", "call");
		let warn = Instant::now() + Duration::from_secs(900);
		check(&sid, warn);
		assert!(take_notice().content.contains("stopped in 5m"));
		check(&sid, warn + Duration::from_secs(300));
		assert!(*stop.borrow());
		assert!(extend(&sid, id).is_err());
		assert!(background_jobs::deliver_for_session(
			&sid,
			id,
			"cancelled",
			claim,
			"<background_job task=\"job-async\">"
		));
		assert!(take_notice().content.contains(STOPPED));
		let result = background_jobs::take_async_result_for_session(&sid, id).unwrap();
		assert!(result.is_error());
		assert_eq!(result.extract_content(), STOPPED);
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
		let (status, _) = register_tap("run");
		tap_runs::finish_run("run", &status, tap_runs::TapJobStatus::Done, None).unwrap();
		check(&sid, Instant::now() + Duration::from_secs(1200));
		assert!(inbox::drain_inbox_batch().is_empty());
		assert!(extend(&sid, "run").is_err());
		assert!(extend(&sid, "unknown").is_err());

		let claim = tap_runs::resume_run("run").unwrap();
		tap_runs::finish_run("run", &status, tap_runs::TapJobStatus::Done, None).unwrap();
		assert!(
			extend(&sid, "run").is_ok(),
			"the old turn cannot forget the resumed turn"
		);
		check(&sid, Instant::now() + Duration::from_secs(900));
		assert!(take_notice().content.contains("tap extend (session: run)"));
		assert!(!*claim.cancel_rx.borrow());
	})
	.await;
	context::cleanup_session(&sid);
}
