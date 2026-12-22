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

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use octolib::llm::ToolResultStatus;
use rmcp::model::{CallToolResult, ContentBlock};
use serde_json::json;
use tokio::sync::{oneshot, watch};

use super::*;
use crate::session::background_jobs::{self, Claim, DELIVERY_ERROR_ATTR};
use crate::session::context::with_session_id;
use crate::session::inbox::{self, InboxMessage, InboxSource};

/// Longer than any step that must not wait; shorter than anyone's patience.
const STILL: Duration = Duration::from_millis(150);

/// A clock the test moves: `until` resolves once `advance` passes it.
struct ManualPace {
	now: Mutex<Instant>,
	sleepers: Mutex<Vec<(Instant, oneshot::Sender<()>)>>,
}

impl ManualPace {
	fn new() -> Arc<Self> {
		Arc::new(Self {
			now: Mutex::new(Instant::now()),
			sleepers: Mutex::new(Vec::new()),
		})
	}

	fn advance(self: &Arc<Self>, seconds: u64) {
		let now = *self.now.lock().unwrap() + Duration::from_secs(seconds);
		*self.now.lock().unwrap() = now;
		let mut sleepers = std::mem::take(&mut *self.sleepers.lock().unwrap());
		let mut kept = Vec::new();
		for (at, sleeper) in sleepers.drain(..) {
			if at > now {
				kept.push((at, sleeper));
			} else {
				let _ = sleeper.send(());
			}
		}
		*self.sleepers.lock().unwrap() = kept;
	}
}

impl Pace for ManualPace {
	fn now(&self) -> Instant {
		*self.now.lock().unwrap()
	}

	fn until<'a>(&'a self, at: Instant) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
		Box::pin(async move {
			if self.now() >= at {
				return;
			}
			let (sleeper, wake) = oneshot::channel();
			self.sleepers.lock().unwrap().push((at, sleeper));
			let _ = wake.await;
		})
	}
}

/// A session as the turn's code finds one, with nothing left of an earlier test.
async fn session(name: &str) -> String {
	let id = format!("async-calls-{name}");
	finish(&id);
	with_session_id(id.clone(), async {
		inbox::init_inbox_for_session();
	})
	.await;
	id
}

fn finish(session_id: &str) {
	inbox::clear_inbox_for_session(&session_id.to_string());
	background_jobs::clear_for_session(session_id);
}

/// A call still running from an earlier round of the session, as its own job.
fn running_call(session_id: &str, key: &str) -> Claim {
	background_jobs::register_async_call_for_session(session_id, "slow-server", key, "slow: build", "slow", "toolu_1").1
}

fn success(text: &str) -> CallToolResult {
	CallToolResult::success(vec![ContentBlock::text(text)])
}

fn deliver(session_id: &str, key: &str, claim: Claim, result: &CallToolResult) -> bool {
	background_jobs::deliver_async_call_for_session(
		session_id,
		key,
		&result
			.content
			.iter()
			.filter_map(|block| block.as_text())
			.map(|text| text.text.as_str())
			.collect::<Vec<_>>()
			.join("\n"),
		claim,
		&format!("<background_job task=\"{key}\">"),
		result,
	)
}

/// Hold a `wait` call of the session on a clock the test moves.
fn hold(
	session_id: &str,
	input: serde_json::Value,
	max_wait_seconds: u32,
	cancelled: Option<watch::Receiver<bool>>,
	pace: Arc<ManualPace>,
) -> tokio::task::JoinHandle<Held> {
	let call = McpToolCall {
		tool_name: WAIT_TOOL_NAME.to_string(),
		parameters: input,
		tool_id: "toolu_wait".to_string(),
	};
	let session_id = session_id.to_string();
	tokio::spawn(async move { answer(&session_id, &call, true, max_wait_seconds, cancelled, pace.as_ref()).await })
}

/// The wait call of the session, given what the model asked for.
fn wait_call(input: serde_json::Value) -> McpToolCall {
	McpToolCall {
		tool_name: WAIT_TOOL_NAME.to_string(),
		parameters: input,
		tool_id: "toolu_wait".to_string(),
	}
}

type Execution = Pin<Box<dyn Future<Output = anyhow::Result<(McpToolResult, u64)>> + Send>>;

/// An execution that ends with `result` once `ms` passed, and sets `dropped`
/// if it is cancelled before.
fn execution(ms: u64, result: CallToolResult, dropped: Option<Arc<AtomicBool>>) -> Execution {
	struct Note(Option<Arc<AtomicBool>>);
	impl Drop for Note {
		fn drop(&mut self) {
			if let Some(dropped) = &self.0 {
				dropped.store(true, Ordering::SeqCst);
			}
		}
	}
	Box::pin(async move {
		let _note = Note(dropped);
		tokio::time::sleep(Duration::from_millis(ms)).await;
		Ok((
			McpToolResult {
				tool_name: "slow".to_string(),
				tool_id: "toolu_1".to_string(),
				result,
				script_calls: Vec::new(),
				async_call: None,
			},
			0,
		))
	})
}

/// Run `execution` as a round does, yielding after `after`: the round's task
/// holds the signal that ends when the call does. Returns what the round is
/// answered with.
async fn round(after: Duration, session_id: &str, execution: Execution) -> McpToolResult {
	let session_id = session_id.to_string();
	let call = McpToolCall {
		tool_name: "slow".to_string(),
		parameters: json!({"package": "api"}),
		tool_id: "toolu_1".to_string(),
	};
	let (ended, ended_rx) = watch::channel(());
	let (handed_off, handed_off_rx) = oneshot::channel();
	let task = tokio::spawn(async move {
		let _ended = ended;
		Yield { after, native: true }
			.run(
				execution,
				call,
				session_id,
				"slow-server".to_string(),
				false,
				ended_rx,
				handed_off,
			)
			.await
	});
	let (first, _) = answered(task, handed_off_rx).await.unwrap().unwrap();
	first
}

/// Wait for a state the call reaches on its own.
async fn wait_for(mut state: impl FnMut() -> bool) {
	let deadline = Instant::now() + Duration::from_secs(15);
	while !state() {
		assert!(Instant::now() < deadline, "the state was never reached");
		tokio::time::sleep(Duration::from_millis(10)).await;
	}
}

#[test]
fn a_hold_is_the_shorter_of_what_was_asked_and_the_maximum() {
	// Nothing asked: the maximum.
	assert_eq!(limit_seconds(&json!({}), 600), 600);
	// A day at most, whatever the configuration says.
	assert_eq!(limit_seconds(&json!({}), u32::MAX), 86_400);
	assert_eq!(limit_seconds(&json!({"timeout_seconds": 30}), 600), 30);
	assert_eq!(limit_seconds(&json!({"timeout_seconds": 3600}), 600), 600);
	// What is not a sane number of seconds is no request.
	for input in [
		json!({"timeout_seconds": "soon"}),
		json!({"timeout_seconds": 0}),
		json!({"timeout_seconds": -5}),
		json!({"timeout_seconds": 1e12}),
		json!({"timeout_seconds": null}),
		json!({"timeout_seconds": [5]}),
	] {
		assert_eq!(limit_seconds(&input, 600), 600, "{input}");
	}
	// A fraction is cut, never rounded up to a longer hold than was asked for.
	assert_eq!(limit_seconds(&json!({"timeout_seconds": 30.7}), 600), 30);
}

#[test]
fn a_running_result_names_the_job_and_nothing_more() {
	let call = McpToolCall {
		tool_name: "slow".to_string(),
		parameters: json!({"package": "api"}),
		tool_id: "toolu_1".to_string(),
	};
	let native = running_result(&call, "job81-3", true);
	assert_eq!(
		native.async_call,
		Some(AsyncCall {
			key: "job81-3".to_string(),
			status: ToolResultStatus::Running
		})
	);
	assert_eq!(native.tool_id, "toolu_1");
	assert_eq!(native.extract_content(), "`slow` is still running as job `job81-3`.");

	// A model that cannot be sent a status is told how the result will reach it.
	let plain = running_result(&call, "job81-3", false);
	assert_eq!(plain.async_call, None, "no status for a model that cannot take it");
	let notice = plain.extract_content();
	assert!(notice.contains("job `job81-3`"), "{notice}");
	assert!(notice.contains("next user message"), "{notice}");
	assert!(!notice.contains("`slow` is still running"), "{notice}");
}

#[tokio::test]
async fn a_wait_call_ends_the_moment_a_result_arrives() {
	let sid = session("wait-result").await;
	let claim = running_call(&sid, "job1-1");
	let pace = ManualPace::new();
	let mut hold = hold(&sid, json!({"timeout_seconds": 60}), 600, None, pace.clone());
	assert!(
		tokio::time::timeout(STILL, &mut hold).await.is_err(),
		"nothing has ended the hold"
	);

	assert!(deliver(&sid, "job1-1", claim, &success("227 passed")));
	let held = tokio::time::timeout(STILL, hold).await.unwrap().unwrap();
	assert_eq!((held.seconds, held.end), (0, HoldEnd::Result));
	assert_eq!(wait_answer(&sid, held.seconds, false), "A result arrived.");
	finish(&sid);
}

#[tokio::test]
async fn a_wait_call_gives_way_to_a_message_from_the_user() {
	let sid = session("wait-user").await;
	let _claim = running_call(&sid, "job2-1");
	let pace = ManualPace::new();
	let mut hold = hold(&sid, json!({}), 600, None, pace.clone());
	assert!(tokio::time::timeout(STILL, &mut hold).await.is_err());

	inbox::push_inbox_message_for_session(
		&sid,
		InboxMessage {
			source: InboxSource::Inject,
			content: "What is taking so long?".to_string(),
		},
	);
	let held = tokio::time::timeout(STILL, hold).await.unwrap().unwrap();
	assert_eq!(held.end, HoldEnd::User);
	// The call stays running: the model is told to answer the user now.
	assert_eq!(
		wait_answer(&sid, held.seconds, true),
		format!("No news. The wait ended after {} seconds. {USER_FOLLOWS}", held.seconds)
	);
	finish(&sid);
}

#[tokio::test]
async fn a_wait_call_ends_at_its_limit() {
	let sid = session("wait-limit").await;
	let _claim = running_call(&sid, "job3-1");
	let pace = ManualPace::new();
	let mut hold = hold(&sid, json!({"timeout_seconds": 5}), 600, None, pace.clone());
	assert!(tokio::time::timeout(STILL, &mut hold).await.is_err());

	pace.advance(4);
	assert!(
		tokio::time::timeout(STILL, &mut hold).await.is_err(),
		"one second short"
	);
	pace.advance(1);
	let held = tokio::time::timeout(STILL, hold).await.unwrap().unwrap();
	assert_eq!((held.seconds, held.end), (5, HoldEnd::Limit));
	assert_eq!(
		wait_answer(&sid, held.seconds, false),
		"No news. The wait ended after 5 seconds."
	);

	// A message of the user's own that is already waiting is not held past.
	inbox::push_inbox_message_for_session(
		&sid,
		InboxMessage {
			source: InboxSource::Inject,
			content: "Hello?".to_string(),
		},
	);
	let held = answer(&sid, &wait_call(json!({})), true, 600, None, pace.as_ref()).await;
	assert_eq!((held.seconds, held.end), (0, HoldEnd::User));
	finish(&sid);
}

#[tokio::test]
async fn a_wait_call_ends_when_a_status_check_of_a_running_call_arrives() {
	let sid = session("wait-status-check").await;
	let _claim = running_call(&sid, "job8-1");
	let pace = ManualPace::new();
	let mut hold = hold(&sid, json!({}), 600, None, pace.clone());
	assert!(tokio::time::timeout(STILL, &mut hold).await.is_err());

	background_jobs::make_check_due_for_tests(&sid, "job8-1");
	crate::session::job_wakeup::check(&sid, Instant::now()).await;
	let held = tokio::time::timeout(STILL, hold).await.unwrap().unwrap();
	assert_eq!(held.end, HoldEnd::Limit);
	finish(&sid);
}

#[tokio::test]
async fn a_wait_call_ends_when_the_turn_is_cancelled() {
	let sid = session("wait-cancel").await;
	let _claim = running_call(&sid, "job4-1");
	let (cancelled, cancelled_rx) = watch::channel(false);
	let pace = ManualPace::new();
	let mut hold = hold(&sid, json!({}), 600, Some(cancelled_rx), pace.clone());
	assert!(tokio::time::timeout(STILL, &mut hold).await.is_err());

	cancelled.send_replace(true);
	let held = tokio::time::timeout(STILL, hold).await.unwrap().unwrap();
	assert_eq!(held.end, HoldEnd::Cancelled);
	finish(&sid);
}

#[tokio::test]
async fn a_wait_call_is_held_only_when_it_is_alone_and_a_call_runs() {
	let sid = session("wait-unheld").await;

	// No call running: nothing can arrive.
	let pace = ManualPace::new();
	let held = answer(&sid, &wait_call(json!({})), true, 600, None, pace.as_ref()).await;
	assert_eq!((held.seconds, held.end), (0, HoldEnd::Limit));
	assert_eq!(wait_answer(&sid, held.seconds, false), "No call is running.");

	// Another call in the same response must not wait behind the hold.
	let _claim = running_call(&sid, "job7-1");
	let held = answer(
		&sid,
		&wait_call(json!({"timeout_seconds": 60})),
		false,
		600,
		None,
		pace.as_ref(),
	)
	.await;
	assert_eq!((held.seconds, held.end), (0, HoldEnd::Limit));
	assert_eq!(
		wait_answer(&sid, held.seconds, false),
		"No news. The wait ended after 0 seconds."
	);
	finish(&sid);
}

#[test]
fn a_call_is_answered_once_and_never_after_its_result() {
	let sid = "async-calls-once";
	finish(sid);

	// A registration that was replaced delivers nothing, late or not.
	let stale = running_call(sid, "job5-1");
	let claim = running_call(sid, "job5-1");
	assert!(
		!deliver(sid, "job5-1", stale, &success("first")),
		"a replaced registration is gone"
	);
	assert!(!background_jobs::has_async_result_for_session(sid));

	assert!(deliver(sid, "job5-1", claim, &success("done")));
	assert!(
		!deliver(sid, "job5-1", claim, &success("again")),
		"nothing after the result"
	);
	assert!(!background_jobs::has_async_calls_for_session(sid));
	let typed = background_jobs::take_async_result_for_session(sid, "job5-1").expect("the call's result");
	assert_eq!(typed.tool_id, "toolu_1");
	assert_eq!(typed.tool_name, "slow");
	assert_eq!(typed.extract_content(), "done");
	assert_eq!(
		typed.async_call.as_ref().map(|call| call.status),
		Some(ToolResultStatus::Completed)
	);
	assert!(
		background_jobs::take_async_result_for_session(sid, "job5-1").is_none(),
		"a result is handed over once"
	);

	// Which status a result carries is its own flag, never read off its text.
	assert!(deliver(
		sid,
		"job5-2",
		running_call(sid, "job5-2"),
		&CallToolResult::error(vec![ContentBlock::text("all good")])
	));
	assert_eq!(
		background_jobs::take_async_result_for_session(sid, "job5-2")
			.unwrap()
			.async_call
			.as_ref()
			.map(|call| call.status),
		Some(ToolResultStatus::Failed)
	);
	assert!(deliver(
		sid,
		"job5-3",
		running_call(sid, "job5-3"),
		&success("failed: 1 test")
	));
	assert_eq!(
		background_jobs::take_async_result_for_session(sid, "job5-3")
			.unwrap()
			.async_call
			.as_ref()
			.map(|call| call.status),
		Some(ToolResultStatus::Completed)
	);
	finish(sid);
}

/// A session whose transcript holds the call `toolu_1` and its first result,
/// which says the call runs when `running` is set.
fn transcript(running: bool) -> ChatSession {
	let call = crate::session::Message {
		role: "assistant".to_string(),
		tool_calls: Some(serde_json::json!([{
			"id": "toolu_1", "type": "function", "function": {"name": "slow", "arguments": "{}"}
		}])),
		..Default::default()
	};
	let first = crate::session::Message {
		role: "tool".to_string(),
		tool_call_id: Some("toolu_1".to_string()),
		name: Some("slow".to_string()),
		content: "`slow` is still running as job `job6-1`.".to_string(),
		tool_result_status: running.then_some(ToolResultStatus::Running),
		..Default::default()
	};
	let mut chat = ChatSession::for_tests(vec![call, first]);
	chat.session.info.name = "async-calls-late".to_string();
	chat
}

/// Everything queued for the session, in queue order.
async fn queued(session_id: &str) -> Vec<InboxMessage> {
	with_session_id(session_id.to_string(), async {
		std::iter::from_fn(inbox::try_pop_inbox_message).collect::<Vec<_>>()
	})
	.await
}

#[tokio::test]
async fn a_late_result_is_the_tool_result_of_its_running_call() {
	let sid = session("late").await;
	let config = crate::session::chat::test_support::fake_provider_config();
	let mut chat = transcript(true);
	chat.session.info.name = sid.clone();
	inbox::push_inbox_message_for_session(
		&sid,
		InboxMessage {
			source: InboxSource::Inject,
			content: "first".to_string(),
		},
	);
	assert!(deliver(
		&sid,
		"job6-1",
		running_call(&sid, "job6-1"),
		&success("227 passed")
	));
	let mut batch = queued(&sid).await;
	assert_eq!(batch.len(), 2);

	let late = crate::session::chat::response::tool_execution::add_late_tool_results(&mut batch, &mut chat, &config)
		.await
		.expect("late results join the transcript");
	assert_eq!(late, vec!["job6-1".to_string()]);

	// The result goes in as the call's own, after the result that said it runs.
	let results: Vec<&crate::session::Message> = chat
		.session
		.messages
		.iter()
		.filter(|message| message.role == "tool")
		.collect();
	assert_eq!(results.len(), 2);
	assert_eq!(results[1].tool_call_id.as_deref(), Some("toolu_1"));
	assert_eq!(results[1].name.as_deref(), Some("slow"));
	assert_eq!(results[1].content, "227 passed");
	assert_eq!(results[1].tool_result_status, Some(ToolResultStatus::Completed));
	// Its delivery is spent with it; the text of the user's own comes next.
	assert_eq!(batch.len(), 1);
	assert_eq!(batch[0].content, "first");
	assert!(!background_jobs::has_async_result_for_session(&sid));
	finish(&sid);
}

#[tokio::test]
async fn a_delivery_for_an_ordinary_result_stays_text() {
	let sid = session("late-text").await;
	let config = crate::session::chat::test_support::fake_provider_config();
	let mut chat = transcript(false);
	chat.session.info.name = sid.clone();
	assert!(deliver(
		&sid,
		"job6-2",
		running_call(&sid, "job6-2"),
		&success("227 passed")
	));
	let mut batch = queued(&sid).await;

	let late = crate::session::chat::response::tool_execution::add_late_tool_results(&mut batch, &mut chat, &config)
		.await
		.expect("nothing to add");
	assert!(late.is_empty());

	// The model was answered with an ordinary result, final as far as it knows:
	// it gets the job's output as the delivery it is, once, with no status.
	assert_eq!(batch.len(), 1);
	assert!(batch[0].content.contains("227 passed"));
	assert_eq!(
		chat.session
			.messages
			.iter()
			.filter(|message| message.role == "tool")
			.count(),
		1
	);
	assert!(!background_jobs::has_async_result_for_session(&sid));
	finish(&sid);
}

#[tokio::test]
async fn a_turn_of_late_results_alone_keeps_a_note_to_start_it() {
	let sid = session("late-note").await;
	let config = crate::session::chat::test_support::fake_provider_config();
	let mut chat = transcript(true);
	chat.session.info.name = sid.clone();
	assert!(deliver(
		&sid,
		"job6-3",
		running_call(&sid, "job6-3"),
		&CallToolResult::error(vec![ContentBlock::text("build failed")])
	));
	let batch = queued(&sid).await;
	let (_cancel, cancelled) = tokio::sync::watch::channel(false);
	with_session_id(sid.clone(), chat.add_inbox_batch(batch, &config, cancelled))
		.await
		.expect("the delivery starts a turn");

	// The failed result goes in as the call's own, and a note starts the turn after it.
	let messages = &chat.session.messages;
	let last = messages.last().expect("the note");
	assert_eq!(last.role, "user");
	assert!(
		last.content
			.contains("Background job `job6-3` finished. Its result is the tool result right before this message."),
		"{}",
		last.content
	);
	let result = messages
		.iter()
		.rev()
		.find(|message| message.role == "tool")
		.expect("the late result");
	assert_eq!(result.tool_call_id.as_deref(), Some("toolu_1"));
	assert_eq!(result.content, "build failed");
	assert_eq!(result.tool_result_status, Some(ToolResultStatus::Failed));
	assert!(!background_jobs::has_async_result_for_session(&sid));
	finish(&sid);
}

#[tokio::test]
async fn a_task_a_server_left_running_is_the_call_s_running_result() {
	let sid = session("server-task").await;
	let round_started = std::time::SystemTime::now();
	tokio::time::sleep(Duration::from_millis(20)).await;
	let claim = running_call(&sid, "job8-1");

	// What the server said is replaced by the short running result of that call.
	let mut result = McpToolResult::success(
		"slow".to_string(),
		"toolu_1".to_string(),
		"Task job8-1 is working".to_string(),
	);
	mark_running(&mut result, &sid, round_started);
	assert_eq!(
		result.async_call.as_ref().map(|call| call.key.clone()),
		Some("job8-1".to_string())
	);
	assert_eq!(result.extract_content(), "`slow` is still running as job `job8-1`.");

	// A failed result is the call's outcome: it stays what the server said.
	let mut failed = McpToolResult::error(
		"slow".to_string(),
		"toolu_1".to_string(),
		"the server lost the task".to_string(),
	);
	mark_running(&mut failed, &sid, round_started);
	assert!(failed.is_error());
	assert_eq!(failed.extract_content(), "the server lost the task");
	assert!(failed.async_call.is_none());

	// A job left by a call before this round is not this call's, though the id is the same.
	let older = running_call(&sid, "job8-2");
	tokio::time::sleep(Duration::from_millis(20)).await;
	let round = std::time::SystemTime::now();
	let mut other = McpToolResult::success(
		"slow".to_string(),
		"toolu_1".to_string(),
		"an older task is working".to_string(),
	);
	mark_running(&mut other, &sid, round);
	assert!(other.async_call.is_none());
	assert_eq!(other.extract_content(), "an older task is working");

	// Once the calls ended there is nothing running to name: the older job shares
	// the id and was registered since this round started, so it ends as well.
	assert!(deliver(&sid, "job8-1", claim, &success("227 passed")));
	assert!(deliver(&sid, "job8-2", older, &success("older done")));
	let mut ended = McpToolResult::success("slow".to_string(), "toolu_1".to_string(), "done after all".to_string());
	mark_running(&mut ended, &sid, round_started);
	assert!(ended.async_call.is_none());
	finish(&sid);
}

#[test]
fn a_result_keeps_its_status_through_the_session_file() {
	let first = transcript(true).session.messages.pop().expect("the running result");
	let line = serde_json::to_string(&first).expect("serializable");
	assert!(line.contains("\"tool_result_status\":\"running\""), "{line}");
	let back: crate::session::Message = serde_json::from_str(&line).expect("deserializable");
	assert_eq!(back.tool_result_status, Some(ToolResultStatus::Running));

	// An ordinary result stores nothing it did not before.
	let ordinary = transcript(false).session.messages.pop().expect("the ordinary result");
	assert!(!serde_json::to_string(&ordinary)
		.expect("serializable")
		.contains("tool_result_status"));
}

#[tokio::test]
async fn a_slow_call_is_handed_off_and_ends_with_its_whole_result() {
	let sid = session("yield").await;
	let structured = json!({"passed": 227, "failed": ["test_login"]});
	let mut result = success("227 passed, 1 failed: test_login");
	result.structured_content = Some(structured.clone());
	let first = round(Duration::from_millis(10), &sid, execution(300, result, None)).await;

	// The round is answered with the running result: short, with the job's key.
	let Some(running) = first.async_call.clone() else {
		panic!(
			"the round waited for the call's own result: {}",
			first.extract_content()
		)
	};
	assert_eq!(running.status, ToolResultStatus::Running);
	assert_eq!(first.tool_id, "toolu_1");
	assert_eq!(first.extract_content(), running_receipt("slow", &running.key));
	assert!(
		!background_jobs::has_async_result_for_session(&sid),
		"the call is still running"
	);

	// It keeps the place its kind of call held in the turn's read/write order.
	assert!(background_jobs::has_async_calls_for_session(&sid));
	assert_eq!(background_jobs::detached_calls_for_session(&sid, false).len(), 1);
	assert_eq!(background_jobs::detached_calls_for_session(&sid, true).len(), 1);

	wait_for(|| background_jobs::has_async_result_for_session(&sid)).await;
	let typed = background_jobs::take_async_result_for_session(&sid, &running.key).expect("the call's typed result");
	assert_eq!(typed.tool_id, "toolu_1");
	assert_eq!(
		typed.async_call.as_ref().map(|call| call.status),
		Some(ToolResultStatus::Completed)
	);
	assert_eq!(typed.result.structured_content, Some(structured));
	// The text is the call's own; what `extract_content` adds to it is the
	// structured content every result carries as metadata.
	let texts: Vec<&str> = typed
		.result
		.content
		.iter()
		.filter_map(|block| block.as_text())
		.map(|text| text.text.as_str())
		.collect();
	assert_eq!(texts, vec!["227 passed, 1 failed: test_login"]);

	// A model that cannot be sent a late result gets the same by the inbox.
	let delivered = queued(&sid).await;
	assert_eq!(delivered.len(), 1);
	assert!(
		matches!(&delivered[0].source, InboxSource::BackgroundJob { id } if id == &running.key),
		"{:?}",
		delivered[0].source
	);
	assert!(
		delivered[0].content.contains("227 passed, 1 failed: test_login"),
		"{}",
		delivered[0].content
	);
	assert!(!delivered[0].content.contains(DELIVERY_ERROR_ATTR));

	wait_for(|| {
		!background_jobs::has_async_calls_for_session(&sid)
			&& background_jobs::detached_calls_for_session(&sid, false).is_empty()
	})
	.await;
	finish(&sid);
}

#[tokio::test]
async fn a_call_that_answers_in_time_is_never_handed_off() {
	let sid = session("yield-fast").await;
	let first = round(
		Duration::from_secs(3600),
		&sid,
		execution(0, success("done at once"), None),
	)
	.await;
	assert_eq!(first.async_call, None);
	assert_eq!(first.extract_content(), "done at once");
	assert!(!background_jobs::has_async_calls_for_session(&sid));
	assert!(background_jobs::detached_calls_for_session(&sid, false).is_empty());
	assert!(queued(&sid).await.is_empty());
	finish(&sid);
}

#[tokio::test]
async fn the_running_result_wins_a_call_that_ends_right_after_the_hand_off() {
	let sid = session("yield-race").await;
	let call = McpToolCall {
		tool_name: "slow".to_string(),
		parameters: json!({}),
		tool_id: "toolu_1".to_string(),
	};
	// Handed off, and ended before the round came round to it.
	let (handed_off, handed_off_rx) = oneshot::channel();
	let key = "job9-1";
	let task = tokio::spawn(async move {
		let _ = handed_off.send(running_result(&call, key, true));
		Ok((
			McpToolResult {
				tool_name: "slow".to_string(),
				tool_id: "toolu_1".to_string(),
				result: success("the outcome"),
				script_calls: Vec::new(),
				async_call: None,
			},
			0,
		))
	});
	let (first, _) = answered(task, handed_off_rx).await.unwrap().unwrap();
	assert_eq!(
		first.async_call.as_ref().map(|call| call.key.clone()),
		Some(key.to_string())
	);
	assert_ne!(first.extract_content(), "the outcome");

	// A call that was never a candidate ends as itself: its channel closes.
	let (never, never_rx) = oneshot::channel();
	drop(never);
	let own = success("its own");
	let task = tokio::spawn(async move {
		Ok((
			McpToolResult {
				tool_name: "slow".to_string(),
				tool_id: "toolu_2".to_string(),
				result: own,
				script_calls: Vec::new(),
				async_call: None,
			},
			0,
		))
	});
	let (first, _) = answered(task, never_rx).await.unwrap().unwrap();
	assert_eq!(first.async_call, None);
	assert_eq!(first.extract_content(), "its own");
	finish(&sid);
}

#[tokio::test]
async fn a_stopped_call_ends_as_stopped_and_the_call_is_cancelled() {
	let sid = session("stopped").await;
	let dropped = Arc::new(AtomicBool::new(false));
	let first = round(
		Duration::from_millis(10),
		&sid,
		execution(600_000, success("never"), Some(dropped.clone())),
	)
	.await;
	let key = first.async_call.expect("handed off").key;
	assert!(!dropped.load(Ordering::SeqCst), "the call runs on its own");

	assert!(background_jobs::stop_task_for_session(&sid, &key));
	wait_for(|| background_jobs::has_async_result_for_session(&sid)).await;
	assert!(
		dropped.load(Ordering::SeqCst),
		"stopping the job cancels the call where it runs"
	);
	let typed = background_jobs::take_async_result_for_session(&sid, &key).expect("the call's result");
	assert_eq!(
		typed.async_call.as_ref().map(|call| call.status),
		Some(ToolResultStatus::Failed)
	);
	assert_eq!(typed.extract_content(), STOPPED);
	let delivered = queued(&sid).await;
	assert_eq!(delivered.len(), 1);
	assert!(
		delivered[0].content.contains(DELIVERY_ERROR_ATTR),
		"{}",
		delivered[0].content
	);

	// What is gone cannot be stopped again.
	assert!(!background_jobs::stop_task_for_session(&sid, &key));
	finish(&sid);
}
