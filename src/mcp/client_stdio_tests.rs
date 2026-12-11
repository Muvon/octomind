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

//! Real-transport tests for the MCP client, complementing the in-memory peer
//! tests in `client_tests.rs`: stdio spawn/timeout/stderr paths against
//! short-lived local stub processes, HTTP failure mapping against a refused
//! loopback port (never an external endpoint), connection reuse in
//! `get_or_connect`, `list_tools`, and the `call_tool` timeout / MRTR / task
//! error arms the in-memory tests do not reach.
//!
//! Every test is `#[serial]`: the client registry and the CLI notification
//! sender are process globals.

use super::*;
use futures::channel::mpsc;
use futures::StreamExt;
use rmcp::model::{
	CallToolResult, ClientRequest, ContentBlock, CreateTaskResult, DetailedTask, GetTaskResult, InputRequiredResult,
	JsonRpcMessage, ListToolsResult, Resource, ServerResult, Task, TaskPayload, TaskStatus,
};
use rmcp::service::{RxJsonRpcMessage, TxJsonRpcMessage};
use serial_test::serial;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc as StdArc;

/// Upper bound for any single await — a hang fails fast instead of stalling
/// the whole test binary.
const WAIT: Duration = Duration::from_secs(2);

fn unique_server(tag: &str) -> String {
	format!("octomind-test-stdio-{tag}")
}

/// A client service served over an in-memory transport (same shape as the
/// fake peer in `client_tests.rs`; the helpers are module-private there).
struct InMemoryPeer {
	service: McpService,
	incoming: mpsc::UnboundedSender<RxJsonRpcMessage<RoleClient>>,
	outgoing: mpsc::UnboundedReceiver<TxJsonRpcMessage<RoleClient>>,
}

fn serve_in_memory(server_name: &str) -> InMemoryPeer {
	let (in_tx, in_rx) = mpsc::unbounded::<RxJsonRpcMessage<RoleClient>>();
	let (out_tx, out_rx) = mpsc::unbounded::<TxJsonRpcMessage<RoleClient>>();
	let service = rmcp::service::serve_directly(
		OctoClientHandler::new(&stdin_config(server_name, "unused-in-memory", Vec::new(), 5)),
		(out_tx, in_rx),
		None,
	);
	InMemoryPeer {
		service,
		incoming: in_tx,
		outgoing: out_rx,
	}
}

fn stdin_config(name: &str, command: &str, args: Vec<String>, timeout_seconds: u64) -> McpServerConfig {
	McpServerConfig::Stdin {
		name: name.to_string(),
		// For registered in-memory services the command is never spawned.
		command: command.to_string(),
		args,
		timeout_seconds,
		tools: vec![],
		env: HashMap::new(),
		cwd: None,
		auto_bind: None,
	}
}

fn tool_call(tool_id: &str) -> McpToolCall {
	McpToolCall {
		tool_name: "echo".to_string(),
		parameters: serde_json::json!({"x": 1}),
		tool_id: tool_id.to_string(),
	}
}

/// Answer every client request with `respond(request)`; `None` stays silent
/// (no response is ever sent for that request).
fn spawn_responder(
	mut outgoing: mpsc::UnboundedReceiver<TxJsonRpcMessage<RoleClient>>,
	incoming: mpsc::UnboundedSender<RxJsonRpcMessage<RoleClient>>,
	respond: impl Fn(ClientRequest) -> Option<ServerResult> + Send + 'static,
) -> tokio::task::JoinHandle<()> {
	tokio::spawn(async move {
		while let Some(message) = outgoing.next().await {
			if let JsonRpcMessage::Request(request) = message {
				if let Some(response) = respond(request.request) {
					incoming
						.unbounded_send(JsonRpcMessage::response(response, request.id))
						.expect("fake server channel must stay open");
				}
			}
		}
	})
}

// ---------------------------------------------------------------------------
// connect_stdio — real child processes
// ---------------------------------------------------------------------------

#[serial]
#[tokio::test]
async fn connect_stdio_reports_spawn_failure_from_both_lifecycle_attempts() {
	let name = unique_server("spawn-fail");
	let server = stdin_config(&name, "octomind-test-no-such-binary", Vec::new(), 5);

	let error = connect_stdio(&server)
		.await
		.err()
		.expect("missing binary must fail both attempts");
	let msg = error.to_string();
	assert!(msg.contains("Failed to start MCP server"), "unexpected error: {msg}");
	assert!(
		msg.contains("modern:") && msg.contains("legacy:"),
		"combined error must include both attempts: {msg}"
	);
	assert!(!is_connected(&name));
}

#[serial]
#[tokio::test]
async fn connect_stdio_times_out_against_silent_stub_and_caps_stderr() {
	let name = unique_server("timeout-stderr");
	// One blank stderr line (skipped by the drain), 60 numbered lines (the
	// diagnostic buffer caps at 50), then silence: the handshake can never
	// complete, so each lifecycle attempt runs into its 1s timeout. The
	// transport drop kills the `sleep` child.
	let server = stdin_config(
		&name,
		"sh",
		vec![
			"-c".to_string(),
			"printf '\\n' >&2; seq 1 60 >&2; exec sleep 30".to_string(),
		],
		1,
	);

	let start = std::time::Instant::now();
	let error = connect_stdio(&server)
		.await
		.err()
		.expect("silent stub must fail both attempts");
	assert!(
		start.elapsed() >= Duration::from_millis(1900),
		"both lifecycle attempts must run their timeout, took {:?}",
		start.elapsed()
	);
	let msg = error.to_string();
	assert!(
		msg.contains("Timed out establishing MCP connection"),
		"unexpected error: {msg}"
	);
	assert!(
		msg.contains("modern:") && msg.contains("legacy:"),
		"combined error must include both attempts: {msg}"
	);

	// The stderr drain task keeps only the last 50 lines per server.
	let buffer = crate::mcp::process::stderr_buffer_for(&name);
	let capped = tokio::time::timeout(WAIT, async {
		while buffer.lock().expect("stderr lock").len() != 50 {
			tokio::time::sleep(Duration::from_millis(10)).await;
		}
	})
	.await;
	assert!(capped.is_ok(), "stderr buffer must cap at 50 lines");
	assert!(
		buffer.lock().expect("stderr lock").iter().any(|line| line == "60"),
		"the newest lines must survive the cap"
	);

	assert!(!is_connected(&name));
	let _ = crate::mcp::process::cleanup_server_process(&name);
}

// ---------------------------------------------------------------------------
// connect_http — refused loopback endpoint, never an external one
// ---------------------------------------------------------------------------

#[serial]
#[tokio::test]
async fn connect_http_fails_fast_against_refused_loopback_endpoint() {
	let name = unique_server("http-refused");
	// Port 1 on loopback has no listener: connection refused, immediately.
	// The static Authorization header keeps OAuth discovery out of the path.
	// 10s per-attempt timeout: Winsock retries refused connects (~1s each),
	// so 2s trips the timeout on Windows before both attempts report.
	let mut server = McpServerConfig::http(&name, "http://127.0.0.1:1/mcp", 10, Vec::new());
	if let McpServerConfig::Http { headers, .. } = &mut server {
		headers.insert("Authorization".to_string(), "Bearer static".to_string());
	}

	let error = connect_http(&server).await.err().expect("refused endpoint must fail");
	let msg = error.to_string();
	assert!(
		msg.contains("Failed to initialize MCP server"),
		"unexpected error: {msg}"
	);
	assert!(
		msg.contains("modern:") && msg.contains("legacy:"),
		"combined error must include both attempts: {msg}"
	);
	assert!(!is_connected(&name));
}

// ---------------------------------------------------------------------------
// get_or_connect — reuse and reconnect arms
// ---------------------------------------------------------------------------

#[serial]
#[tokio::test]
async fn get_or_connect_reuses_live_http_connection_without_reconnecting() {
	let name = unique_server("http-reuse");
	let peer = serve_in_memory(&name);
	let registered = register(&name, peer.service);

	let mut server = McpServerConfig::http(&name, "http://127.0.0.1:1/mcp", 2, Vec::new());
	if let McpServerConfig::Http { headers, .. } = &mut server {
		headers.insert("Authorization".to_string(), "Bearer static".to_string());
	}

	let service = get_or_connect(&server)
		.await
		.expect("live connection must be reused, not reconnected");
	assert!(
		Arc::ptr_eq(&service, &registered),
		"must return the registered connection"
	);

	disconnect(&name);
}

#[serial]
#[tokio::test]
async fn get_or_connect_discards_closed_http_connection_and_reconnects() {
	let name = unique_server("http-stale");
	let peer = serve_in_memory(&name);
	let registered = register(&name, peer.service);
	registered.cancellation_token().cancel();
	assert!(!is_connected(&name), "cancelled service must read as closed");

	// 10s per-attempt timeout: see connect_http_fails_fast_against_refused_loopback_endpoint.
	let mut server = McpServerConfig::http(&name, "http://127.0.0.1:1/mcp", 10, Vec::new());
	if let McpServerConfig::Http { headers, .. } = &mut server {
		headers.insert("Authorization".to_string(), "Bearer static".to_string());
	}
	let error = get_or_connect(&server)
		.await
		.err()
		.expect("reconnect against a refused endpoint must fail");
	assert!(
		error.to_string().contains("Failed to initialize MCP server"),
		"unexpected error: {error}"
	);
	assert!(get(&name).is_none(), "stale connection must be discarded");
}

#[serial]
#[tokio::test]
async fn get_or_connect_reuses_live_stdio_connection() {
	let name = unique_server("stdio-reuse");
	let peer = serve_in_memory(&name);
	let registered = register(&name, peer.service);

	// No pgid is registered for the name, so liveness is unknown and the
	// open service is trusted — the command is never spawned.
	let server = stdin_config(&name, "unused-in-memory", Vec::new(), 30);
	let service = get_or_connect(&server)
		.await
		.expect("live stdio connection must be reused");
	assert!(Arc::ptr_eq(&service, &registered));

	disconnect(&name);
}

#[serial]
#[tokio::test]
async fn get_or_connect_starts_stdio_servers_through_the_process_manager() {
	let name = unique_server("stdio-start");
	let server = stdin_config(&name, "octomind-test-no-such-binary", Vec::new(), 5);

	let error = get_or_connect(&server)
		.await
		.err()
		.expect("spawn failure must propagate through ensure_server_running");
	assert!(
		error.to_string().contains("Failed to start server"),
		"unexpected error: {error}"
	);
}

// ---------------------------------------------------------------------------
// list_tools
// ---------------------------------------------------------------------------

#[serial]
#[tokio::test]
async fn list_tools_returns_the_advertised_tool_list() {
	let name = unique_server("list-tools");
	let InMemoryPeer {
		service,
		incoming,
		outgoing,
	} = serve_in_memory(&name);
	register(&name, service);
	let server = stdin_config(&name, "unused-in-memory", Vec::new(), 5);

	let responder = spawn_responder(outgoing, incoming, |request| match request {
		ClientRequest::ListToolsRequest(_) => Some(ServerResult::ListToolsResult(ListToolsResult::with_all_items(
			Vec::new(),
		))),
		_ => None,
	});
	let list = list_tools(&server).await.expect("tools/list must succeed");
	assert!(list.tools.is_empty());
	assert!(!list.session_scoped, "a list without cacheScope is shared");

	responder.abort();
	disconnect(&name);
}

/// `tools/list` names the calling session in its request metadata (the shared
/// connection's connect-time capabilities belong to another session) and
/// reports a list the server marks private as session-scoped.
#[serial]
#[tokio::test]
async fn list_tools_sends_the_calling_session_and_reports_private_lists() {
	let name = unique_server("list-session");
	let InMemoryPeer {
		service,
		incoming,
		outgoing,
	} = serve_in_memory(&name);
	register(&name, service);
	let server = stdin_config(&name, "unused-in-memory", Vec::new(), 5);
	let sessions = StdArc::new(std::sync::Mutex::new(Vec::new()));
	let seen = sessions.clone();

	let responder = spawn_responder(outgoing, incoming, move |request| match request {
		ClientRequest::ListToolsRequest(list) => {
			let wire = serde_json::to_value(&list).expect("serialize tools/list");
			seen.lock().unwrap().push(
				wire["params"]["_meta"]["io.modelcontextprotocol/clientCapabilities"]["experimental"]["session"]
					["session_id"]
					.clone(),
			);
			Some(ServerResult::ListToolsResult(
				ListToolsResult::with_all_items(Vec::new()).with_cache_scope(rmcp::model::CacheScope::Private),
			))
		}
		_ => None,
	});
	let list = crate::session::context::with_session_id("list-session-a".to_string(), async {
		list_tools(&server).await.expect("tools/list must succeed")
	})
	.await;
	assert!(list.session_scoped);
	assert_eq!(*sessions.lock().unwrap(), vec![serde_json::json!("list-session-a")]);

	responder.abort();
	disconnect(&name);
}

/// The calling session's `shell` grant rides in every `tools/list` request: a
/// server whose filter lacks `shell` is told `false`, an open filter, an exact
/// or prefix match, or a runtime overlay extra is told `true`.
#[serial]
#[tokio::test]
async fn list_tools_tells_the_server_whether_shell_is_granted() {
	let name = unique_server("list-shell");
	let InMemoryPeer {
		service,
		incoming,
		outgoing,
	} = serve_in_memory(&name);
	register(&name, service);
	let granted = StdArc::new(std::sync::Mutex::new(Vec::new()));
	let seen = granted.clone();
	let responder = spawn_responder(outgoing, incoming, move |request| match request {
		ClientRequest::ListToolsRequest(list) => {
			let wire = serde_json::to_value(&list).expect("serialize tools/list");
			seen.lock().unwrap().push(
				wire["params"]["_meta"]["io.modelcontextprotocol/clientCapabilities"]["experimental"]["session"]
					["shell"]
					.clone(),
			);
			Some(ServerResult::ListToolsResult(ListToolsResult::with_all_items(
				Vec::new(),
			)))
		}
		_ => None,
	});

	let server_with_tools = |tools: &[&str]| {
		let mut server = stdin_config(&name, "unused-in-memory", Vec::new(), 5);
		if let McpServerConfig::Stdin { tools: filter, .. } = &mut server {
			*filter = tools.iter().map(|tool| tool.to_string()).collect();
		}
		server
	};
	for tools in [&[][..], &["view"], &["shell"], &["sh*"], &["view", "*"]] {
		list_tools(&server_with_tools(tools))
			.await
			.expect("tools/list must succeed");
	}

	let overlay_cap = "list-shell-overlay";
	crate::config::runtime_overlay::set_capability_extras(
		overlay_cap,
		HashMap::from([(name.clone(), vec!["shell".to_string()])]),
	);
	list_tools(&server_with_tools(&["view"]))
		.await
		.expect("tools/list must succeed");
	crate::config::runtime_overlay::clear_capability_extras(overlay_cap);

	let expected = [true, false, true, true, true, true].map(serde_json::Value::from);
	assert_eq!(*granted.lock().unwrap(), expected);

	responder.abort();
	disconnect(&name);
}

#[serial]
#[tokio::test]
async fn list_tools_times_out_when_the_server_stays_silent() {
	let name = unique_server("list-timeout");
	let peer = serve_in_memory(&name);
	register(&name, peer.service);
	let server = stdin_config(&name, "unused-in-memory", Vec::new(), 1);

	let error = list_tools(&server).await.expect_err("silent server must time out");
	assert!(
		error.to_string().contains("tools/list timed out"),
		"unexpected error: {error}"
	);

	disconnect(&name);
}

// ---------------------------------------------------------------------------
// call_tool — timeout, MRTR and response-shape error arms
// ---------------------------------------------------------------------------

#[serial]
#[tokio::test]
async fn call_tool_maps_idle_timeout_to_the_actionable_error() {
	let name = unique_server("idle-timeout");
	let peer = serve_in_memory(&name);
	register(&name, peer.service);
	let server = stdin_config(&name, "unused-in-memory", Vec::new(), 1);

	// No responder: the round never hears back, not even progress, so the
	// idle (not absolute) timeout fires.
	let error = tokio::time::timeout(WAIT, call_tool(&server, &tool_call("call-idle"), None))
		.await
		.expect("idle timeout must fire within the harness wait")
		.expect_err("silent server must fail the round");
	let msg = error.to_string();
	assert!(msg.contains("timed out after PT1S idle"), "unexpected error: {msg}");
	assert!(msg.contains("check for side effects"), "unexpected error: {msg}");

	disconnect(&name);
}

/// Time the user spends answering an elicitation is not server silence: the
/// round's idle timer holds while a question is open for its call and
/// restarts once it closes.
#[serial]
#[tokio::test]
async fn call_tool_idle_timer_pauses_while_a_question_is_open() {
	/// Long enough for the round to send `tools/call` and register itself,
	/// well under the 1s idle timeout.
	const ROUND_START: Duration = Duration::from_millis(200);
	let name = unique_server("idle-question");
	let peer = serve_in_memory(&name);
	register(&name, peer.service);
	let server = stdin_config(&name, "unused-in-memory", Vec::new(), 1);
	let call_args = tool_call("call-question");

	let call = call_tool(&server, &call_args, None);
	tokio::pin!(call);
	assert!(tokio::time::timeout(ROUND_START, &mut call).await.is_err());
	let in_flight: Vec<InFlightCall> = IN_FLIGHT_CALLS
		.read()
		.unwrap()
		.values()
		.filter(|call| call.server == name)
		.cloned()
		.collect();
	assert_eq!(in_flight.len(), 1, "the round must be registered while in flight");

	let question = AwaitingUser::hold(in_flight);
	// WAIT is twice the 1s idle timeout: an unpaused timer would have fired.
	assert!(
		tokio::time::timeout(WAIT, &mut call).await.is_err(),
		"an open question must hold the idle timer"
	);

	drop(question);
	let error = tokio::time::timeout(WAIT, &mut call)
		.await
		.expect("the idle timer must restart once the question closes")
		.expect_err("silent server must still fail the round");
	let msg = error.to_string();
	assert!(msg.contains("timed out after PT1S idle"), "unexpected error: {msg}");
	assert!(
		!IN_FLIGHT_CALLS.read().unwrap().values().any(|call| call.server == name),
		"a finished round must unregister"
	);

	disconnect(&name);
}

#[serial]
#[tokio::test]
async fn call_tool_rejects_input_required_without_requests_or_state() {
	let name = unique_server("input-bare");
	let InMemoryPeer {
		service,
		incoming,
		outgoing,
	} = serve_in_memory(&name);
	register(&name, service);
	let server = stdin_config(&name, "unused-in-memory", Vec::new(), 5);

	let responder = spawn_responder(outgoing, incoming, |request| match request {
		ClientRequest::CallToolRequest(_) => {
			Some(ServerResult::InputRequiredResult(InputRequiredResult::new(None, None)))
		}
		_ => None,
	});
	let error = call_tool(&server, &tool_call("call-bare"), None)
		.await
		.expect_err("bare input_required must fail");
	assert!(
		error.to_string().contains("without inputRequests or requestState"),
		"unexpected error: {error}"
	);

	responder.abort();
	disconnect(&name);
}

#[serial]
#[tokio::test]
async fn call_tool_enforces_the_mrtr_round_limit_for_state_only_rounds() {
	let name = unique_server("mrtr-limit");
	let InMemoryPeer {
		service,
		incoming,
		outgoing,
	} = serve_in_memory(&name);
	register(&name, service);
	let server = stdin_config(&name, "unused-in-memory", Vec::new(), 5);

	// Every round answers state-only input_required: the client echoes the
	// state and backs off, until the round limit aborts the call.
	let responder = spawn_responder(outgoing, incoming, |request| match request {
		ClientRequest::CallToolRequest(_) => Some(ServerResult::InputRequiredResult(
			InputRequiredResult::from_request_state("opaque-forever"),
		)),
		_ => None,
	});
	let error = tokio::time::timeout(WAIT * 4, call_tool(&server, &tool_call("call-mrtr"), None))
		.await
		.expect("round limit must be reached within the harness wait")
		.expect_err("runaway input_required must fail");
	assert!(
		error
			.to_string()
			.contains("exceeded the MCP input-required round limit (10)"),
		"unexpected error: {error}"
	);

	responder.abort();
	disconnect(&name);
}

#[serial]
#[tokio::test]
async fn call_tool_rejects_unexpected_tools_call_response_type() {
	let name = unique_server("wrong-result");
	let InMemoryPeer {
		service,
		incoming,
		outgoing,
	} = serve_in_memory(&name);
	register(&name, service);
	let server = stdin_config(&name, "unused-in-memory", Vec::new(), 5);

	let responder = spawn_responder(outgoing, incoming, |request| match request {
		ClientRequest::CallToolRequest(_) => Some(ServerResult::ListToolsResult(ListToolsResult::default())),
		_ => None,
	});
	let error = call_tool(&server, &tool_call("call-wrong"), None)
		.await
		.expect_err("wrong response shape must fail");
	assert!(
		error.to_string().contains("Unexpected response type for tools/call"),
		"unexpected error: {error}"
	);

	responder.abort();
	disconnect(&name);
}

// ---------------------------------------------------------------------------
// drive_task — terminal task payloads and upfront cancellation
// ---------------------------------------------------------------------------

#[serial]
#[tokio::test]
async fn drive_task_surfaces_failed_and_cancelled_task_payloads() {
	let name = unique_server("task-endings");
	let InMemoryPeer {
		service,
		incoming,
		outgoing,
	} = serve_in_memory(&name);
	register(&name, service);
	let server = stdin_config(&name, "unused-in-memory", Vec::new(), 5);

	let rounds = StdArc::new(AtomicUsize::new(0));
	let counter = rounds.clone();
	let responder = spawn_responder(outgoing, incoming, move |request| match request {
		ClientRequest::CallToolRequest(_) => {
			let task = Task::new(
				"task-f1",
				TaskStatus::Working,
				"2026-01-01T00:00:00Z",
				"2026-01-01T00:00:00Z",
			)
			.with_poll_interval_ms(50);
			Some(ServerResult::CreateTaskResult(CreateTaskResult::new(task)))
		}
		ClientRequest::GetTaskRequest(_) => {
			let round = counter.fetch_add(1, Ordering::SeqCst);
			let (status, payload) = if round == 0 {
				(
					TaskStatus::Failed,
					TaskPayload::Failed {
						error: serde_json::json!({"code": 13, "message": "boom"})
							.as_object()
							.expect("error object")
							.clone(),
					},
				)
			} else {
				(TaskStatus::Cancelled, TaskPayload::Cancelled)
			};
			let task = DetailedTask::new(
				Task::new("task-f1", status, "2026-01-01T00:00:00Z", "2026-01-01T00:00:01Z"),
				payload,
			);
			Some(ServerResult::GetTaskResult(GetTaskResult::new(task)))
		}
		_ => None,
	});

	let failed = call_tool(&server, &tool_call("call-fail"), None)
		.await
		.expect_err("failed task must error");
	assert!(
		failed.to_string().contains("MCP task 'task-f1' failed"),
		"unexpected error: {failed}"
	);

	let cancelled = call_tool(&server, &tool_call("call-task-cancel"), None)
		.await
		.expect_err("cancelled task must error");
	assert!(
		crate::session::cancellation::is_cancelled(&cancelled),
		"unexpected error: {cancelled}"
	);

	responder.abort();
	disconnect(&name);
}

#[serial]
#[tokio::test]
async fn drive_task_cancels_the_server_task_when_the_call_is_cancelled() {
	let name = unique_server("task-cancel-upfront");
	let InMemoryPeer {
		service,
		incoming,
		outgoing,
	} = serve_in_memory(&name);
	register(&name, service);
	// 1s keeps the cooperative tasks/cancel wait short when the responder
	// stays silent for it.
	let server = stdin_config(&name, "unused-in-memory", Vec::new(), 1);

	let responder = spawn_responder(outgoing, incoming, |request| match request {
		ClientRequest::CallToolRequest(_) => {
			let task = Task::new(
				"task-c1",
				TaskStatus::Working,
				"2026-01-01T00:00:00Z",
				"2026-01-01T00:00:00Z",
			)
			.with_poll_interval_ms(50);
			Some(ServerResult::CreateTaskResult(CreateTaskResult::new(task)))
		}
		_ => None,
	});

	let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
	cancel_tx.send(true).expect("cancel send must succeed");
	let error = tokio::time::timeout(WAIT * 4, call_tool(&server, &tool_call("call-ct"), Some(cancel_rx)))
		.await
		.expect("upfront cancellation must not hang")
		.expect_err("cancelled task call must fail");
	assert!(
		crate::session::cancellation::is_cancelled(&error),
		"unexpected error: {error}"
	);

	responder.abort();
	disconnect(&name);
}

#[serial]
#[tokio::test]
async fn drive_task_does_not_reconnect_once_released() {
	let name = unique_server("task-teardown");
	let InMemoryPeer {
		service,
		incoming,
		mut outgoing,
	} = serve_in_memory(&name);
	let service = register(&name, service);
	let server = stdin_config(&name, "octomind-test-no-such-binary", Vec::new(), 1);
	let task = Task::new(
		"task-teardown",
		TaskStatus::Working,
		"2026-01-01T00:00:00Z",
		"2026-01-01T00:00:00Z",
	)
	.with_poll_interval_ms(50);
	let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
	let poller = tokio::spawn(async move {
		drive_task(
			service,
			&server,
			CreateTaskResult::new(task),
			&mut Some(stop_rx),
			|_| {},
			|| true,
		)
		.await
	});
	tokio::time::timeout(WAIT, async {
		loop {
			if let JsonRpcMessage::Request(request) = outgoing.next().await.expect("poller connection must stay open") {
				if matches!(request.request, ClientRequest::GetTaskRequest(_)) {
					break;
				}
			}
		}
	})
	.await
	.expect("poller must send tasks/get");

	// Dropping the stop sender is what a released entry does (a completion, a
	// replacement, tracking lost): the poller ends at once, without cancelling
	// the task, and both it and the transport are gone before the poller
	// resumes on this single-thread runtime.
	drop(stop_tx);
	disconnect(&name);
	drop(incoming);
	let error = tokio::time::timeout(WAIT, poller).await.unwrap().unwrap().unwrap_err();
	assert!(is_released(&error), "a released entry only ends the polling: {error}");
	assert!(!crate::session::cancellation::is_cancelled(&error));
	assert_eq!(
		super::super::process::get_server_restart_info(&name).consecutive_failures,
		0
	);
}

// ---------------------------------------------------------------------------
// watch_resource_links — no-session early return
// ---------------------------------------------------------------------------

#[serial]
#[tokio::test]
async fn completed_result_with_resource_links_is_returned_outside_sessions() {
	let name = unique_server("resource-link");
	let InMemoryPeer {
		service,
		incoming,
		outgoing,
	} = serve_in_memory(&name);
	register(&name, service);
	let server = stdin_config(&name, "unused-in-memory", Vec::new(), 5);

	let responder = spawn_responder(outgoing, incoming, |request| match request {
		ClientRequest::CallToolRequest(_) => Some(ServerResult::CallToolResult(CallToolResult::success(vec![
			ContentBlock::resource_link(Resource::new("octofs://jobs/link-1", "shell: make test")),
		]))),
		_ => None,
	});
	let result = call_tool(&server, &tool_call("call-link"), None)
		.await
		.expect("linked result must complete normally");
	assert_eq!(result.content.len(), 1);
	// Outside a session no watcher can be established — the link is noted
	// nowhere and the result is still returned.

	responder.abort();
	disconnect(&name);
}

#[serial]
#[tokio::test]
async fn background_task_registration_retains_the_outer_plugin_call_id() {
	let name = unique_server("task-call-link");
	let sid = "task-call-link-session".to_string();
	let InMemoryPeer {
		service,
		incoming,
		outgoing,
	} = serve_in_memory(&name);
	register(&name, service);
	let server = stdin_config(&name, "unused-in-memory", Vec::new(), 5);
	let responder = spawn_responder(outgoing, incoming, |request| match request {
		ClientRequest::CallToolRequest(_) => Some(ServerResult::CreateTaskResult(CreateTaskResult::new(Task::new(
			"server-task",
			TaskStatus::Working,
			"2026-01-01T00:00:00Z",
			"2026-01-01T00:00:00Z",
		)))),
		_ => None,
	});
	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		let call = tool_call("nested-id-with-no-parent-encoding");
		crate::mcp::with_plugin_call_id(Some("outer-call".into()), call_tool(&server, &call, None))
			.await
			.unwrap();
		let key = crate::session::background_jobs::pending_resources_for_session(&sid)[0]
			.uri
			.clone();
		assert!(key.starts_with("job"));
		assert!(crate::session::background_jobs::complete_for_session(
			&sid, &key, "finished"
		));
		let completed = crate::session::background_jobs::take_completed_for_session(&sid);
		assert_eq!(completed.len(), 1);
		assert_eq!(completed[0].call_id.as_deref(), Some("outer-call"));
	})
	.await;
	crate::session::context::cleanup_session(&sid);
	responder.abort();
	disconnect(&name);
}
