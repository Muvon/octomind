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
use std::time::{Duration, Instant};

/// The tap/agent client speaks raw JSON while the octomind ACP server
/// deserializes with the `agent-client-protocol` schema — pin every
/// outgoing params shape against those types so a crate upgrade that
/// changes the wire format fails here instead of at runtime (e.g. the
/// protocolVersion string → u16 break).
#[test]
fn outgoing_params_match_acp_schema() {
	use agent_client_protocol::v1::schema::{InitializeRequest, NewSessionRequest, PromptRequest};

	serde_json::from_value::<InitializeRequest>(acp_initialize_params())
		.expect("initialize params must match ACP v1 schema");
	serde_json::from_value::<NewSessionRequest>(acp_new_session_params(std::path::Path::new("/tmp")))
		.expect("session/new params must match ACP v1 schema");
	serde_json::from_value::<PromptRequest>(acp_prompt_params("sess", "task"))
		.expect("session/prompt params must match ACP v1 schema");
}

/// initialize (id=1) + session/new (id=2) + one streamed message chunk.
const HANDSHAKE: &str = r#"
echo '{"jsonrpc":"2.0","id":1,"result":{}}'
echo '{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s"}}'
echo '{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"hello"}}}}'
"#;

/// Keeps the fake server alive until the client closes stdin. A script
/// that exits the instant its echos finish races the client's pipelined
/// writes: once the process is gone the stdin pipe has no reader, so
/// write_all fails with EPIPE (seen on macOS) before the client reads
/// the id=3 response.
const WAIT_STDIN_EOF: &str = "\ncat >/dev/null";

async fn run_fake_server(script: String, cancel_rx: watch::Receiver<bool>) -> Result<String> {
	run_acp_command(
		"sh",
		&["-c", &script],
		"task",
		&std::env::temp_dir(),
		cancel_rx,
		None,
		false,
	)
	.await
}

#[tokio::test]
async fn tap_send_uses_sequential_user_prompts_and_keeps_background_input_open() {
	use crate::session::tap_runs::{self, TapJob, TapJobStatus, TapLiveState, TapRunInput};
	use std::sync::{Arc, RwLock};
	for background in [false, true] {
		let parent = format!("tap-send-acp-{background}");
		crate::session::context::with_session_id(parent.clone(), async {
			tap_runs::init_for_session();
			let (cancel_tx, cancel_rx) = watch::channel(false);
			tap_runs::register_job(TapJob {
				mode: Default::default(),
				id: "run".into(), role: "developer:general".into(), workdir: ".".into(),
				started_at: std::time::SystemTime::now(), status: Arc::new(RwLock::new(TapJobStatus::Running)),
				error: None, cancel_tx, live: Arc::new(RwLock::new(TapLiveState::default())),
			});
			let prompts = tap_runs::open_prompt_channel("run").unwrap();
			let (tx, mut notifications) = tokio::sync::mpsc::unbounded_channel();
			crate::mcp::process::set_notification_sender(Some(parent.clone()), tx);
			let dir = tempfile::tempdir().unwrap();
			let requests = dir.path().join("requests.jsonl");
			let script = format!(r#"
IFS= read -r initialize
echo '{{"jsonrpc":"2.0","id":1,"result":{{}}}}'
IFS= read -r new_session
echo '{{"jsonrpc":"2.0","id":2,"result":{{"sessionId":"child"}}}}'
IFS= read -r initial
echo '{{"jsonrpc":"2.0","id":3,"result":{{"stopReason":"end_turn","_meta":{{"octomind.pending_work":{background}}}}}}}'
echo '{{"jsonrpc":"2.0","method":"session/update","params":{{"update":{{"sessionUpdate":"agent_message_chunk","content":{{"type":"text","text":"background-ready"}}}}}}}}'
IFS= read -r followup || exit 1
printf '%s\n' "$followup" >> "$1"
echo '{{"jsonrpc":"2.0","method":"session/update","params":{{"update":{{"sessionUpdate":"agent_message_chunk","content":{{"type":"text","text":"first reply"}}}}}}}}'
echo '{{"jsonrpc":"2.0","id":4,"result":{{"stopReason":"end_turn","_meta":{{"octomind.pending_work":false}}}}}}'
IFS= read -r followup || exit 1
printf '%s\n' "$followup" >> "$1"
echo '{{"jsonrpc":"2.0","method":"session/update","params":{{"update":{{"sessionUpdate":"agent_message_chunk","content":{{"type":"text","text":"second reply"}}}}}}}}'
echo '{{"jsonrpc":"2.0","id":5,"result":{{"stopReason":"end_turn"}}}}'
cat >/dev/null
"#);
			let send = || {
				tap_runs::send_prompt("run", "first follow-up".into()).unwrap();
				tap_runs::send_prompt("run", "second follow-up".into()).unwrap();
			};
			if !background { send(); }
			let args = ["-c", &script, "tap-send-test", requests.to_str().unwrap()];
			let driver = run_acp_command("sh", &args, "initial", dir.path(), cancel_rx, Some(TapRunInput { id: "run", prompts, context_grant: None }), false);
			let send_later = async {
				if background {
					loop {
						if let Some(crate::protocol::ServerMessage::Assistant(message)) = notifications.recv().await {
							if message.content == "background-ready" { break; }
						}
					}
					send();
				}
			};
			let (output, ()) = tokio::time::timeout(Duration::from_secs(10), async { tokio::join!(driver, send_later) }).await.unwrap();
			let output = output.unwrap();
			assert!(output.contains("first reply") && output.contains("second reply"), "{output}");
			let recorded = std::fs::read_to_string(requests).unwrap();
			let recorded: Vec<Value> = recorded.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
			assert_eq!(recorded.len(), 2);
			for (index, prompt) in ["first follow-up", "second follow-up"].into_iter().enumerate() {
				assert_eq!(recorded[index]["method"], "session/prompt");
				assert_eq!(recorded[index]["params"], acp_prompt_params("child", prompt));
				assert_eq!(recorded[index]["id"], index + 4);
			}
			assert!(tap_runs::send_prompt("run", "late".into()).is_err());
			crate::session::context::cleanup_session(&parent);
		}).await;
	}
}

#[tokio::test]
async fn tap_followup_error_or_early_eof_fails_the_run() {
	for failure in [
		r#"echo '{"jsonrpc":"2.0","id":4,"error":{"code":-32603,"message":"followup failed"}}'; cat >/dev/null"#,
		"exit 0",
	] {
		let (tx, prompts) = tokio::sync::mpsc::channel(1);
		tx.try_send("follow-up".to_string()).unwrap();
		let script = format!(
			"{HANDSHAKE}\nread -r initialize\nread -r new_session\nread -r initial\necho '{{\"jsonrpc\":\"2.0\",\"id\":3,\"result\":{{\"stopReason\":\"end_turn\"}}}}'\nread -r followup\n{failure}"
		);
		let (_cancel, cancel_rx) = watch::channel(false);
		let result = tokio::time::timeout(
			Duration::from_secs(10),
			run_acp_command(
				"sh",
				&["-c", &script],
				"initial",
				&std::env::temp_dir(),
				cancel_rx,
				Some(crate::session::tap_runs::TapRunInput {
					id: "followup-failure",
					prompts,
					context_grant: None,
				}),
				false,
			),
		)
		.await
		.unwrap();
		let error = result.unwrap_err().to_string();
		assert!(
			error.contains("followup failed") || error.contains("closed before the session/prompt response"),
			"{error}"
		);
	}
}

#[tokio::test]
async fn tap_closes_input_when_background_work_reports_idle() {
	let (_tx, prompts) = tokio::sync::mpsc::channel(1);
	let script = format!(
		"{HANDSHAKE}\nread -r initialize\nread -r new_session\nread -r initial\necho '{}'\necho '{}'{WAIT_STDIN_EOF}",
		r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn","_meta":{"octomind.pending_work":true}}}"#,
		r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"session_info_update"},"_meta":{"octomind.pending_work":false}}}"#,
	);
	let (_cancel, cancel_rx) = watch::channel(false);
	let result = tokio::time::timeout(
		Duration::from_secs(10),
		run_acp_command(
			"sh",
			&["-c", &script],
			"initial",
			&std::env::temp_dir(),
			cancel_rx,
			Some(crate::session::tap_runs::TapRunInput {
				id: "background-idle",
				prompts,
				context_grant: None,
			}),
			false,
		),
	)
	.await
	.unwrap()
	.unwrap();
	assert_eq!(result, "hello");
}

#[tokio::test]
async fn dropping_tap_input_owner_cancels_pending_background_work() {
	let (tx, prompts) = tokio::sync::mpsc::channel(1);
	drop(tx);
	let script = format!(
		"{HANDSHAKE}\nread -r initialize\nread -r new_session\nread -r initial\necho '{}'{WAIT_STDIN_EOF}",
		r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn","_meta":{"octomind.pending_work":true}}}"#,
	);
	let (_cancel, cancel_rx) = watch::channel(false);
	let result = tokio::time::timeout(
		Duration::from_secs(10),
		run_acp_command(
			"sh",
			&["-c", &script],
			"initial",
			&std::env::temp_dir(),
			cancel_rx,
			Some(crate::session::tap_runs::TapRunInput {
				id: "owner-gone",
				prompts,
				context_grant: None,
			}),
			false,
		),
	)
	.await
	.unwrap();
	assert!(crate::session::cancellation::is_cancelled(&result.unwrap_err()));
}

#[tokio::test]
async fn streams_live_updates_into_tap_registry() {
	use crate::session::tap_runs::{self, TapJob, TapJobStatus, TapLiveState};
	use std::sync::{Arc, RwLock};
	use std::time::SystemTime;

	// An exact banked total is asserted below, so it is read from a bank of this
	// test's own: another test's driver records against the shared one.
	let body = crate::session::context::with_session_id("tap-live-test-session".to_string(), async {
		let (cancel_tx, _keep_alive) = watch::channel(false);
		tap_runs::register_job(TapJob {
			mode: Default::default(),
			id: "tap-test-live-000001".to_string(),
			role: "test:live".to_string(),
			workdir: ".".to_string(),
			started_at: SystemTime::now(),
			status: Arc::new(RwLock::new(TapJobStatus::Running)),
			error: None,
			cancel_tx,
			live: Arc::new(RwLock::new(TapLiveState::default())),
		});

		let script = format!(
			"{HANDSHAKE}{}\n{}\n{}{WAIT_STDIN_EOF}",
			r#"echo '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"tool_call","toolCallId":"t1","title":"shell","rawInput":{"command":"ls -la"}}}}'"#,
			r#"echo '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"session_info_update"},"_meta":{"octomind.usage":{"session_tokens":100,"session_cost":0.5,"input_tokens":80,"output_tokens":20,"cache_read_tokens":7,"cache_write_tokens":0,"reasoning_tokens":0}}}}'"#,
			r#"echo '{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}'"#
		);
		// Keep the run's cancel sender alive across both runs: a dropped
		// sender reads as cancellation and aborts at the id=1 handshake.
		let (cancel_tx, cancel_rx) = watch::channel(false);
		run_acp_command(
			"sh",
			&["-c", &script],
			"task",
			&std::env::temp_dir(),
			cancel_rx,
			Some(tap_runs::TapRunInput {
				id: "tap-test-live-000001",
				prompts: tap_runs::open_prompt_channel("tap-test-live-000001").unwrap(),
				context_grant: None,
			}),
			false,
		)
		.await
		.expect("run succeeds");

		let job = tap_runs::find_job("tap-test-live-000001").expect("job registered");
		assert_eq!(job.live.last_action.as_deref(), Some("shell ls -la"));
		let usage = job.live.usage.expect("usage recorded from _meta");
		assert_eq!(usage.input_tokens, 80);
		assert_eq!(usage.output_tokens, 20);
		assert_eq!(usage.cache_read_tokens, 7);
		assert!((usage.cost - 0.5).abs() < 1e-9);

		// Resuming the same tap run replays the child's cumulative total, so
		// only the increment may be banked: 0.5 then 0.8 owes 0.8, not 1.3.
		let script = format!(
			"{HANDSHAKE}{}\n{}{WAIT_STDIN_EOF}",
			r#"echo '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"session_info_update"},"_meta":{"octomind.usage":{"session_tokens":160,"session_cost":0.8,"input_tokens":120,"output_tokens":40,"cache_read_tokens":7,"cache_write_tokens":0,"reasoning_tokens":0}}}}'"#,
			r#"echo '{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}'"#
		);
		run_acp_command(
			"sh",
			&["-c", &script],
			"task",
			&std::env::temp_dir(),
			cancel_tx.subscribe(),
			Some(tap_runs::TapRunInput {
				id: "tap-test-live-000001",
				prompts: tap_runs::open_prompt_channel("tap-test-live-000001").unwrap(),
				context_grant: None,
			}),
			false,
		)
		.await
		.expect("resume succeeds");

		let banked = crate::session::external_spend::take();
		assert!(
			(banked - 0.8).abs() < 1e-9,
			"expected 0.8 banked for the parent, got {banked}"
		);
	});
	crate::session::external_spend::isolated(body).await;
}

#[tokio::test]
async fn collects_output_and_returns_on_clean_exit() {
	let script = format!(
		"{HANDSHAKE}echo '{}'{WAIT_STDIN_EOF}",
		r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}"#
	);
	let started = Instant::now();
	// A dropped cancel sender reads as cancellation — keep it alive for the run.
	let (cancel_tx, cancel_rx) = watch::channel(false);
	let out = run_fake_server(script, cancel_rx).await.expect("clean run succeeds");
	assert_eq!(out, "hello");
	// Child exited on its own — the kill grace period must not be consumed.
	assert!(started.elapsed() < Duration::from_secs(4));
	drop(cancel_tx);
}

#[tokio::test]
async fn collects_background_turn_after_initial_prompt_response() {
	let script = format!(
		"{HANDSHAKE}echo '{}'\ncat >/dev/null\necho '{}'\necho '{}'",
		r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn","_meta":{"octomind.pending_work":true}}}"#,
		r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"user_message_chunk","content":{"type":"text","text":"job finished"}}}}"#,
		r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"final result"}}}}"#,
	);
	// A dropped cancel sender reads as cancellation — keep it alive for the run.
	let (cancel_tx, cancel_rx) = watch::channel(false);
	let out = run_fake_server(script, cancel_rx)
		.await
		.expect("background turn is collected before child EOF");
	assert_eq!(out, "hello\n\nfinal result");
	drop(cancel_tx);
}

#[tokio::test]
async fn kills_child_that_does_not_exit_after_response() {
	// `exec` keeps the same PID so the kill hits the sleeping process.
	let script = format!(
		"{HANDSHAKE}echo '{}'\nexec sleep 1000",
		r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}"#
	);
	let started = Instant::now();
	// A dropped cancel sender reads as cancellation — keep it alive for the run.
	let (cancel_tx, cancel_rx) = watch::channel(false);
	let out = run_fake_server(script, cancel_rx)
		.await
		.expect("wedged child still yields the response");
	assert_eq!(out, "hello");
	let elapsed = started.elapsed();
	// Returned via the grace-wait + kill path, not by hanging on wait().
	assert!(elapsed >= Duration::from_secs(5), "kill fired too early: {elapsed:?}");
	assert!(elapsed < Duration::from_secs(15), "run hung: {elapsed:?}");
	drop(cancel_tx);
}

#[tokio::test]
async fn surfaces_prompt_error_instead_of_empty_output() {
	let script = format!(
		"{HANDSHAKE}echo '{}'{WAIT_STDIN_EOF}",
		r#"{"jsonrpc":"2.0","id":3,"error":{"code":-32000,"message":"boom"}}"#
	);
	// A dropped cancel sender reads as cancellation — keep it alive for the run.
	let (cancel_tx, cancel_rx) = watch::channel(false);
	let err = run_fake_server(script, cancel_rx)
		.await
		.expect_err("prompt error must fail the run");
	assert!(err.to_string().contains("boom"), "got: {err:#}");
	drop(cancel_tx);
}

/// Real octomind failures arrive as `-32603` with the fixed JSON-RPC
/// message and the cause in `data` — reporting only `message` would tell
/// the parent nothing but "Internal error".
#[tokio::test]
async fn surfaces_error_data_over_generic_message() {
	let script = format!(
		"{HANDSHAKE}echo '{}'{WAIT_STDIN_EOF}",
		r#"{"jsonrpc":"2.0","id":3,"error":{"code":-32603,"message":"Internal error","data":"API call failed: 429 rate limit"}}"#
	);
	// A dropped cancel sender reads as cancellation — keep it alive for the run.
	let (cancel_tx, cancel_rx) = watch::channel(false);
	let err = run_fake_server(script, cancel_rx)
		.await
		.expect_err("prompt error must fail the run");
	assert!(err.to_string().contains("429 rate limit"), "got: {err:#}");
	drop(cancel_tx);
}

#[tokio::test]
async fn cancellation_kills_child_mid_prompt() {
	// Server never answers the prompt (no id=3) and never exits.
	let script = format!("{HANDSHAKE}exec sleep 1000");
	let (cancel_tx, cancel_rx) = watch::channel(false);
	tokio::spawn(async move {
		tokio::time::sleep(Duration::from_millis(200)).await;
		let _ = cancel_tx.send(true);
	});
	let started = Instant::now();
	let err = run_fake_server(script, cancel_rx)
		.await
		.expect_err("cancellation must fail the run");
	assert!(crate::session::cancellation::is_cancelled(&err), "got: {err:#}");
	// Cancel must act immediately — not wait out any grace period.
	assert!(started.elapsed() < Duration::from_secs(4));
}

#[tokio::test]
async fn cancellation_kills_child_during_handshake() {
	let (cancel_tx, cancel_rx) = watch::channel(false);
	tokio::spawn(async move {
		tokio::time::sleep(Duration::from_millis(200)).await;
		let _ = cancel_tx.send(true);
	});
	let started = Instant::now();
	let err = run_fake_server("exec sleep 1000".to_string(), cancel_rx)
		.await
		.expect_err("handshake cancellation must fail the run");
	assert!(crate::session::cancellation::is_cancelled(&err));
	assert!(started.elapsed() < Duration::from_secs(4));
}

#[tokio::test]
async fn eof_before_prompt_response_is_failure() {
	let script = format!("{HANDSHAKE}IFS= read -r _\nIFS= read -r _\nIFS= read -r _\nexit 0");
	// A dropped cancel sender reads as cancellation — keep it alive for the run.
	let (cancel_tx, cancel_rx) = watch::channel(false);
	let err = run_fake_server(script, cancel_rx)
		.await
		.expect_err("missing id=3 response must fail the run");
	assert!(
		err.to_string().contains("closed before the session/prompt response"),
		"got: {err:#}"
	);
	drop(cancel_tx);
}

#[tokio::test]
async fn handshake_error_response_fails_the_run() {
	let script = format!(
		"echo '{}'\ncat >/dev/null",
		r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32603,"message":"handshake refused"}}"#
	);
	// A dropped cancel sender reads as cancellation — keep it alive for the run.
	let (cancel_tx, cancel_rx) = watch::channel(false);
	let err = run_fake_server(script, cancel_rx)
		.await
		.expect_err("initialize error must fail the run");
	assert!(err.to_string().contains("ACP error"), "got: {err:#}");
	assert!(err.to_string().contains("handshake refused"), "got: {err:#}");
	drop(cancel_tx);
}

#[tokio::test]
async fn session_new_without_session_id_fails_the_run() {
	let script = concat!(
		"echo '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{}}'\n",
		"echo '{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{}}'\n",
		"cat >/dev/null"
	)
	.to_string();
	// Keep the cancel sender alive for the whole run: the product treats a
	// dropped sender as cancellation (nobody can resume the request), which
	// would abort at the id=1 handshake before session/new is ever read.
	let (cancel_tx, cancel_rx) = watch::channel(false);
	let err = run_fake_server(script, cancel_rx)
		.await
		.expect_err("missing sessionId must fail the run");
	drop(cancel_tx);
	assert!(
		err.to_string().contains("No sessionId in session/new response"),
		"got: {err:#}"
	);
}

#[tokio::test]
async fn malformed_open_handshake_stream_times_out() {
	let (mut writer, reader) = tokio::io::duplex(128);
	writer
		.write_all(b"{malformed json}\n")
		.await
		.expect("write malformed response");
	let mut lines = BufReader::new(reader).lines();
	let error = wait_for_response(&mut lines, 1, Duration::from_millis(25))
		.await
		.expect_err("an open stream without a valid response must be bounded");
	assert!(
		error.to_string().contains("Timed out waiting for ACP response id=1"),
		"got: {error:#}"
	);
}

/// `session/new` waits for the agent's MCP servers, which may take longer than the
/// handshake allows: an answer too late for the bounded wait is still read.
#[tokio::test]
async fn a_late_answer_ends_only_the_bounded_wait() {
	const LIMIT: Duration = Duration::from_millis(25);
	let answer_late = |id: u64| {
		let (mut writer, reader) = tokio::io::duplex(128);
		tokio::spawn(async move {
			tokio::time::sleep(LIMIT * 4).await;
			let line = format!("{}\n", json!({"jsonrpc": "2.0", "id": id, "result": {}}));
			writer
				.write_all(line.as_bytes())
				.await
				.expect("write the late response");
		});
		BufReader::new(reader).lines()
	};

	let mut lines = answer_late(1);
	assert!(wait_for_response(&mut lines, 1, LIMIT).await.is_err());

	let mut lines = answer_late(2);
	let response = read_response(&mut lines, 2).await.expect("the late answer is read");
	assert_eq!(response["id"], 2);
}

#[tokio::test]
async fn non_json_and_blank_lines_are_skipped() {
	let script = format!(
		"echo 'not json'\necho ''\n{HANDSHAKE}echo 'garbage'\necho '{}'\ncat >/dev/null",
		r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}"#
	);
	// A dropped cancel sender reads as cancellation — keep it alive for the run.
	let (cancel_tx, cancel_rx) = watch::channel(false);
	let out = run_fake_server(script, cancel_rx)
		.await
		.expect("noise lines must not break the protocol");
	assert_eq!(out, "hello");
	drop(cancel_tx);
}

/// The handback guard reports exactly one verdict per run: the child's own
/// `_meta["octomind.verified"]` when present, unverified otherwise.
#[tokio::test]
async fn handback_banks_the_childs_verified_verdict() {
	let sid = "__agenttest_handback".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		let script = format!(
			"{HANDSHAKE}echo '{}'\necho '{}'\ncat >/dev/null",
			r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"plan"},"_meta":{"octomind.verified":true}}}"#,
			r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}"#
		);
		// Keep the cancel sender alive across both runs: a dropped sender
		// reads as cancellation and aborts at the id=1 handshake.
		let (cancel_tx, cancel_rx) = watch::channel(false);
		run_acp_command(
			"sh",
			&["-c", &script],
			"task",
			&std::env::temp_dir(),
			cancel_rx,
			None,
			true,
		)
		.await
		.expect("verified run succeeds");
		assert_eq!(crate::acp::handback::take_handback(), (1, 1));

		let script = format!(
			"{HANDSHAKE}echo '{}'\ncat >/dev/null",
			r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}"#
		);
		run_acp_command(
			"sh",
			&["-c", &script],
			"task",
			&std::env::temp_dir(),
			cancel_tx.subscribe(),
			None,
			true,
		)
		.await
		.expect("unverified run succeeds");
		assert_eq!(crate::acp::handback::take_handback(), (1, 0));
		drop(cancel_tx);

		crate::acp::handback::clear_handback_for_session(&sid);
	})
	.await;
}

#[tokio::test]
async fn a_child_that_could_not_price_a_request_marks_its_parent() {
	let body = crate::session::context::with_session_id("unpriced-parent".to_string(), async {
		let script = format!(
			"{HANDSHAKE}{}\n{}{WAIT_STDIN_EOF}",
			r#"echo '{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s","update":{"sessionUpdate":"session_info_update"},"_meta":{"octomind.usage":{"session_cost":0.5,"unpriced":true}}}}'"#,
			r#"echo '{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn"}}'"#
		);
		let (_cancel_tx, cancel_rx) = watch::channel(false);
		run_fake_server(script, cancel_rx).await.expect("run succeeds");

		let spend = crate::session::external_spend::take_for("unpriced-parent");
		assert!(spend.unpriced, "{spend:?}");
		assert!((spend.cost - 0.5).abs() < 1e-9, "the known part is still banked");
	});
	crate::session::external_spend::isolated(body).await;
}
