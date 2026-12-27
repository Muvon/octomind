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

//! Binary-level end-to-end: spawn the real `octomind` binary with HOME
//! sandboxed into a tempdir and the ollama provider pointed at a local
//! scripted stub. Exercises the full stack a user hits: CLI parsing, config
//! load, session creation and persistence, the non-interactive main loop,
//! provider round trip, and process exit — with zero network and zero
//! writes outside the tempdir.

#[path = "fixtures/template_with_assistant_role.rs"]
mod template_with_assistant_role;

use std::io::Write as _;
use std::process::{Command, Stdio};

use tokio::io::{AsyncReadExt, AsyncWriteExt};

const MARKER: &str = "E2E-OK-MARKER";

/// Minimal always-answers OpenAI-compatible stub. Every request gets the
/// same final response carrying MARKER.
async fn spawn_openai_stub() -> String {
	spawn_openai_stub_with_response(format!("{MARKER}: everything works")).await
}

async fn spawn_openai_stub_with_response(response_content: String) -> String {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind stub");
	let addr = listener.local_addr().expect("addr");

	tokio::spawn(async move {
		while let Ok((mut sock, _)) = listener.accept().await {
			let response_content = response_content.clone();
			tokio::spawn(async move {
				let mut buf = Vec::new();
				let mut tmp = [0u8; 8192];
				let header_end = loop {
					let n = sock.read(&mut tmp).await.unwrap_or(0);
					if n == 0 {
						return;
					}
					buf.extend_from_slice(&tmp[..n]);
					if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
						break pos + 4;
					}
				};
				let headers = String::from_utf8_lossy(&buf[..header_end]).to_lowercase();
				let content_length: usize = headers
					.lines()
					.find_map(|l| l.strip_prefix("content-length:"))
					.and_then(|v| v.trim().parse().ok())
					.unwrap_or(0);
				while buf.len() < header_end + content_length {
					let n = sock.read(&mut tmp).await.unwrap_or(0);
					if n == 0 {
						break;
					}
					buf.extend_from_slice(&tmp[..n]);
				}
				let body = serde_json::json!({
					"choices": [{
						"message": {"role": "assistant", "content": response_content},
						"finish_reason": "stop"
					}],
					"usage": {"prompt_tokens": 10, "completion_tokens": 8, "total_tokens": 18, "cost": 0.0001}
				})
				.to_string();
				let response = format!(
					"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
					body.len(),
					body
				);
				let _ = sock.write_all(response.as_bytes()).await;
				let _ = sock.shutdown().await;
			});
		}
	});

	format!("http://{}/v1/chat/completions", addr)
}

/// Sandboxed config derived from the shipped template: fake-provider model,
/// every network/model-heavy subsystem off.
fn write_sandbox_config(home: &std::path::Path) {
	let mut config: octomind::config::Config =
		toml::from_str(&template_with_assistant_role::template_with_assistant_role())
			.expect("parse default config template");
	config.model = "ollama:fake-model".to_string();
	config.default = "assistant".to_string();
	config.telemetry = false;
	config.plugins.clear(); // Avoid downloading Besydr on first use.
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

fn octomind_cmd(home: &std::path::Path, stub_url: &str) -> Command {
	let mut cmd = Command::new(env!("CARGO_BIN_EXE_octomind"));
	cmd.env("HOME", home)
		.env("OCTOMIND_DATA_DIR", home.join(".local/share/octomind"))
		.env("OLLAMA_API_URL", stub_url)
		.env_remove("OCTOMIND_TELEMETRY")
		.env("DO_NOT_TRACK", "1")
		.current_dir(home);
	cmd
}

#[test]
fn first_run_initializes_the_registry_before_listing_taps() {
	for existing_directory in [false, true] {
		let home = tempfile::tempdir().expect("empty home");
		let directory = home.path().join("config");
		if existing_directory {
			std::fs::create_dir(&directory).unwrap();
		}
		let path = directory.join("config.toml");
		let output = octomind_cmd(home.path(), "http://127.0.0.1")
			.env("OCTOMIND_CONFIG_PATH", &path)
			.arg("tap")
			.output()
			.expect("run tap on first startup");
		assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
		let saved: toml::Value = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
		let tap = saved["registry"]["tap"].as_str().unwrap();
		assert!(String::from_utf8_lossy(&output.stdout).contains(tap));
	}
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_run_non_interactive_end_to_end() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let mut child = octomind_cmd(home.path(), &stub_url)
		.args(["run", "--format", "plain"])
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn octomind run");
	child
		.stdin
		.take()
		.expect("stdin")
		.write_all(b"please respond with the marker\n")
		.expect("write prompt");

	let output = child.wait_with_output().expect("octomind exits");
	let stdout = String::from_utf8_lossy(&output.stdout);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(
		output.status.success(),
		"octomind run failed.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
	assert!(
		stdout.contains(MARKER),
		"assistant answer missing from output.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);

	// The session was persisted inside the sandbox
	let sessions_dir = home.path().join(".local/share/octomind/sessions");
	let persisted = std::fs::read_dir(&sessions_dir)
		.map(|entries| entries.count())
		.unwrap_or(0);
	assert!(persisted > 0, "no session file written in sandbox");
}

/// `run --readonly` starts and answers like a writable session; the tool
/// filter itself is covered by unit tests.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_run_readonly_non_interactive_end_to_end() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let mut child = octomind_cmd(home.path(), &stub_url)
		.args(["run", "--readonly", "--format", "plain"])
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn octomind run --readonly");
	child
		.stdin
		.take()
		.expect("stdin")
		.write_all(b"please respond with the marker\n")
		.expect("write prompt");

	let output = child.wait_with_output().expect("octomind exits");
	let stdout = String::from_utf8_lossy(&output.stdout);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(
		output.status.success() && stdout.contains(MARKER),
		"read-only run failed.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
}

/// Bare `octomind` (no subcommand) defaults to `run`. Non-interactively that
/// must still fail loudly: empty piped stdin is an error, not a silent hang.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_bare_invocation_non_interactive_requires_input() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let mut child = octomind_cmd(home.path(), &stub_url)
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn bare octomind");
	drop(child.stdin.take());

	let output = child.wait_with_output().expect("octomind exits");
	let stdout = String::from_utf8_lossy(&output.stdout);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(
		!output.status.success(),
		"bare octomind with empty stdin must fail.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
	assert!(
		stderr.contains("No input provided via stdin"),
		"expected stdin error.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_config_show_against_sandbox() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let output = octomind_cmd(home.path(), &stub_url)
		.args(["config", "--show"])
		.output()
		.expect("octomind config --show runs");
	let stdout = String::from_utf8_lossy(&output.stdout);
	assert!(
		output.status.success(),
		"config --show failed: {}",
		String::from_utf8_lossy(&output.stderr)
	);
	assert!(
		stdout.contains("ollama:fake-model"),
		"sandbox config not in effect:\n{stdout}"
	);
}

/// Stateful stub: first request answers with a tool call, every later
/// request answers with the final MARKER response — driving the child
/// binary through a full tool round.
async fn spawn_tool_round_stub() -> String {
	use std::sync::atomic::{AtomicUsize, Ordering};
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind stub");
	let addr = listener.local_addr().expect("addr");
	let counter = std::sync::Arc::new(AtomicUsize::new(0));

	tokio::spawn(async move {
		while let Ok((mut sock, _)) = listener.accept().await {
			let counter = counter.clone();
			tokio::spawn(async move {
				let mut buf = Vec::new();
				let mut tmp = [0u8; 8192];
				let header_end = loop {
					let n = sock.read(&mut tmp).await.unwrap_or(0);
					if n == 0 {
						return;
					}
					buf.extend_from_slice(&tmp[..n]);
					if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
						break pos + 4;
					}
				};
				let headers = String::from_utf8_lossy(&buf[..header_end]).to_lowercase();
				let content_length: usize = headers
					.lines()
					.find_map(|l| l.strip_prefix("content-length:"))
					.and_then(|v| v.trim().parse().ok())
					.unwrap_or(0);
				while buf.len() < header_end + content_length {
					let n = sock.read(&mut tmp).await.unwrap_or(0);
					if n == 0 {
						break;
					}
					buf.extend_from_slice(&tmp[..n]);
				}
				let body = if counter.fetch_add(1, Ordering::SeqCst) == 0 {
					serde_json::json!({
						"choices": [{
							"message": {
								"role": "assistant",
								"content": "",
								"tool_calls": [{
									"id": "call_e2e",
									"type": "function",
									"function": {"name": "e2e_missing_tool", "arguments": "{}"}
								}]
							},
							"finish_reason": "tool_calls"
						}],
						"usage": {"prompt_tokens": 10, "completion_tokens": 5, "total_tokens": 15}
					})
				} else {
					serde_json::json!({
						"choices": [{
							"message": {"role": "assistant", "content": format!("{MARKER}: tool round survived")},
							"finish_reason": "stop"
						}],
						"usage": {"prompt_tokens": 20, "completion_tokens": 8, "total_tokens": 28}
					})
				}
				.to_string();
				let response = format!(
					"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
					body.len(),
					body
				);
				let _ = sock.write_all(response.as_bytes()).await;
				let _ = sock.shutdown().await;
			});
		}
	});

	format!("http://{}/v1/chat/completions", addr)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_run_with_tool_round_end_to_end() {
	let stub_url = spawn_tool_round_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let mut child = octomind_cmd(home.path(), &stub_url)
		.args(["run", "--format", "plain"])
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn octomind run");
	child
		.stdin
		.take()
		.expect("stdin")
		.write_all(b"use your tool\n")
		.expect("write prompt");

	let output = child.wait_with_output().expect("octomind exits");
	let stdout = String::from_utf8_lossy(&output.stdout);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(
		output.status.success(),
		"tool-round run failed.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
	// The unknown tool errored inside the round, the follow-up call still
	// produced the final answer — the loop must survive tool failures.
	assert!(
		stdout.contains(MARKER),
		"final answer missing.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_workflow_single_step_end_to_end() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	// Minimal one-step workflow: the step runs `octomind run` as a child of
	// the workflow process, inside the same sandbox and against the stub.
	let workflow_path = home.path().join("e2e-workflow.toml");
	std::fs::write(
		&workflow_path,
		r#"name = "e2e"

[[steps]]
name = "answer"
role = "assistant"
session = "fresh"
prompt = "{{input}}"
"#,
	)
	.expect("write workflow");

	let mut child = octomind_cmd(home.path(), &stub_url)
		.args([
			"workflow",
			workflow_path.to_str().expect("utf8 path"),
			"--format",
			"jsonl",
		])
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn octomind workflow");
	child
		.stdin
		.take()
		.expect("stdin")
		.write_all(b"answer with the marker\n")
		.expect("write input");

	let output = child.wait_with_output().expect("workflow exits");
	let stdout = String::from_utf8_lossy(&output.stdout);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(
		output.status.success(),
		"workflow failed.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
	assert!(
		stdout.contains(MARKER),
		"step output missing marker.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_workflow_jsonl_keeps_markdown_step_output_off_stdout() {
	let stub_url = spawn_openai_stub_with_response(format!("# {MARKER}\n\n- markdown step")).await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let workflow_path = home.path().join("markdown-workflow.toml");
	std::fs::write(
		&workflow_path,
		r#"name = "markdown-e2e"

[[steps]]
name = "answer"
role = "assistant"
session = "fresh"
prompt = "{{input}}"
"#,
	)
	.expect("write workflow");

	let mut child = octomind_cmd(home.path(), &stub_url)
		.args([
			"workflow",
			workflow_path.to_str().expect("utf8 path"),
			"--format",
			"jsonl",
		])
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn markdown workflow");
	child
		.stdin
		.take()
		.expect("stdin")
		.write_all(b"answer with markdown\n")
		.expect("write input");

	let output = child.wait_with_output().expect("workflow exits");
	let stdout = String::from_utf8_lossy(&output.stdout);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(
		output.status.success(),
		"markdown workflow failed.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
	for (line_no, line) in stdout.lines().enumerate() {
		if line.trim().is_empty() {
			continue;
		}
		serde_json::from_str::<serde_json::Value>(line)
			.unwrap_or_else(|err| panic!("stdout line {} is not JSON: {err}\nstdout:\n{stdout}", line_no + 1));
	}
	assert!(
		stderr.contains(MARKER),
		"markdown step output must be visible on stderr.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
}

/// Loop (with exit condition) + parallel fan-out + final synthesis: the
/// three orchestration shapes in one run. The stub always answers with the
/// marker, so the loop's exit_when fires on the first iteration.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_workflow_loop_and_parallel_end_to_end() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let workflow_path = home.path().join("shapes-workflow.toml");
	std::fs::write(
		&workflow_path,
		format!(
			r#"name = "shapes"

[[steps]]
name           = "refine"
loop           = true
max_iterations = 2
exit_when      = {{ output = "worker", contains = "{MARKER}" }}

  [[steps.run]]
  name    = "worker"
  role    = "assistant"
  session = "fresh"
  prompt  = "work on: {{{{input}}}}"

[[steps]]
name     = "fanout"
parallel = true

  [[steps.run]]
  name   = "left"
  role   = "assistant"
  prompt = "left view of {{{{input}}}}"

  [[steps.run]]
  name   = "right"
  role   = "assistant"
  prompt = "right view of {{{{input}}}}"

[[steps]]
name   = "synthesis"
role   = "assistant"
prompt = "combine: {{{{left}}}} and {{{{right}}}} and {{{{worker}}}}"
"#
		),
	)
	.expect("write workflow");

	let mut child = octomind_cmd(home.path(), &stub_url)
		.args([
			"workflow",
			workflow_path.to_str().expect("utf8 path"),
			"--format",
			"jsonl",
		])
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn octomind workflow");
	child
		.stdin
		.take()
		.expect("stdin")
		.write_all(b"the task\n")
		.expect("write input");

	let output = child.wait_with_output().expect("workflow exits");
	let stdout = String::from_utf8_lossy(&output.stdout);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(
		output.status.success(),
		"shapes workflow failed.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
	// Every step emits a jsonl assistant event; the final synthesis step
	// must be present and carry the marker.
	assert!(
		stdout.contains("synthesis"),
		"synthesis step missing.\nstdout:\n{stdout}"
	);
	assert!(stdout.contains(MARKER));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_workflow_dry_run_prints_plan() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());
	let workflow_path = home.path().join("plan-workflow.toml");
	std::fs::write(
		&workflow_path,
		"name = \"plan\"\n\n[[steps]]\nname = \"only\"\nrole = \"assistant\"\nprompt = \"{{input}}\"\n",
	)
	.expect("write workflow");

	let output = octomind_cmd(home.path(), &stub_url)
		.args(["workflow", workflow_path.to_str().expect("utf8"), "--dry-run"])
		.output()
		.expect("dry run executes");
	assert!(
		output.status.success(),
		"dry-run failed: {}",
		String::from_utf8_lossy(&output.stderr)
	);
	let stdout = String::from_utf8_lossy(&output.stdout);
	assert!(stdout.contains("only"), "plan missing step name:\n{stdout}");
}

fn run_session(mut cmd: Command, args: &[&str], prompt: &str) -> String {
	cmd.arg("run").args(args);
	let mut child = cmd
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn octomind run");
	child
		.stdin
		.take()
		.expect("stdin")
		.write_all(prompt.as_bytes())
		.expect("write prompt");
	let output = child.wait_with_output().expect("octomind exits");
	let stdout = String::from_utf8_lossy(&output.stdout);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(
		output.status.success(),
		"{args:?} failed.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
	stdout.into_owned()
}

/// Named session, then resume: the second run must load the persisted
/// session (restore path) instead of starting fresh.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_named_session_resume_roundtrip() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	for (turn, prompt) in [(1, "first turn\n"), (2, "second turn\n")] {
		let flag = if turn == 1 { "-n" } else { "-r" };
		let stdout = run_session(
			octomind_cmd(home.path(), &stub_url),
			&["--format", "plain", flag, "resume-e2e"],
			prompt,
		);
		assert!(stdout.contains(MARKER), "turn {turn} missing answer");
	}
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_effort_survives_resume() {
	use octomind::session::persistence::SessionLog;
	use serde_json::Value;

	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());
	let run = |flag: &str, input: &str| {
		run_session(
			octomind_cmd(home.path(), &stub_url),
			&["--format", "jsonl", flag, "notes.v1"],
			input,
		)
	};
	run("--name", "hello\n");
	let resume = |input: &str| {
		let stdout = run("--resume", input);
		stdout
			.lines()
			.map(|line| serde_json::from_str::<Value>(line).unwrap())
			.find(|event| event["command_type"] == "effort")
			.unwrap_or_else(|| panic!("missing effort result: {stdout}"))
	};
	assert_eq!(resume("/effort high\n")["saved"], true);
	assert_eq!(resume("/effort\n")["new_effort"], "high");
	assert_eq!(resume("/effort high\n")["changed"], false);

	assert_eq!(resume("/effort low\n")["saved"], true);
	assert_eq!(resume("/effort\n")["new_effort"], "low");

	let sessions = home.path().join(".local/share/octomind/sessions");
	let count = SessionLog::open(&sessions.join("notes.v1.jsonl.zst"))
		.unwrap()
		.map(|line| serde_json::from_str::<Value>(&line.unwrap()).unwrap())
		.filter(|entry| entry["type"] == "COMMAND" && entry["command"] == "/effort high")
		.count();
	assert_eq!(count, 1);
	assert!(!sessions.join("notes.v1.jsonl.jsonl.zst").exists());
}

/// Stub that answers call N with `bodies[N]` (clamped to the last entry).
async fn spawn_scripted_stub(bodies: Vec<String>) -> String {
	use std::sync::atomic::{AtomicUsize, Ordering};
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind stub");
	let addr = listener.local_addr().expect("addr");
	let counter = std::sync::Arc::new(AtomicUsize::new(0));
	let bodies = std::sync::Arc::new(bodies);

	tokio::spawn(async move {
		while let Ok((mut sock, _)) = listener.accept().await {
			let counter = counter.clone();
			let bodies = bodies.clone();
			tokio::spawn(async move {
				let mut buf = Vec::new();
				let mut tmp = [0u8; 8192];
				let header_end = loop {
					let n = sock.read(&mut tmp).await.unwrap_or(0);
					if n == 0 {
						return;
					}
					buf.extend_from_slice(&tmp[..n]);
					if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
						break pos + 4;
					}
				};
				let headers = String::from_utf8_lossy(&buf[..header_end]).to_lowercase();
				let content_length: usize = headers
					.lines()
					.find_map(|l| l.strip_prefix("content-length:"))
					.and_then(|v| v.trim().parse().ok())
					.unwrap_or(0);
				while buf.len() < header_end + content_length {
					let n = sock.read(&mut tmp).await.unwrap_or(0);
					if n == 0 {
						break;
					}
					buf.extend_from_slice(&tmp[..n]);
				}
				let idx = counter.fetch_add(1, Ordering::SeqCst).min(bodies.len() - 1);
				let body = &bodies[idx];
				let response = format!(
					"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
					body.len(),
					body
				);
				let _ = sock.write_all(response.as_bytes()).await;
				let _ = sock.shutdown().await;
			});
		}
	});

	format!("http://{}/v1/chat/completions", addr)
}

fn completion_body(content: &str) -> String {
	serde_json::json!({
		"choices": [{
			"message": {"role": "assistant", "content": content},
			"finish_reason": "stop"
		}],
		"usage": {"prompt_tokens": 10, "completion_tokens": 8, "total_tokens": 18, "cost": 0.0001}
	})
	.to_string()
}

/// `config --model/--log-level` must persist into the sandbox config file
/// and be visible on the next `config --show`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_config_setters_roundtrip() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let output = octomind_cmd(home.path(), &stub_url)
		.args(["config", "--model", "ollama:cfg-model", "--log-level", "debug"])
		.output()
		.expect("config setters run");
	assert!(
		output.status.success(),
		"config setters failed: {}",
		String::from_utf8_lossy(&output.stderr)
	);

	let output = octomind_cmd(home.path(), &stub_url)
		.args(["config", "--show"])
		.output()
		.expect("config --show runs");
	let stdout = String::from_utf8_lossy(&output.stdout);
	assert!(output.status.success());
	assert!(
		stdout.contains("ollama:cfg-model"),
		"model change not persisted:\n{stdout}"
	);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_vars_preview() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	for args in [vec!["vars"], vec!["vars", "--preview"]] {
		let output = octomind_cmd(home.path(), &stub_url)
			.args(&args)
			.output()
			.expect("vars runs");
		let stdout = String::from_utf8_lossy(&output.stdout);
		assert!(
			output.status.success(),
			"{args:?} failed: {}",
			String::from_utf8_lossy(&output.stderr)
		);
		assert!(stdout.contains("DATE"), "{args:?} missing DATE:\n{stdout}");
	}
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_complete_run_lists_roles() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let output = octomind_cmd(home.path(), &stub_url)
		.args(["complete", "run"])
		.output()
		.expect("complete run executes");
	assert!(output.status.success());
	let stdout = String::from_utf8_lossy(&output.stdout);
	assert!(
		stdout.lines().any(|l| l.trim() == "assistant"),
		"roles missing from candidates:\n{stdout}"
	);
}

#[test]
fn test_version_flag() {
	let output = Command::new(env!("CARGO_BIN_EXE_octomind"))
		.arg("--version")
		.output()
		.expect("octomind --version runs");
	assert!(output.status.success());
	assert!(String::from_utf8_lossy(&output.stdout).contains("octomind"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_send_to_unknown_session_fails() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let output = octomind_cmd(home.path(), &stub_url)
		.args(["send", "-n", "no-such-session-e2e", "hello?"])
		.output()
		.expect("send runs");
	assert!(!output.status.success(), "send to missing session must fail");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_tap_list_and_untap_unknown() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	// Bare `tap` lists active taps from the sandbox (no network)
	let output = octomind_cmd(home.path(), &stub_url)
		.args(["tap"])
		.output()
		.expect("tap runs");
	assert!(
		output.status.success(),
		"tap list failed: {}",
		String::from_utf8_lossy(&output.stderr)
	);

	// Removing a tap that was never added must fail
	let output = octomind_cmd(home.path(), &stub_url)
		.args(["untap", "no-such-tap-e2e"])
		.output()
		.expect("untap runs");
	assert!(!output.status.success(), "untap of unknown tap must fail");
}

/// The jsonl output format drives its own sink through the non-interactive
/// loop; it must deliver the answer on stdout. Plain is covered by the other
/// `run --format plain` tests.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_run_jsonl_format() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let mut child = octomind_cmd(home.path(), &stub_url)
		.args(["run", "--format", "jsonl"])
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn octomind run");
	child
		.stdin
		.take()
		.expect("stdin")
		.write_all(b"answer with the marker\n")
		.expect("write prompt");
	let output = child.wait_with_output().expect("octomind exits");
	let stdout = String::from_utf8_lossy(&output.stdout);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(
		output.status.success(),
		"--format jsonl failed.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
	assert!(
		stdout.contains(MARKER),
		"--format jsonl missing answer.\nstdout:\n{stdout}"
	);
}

/// A guardrails file that does not parse must stop a non-interactive run
/// instead of letting it start without its rules.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_run_refuses_unparseable_guardrails() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());
	std::fs::create_dir_all(home.path().join(".agents")).expect("agents dir");
	std::fs::write(
		home.path().join(".agents").join("guardrails.toml"),
		"[[guard]]\nmatch = \"shell(command=^rm\\\\s+[)\"\nmessage = \"rm blocked.\"\n",
	)
	.expect("write broken guardrails");

	let mut child = octomind_cmd(home.path(), &stub_url)
		.args(["run", "--format", "jsonl"])
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn octomind run");
	child
		.stdin
		.take()
		.expect("stdin")
		.write_all(b"hello\n")
		.expect("write prompt");
	let output = child.wait_with_output().expect("octomind exits");
	let stdout = String::from_utf8_lossy(&output.stdout);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(
		!output.status.success(),
		"run must fail on a broken guardrails file.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
	assert!(stderr.contains("failed to parse"), "stderr:\n{stderr}");
	assert!(!stdout.contains(MARKER), "run must not answer.\nstdout:\n{stdout}");
}

#[cfg(unix)]
#[tokio::test]
async fn sighup_reload_rejection_reaches_cli_stderr_with_or_without_tracing() {
	use tokio::io::{AsyncBufReadExt, BufReader};

	let stub_url = spawn_openai_stub().await;
	for rust_log in [Some("off"), None] {
		let home = tempfile::tempdir().expect("temp home");
		write_sandbox_config(home.path());
		let mut command = tokio::process::Command::from(octomind_cmd(home.path(), &stub_url));
		match rust_log {
			Some(value) => command.env("RUST_LOG", value),
			None => command.env_remove("RUST_LOG"),
		};
		let mut child = command
			.args(["run", "--daemon", "--format", "jsonl"])
			.stdin(Stdio::piped())
			.stdout(Stdio::piped())
			.stderr(Stdio::piped())
			.kill_on_drop(true)
			.spawn()
			.expect("spawn octomind run");
		child
			.stdin
			.take()
			.expect("CLI stdin")
			.write_all(b"answer with the marker\n")
			.await
			.expect("write prompt");
		let mut stdout = BufReader::new(child.stdout.take().unwrap()).lines();
		tokio::time::timeout(std::time::Duration::from_secs(15), async {
			while let Some(line) = stdout.next_line().await.expect("read CLI stdout") {
				if line.contains(MARKER) {
					return;
				}
			}
			panic!("CLI exited before responding");
		})
		.await
		.expect("CLI responded before SIGHUP");

		let fragment = home.path().join(".local/share/octomind/config/reload.toml");
		std::fs::write(fragment, "max_session_tokens_threshold = 1\n").expect("write restart-only setting");
		assert!(tokio::process::Command::new("kill")
			.args(["-HUP", &child.id().expect("CLI PID").to_string()])
			.status()
			.await
			.expect("signal CLI")
			.success());
		let mut stderr = BufReader::new(child.stderr.take().unwrap()).lines();
		tokio::time::timeout(std::time::Duration::from_secs(10), async {
			while let Some(line) = stderr.next_line().await.unwrap() {
				if line
					.contains("SIGHUP: configuration reload rejected; restart required (max_session_tokens_threshold)")
				{
					return;
				}
				assert!(!line.contains("SIGHUP"), "unexpected SIGHUP diagnostic: {line}");
			}
			panic!("CLI exited without reporting rejection with RUST_LOG={rust_log:?}");
		})
		.await
		.unwrap_or_else(|_| panic!("no SIGHUP rejection on stderr with RUST_LOG={rust_log:?}"));
		child.kill().await.expect("stop daemon");
	}
}

/// `--format jsonl` reserves stdout for JSON events: every non-empty line must
/// parse, whatever human notices the run printed along the way.
fn assert_stdout_is_jsonl(stdout: &str, stderr: &str) {
	for (line_no, line) in stdout.lines().enumerate() {
		if line.trim().is_empty() {
			continue;
		}
		serde_json::from_str::<serde_json::Value>(line).unwrap_or_else(|err| {
			panic!(
				"stdout line {} is not JSON: {err}\nstdout:\n{stdout}\nstderr:\n{stderr}",
				line_no + 1
			)
		});
	}
}

#[test]
fn test_run_jsonl_role_switch_emits_only_command_result() {
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());
	let stdout = run_session(
		octomind_cmd(home.path(), ""),
		&["task_refiner", "--format", "jsonl", "--name", "switch"],
		"/role task_researcher\n",
	);
	assert_stdout_is_jsonl(&stdout, "");
	let result: serde_json::Value = serde_json::from_str(&stdout).expect("one command result");
	assert_eq!(result["command_type"], "role");
	assert_eq!(result["changed"], true);
	assert_eq!(result["new_role"], "task_researcher");
}

/// A tool round whose spend crosses the request threshold, answering in
/// HTML-ish markdown: the threshold banner and the "follow-up cancelled" notice
/// are human text and must land on stderr, never in the jsonl stream.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_run_jsonl_budget_stop_keeps_stdout_json() {
	let tool_call = serde_json::json!({
		"choices": [{
			"message": {
				"role": "assistant",
				"content": format!("<n>{MARKER}</n>\n\n# checking"),
				"tool_calls": [{
					"id": "call_e2e",
					"type": "function",
					"function": {"name": "e2e_missing_tool", "arguments": "{}"}
				}]
			},
			"finish_reason": "tool_calls"
		}],
		"usage": {"prompt_tokens": 10, "completion_tokens": 5, "total_tokens": 15, "cost": 0.01}
	})
	.to_string();
	let stub_url = spawn_scripted_stub(vec![tool_call, completion_body(&format!("<n>{MARKER}</n>"))]).await;
	let home = tempfile::tempdir().expect("temp home");
	{
		let mut config: octomind::config::Config =
			toml::from_str(&template_with_assistant_role::template_with_assistant_role())
				.expect("parse default config template");
		config.model = "ollama:fake-model".to_string();
		config.default = "assistant".to_string();
		config.telemetry = false;
		config.auto_capabilities = false;
		config.skills.auto_activation = false;
		config.skills.auto_validation = false;
		config.max_request_spending_threshold = 0.001;
		let config_dir = home.path().join(".local/share/octomind/config");
		std::fs::create_dir_all(&config_dir).expect("create config dir");
		std::fs::write(
			config_dir.join("config.toml"),
			toml::to_string(&config).expect("serialize config"),
		)
		.expect("write config");
	}

	let mut child = octomind_cmd(home.path(), &stub_url)
		.args(["run", "--format", "jsonl"])
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn octomind run");
	child
		.stdin
		.take()
		.expect("stdin")
		.write_all(b"use your tool\n")
		.expect("write prompt");
	let output = child.wait_with_output().expect("octomind exits");
	let stdout = String::from_utf8_lossy(&output.stdout);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert_eq!(
		output.status.code(),
		Some(75),
		"a budget stop exits 75.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
	assert_stdout_is_jsonl(&stdout, &stderr);
	assert!(
		stderr.contains("REQUEST SPENDING THRESHOLD EXCEEDED"),
		"threshold notice must be visible on stderr.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
}

/// `/done` in a jsonl run reports its outcome as a human notice: stderr only.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_run_jsonl_done_notice_stays_off_stdout() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let mut child = octomind_cmd(home.path(), &stub_url)
		.args(["run", "--format", "jsonl"])
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn octomind run");
	child
		.stdin
		.take()
		.expect("stdin")
		.write_all(b"/done\n")
		.expect("write prompt");
	let output = child.wait_with_output().expect("octomind exits");
	let stdout = String::from_utf8_lossy(&output.stdout);
	let stderr = String::from_utf8_lossy(&output.stderr);
	assert!(
		output.status.success(),
		"/done run failed.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
	assert_stdout_is_jsonl(&stdout, &stderr);
	assert!(
		stderr.contains("compress"),
		"/done outcome must be visible on stderr.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
}

/// SIGTERM ends a jsonl daemon with a human notice; it must not land in the
/// event stream. Unix-only: SIGTERM has no Windows equivalent.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_run_jsonl_daemon_sigterm_notice_stays_off_stdout() {
	use std::io::{BufRead, Read};

	let stub_url = spawn_openai_stub_with_response(format!("<n>{MARKER}</n>")).await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let mut child = octomind_cmd(home.path(), &stub_url)
		.args(["run", "--format", "jsonl", "--daemon"])
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn octomind daemon");
	child
		.stdin
		.take()
		.expect("stdin")
		.write_all(b"answer with the marker\n")
		.expect("write prompt");

	// The signal handler is installed before the first turn runs, so once the
	// answer is out the daemon is idle and SIGTERM takes the notice path.
	let (line_tx, line_rx) = std::sync::mpsc::channel::<String>();
	let stdout_pipe = child.stdout.take().expect("stdout");
	let reader = std::thread::spawn(move || {
		for line in std::io::BufReader::new(stdout_pipe).lines() {
			let Ok(line) = line else { break };
			if line_tx.send(line).is_err() {
				break;
			}
		}
	});
	let mut stdout = String::new();
	let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
	loop {
		let remaining = deadline.saturating_duration_since(std::time::Instant::now());
		let line = line_rx
			.recv_timeout(remaining)
			.unwrap_or_else(|err| panic!("daemon never answered ({err}).\nstdout:\n{stdout}"));
		stdout.push_str(&line);
		stdout.push('\n');
		if line.contains(MARKER) {
			break;
		}
	}

	let status = Command::new("kill")
		.args(["-TERM", &child.id().to_string()])
		.status()
		.expect("run kill");
	assert!(status.success(), "kill -TERM failed");
	let exit = child.wait().expect("daemon exits");
	reader.join().expect("stdout reader");
	stdout.extend(line_rx.try_iter().map(|line| line + "\n"));
	let mut stderr = String::new();
	child
		.stderr
		.take()
		.expect("stderr")
		.read_to_string(&mut stderr)
		.expect("read stderr");

	assert_eq!(exit.code(), Some(130), "SIGTERM exits 130.\nstderr:\n{stderr}");
	assert_stdout_is_jsonl(&stdout, &stderr);
	assert!(
		stderr.contains("Termination signal received"),
		"SIGTERM notice must be visible on stderr.\nstdout:\n{stdout}\nstderr:\n{stderr}"
	);
}

/// Remaining config surfaces: markdown setters persist, validate and
/// upgrade run cleanly against the sandbox config.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_config_markdown_validate_upgrade() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let output = octomind_cmd(home.path(), &stub_url)
		.args(["config", "--markdown-enable", "true", "--markdown-theme", "dark"])
		.output()
		.expect("markdown setters run");
	assert!(
		output.status.success(),
		"markdown setters failed: {}",
		String::from_utf8_lossy(&output.stderr)
	);

	let output = octomind_cmd(home.path(), &stub_url)
		.args(["config", "--show"])
		.output()
		.expect("config --show runs");
	assert!(output.status.success());
	assert!(
		String::from_utf8_lossy(&output.stdout).contains("dark"),
		"theme change not visible"
	);

	for flag in ["--validate", "--upgrade"] {
		let output = octomind_cmd(home.path(), &stub_url)
			.args(["config", flag])
			.output()
			.expect("config flag runs");
		assert!(
			output.status.success(),
			"config {flag} failed: {}",
			String::from_utf8_lossy(&output.stderr)
		);
	}
}

/// A workflow whose provider is unreachable: every step attempt fails, the
/// retry loop runs out, and the workflow must exit nonzero with diagnostics
/// — never hang or report success.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_workflow_dead_provider_fails_cleanly() {
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());
	let workflow_path = home.path().join("dead-provider.toml");
	std::fs::write(
		&workflow_path,
		"name = \"dead\"\n\n[[steps]]\nname = \"only\"\nrole = \"assistant\"\nsession = \"fresh\"\nprompt = \"{{input}}\"\n",
	)
	.expect("write workflow");

	// Port 9 (discard) — nothing answers; the provider call fails fast.
	let mut child = octomind_cmd(home.path(), "http://127.0.0.1:9/v1/chat/completions")
		.args(["workflow", workflow_path.to_str().expect("utf8")])
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn()
		.expect("spawn workflow");
	child
		.stdin
		.take()
		.expect("stdin")
		.write_all(b"the task\n")
		.expect("write input");
	let output = child.wait_with_output().expect("workflow exits");
	assert!(
		!output.status.success(),
		"dead-provider workflow must fail.\nstdout:\n{}\nstderr:\n{}",
		String::from_utf8_lossy(&output.stdout),
		String::from_utf8_lossy(&output.stderr)
	);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_completion_generation_and_api_key_setter() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	for shell in ["bash", "zsh"] {
		let output = octomind_cmd(home.path(), &stub_url)
			.args(["completion", shell])
			.output()
			.expect("completion runs");
		assert!(output.status.success(), "completion {shell} failed");
		assert!(!output.stdout.is_empty(), "completion {shell} produced nothing");
	}

	// API key setter writes into the sandbox config only
	let output = octomind_cmd(home.path(), &stub_url)
		.args(["config", "--api-key", "openrouter:test-key-e2e"])
		.output()
		.expect("api-key setter runs");
	assert!(
		output.status.success(),
		"api-key setter failed: {}",
		String::from_utf8_lossy(&output.stderr)
	);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_vars_expand_and_system_prompt_setter() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let output = octomind_cmd(home.path(), &stub_url)
		.args(["vars", "--expand"])
		.output()
		.expect("vars --expand runs");
	assert!(output.status.success());
	assert!(String::from_utf8_lossy(&output.stdout).contains("DATE"));

	// Custom system prompt, then reset to default — both must persist cleanly
	for system in ["my custom sandbox prompt", "default"] {
		let output = octomind_cmd(home.path(), &stub_url)
			.args(["config", "--system", system])
			.output()
			.expect("system setter runs");
		assert!(
			output.status.success(),
			"config --system {system} failed: {}",
			String::from_utf8_lossy(&output.stderr)
		);
	}
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_config_local_api_key_diagnostics() {
	let stub_url = spawn_openai_stub().await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	// 1. Unset LOCAL_API_KEY
	for args in [vec!["config"], vec!["config", "--show"]] {
		let output = octomind_cmd(home.path(), &stub_url)
			.args(&args)
			.env_remove("LOCAL_API_KEY")
			.output()
			.expect("octomind config runs");
		assert!(output.status.success());
		let stdout = String::from_utf8_lossy(&output.stdout);
		assert!(stdout.contains("Local"), "{args:?} missing Local row:\n{stdout}");
		assert!(
			stdout.contains("optional (not set)"),
			"{args:?} missing optional (not set):\n{stdout}"
		);
		assert!(
			!stdout.contains("not set (export LOCAL_API_KEY)"),
			"{args:?} must not suggest exporting optional LOCAL_API_KEY:\n{stdout}"
		);
	}

	// 2. Whitespace-only LOCAL_API_KEY
	for args in [vec!["config"], vec!["config", "--show"]] {
		let output = octomind_cmd(home.path(), &stub_url)
			.args(&args)
			.env("LOCAL_API_KEY", "   \t  ")
			.output()
			.expect("octomind config runs");
		assert!(output.status.success());
		let stdout = String::from_utf8_lossy(&output.stdout);
		assert!(stdout.contains("Local"), "{args:?} missing Local row:\n{stdout}");
		assert!(
			stdout.contains("optional (not set)"),
			"{args:?} whitespace key must be optional:\n{stdout}"
		);
	}

	// 3. Set via system environment variable
	let secret_env = "test-secret-env-key-999";
	for args in [vec!["config"], vec!["config", "--show"]] {
		let output = octomind_cmd(home.path(), &stub_url)
			.args(&args)
			.env("LOCAL_API_KEY", secret_env)
			.output()
			.expect("octomind config runs");
		assert!(output.status.success());
		let stdout = String::from_utf8_lossy(&output.stdout);
		assert!(stdout.contains("Local"), "{args:?} missing Local row:\n{stdout}");
		assert!(
			stdout.contains("set via environment variable"),
			"{args:?} missing env var source:\n{stdout}"
		);
		assert!(!stdout.contains(secret_env), "secret leaked in output:\n{stdout}");
	}

	// 4. Precedence: User-scope .env vs System environment
	// User-scope .env is located at $OCTOMIND_DATA_DIR/config/.env
	let config_dir = home.path().join(".local/share/octomind/config");
	let user_secret = "test-user-env-secret-888";
	std::fs::write(config_dir.join(".env"), format!("LOCAL_API_KEY={user_secret}\n")).expect("write user .env");

	for args in [vec!["config"], vec!["config", "--show"]] {
		let output = octomind_cmd(home.path(), &stub_url)
			.args(&args)
			.env("LOCAL_API_KEY", secret_env)
			.output()
			.expect("octomind config runs");
		assert!(output.status.success());
		let stdout = String::from_utf8_lossy(&output.stdout);
		assert!(stdout.contains("Local"), "{args:?} missing Local row:\n{stdout}");
		assert!(
			stdout.contains("set via environment/.env file"),
			"{args:?} missing user .env source:\n{stdout}"
		);
		assert!(!stdout.contains(secret_env), "system secret leaked:\n{stdout}");
		assert!(!stdout.contains(user_secret), "user secret leaked:\n{stdout}");
	}

	// 5. Precedence: Project-local .env overrides User-scope .env and System env
	// Project-local .env is located at cwd (home.path())
	let project_secret = "test-project-env-secret-777";
	std::fs::write(home.path().join(".env"), format!("LOCAL_API_KEY={project_secret}\n")).expect("write project .env");

	for args in [vec!["config"], vec!["config", "--show"]] {
		let output = octomind_cmd(home.path(), &stub_url)
			.args(&args)
			.env("LOCAL_API_KEY", secret_env)
			.output()
			.expect("octomind config runs");
		assert!(output.status.success());
		let stdout = String::from_utf8_lossy(&output.stdout);
		assert!(stdout.contains("Local"), "{args:?} missing Local row:\n{stdout}");
		assert!(
			stdout.contains("set via environment/.env file"),
			"{args:?} missing project .env source:\n{stdout}"
		);
		assert!(!stdout.contains(secret_env), "system secret leaked:\n{stdout}");
		assert!(!stdout.contains(user_secret), "user secret leaked:\n{stdout}");
		assert!(!stdout.contains(project_secret), "project secret leaked:\n{stdout}");
	}
}
