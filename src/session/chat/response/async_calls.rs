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

//! Tool calls that outlive their round, and Anthropic's `wait` call that waits
//! for them.
//!
//! A call still running `mcp.async_yield_seconds` after it started is answered
//! with a running result and the model goes on. The call itself keeps running
//! where it was, so it still holds the turn's read/write order, and its outcome
//! is queued as the call's own late result. A model that is offered the `wait`
//! tool asks for it; the round then holds that call, never the running one,
//! until a result, a message from the user, a cancellation or the time limit
//! ends the hold. Wording and limits follow Anthropic's "Make tool calls async":
//! <https://platform.claude.com/docs/en/agents-and-tools/tool-use/make-tool-calls-async>

use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, Instant};

use anyhow::Result;
use octolib::llm::ToolResultStatus;
use rmcp::model::{CallToolResult, ContentBlock};
use tokio::sync::{oneshot, watch};

use crate::config::Config;
use crate::mcp::{AsyncCall, McpToolCall, McpToolResult, WAIT_TOOL_NAME};
use crate::session::background_jobs::{self, Claim};
use crate::session::chat::session::ChatSession;
use crate::utils::terminal_output;

/// Whether a slow call of `tool_name` is answered with a running result: one
/// that goes to an MCP server or runs a script (`code`, a project tool). The
/// built-in orchestration tools answer at once and keep their own lifecycle.
fn yields_when_slow(tool_name: &str) -> bool {
	if tool_name == crate::mcp::code::TOOL_NAME {
		return true;
	}
	crate::mcp::tool_map::get_server_for_tool(tool_name).is_some_and(|server| {
		server.name() == crate::mcp::core::local_tool::SERVER_NAME
			|| !matches!(server.connection_type(), crate::config::McpConnectionType::Builtin)
	})
}

/// What a tool call answers while it runs: its result and the milliseconds it took.
pub(crate) type CallOutcome = Result<(McpToolResult, u64)>;

/// What one tool round does with a call that runs long.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Yield {
	/// Answer with a running result once the call has run this long.
	after: Duration,
	/// The model takes async results natively, so the running result can be the
	/// short one Anthropic asks for; any other model is told how the result
	/// will reach it.
	native: bool,
}

impl Yield {
	/// The plan for `call`, or `None` when the round waits for it however
	/// long it takes. `native` says whether the session's model takes async
	/// results natively.
	pub(crate) fn for_call(config: &Config, call: &McpToolCall, native: bool) -> Option<Self> {
		let seconds = config.mcp.async_yield_seconds;
		if seconds == 0 || !yields_when_slow(&call.tool_name) {
			return None;
		}
		Some(Self {
			after: Duration::from_secs(seconds),
			native,
		})
	}

	/// Await the running call for its round. Answered in time, its result is the
	/// round's. Past `after` the call is registered as its own job and handed
	/// off: `handed_off` carries the running result to the round, the call goes
	/// on exactly where it was, and its outcome is queued as its late result.
	/// `finished` closes when the call ends, for the rounds that come after.
	#[allow(clippy::too_many_arguments)]
	pub(crate) async fn run(
		self,
		mut execution: Pin<Box<dyn Future<Output = CallOutcome> + Send>>,
		call: McpToolCall,
		session_id: String,
		server_name: String,
		read_only: bool,
		finished: watch::Receiver<()>,
		handed_off: oneshot::Sender<McpToolResult>,
	) -> Result<(McpToolResult, u64)> {
		let deadline = tokio::time::Instant::now() + self.after;
		let outcome = tokio::select! {
			outcome = &mut execution => Some(outcome),
			_ = tokio::time::sleep_until(deadline) => None,
		};
		match outcome {
			Some(outcome) => outcome,
			None => {
				self.hand_off(
					execution,
					call,
					session_id,
					server_name,
					read_only,
					finished,
					handed_off,
				)
				.await
			}
		}
	}

	#[allow(clippy::too_many_arguments)]
	async fn hand_off(
		self,
		execution: Pin<Box<dyn Future<Output = CallOutcome> + Send>>,
		call: McpToolCall,
		session_id: String,
		server_name: String,
		read_only: bool,
		finished: watch::Receiver<()>,
		handed_off: oneshot::Sender<McpToolResult>,
	) -> Result<(McpToolResult, u64)> {
		// Without a handle for the job the call stays the round's own.
		let Ok(key) = crate::mcp::client::next_job_key().await else {
			return execution.await;
		};
		let (mut stop, claim) = background_jobs::register_async_call_for_session(
			&session_id,
			&server_name,
			&key,
			&label(&call),
			&call.tool_name,
			&call.tool_id,
		);
		background_jobs::note_detached_call(&session_id, read_only, finished);
		crate::log_info!(
			"tool call '{}' handed off as job {}: still running after {}s",
			call.tool_name,
			key,
			self.after.as_secs()
		);
		let job = LateCall {
			session_id,
			key: key.clone(),
			claim,
		};
		// A round already gone (cancelled) leaves the call the job's own.
		let _ = handed_off.send(running_result(&call, &key, self.native));
		let result = tokio::select! {
			outcome = execution => outcome.map(|(result, _)| result.result).unwrap_or_else(|error| {
				CallToolResult::error(vec![ContentBlock::text(format!("Tool execution failed: {error}"))])
			}),
			_ = signalled(&mut stop) => {
				// Dropping the call cancels it where it runs.
				crate::log_info!("tool call '{}' stopped as job {}", call.tool_name, key);
				CallToolResult::error(vec![ContentBlock::text(STOPPED)])
			}
		};
		job.deliver(result, &call);
		Ok((McpToolResult::success(call.tool_name, call.tool_id, String::new()), 0))
	}
}

/// The round's side of a call that may be handed off: its own result while it
/// answers in time, else the running result it was handed off with.
pub(crate) async fn answered(
	task: tokio::task::JoinHandle<Result<(McpToolResult, u64)>>,
	handed_off: oneshot::Receiver<McpToolResult>,
) -> Result<Result<(McpToolResult, u64)>, tokio::task::JoinError> {
	// A call that ended right after its limit was handed off first: its
	// running result is the one the round must answer with. A call that was
	// never a candidate closes the channel at once.
	tokio::select! {
		biased;
		Ok(first) = handed_off => Ok(Ok((first, 0))),
		result = task => result,
	}
}

/// A job label in the style of a detached task's: what `/status` lists.
fn label(call: &McpToolCall) -> String {
	let arguments = call.parameters.to_string();
	match arguments.as_str() {
		"" | "{}" => call.tool_name.clone(),
		_ => format!("{} {}", call.tool_name, arguments.chars().take(80).collect::<String>()),
	}
}

/// The running result of a call that outlives its round: the first result of
/// that call, so it carries the job's key and says the work is still running.
fn running_result(call: &McpToolCall, key: &str, native: bool) -> McpToolResult {
	McpToolResult {
		tool_name: call.tool_name.clone(),
		tool_id: call.tool_id.clone(),
		result: CallToolResult::success(vec![ContentBlock::text(if native {
			running_receipt(&call.tool_name, key)
		} else {
			background_notice(key)
		})]),
		script_calls: Vec::new(),
		// Only a model that takes async results is told the status. Any other is
		// answered with an ordinary result, final as far as the API is concerned.
		async_call: native.then(|| AsyncCall {
			key: key.to_string(),
			status: ToolResultStatus::Running,
		}),
	}
}

/// What a model that takes native async results is told while a call runs.
/// Short, as Anthropic asks: content that reads like an outcome can pass for
/// the call's final result. The key is what `monitor` and `wait` refer to.
pub(crate) fn running_receipt(tool_name: &str, key: &str) -> String {
	format!("`{tool_name}` is still running as job `{key}`.")
}

/// What any other model is told while a call runs in the background.
fn background_notice(key: &str) -> String {
	format!(
		"Still running in the background as job `{key}`. Its result arrives by itself as your next user \
		 message. Do not call `monitor` to check on it: listing shows no progress and does not bring the \
		 result sooner. If it runs for minutes, a status check comes by itself too. Keep doing work that \
		 doesn't need it. If none is left, reply with a short status and no tool call; the result wakes you."
	)
}

/// A call the round answered with a running result while it keeps running.
#[derive(Debug, Clone)]
struct LateCall {
	session_id: String,
	key: String,
	claim: Claim,
}

impl LateCall {
	/// The call ended, however it ended: its outcome is queued as the call's
	/// late result, whole, so structured content reaches the model as it would
	/// have on time.
	fn deliver(self, result: CallToolResult, call: &McpToolCall) {
		let whole = McpToolResult {
			tool_name: call.tool_name.clone(),
			tool_id: call.tool_id.clone(),
			result,
			script_calls: Vec::new(),
			async_call: None,
		};
		let failed = if whole.is_error() {
			background_jobs::DELIVERY_ERROR_ATTR
		} else {
			""
		};
		let open_tag = format!("<background_job task=\"{}\"{failed}>", self.key);
		if !background_jobs::deliver_async_call_for_session(
			&self.session_id,
			&self.key,
			&whole.extract_content(),
			self.claim,
			&open_tag,
			&whole.result,
		) {
			crate::log_debug!(
				"call {}: registration replaced before its outcome; dropping the result",
				self.key
			);
		}
	}
}

/// Whether the model was answered with a running result for its call
/// `tool_id`: its outcome then goes to that call as its late result. Anything
/// else — a model without the wait tool, a round cancelled before its result
/// was stored — gets the job's delivery as text.
pub(crate) fn answered_as_running(chat_session: &ChatSession, tool_id: &str) -> bool {
	chat_session.session.messages.iter().any(|message| {
		message.role == "tool"
			&& message.tool_call_id.as_deref() == Some(tool_id)
			&& message.tool_result_status == Some(ToolResultStatus::Running)
	})
}

/// The first result of a call that a server's task left running during this
/// round, where the model takes async results natively: the short running
/// result naming the job, so the call's outcome follows as its late result. A
/// result that says so already, or failed, is left as it is.
pub(crate) fn mark_running(result: &mut McpToolResult, session_id: &str, since: std::time::SystemTime) {
	if result.async_call.is_some() || result.is_error() {
		return;
	}
	let Some(running) = background_jobs::async_call_for_session(session_id, &result.tool_id, since) else {
		return;
	};
	result.result = CallToolResult::success(vec![ContentBlock::text(running_receipt(
		&result.tool_name,
		&running.key,
	))]);
	result.async_call = Some(running);
}

/// Time as a hold of the wait tool sees it. octomind reads tokio's clock; a
/// test decides when time passes.
pub(crate) trait Pace: Send + Sync {
	fn now(&self) -> Instant;
	/// Resolves once `now` is `at` or later.
	fn until<'a>(&'a self, at: Instant) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>>;
}

/// tokio's clock.
pub(crate) struct TokioPace;

impl Pace for TokioPace {
	fn now(&self) -> Instant {
		tokio::time::Instant::now().into_std()
	}

	fn until<'a>(&'a self, at: Instant) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
		Box::pin(tokio::time::sleep_until(tokio::time::Instant::from_std(at)))
	}
}

/// What a call says when it was ended before it finished, in Anthropic's
/// wording: the result of a call that was stopped on request. The model must
/// not take it for the call's outcome.
pub(crate) const STOPPED: &str = "This tool call was stopped before it finished. Its outcome is unknown.";

/// Whether the model's call is Anthropic's wait tool. A tool of a server that
/// is called `wait` is that server's: the wait tool is only offered where
/// there is none.
pub(crate) fn is_wait_call(call: &McpToolCall) -> bool {
	call.tool_name == WAIT_TOOL_NAME && crate::mcp::tool_map::get_server_for_tool(WAIT_TOOL_NAME).is_none()
}

/// How long one hold of the wait tool lasts at most: the smaller of what the
/// model asked for (`timeout_seconds`, if it is a sane number) and
/// `max_wait_seconds`, which never exceeds a day.
pub(crate) fn limit_seconds(input: &serde_json::Value, max_wait_seconds: u32) -> u64 {
	let requested = input
		.get("timeout_seconds")
		.and_then(serde_json::Value::as_f64)
		.filter(|seconds| seconds.is_finite() && *seconds >= 1.0)
		.map(|seconds| seconds.floor() as u64)
		.unwrap_or(u64::MAX);
	requested.min(u64::from(max_wait_seconds)).min(86_400)
}

/// Why a hold of the wait tool ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HoldEnd {
	/// A running call has a result to send.
	Result,
	/// The user sent a message.
	User,
	/// The time limit passed, or a status check of the running calls came first.
	Limit,
	/// The turn was cancelled.
	Cancelled,
}

/// Whether a message of the user's own is waiting for the turn: one typed into
/// the terminal, or one queued in the inbox.
fn user_pending(session_id: &str) -> bool {
	crate::session::inbox::user_message_pending(session_id) || terminal_output::has_typed_messages()
}

async fn inbox_wake(session_id: &str) {
	match crate::session::inbox::notify_for_session(session_id) {
		Some(notify) => notify.notified().await,
		None => std::future::pending().await,
	}
}

/// Ends when the watch is set, or when its channel closes and can no longer
/// say so.
async fn signalled(rx: &mut watch::Receiver<bool>) {
	loop {
		if *rx.borrow() {
			return;
		}
		if rx.changed().await.is_err() {
			return;
		}
	}
}

/// Hold a wait call: leave it unanswered until a running call has a result to
/// send, the user sends a message, the turn is cancelled or `limit` passes,
/// whichever comes first. Event-driven throughout: nothing is polled.
async fn hold(session_id: &str, limit: Duration, cancelled: Option<watch::Receiver<bool>>, pace: &impl Pace) -> Held {
	let started = pace.now();
	let mut cancelled = cancelled;
	loop {
		// Registered before the state is read, so a wake that lands in between
		// is not lost.
		let inbox = inbox_wake(session_id);
		let typed = terminal_output::typed_wake();
		tokio::pin!(inbox, typed);
		let elapsed = pace.now().duration_since(started);
		let end = if background_jobs::has_async_result_for_session(session_id) {
			HoldEnd::Result
		} else if user_pending(session_id) {
			HoldEnd::User
		} else if cancelled.as_ref().is_some_and(|rx| *rx.borrow()) {
			HoldEnd::Cancelled
		} else if elapsed >= limit || crate::session::inbox::status_check_pending(session_id) {
			// A status check follows the answer, so the model decides on it now.
			HoldEnd::Limit
		} else {
			tokio::select! {
				_ = pace.until(started + limit) => {}
				_ = inbox.as_mut() => {}
				_ = typed.as_mut() => {}
				_ = async {
					match cancelled.as_mut() {
						Some(rx) => signalled(rx).await,
						None => std::future::pending().await,
					}
				} => {
					if cancelled.as_ref().is_some_and(|rx| !*rx.borrow()) {
						// The sender closed without cancelling. No further signal can arrive.
						cancelled = None;
					}
				}
			}
			continue;
		};
		return Held {
			seconds: elapsed.as_secs(),
			end,
		};
	}
}

/// How a hold ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Held {
	/// Whole seconds the wait call was held.
	pub(crate) seconds: u64,
	pub(crate) end: HoldEnd,
}

/// Answer one wait call of a round. It is held only when it is the response's
/// only call and a call is running: with another call in the same response
/// holding would delay that call's first result, and with none running no
/// result can arrive. `max_wait_seconds` bounds the hold.
pub(crate) async fn answer(
	session_id: &str,
	call: &McpToolCall,
	alone: bool,
	max_wait_seconds: u32,
	cancelled: Option<watch::Receiver<bool>>,
	pace: &impl Pace,
) -> Held {
	if !alone || !background_jobs::has_async_calls_for_session(session_id) {
		return Held {
			seconds: 0,
			end: HoldEnd::Limit,
		};
	}
	if user_pending(session_id) {
		// Nothing to hold for: the user's message must not wait behind the hold.
		return Held {
			seconds: 0,
			end: HoldEnd::User,
		};
	}
	let limit = Duration::from_secs(limit_seconds(&call.parameters, max_wait_seconds));
	crate::log_debug!("wait: holding up to {}s for a running tool call", limit.as_secs());
	let held = hold(session_id, limit, cancelled, pace).await;
	crate::log_debug!("wait: held {}s, ended by {:?}", held.seconds, held.end);
	held
}

/// The text of a wait call's answer, in Anthropic's recommended wording: it
/// tells how the wait ended. Never a running result.
pub(crate) fn wait_answer(session_id: &str, held_seconds: u64, user_follows: bool) -> String {
	let running = background_jobs::has_async_calls_for_session(session_id);
	let text = if background_jobs::has_async_result_for_session(session_id) {
		"A result arrived.".to_string()
	} else if !running {
		"No call is running.".to_string()
	} else {
		format!("No news. The wait ended after {held_seconds} seconds.")
	};
	// A message from the user ends the hold; the call stays running, so the
	// model is told to answer the user now rather than wait again.
	if user_follows && running {
		format!("{text} {USER_FOLLOWS}")
	} else {
		text
	}
}

/// Anthropic's recommended addition to a wait answer that ends on a message
/// from the user while a call is still running.
const USER_FOLLOWS: &str =
	"If a message from the user follows that you have not answered and it needs a tool call, make that \
call now. Otherwise write your reply in a response with no call, even if you can only say that the work is \
still running. Do not call wait in that response.";

#[cfg(test)]
#[path = "async_calls_tests.rs"]
mod tests;
