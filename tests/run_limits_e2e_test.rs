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

//! Cost limits, the final cost report and bind-time skills, driven through the
//! real binary: workflow steps are real child processes and the provider is a
//! local scripted stub whose requests are counted.

#[path = "fixtures/template_with_assistant_role.rs"]
mod template_with_assistant_role;

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Tokens the stub reports for every response: 10 in, 8 out.
const TOKENS_PER_REQUEST: u64 = 18;

#[derive(Clone, Copy)]
enum Reply {
	/// A final answer. `None`: the response carries no price.
	Answer(Option<f64>),
	/// A tool call, so the turn needs another request.
	Tool(Option<f64>),
	/// A paid response without anything in it.
	#[cfg(feature = "server")]
	Empty(f64),
	/// The provider refuses the request.
	Fail,
	/// The provider never answers.
	#[cfg(unix)]
	Hold,
}

struct Stub {
	url: String,
	requests: Arc<Mutex<Vec<String>>>,
}

impl Stub {
	fn count(&self) -> usize {
		self.requests.lock().unwrap().len()
	}
}

/// An OpenAI-compatible stub answering the n-th request with `script(n)`.
async fn stub(script: impl Fn(usize) -> Reply + Send + Sync + 'static) -> Stub {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind stub");
	let url = format!("http://{}/v1/chat/completions", listener.local_addr().expect("addr"));
	let requests = Arc::new(Mutex::new(Vec::new()));
	let seen = Arc::clone(&requests);
	let script = Arc::new(script);
	tokio::spawn(async move {
		while let Ok((mut sock, _)) = listener.accept().await {
			let seen = Arc::clone(&seen);
			let script = Arc::clone(&script);
			tokio::spawn(async move {
				let mut buf = Vec::new();
				let mut tmp = [0u8; 8192];
				let (header_end, content_length) = loop {
					let n = sock.read(&mut tmp).await.unwrap_or(0);
					if n == 0 {
						return;
					}
					buf.extend_from_slice(&tmp[..n]);
					if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
						let headers = String::from_utf8_lossy(&buf[..pos]).to_lowercase();
						let length: usize = headers
							.lines()
							.find_map(|l| l.strip_prefix("content-length:"))
							.and_then(|v| v.trim().parse().ok())
							.unwrap_or(0);
						break (pos + 4, length);
					}
				};
				while buf.len() < header_end + content_length {
					let n = sock.read(&mut tmp).await.unwrap_or(0);
					if n == 0 {
						return;
					}
					buf.extend_from_slice(&tmp[..n]);
				}
				let index = {
					let mut seen = seen.lock().unwrap();
					seen.push(String::from_utf8_lossy(&buf[header_end..]).into_owned());
					seen.len() - 1
				};
				let (status, message, finish, cost) = match script(index) {
					Reply::Answer(cost) => (
						"200 OK",
						json!({"role": "assistant", "content": "ANSWER-MARKER"}),
						"stop",
						cost,
					),
					Reply::Tool(cost) => (
						"200 OK",
						json!({"role": "assistant", "content": "", "tool_calls": [{
							"id": format!("call_{index}"),
							"type": "function",
							"function": {"name": "e2e_missing_tool", "arguments": "{}"}
						}]}),
						"tool_calls",
						cost,
					),
					#[cfg(feature = "server")]
					Reply::Empty(cost) => (
						"200 OK",
						json!({"role": "assistant", "content": ""}),
						"stop",
						Some(cost),
					),
					Reply::Fail => ("400 Bad Request", Value::Null, "stop", None),
					#[cfg(unix)]
					Reply::Hold => return std::future::pending().await,
				};
				let mut usage = json!({"prompt_tokens": 10, "completion_tokens": 8, "total_tokens": 18});
				if let Some(cost) = cost {
					usage["cost"] = json!(cost);
				}
				let body =
					json!({"choices": [{"message": message, "finish_reason": finish}], "usage": usage}).to_string();
				let response = format!(
					"HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
					body.len()
				);
				let _ = sock.write_all(response.as_bytes()).await;
				let _ = sock.shutdown().await;
			});
		}
	});
	Stub { url, requests }
}

fn write_sandbox_config(home: &Path) {
	let mut config: octomind::config::Config =
		toml::from_str(&template_with_assistant_role::template_with_assistant_role())
			.expect("parse default config template");
	config.model = "ollama:fake-model".to_string();
	config.default = "assistant".to_string();
	config.telemetry = false;
	config.max_retries = 3;
	config.auto_capabilities = false;
	config.skills.auto_activation = false;
	config.skills.auto_validation = false;

	let config_dir = home.join(".local/share/octomind/config");
	std::fs::create_dir_all(&config_dir).expect("create config dir");
	std::fs::write(
		config_dir.join("config.toml"),
		toml::to_string(&config).expect("serialize config"),
	)
	.expect("write config");
}

fn sandbox() -> tempfile::TempDir {
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());
	home
}

fn octomind_cmd(home: &Path, stub_url: &str) -> Command {
	let mut cmd = Command::new(env!("CARGO_BIN_EXE_octomind"));
	cmd.env("HOME", home)
		.env("OCTOMIND_DATA_DIR", home.join(".local/share/octomind"))
		.env("OLLAMA_API_URL", stub_url)
		.env_remove("OCTOMIND_TELEMETRY")
		.env_remove("OCTOMIND_SKILLS")
		.env_remove("OCTOMIND_SERVER_TOKEN")
		// CI sets it, and a step's stack trace would push the reason out of the shown end of its stderr.
		.env_remove("RUST_BACKTRACE")
		.env("DO_NOT_TRACK", "1")
		.current_dir(home);
	cmd
}

fn start_workflow(home: &Path, stub: &Stub, workflow: &str) -> std::process::Child {
	let path = home.join("workflow.toml");
	std::fs::write(&path, workflow).expect("write workflow");
	let mut cmd = octomind_cmd(home, &stub.url);
	cmd.arg("workflow")
		.arg(&path)
		.args(["--format", "jsonl"])
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped());
	// Its own process group, as a caller that cancels the whole run has it.
	#[cfg(unix)]
	std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
	let mut child = cmd.spawn().expect("spawn octomind workflow");
	child
		.stdin
		.take()
		.expect("stdin")
		.write_all(b"the task\n")
		.expect("write input");
	child
}

fn run_workflow(home: &Path, stub: &Stub, workflow: &str) -> Output {
	start_workflow(home, stub, workflow)
		.wait_with_output()
		.expect("workflow exits")
}

/// The run's last report, from a stdout that is JSON lines only.
///
/// Callers from before reports existed take a `cost` line as the end of a finished run,
/// with numbers in it. So a finished run closes with exactly one and no other run has any.
fn report(output: &Output) -> Value {
	let stdout = String::from_utf8_lossy(&output.stdout);
	let mut lines: Vec<Value> = stdout
		.lines()
		.map(|line| serde_json::from_str(line).unwrap_or_else(|e| panic!("not JSON ({e}): {line}")))
		.collect();
	let closing = lines.pop_if(|_| output.status.success());
	assert!(lines.iter().all(|line| line["type"] != "cost"), "stdout:\n{stdout}");
	let last = lines.pop().unwrap_or_else(|| {
		panic!(
			"no report on stdout; stderr:\n{}",
			String::from_utf8_lossy(&output.stderr)
		)
	});
	assert_eq!(last["type"], "workflow_report", "stdout:\n{stdout}");
	assert!(last["session_cost"].is_number(), "{last}");
	if let Some(cost) = closing {
		assert_eq!(cost["type"], "cost", "stdout:\n{stdout}");
		assert!(cost["session_cost"].is_number(), "{cost}");
		for field in ["session_cost", "session_tokens", "aux_cost", "unpriced"] {
			assert_eq!(cost.get(field), last.get(field), "{field}");
		}
		assert!(
			cost.get("steps").is_none() && cost.get("end_reason").is_none(),
			"{cost}"
		);
	}
	last
}

/// `(name, cost, tokens, result)` of every step of a report.
fn steps(report: &Value) -> Vec<(String, f64, u64, String)> {
	report["steps"]
		.as_array()
		.expect("steps")
		.iter()
		.map(|step| {
			(
				step["name"].as_str().unwrap().to_string(),
				step["cost"].as_f64().expect("a cost is always a number"),
				step["tokens"].as_u64().unwrap(),
				step["result"].as_str().unwrap().to_string(),
			)
		})
		.collect()
}

fn step(name: &str, cost: f64, requests: u64, result: &str) -> (String, f64, u64, String) {
	(
		name.to_string(),
		cost,
		requests * TOKENS_PER_REQUEST,
		result.to_string(),
	)
}

/// A workflow of plain steps under `max_cost`, when one is given.
fn sequence(max_cost: Option<f64>, names: &[&str]) -> String {
	let mut workflow = "name = \"limits\"\n".to_string();
	if let Some(max_cost) = max_cost {
		workflow += &format!("max_cost = {max_cost}\n");
	}
	for name in names {
		workflow += &format!("[[steps]]\nname = \"{name}\"\nrole = \"assistant\"\nprompt = \"{{{{input}}}}\"\n");
	}
	workflow
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_step_requests_a_model_once_the_run_reaches_max_cost() {
	let stub = stub(|_| Reply::Answer(Some(0.5))).await;
	let home = sandbox();
	let output = run_workflow(home.path(), &stub, &sequence(Some(1.0), &["a", "b", "c", "d"]));
	let report = report(&output);

	assert_eq!(stub.count(), 2);
	assert!(!output.status.success());
	assert_eq!(report["end_reason"], "cost_limit");
	assert_eq!(report["session_cost"], 1.0);
	assert_eq!(report["session_tokens"], 2 * TOKENS_PER_REQUEST);
	assert_eq!(report["input_tokens"], 20);
	assert_eq!(report["output_tokens"], 16);
	assert_eq!(
		steps(&report),
		[
			step("a", 0.5, 1, "ok"),
			step("b", 0.5, 1, "ok"),
			step("c", 0.0, 0, "cost_limit"),
			step("d", 0.0, 0, "skipped"),
		]
	);
	assert!(String::from_utf8_lossy(&output.stderr).contains("workflow cost limit reached"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn finishing_on_the_limit_succeeds_and_passing_it_does_not() {
	for (max_cost, end_reason, result) in [(1.0, "finished", "ok"), (0.75, "cost_limit", "cost_limit")] {
		let stub = stub(|_| Reply::Answer(Some(0.5))).await;
		let home = sandbox();
		let output = run_workflow(home.path(), &stub, &sequence(Some(max_cost), &["a", "b"]));
		let report = report(&output);

		assert_eq!(stub.count(), 2);
		assert_eq!(report["end_reason"], end_reason, "max_cost {max_cost}");
		assert_eq!(output.status.success(), end_reason == "finished");
		assert_eq!(steps(&report)[1], step("b", 0.5, 1, result));
	}
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_step_stopped_inside_its_turn_is_not_retried() {
	let stub = stub(|_| Reply::Tool(Some(0.5))).await;
	let home = sandbox();
	let workflow = sequence(Some(0.5), &["a"]) + "retries = 2\n";
	let output = run_workflow(home.path(), &stub, &workflow);
	let report = report(&output);

	assert_eq!(stub.count(), 1, "the tool follow-up and the retries are refused");
	assert_eq!(report["end_reason"], "cost_limit");
	assert_eq!(steps(&report), [step("a", 0.5, 1, "cost_limit")]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_limit_binds_parallel_steps_and_loops() {
	let parallel = r#"name = "fan"
max_cost = 0.5
[[steps]]
parallel = true
name = "fan"
max_parallel = 1
  [[steps.run]]
  name = "left"
  role = "assistant"
  prompt = "{{input}}"
  [[steps.run]]
  name = "right"
  role = "assistant"
  prompt = "{{input}}"
  retries = 3
"#;
	let repeat = r#"name = "again"
max_cost = 1.0
[[steps]]
loop = true
name = "again"
max_iterations = 5
exit_when = { contains = "never" }
  [[steps.run]]
  name = "work"
  role = "assistant"
  prompt = "{{input}}"
"#;
	for (workflow, requests, cost) in [(parallel, 1, 0.5), (repeat, 2, 1.0)] {
		let stub = stub(|_| Reply::Answer(Some(0.5))).await;
		let home = sandbox();
		let report = report(&run_workflow(home.path(), &stub, workflow));

		assert_eq!(stub.count(), requests, "{workflow}");
		assert_eq!(report["end_reason"], "cost_limit", "{workflow}");
		assert_eq!(report["session_cost"], cost);
		assert!(steps(&report).iter().any(|step| step.3 == "cost_limit"), "{report}");
	}
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_step_is_reported_with_what_was_spent() {
	let stub = stub(|n| if n == 0 { Reply::Answer(Some(0.5)) } else { Reply::Fail }).await;
	let home = sandbox();
	let output = run_workflow(home.path(), &stub, &sequence(None, &["a", "b", "c"]));
	let report = report(&output);

	assert!(!output.status.success());
	assert_eq!(report["end_reason"], "failed");
	assert_eq!(report["session_cost"], 0.5);
	assert_eq!(
		steps(&report),
		[
			step("a", 0.5, 1, "ok"),
			step("b", 0.0, 0, "failed"),
			step("c", 0.0, 0, "skipped"),
		]
	);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failed_attempts_count() {
	// The first attempt pays for a tool round and then loses its follow-up.
	let stub = stub(|n| match n {
		0 => Reply::Tool(Some(0.5)),
		1 => Reply::Fail,
		_ => Reply::Answer(Some(0.25)),
	})
	.await;
	let home = sandbox();
	let workflow = sequence(None, &["a"]) + "retries = 1\n";
	let report = report(&run_workflow(home.path(), &stub, &workflow));

	assert_eq!(report["end_reason"], "finished");
	assert_eq!(report["session_cost"], 0.75);
	assert_eq!(steps(&report), [step("a", 0.75, 2, "ok")]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unknown_price_counts_as_zero_and_stops_nothing() {
	for max_cost in [None, Some(5.0)] {
		for (first, total) in [(None, 0.0), (Some(0.5), 0.5)] {
			let stub = stub(move |n| Reply::Answer(first.filter(|_| n == 0))).await;
			let home = sandbox();
			let output = run_workflow(home.path(), &stub, &sequence(max_cost, &["a", "b"]));
			let report = report(&output);

			assert!(output.status.success(), "{max_cost:?} {first:?}");
			assert_eq!(stub.count(), 2);
			assert_eq!(report["end_reason"], "finished");
			assert_eq!(report["session_cost"], total);
			assert_eq!(report["unpriced"], true);
			assert_eq!(report["session_tokens"], 2 * TOKENS_PER_REQUEST);
			assert_eq!(steps(&report), [step("a", total, 1, "ok"), step("b", 0.0, 1, "ok")]);
			let flagged: Vec<bool> = (0..2).map(|i| report["steps"][i].get("unpriced").is_some()).collect();
			assert_eq!(flagged, [first.is_none(), true]);
		}
	}
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_step_that_names_a_missing_skill_fails_before_any_request() {
	let stub = stub(|_| Reply::Answer(Some(0.5))).await;
	let home = sandbox();
	let workflow = sequence(None, &["a"]) + "skills = [\"no-such-skill\"]\n";
	let output = run_workflow(home.path(), &stub, &workflow);
	let report = report(&output);

	assert_eq!(stub.count(), 0);
	assert_eq!(report["end_reason"], "failed");
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(stderr.contains("Skill no-such-skill not found"), "{stderr}");
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_canceled_run_reports_and_still_dies_by_the_signal() {
	use std::os::unix::process::ExitStatusExt;
	use std::time::Instant;
	let parallel = r#"
[[steps]]
parallel = true
name = "fan"
  [[steps.run]]
  name = "left"
  role = "assistant"
  prompt = "{{input}}"
  [[steps.run]]
  name = "right"
  role = "assistant"
  prompt = "{{input}}"
[[steps]]
name = "last"
role = "assistant"
prompt = "{{input}}"
"#;
	for signal in [libc::SIGTERM, libc::SIGINT] {
		let stub = stub(|n| if n == 0 { Reply::Answer(Some(0.5)) } else { Reply::Hold }).await;
		let home = sandbox();
		let child = start_workflow(home.path(), &stub, &(sequence(Some(5.0), &["a"]) + parallel));
		let deadline = Instant::now() + Duration::from_secs(60);
		while stub.count() < 3 {
			assert!(Instant::now() < deadline, "the held steps never asked");
			tokio::time::sleep(Duration::from_millis(20)).await;
		}
		let canceled = Instant::now();
		// SAFETY: signals the process group this test created for its child.
		unsafe { libc::killpg(child.id() as i32, signal) };
		let output = child.wait_with_output().expect("workflow exits");

		assert!(canceled.elapsed() < Duration::from_secs(5));
		assert_eq!(output.status.signal(), Some(signal));
		let report = report(&output);
		assert_eq!(report["end_reason"], "canceled");
		assert_eq!(report["session_cost"], 0.5);
		assert_eq!(
			steps(&report),
			[
				step("a", 0.5, 1, "ok"),
				step("left", 0.0, 0, "canceled"),
				step("right", 0.0, 0, "canceled"),
				step("last", 0.0, 0, "skipped"),
			]
		);
	}
}

/// The states of the steps in one report.
fn states(event: &Value) -> Vec<String> {
	steps(event).into_iter().map(|(_, _, _, state)| state).collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_run_reports_each_step_as_it_starts_and_ends() {
	let stub = stub(|_| Reply::Answer(Some(0.5))).await;
	let home = sandbox();
	let output = run_workflow(home.path(), &stub, &sequence(None, &["a", "b"]));
	assert!(output.status.success());

	let mut events: Vec<Value> = String::from_utf8_lossy(&output.stdout)
		.lines()
		.map(|line| serde_json::from_str(line).expect("JSON lines"))
		.filter(|event: &Value| event["type"] == "workflow_report")
		.collect();
	assert_eq!(events.pop().expect("a report")["end_reason"], "finished");
	assert!(events.iter().all(|event| event.get("end_reason").is_none()));
	// A slow machine adds events between two states, never another state.
	events.dedup_by_key(|event| states(event));
	assert_eq!(
		events.iter().map(states).collect::<Vec<_>>(),
		[
			["running", "pending"],
			["ok", "pending"],
			["ok", "running"],
			["ok", "ok"]
		]
	);
	assert_eq!(events[3]["session_cost"], 1.0);
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_long_step_reports_what_it_has_spent() {
	use std::io::BufRead;
	let stub = stub(|n| if n == 0 { Reply::Tool(Some(0.5)) } else { Reply::Hold }).await;
	let home = sandbox();
	let mut child = start_workflow(home.path(), &stub, &sequence(None, &["a"]));
	let stdout = child.stdout.take().expect("stdout");
	let spent = tokio::task::spawn_blocking(move || {
		std::io::BufReader::new(stdout)
			.lines()
			.map(|line| serde_json::from_str::<Value>(&line.expect("stdout")).expect("JSON lines"))
			.find(|event| event["session_cost"] == 0.5)
	});
	let event = tokio::time::timeout(Duration::from_secs(60), spent).await;
	// SAFETY: signals the process group this test created for its child.
	unsafe { libc::killpg(child.id() as i32, libc::SIGTERM) };
	child.wait().expect("workflow exits");

	let event = event.expect("reported in time").expect("reader").expect("an event");
	assert!(event.get("end_reason").is_none());
	assert_eq!(steps(&event), [step("a", 0.5, 1, "running")]);
}

// ── WebSocket sessions ──────────────────────────────────────────────────────

#[cfg(feature = "server")]
mod websocket {
	use super::*;
	use futures::{SinkExt, StreamExt};

	type Socket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

	async fn serve(home: &Path, stub: &Stub) -> (tokio::process::Child, Socket) {
		use tokio::io::AsyncBufReadExt;
		let mut command = tokio::process::Command::from(octomind_cmd(home, &stub.url));
		let mut server = command
			.args(["server", "assistant", "--port", "0"])
			.stdin(Stdio::null())
			.stdout(Stdio::piped())
			.stderr(Stdio::null())
			.kill_on_drop(true)
			.spawn()
			.expect("spawn server");
		let mut lines = tokio::io::BufReader::new(server.stdout.take().expect("stdout")).lines();
		let url = tokio::time::timeout(Duration::from_secs(60), async {
			while let Some(line) = lines.next_line().await.expect("server stdout") {
				if line.contains("WebSocket server started on ") {
					return line.split_whitespace().last().unwrap().to_string();
				}
			}
			panic!("server ended without listening");
		})
		.await
		.expect("server starts");
		tokio::spawn(async move { while let Ok(Some(_)) = lines.next_line().await {} });
		let (socket, _) = tokio_tungstenite::connect_async(&url).await.expect("connect");
		(server, socket)
	}

	async fn send(socket: &mut Socket, frame: Value) {
		socket
			.send(tokio_tungstenite::tungstenite::Message::Text(frame.to_string().into()))
			.await
			.expect("send frame");
	}

	/// Frames up to and including the first one `done` accepts.
	async fn read_until(socket: &mut Socket, done: impl Fn(&Value) -> bool) -> Vec<Value> {
		let mut seen = Vec::new();
		let read = async {
			while let Some(message) = socket.next().await {
				let message = message.expect("websocket frame");
				let Ok(text) = message.to_text() else {
					continue;
				};
				let Ok(frame) = serde_json::from_str::<Value>(text) else {
					continue;
				};
				seen.push(frame);
				if done(seen.last().unwrap()) {
					return true;
				}
			}
			false
		};
		let found = tokio::time::timeout(Duration::from_secs(60), read).await;
		assert_eq!(found.ok(), Some(true), "frame never arrived; seen: {seen:?}");
		seen
	}

	/// Send a message and return the cost frame that closes its turn.
	async fn turn(socket: &mut Socket, session: &str, id: &str) -> Value {
		send(
			socket,
			json!({"type": "message", "session_id": session, "content": "go", "request_id": id}),
		)
		.await;
		let frames = read_until(socket, |f| f["type"] == "cost" && f["request_id"] == id).await;
		frames.last().unwrap().clone()
	}

	async fn bind(socket: &mut Socket, frame: Value) {
		send(socket, frame).await;
		// The greeting of the connection is a status too; the bind's names its session.
		read_until(socket, |f| f["type"] == "status" && f["session_id"].is_string()).await;
	}

	#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
	async fn a_bound_max_cost_stops_each_turn_on_its_own() {
		// Every turn wants more tool rounds than its budget pays for.
		let stub = stub(|_| Reply::Tool(Some(0.5))).await;
		let home = sandbox();
		let (_server, mut socket) = serve(home.path(), &stub).await;
		bind(
			&mut socket,
			json!({"type": "session", "session_id": "limited", "max_cost": 1.0}),
		)
		.await;

		let first = turn(&mut socket, "limited", "m1").await;
		assert_eq!(stub.count(), 2, "the second response reached the limit exactly");
		assert_eq!(first["end_reason"], "cost_limit");
		assert_eq!(first["session_cost"], 1.0);

		let second = turn(&mut socket, "limited", "m2").await;
		assert_eq!(stub.count(), 4, "the next message gets a budget of its own");
		assert_eq!(second["end_reason"], "cost_limit");
		assert_eq!(second["session_cost"], 2.0);
	}

	#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
	async fn an_empty_reply_is_not_retried_once_the_turn_reached_its_limit() {
		// The retry after a tool call counts what the turn had spent before.
		let stub = stub(|n| {
			if n == 3 {
				Reply::Tool(Some(0.5))
			} else {
				Reply::Empty(0.5)
			}
		})
		.await;
		let home = sandbox();
		let (_server, mut socket) = serve(home.path(), &stub).await;
		bind(
			&mut socket,
			json!({"type": "session", "session_id": "empty", "max_cost": 1.5}),
		)
		.await;

		let first = turn(&mut socket, "empty", "m1").await;
		assert_eq!(stub.count(), 3, "the third empty reply reached the limit exactly");
		assert_eq!(first["end_reason"], "cost_limit");
		assert_eq!(first["session_cost"], 1.5);

		let second = turn(&mut socket, "empty", "m2").await;
		assert_eq!(
			stub.count(),
			6,
			"one tool call and two empty replies are the whole budget"
		);
		assert_eq!(second["end_reason"], "cost_limit");
		assert_eq!(second["session_cost"], 3.0);
	}

	#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
	async fn a_turn_within_its_limit_has_no_end_reason() {
		let stub = stub(|n| {
			if n == 0 {
				Reply::Tool(Some(0.5))
			} else {
				Reply::Answer(Some(0.5))
			}
		})
		.await;
		let home = sandbox();
		let (_server, mut socket) = serve(home.path(), &stub).await;
		bind(
			&mut socket,
			json!({"type": "session", "session_id": "within", "max_cost": 1.0}),
		)
		.await;

		let cost = turn(&mut socket, "within", "m1").await;
		assert_eq!(stub.count(), 2);
		assert!(cost.get("end_reason").is_none(), "{cost}");
	}

	#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
	async fn an_unknown_price_counts_as_zero_in_a_limited_turn() {
		let stub = stub(|n| if n == 0 { Reply::Tool(None) } else { Reply::Answer(None) }).await;
		let home = sandbox();
		let (_server, mut socket) = serve(home.path(), &stub).await;
		bind(
			&mut socket,
			json!({"type": "session", "session_id": "unpriced", "max_cost": 5.0}),
		)
		.await;

		let limited = turn(&mut socket, "unpriced", "m1").await;
		assert_eq!(stub.count(), 2, "the turn went on to its answer");
		assert!(limited.get("end_reason").is_none(), "{limited}");
		assert_eq!(limited["session_cost"], 0.0);
		assert_eq!(limited["unpriced"], true);
		assert_eq!(limited["session_tokens"], 2 * TOKENS_PER_REQUEST);
	}

	#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
	async fn bound_skills_are_on_from_the_first_message_and_stay_on() {
		let stub = stub(|_| Reply::Answer(Some(0.5))).await;
		let home = sandbox();
		let skill = home.path().join(".agents/skills/bound-skill");
		std::fs::create_dir_all(&skill).unwrap();
		std::fs::write(
			skill.join("SKILL.md"),
			"---\nname: bound-skill\ndescription: test\n---\nSKILL-BODY-MARKER\n",
		)
		.unwrap();
		let (_server, mut socket) = serve(home.path(), &stub).await;
		let frame = json!({"type": "session", "session_id": "skilled", "skills": ["bound-skill"]});
		bind(&mut socket, frame.clone()).await;
		bind(&mut socket, frame.clone()).await;
		turn(&mut socket, "skilled", "m1").await;
		bind(&mut socket, frame).await;
		turn(&mut socket, "skilled", "m2").await;

		let requests = stub.requests.lock().unwrap();
		for request in requests.iter() {
			assert_eq!(request.matches("SKILL-BODY-MARKER").count(), 1, "{request}");
		}
		assert_eq!(requests.len(), 2);
	}

	#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
	async fn a_bind_that_names_a_missing_skill_is_refused() {
		let stub = stub(|_| Reply::Answer(Some(0.5))).await;
		let home = sandbox();
		let (_server, mut socket) = serve(home.path(), &stub).await;
		send(
			&mut socket,
			json!({"type": "session", "session_id": "bad", "skills": ["no-such-skill"], "request_id": "b1"}),
		)
		.await;
		let frames = read_until(&mut socket, |f| f["type"] == "error").await;

		let error = frames.last().unwrap();
		assert_eq!(error["message"], "Skill no-such-skill not found");
		assert_eq!(error["request_id"], "b1");
		let bound = frames
			.iter()
			.any(|f| f["type"] == "status" && f["session_id"].is_string());
		assert!(!bound, "{frames:?}");
	}
}
