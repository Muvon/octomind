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
use crate::session::inbox::{self, InboxMessage, InboxSource};
use crate::session::tap_runs;
use rmcp::model::{CallToolResult, ContentBlock};
use std::sync::{Arc, RwLock};
use std::time::SystemTime;

const MINUTE: u64 = 60;

fn init(sid: &SessionId) -> crate::config::Config {
	let config = toml::from_str(include_str!("../../config-templates/default.toml")).unwrap();
	context::set_session_config(sid, &config);
	context::set_session_mode(sid, context::SessionMode::default());
	inbox::init_inbox_for_session();
	tap_runs::init_for_session();
	init_for_session(sid);
	config
}

fn start_task(sid: &str, id: &str, label: &str) -> background_jobs::Claim {
	background_jobs::register_async_call_for_session(sid, "test", id, label, "shell", "call").1
}

fn finish_task(sid: &str, id: &str, claim: background_jobs::Claim) {
	let result = CallToolResult::success(vec![ContentBlock::text("done")]);
	let tag = format!("<background_job task=\"{id}\">");
	assert!(background_jobs::deliver_async_call_for_session(
		sid, id, "done", claim, &tag, &result
	));
}

fn take_one() -> InboxMessage {
	let mut messages = inbox::drain_inbox_batch();
	assert_eq!(messages.len(), 1, "{messages:?}");
	messages.remove(0)
}

fn after(seconds: u64) -> Instant {
	Instant::now() + Duration::from_secs(seconds)
}

/// The seconds at which a session ticking for `total` seconds gets a message.
async fn wakes(sid: &SessionId, total: u64) -> Vec<u64> {
	let start = Instant::now();
	let mut wakes = Vec::new();
	for second in (0..=total).step_by(TICK.as_secs() as usize) {
		check(sid, start + Duration::from_secs(second)).await;
		wakes.extend(inbox::drain_inbox_batch().iter().map(|_| second));
	}
	wakes
}

#[tokio::test]
async fn a_build_of_normal_length_wakes_the_model_only_with_its_result() {
	let sid = "wakeup-normal-build".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid);
		let claim = start_task(&sid, "job", "shell: make");
		assert!(wakes(&sid, 3 * MINUTE - 5).await.is_empty());
		finish_task(&sid, "job", claim);
		assert!(matches!(take_one().source, InboxSource::BackgroundJob { .. }));
		assert!(
			wakes(&sid, 60 * MINUTE).await.is_empty(),
			"a finished job is never checked"
		);
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn a_healthy_hour_long_job_gets_four_checks_and_is_never_stopped() {
	let sid = "wakeup-long-job".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid);
		let (stop, _claim) =
			background_jobs::register_async_call_for_session(&sid, "test", "job", "shell: make", "shell", "call");
		let wakes = wakes(&sid, 60 * MINUTE).await;
		assert_eq!(wakes.len(), 4, "{wakes:?}");
		for (at, minutes) in wakes.iter().zip([3, 9, 21, 45]) {
			let late = at - minutes * MINUTE;
			assert!(
				late <= 4 * TICK.as_secs(),
				"expected about {minutes} minutes, got {at} s"
			);
		}
		assert!(!*stop.borrow());
		assert!(background_jobs::has_pending_for_session(&sid));
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn a_check_shows_the_latest_output_and_what_to_do() {
	let sid = "wakeup-output".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid);
		let label = "shell: cargo test · PID 42 (stop: kill -- -42)";
		let claim = start_task(&sid, "job1-2", label);
		let status = |line: &str| {
			assert!(background_jobs::set_status_for_claim(
				&sid,
				"job1-2",
				claim,
				&format!("{label} · {line}")
			));
		};
		background_jobs::set_status_for_claim(&sid, "job1-2", claim, label);
		for line in ["one", "two", "two", "three", "four", "five", "..", "....", "......"] {
			status(line);
		}
		check(&sid, after(200)).await;
		let message = take_one();
		assert!(matches!(&message.source, InboxSource::BackgroundJobStatus { id } if id == "job1-2"));
		let content = &message.content;
		assert!(
			content.starts_with("<background_job task=\"job1-2\" state=\"status_check\" elapsed_secs=\""),
			"{content}"
		);
		assert!(
			content.contains("Latest output seen:\ntwo\nthree\nfour\nfive\n......\nNothing new for 3 minutes.\n"),
			"{content}"
		);
		assert!(content.contains("no tool call"), "{content}");
		assert!(content.contains("`monitor` with action `stop`"), "{content}");
		assert!(content.contains("comes by itself in 6 minutes"), "{content}");
		assert!(content.contains("do not check in between"), "{content}");
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn jobs_launched_close_together_share_one_message() {
	let sid = "wakeup-shared".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid);
		start_task(&sid, "a", "shell: make a");
		start_task(&sid, "b", "shell: make b");
		// Only `a` is due; `b` would be within a minute and a half.
		background_jobs::make_check_due_for_tests(&sid, "a");
		check(&sid, after(100)).await;
		let content = take_one().content;
		assert!(content.contains("Job `a`") && content.contains("Job `b`"), "{content}");
		// From here on they are due at the same time.
		assert_eq!(wakes(&sid, 8 * MINUTE).await.len(), 1);
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn an_unread_check_is_replaced_by_the_next_and_withdrawn_at_the_end() {
	let sid = "wakeup-unread".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid);
		let claim = start_task(&sid, "job", "shell: make");
		check(&sid, after(200)).await;
		check(&sid, after(600)).await;
		assert!(inbox::status_check_pending(&sid));
		assert!(
			take_one().content.contains("in 12 minutes"),
			"only the newest check is read"
		);

		check(&sid, after(1400)).await;
		finish_task(&sid, "job", claim);
		assert!(!inbox::status_check_pending(&sid));
		assert!(matches!(take_one().source, InboxSource::BackgroundJob { .. }));
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn a_job_being_stopped_gets_no_check() {
	let sid = "wakeup-stopping".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid);
		start_task(&sid, "job", "shell: make");
		assert!(background_jobs::stop_task_for_session(&sid, "job"));
		assert!(wakes(&sid, 10 * MINUTE).await.is_empty());
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn delegated_runs_get_no_checks() {
	let sid = "wakeup-delegated".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid);
		let mut stops = Vec::new();
		for (id, role) in [("agent", "developer"), ("flow", "workflow:test")] {
			let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
			stops.push(cancel_rx);
			tap_runs::register_job(tap_runs::TapJob {
				id: id.into(),
				role: role.into(),
				workdir: "/tmp".into(),
				started_at: SystemTime::now(),
				mode: context::SessionMode::default(),
				status: Arc::new(RwLock::new(tap_runs::TapJobStatus::Running)),
				error: None,
				cancel_tx,
				live: Arc::default(),
			});
		}
		assert!(wakes(&sid, 60 * MINUTE).await.is_empty());
		assert!(stops.iter().all(|stop| !*stop.borrow()));
		assert!(TICKERS.lock().unwrap()[&sid].is_none(), "no job, no ticker");
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn a_check_names_the_monitor_tool_only_where_it_is_available() {
	let sid = "wakeup-no-monitor".to_string();
	context::with_session_id(sid.clone(), async {
		init(&sid);
		context::set_session_mode(
			&sid,
			context::SessionMode {
				readonly: true,
				copy: false,
			},
		);
		start_task(&sid, "job", "shell: make");
		check(&sid, after(200)).await;
		assert!(!take_one().content.contains("`monitor`"));
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn a_resource_nobody_can_read_is_reported_and_then_lost_once() {
	let sid = "wakeup-unreadable".to_string();
	let uri = "test-mcp://jobs/quiet";
	context::with_session_id(sid.clone(), async {
		init(&sid);
		background_jobs::register_for_session(&sid, "test-mcp", uri, "shell: cargo build");
		check(&sid, after(200)).await;
		let content = take_one().content;
		assert!(content.contains("The status could not be read"), "{content}");
		assert!(content.contains("the way its tool described"), "{content}");
		assert!(background_jobs::is_watched_for_session(&sid, uri), "still tracked");

		assert!(background_jobs::exhaust_outage_for_tests(&sid, uri));
		check(&sid, after(600)).await;
		assert!(take_one().content.contains("lost track"));
		assert!(!background_jobs::is_watched_for_session(&sid, uri));
	})
	.await;
	context::cleanup_session(&sid);
}

#[test]
fn a_long_resource_text_keeps_its_state_line_and_its_end() {
	let text = (0..40).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n\n");
	let lines = excerpt(&text);
	assert_eq!(lines.len(), MAX_STATUS_LINES);
	assert_eq!(lines[0], "line 0");
	assert_eq!(lines[1], "line 31");
	assert_eq!(lines[MAX_STATUS_LINES - 1], "line 39");
	assert_eq!(
		shortened(&"é".repeat(MAX_LINE_CHARS + 1)),
		format!("{}…", "é".repeat(MAX_LINE_CHARS))
	);
}
