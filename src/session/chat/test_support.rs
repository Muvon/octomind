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

//! Shared fake-provider test harness: a scripted OpenAI-compatible HTTP stub
//! plus session/config builders wired to octolib's ollama provider via
//! `OLLAMA_API_URL`. Used by every in-crate e2e-style test that drives a
//! real LLM round trip (api executor, conversation compression, …).

use crate::config::Config;
use crate::session::chat::session::ChatSession;
use std::collections::VecDeque;
use std::sync::Mutex as StdMutex;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// `OLLAMA_API_URL` is process-global env — tests touching it must not
/// overlap, across ALL test modules in this binary. An async mutex because
/// the guard is deliberately held across the awaited LLM round trip, and it
/// cannot poison — a failed test must not cascade.
pub(crate) static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Spawn a one-shot-per-connection HTTP stub returning scripted
/// chat-completion bodies in order. Returns the chat-completions URL.
pub(crate) async fn spawn_stub(responses: Vec<serde_json::Value>) -> String {
	spawn_stub_with_status(responses.into_iter().map(|r| (200, r)).collect()).await
}

/// Like [`spawn_stub`] but each scripted entry carries its HTTP status,
/// so provider-level error handling can be exercised.
pub(crate) async fn spawn_stub_with_status(responses: Vec<(u16, serde_json::Value)>) -> String {
	spawn_recording_stub_with_status(responses).await.0
}

pub(crate) type CapturedRequests = std::sync::Arc<StdMutex<Vec<serde_json::Value>>>;

pub(crate) async fn spawn_recording_stub(responses: Vec<serde_json::Value>) -> (String, CapturedRequests) {
	spawn_recording_stub_with_status(responses.into_iter().map(|r| (200, r)).collect()).await
}

async fn spawn_recording_stub_with_status(responses: Vec<(u16, serde_json::Value)>) -> (String, CapturedRequests) {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind stub listener");
	let addr = listener.local_addr().expect("stub addr");
	let queue = std::sync::Arc::new(StdMutex::new(VecDeque::from(responses)));
	let captured = std::sync::Arc::new(StdMutex::new(Vec::new()));
	let requests = captured.clone();

	tokio::spawn(async move {
		while let Ok((mut sock, _)) = listener.accept().await {
			let queue = queue.clone();
			let requests = requests.clone();
			tokio::spawn(async move {
				// Read headers + Content-Length body of the POST request.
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

				requests
					.lock()
					.expect("captured requests")
					.push(serde_json::from_slice(&buf[header_end..header_end + content_length]).expect("request JSON"));

				let (status, body) = queue.lock().expect("stub queue").pop_front().unwrap_or_else(|| {
					(
						200,
						serde_json::json!({
							"choices": [{
								"message": {"role": "assistant", "content": "SCRIPT EXHAUSTED"},
								"finish_reason": "stop"
							}],
							"usage": {"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2}
						}),
					)
				});
				let body = body.to_string();
				let reason = if status == 200 { "OK" } else { "Error" };
				let response = format!(
					"HTTP/1.1 {status} {reason}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
					body.len(),
					body
				);
				let _ = sock.write_all(response.as_bytes()).await;
				let _ = sock.shutdown().await;
			});
		}
	});

	(format!("http://{}/v1/chat/completions", addr), captured)
}

pub(crate) fn final_response(text: &str) -> serde_json::Value {
	serde_json::json!({
		"choices": [{
			"message": {"role": "assistant", "content": text},
			"finish_reason": "stop"
		}],
		"usage": {"prompt_tokens": 20, "completion_tokens": 10, "total_tokens": 30, "cost": 0.001}
	})
}

pub(crate) fn tool_calls_response(calls: &[(&str, &str, serde_json::Value)]) -> serde_json::Value {
	let tool_calls: Vec<serde_json::Value> = calls
		.iter()
		.map(|(id, name, arguments)| {
			serde_json::json!({
				"id": id,
				"type": "function",
				"function": {"name": name, "arguments": arguments.to_string()}
			})
		})
		.collect();
	serde_json::json!({
		"choices": [{
			"message": {"role": "assistant", "content": "", "tool_calls": tool_calls},
			"finish_reason": "tool_calls"
		}],
		"usage": {"prompt_tokens": 25, "completion_tokens": 15, "total_tokens": 40, "cost": 0.002}
	})
}

pub(crate) fn tool_call_response(tool_name: &str, arguments: serde_json::Value) -> serde_json::Value {
	tool_calls_response(&[("call_1", tool_name, arguments)])
}

/// Merged config wired for the fake provider: real template + assistant role.
pub(crate) fn fake_provider_config() -> Config {
	let mut config: Config =
		toml::from_str(&crate::config::template_with_assistant_role::template_with_assistant_role())
			.expect("parse default config template");
	config.build_role_map();
	config.model = "ollama:fake-model".to_string();
	// Scripted queues describe exact call sequences. Tests that exercise retry
	// behavior opt back in explicitly instead of consuming an unrelated entry.
	config.max_retries = 0;
	let mut merged = config.get_merged_config_for_role("assistant");
	merged.model = "ollama:fake-model".to_string();
	merged
}

/// Both transports run the same two turns against role-specific shell scripts.
#[cfg(unix)]
pub(crate) async fn role_guardrails(config: &mut Config) -> (tempfile::TempDir, CapturedRequests) {
	let mut reviewer = config.role_map["assistant"].clone();
	reviewer.name = "reviewer".into();
	config.roles.push(reviewer);
	config.build_role_map();

	let dir = tempfile::tempdir().expect("workdir");
	let agents = dir.path().join(".agents");
	std::fs::create_dir(&agents).expect("agents dir");
	let mut rules = String::new();
	for role in ["assistant", "reviewer"] {
		rules.push_str(&format!(
			r#"
[[pipe]]
name = "prefix-{role}"
roles = ["{role}"]
command = ".agents/{role}-pipe.sh"

[[validator]]
name = "log-{role}"
roles = ["{role}"]
script = ".agents/{role}-validator.sh"
"#
		));
		std::fs::write(
			agents.join(format!("{role}-pipe.sh")),
			format!("#!/bin/sh\nprintf '[{role}] '\ncat\n"),
		)
		.expect("pipe");
		std::fs::write(
			agents.join(format!("{role}-validator.sh")),
			format!("#!/bin/sh\necho {role} >> validators.log\n"),
		)
		.expect("validator");
	}
	std::fs::write(agents.join("guardrails.toml"), rules).expect("guardrails");
	let (url, requests) = spawn_recording_stub(vec![final_response("first"), final_response("second")]).await;
	std::env::set_var("OLLAMA_API_URL", url);
	(dir, requests)
}

#[cfg(unix)]
pub(crate) fn assert_role_guardrails(dir: &std::path::Path, requests: CapturedRequests) {
	let requests = requests.lock().expect("requests");
	let inputs: Vec<_> = requests
		.iter()
		.map(|request| {
			let messages = request["messages"].as_array().expect("messages");
			&messages.last().expect("last message")["content"]
		})
		.collect();
	let validators = std::fs::read_to_string(dir.join("validators.log")).expect("validator log");
	assert_eq!(
		inputs,
		["[assistant] before", "[reviewer] after"],
		"validators: {validators}"
	);
	assert_eq!(validators, "assistant\nreviewer\n");
}

pub(crate) fn fake_session(user_input: &str) -> ChatSession {
	let mut session = ChatSession::for_tests(Vec::new());
	session.model = "ollama:fake-model".to_string();
	session.session.info.model = "ollama:fake-model".to_string();
	session.add_user_message(user_input).expect("add user message");
	session
}

/// Snapshot environment variables and restore them on drop, so a failed assert
/// cannot leak a sandboxed data dir or API URL into the next test.
pub(crate) struct EnvGuard(Vec<(&'static str, Option<std::ffi::OsString>)>);

impl EnvGuard {
	pub(crate) fn new(keys: &[&'static str]) -> Self {
		Self(keys.iter().map(|k| (*k, std::env::var_os(k))).collect())
	}
}

impl Drop for EnvGuard {
	fn drop(&mut self) {
		for (key, saved) in &self.0 {
			match saved {
				Some(v) => std::env::set_var(key, v),
				None => std::env::remove_var(key),
			}
		}
	}
}

/// Replace fd 0 with `/dev/null` for the duration of a test so a blocking
/// stdin read returns EOF immediately and deterministically, whatever stdin
/// the test harness inherited. fd 0 is process-global: the test using it must
/// be `serial_test::serial`.
#[cfg(unix)]
pub(crate) struct StdinNullGuard {
	saved_fd: i32,
}

#[cfg(unix)]
impl StdinNullGuard {
	pub(crate) fn new() -> Self {
		use std::os::unix::io::AsRawFd;
		// SAFETY: `dup` only reads the open descriptor table and returns a fresh
		// copy of fd 0, which this guard owns and closes when it drops.
		let saved_fd = unsafe { libc::dup(0) };
		assert!(saved_fd >= 0, "failed to dup stdin for the guard");
		let devnull = std::fs::File::open("/dev/null").expect("open /dev/null");
		// SAFETY: both descriptors are open: `/dev/null` is held by `devnull`
		// and fd 0 is the process's own standard input, which this guard replaces.
		unsafe {
			assert!(libc::dup2(devnull.as_raw_fd(), 0) == 0, "failed to redirect stdin");
		}
		Self { saved_fd }
	}
}

#[cfg(unix)]
impl Drop for StdinNullGuard {
	fn drop(&mut self) {
		// SAFETY: `saved_fd` is the copy of the original standard input that
		// `new` created and nothing else closes; it is closed here exactly once.
		unsafe {
			assert!(libc::dup2(self.saved_fd, 0) == 0, "failed to restore stdin");
			libc::close(self.saved_fd);
		}
	}
}

// Gated to unix: the display probes this helper serves are verified on unix only.
/// The environment variable that marks a probe child. [`probe_stdout`] sets it
/// to the path of the one test it started; see [`is_probe_child`].
#[cfg(unix)]
pub(crate) const PROBE_ENV: &str = "OCTOMIND_TEST_PROBE_CHILD";

/// The line a probe child prints before its own output. libtest writes its own
/// text around what a test prints (`test <name> ... ` on the first line, the
/// status on the last), so these markers tell the test's lines from libtest's.
#[cfg(unix)]
pub(crate) const PROBE_BEGIN: &str = "@@begin@@";

/// The line a probe child prints after its own output; see [`PROBE_BEGIN`].
#[cfg(unix)]
pub(crate) const PROBE_END: &str = "@@end@@";

/// The module every probe test lives under; the helper completes it with the
/// path a caller passes.
#[cfg(unix)]
const PROBE_MODULE: &str = "session::chat";

/// The environment variable a probe child reads to pick which case to print.
#[cfg(unix)]
pub(crate) const PROBE_MODE_ENV: &str = "OCTOMIND_TEST_PROBE_MODE";

/// How long a probe child may take. A child prints a few lines and exits,
/// which takes milliseconds; the bound only has to cover a loaded machine
/// starting the test binary, and past it the child is hung, not slow.
#[cfg(unix)]
const PROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// How often the probe child is asked whether it has exited.
#[cfg(unix)]
const PROBE_POLL: std::time::Duration = std::time::Duration::from_millis(10);

/// Read what a probe child wrote to one of its output files.
#[cfg(unix)]
fn read_probe_file(file: &tempfile::NamedTempFile) -> String {
	std::fs::read_to_string(file.path()).expect("read the probe child output")
}

/// Whether this process is the probe child [`probe_stdout`] started for
/// `test_name`. A probe test opens with
/// `if is_probe_child("…") { print between the markers; return; }`.
///
/// The marker is compared with the test's own path, never only looked for. The
/// child branch returns before one assertion runs, so a test process that merely
/// inherited the variable would take that branch and pass with nothing checked;
/// such a process fails here instead.
#[cfg(unix)]
pub(crate) fn is_probe_child(test_name: &str) -> bool {
	let test_path = format!("{PROBE_MODULE}::{test_name}");
	match std::env::var(PROBE_ENV) {
		Ok(path) if path == test_path => true,
		Ok(other) => panic!("{PROBE_ENV} is set to {other:?} in a test process: unset it, it only marks a probe child"),
		Err(_) => false,
	}
}

/// Run the `test_name` test of this binary again in a child process and return
/// what that test printed between [`PROBE_BEGIN`] and [`PROBE_END`]. `test_name`
/// is the test's path below [`PROBE_MODULE`], because `--exact` matches the full
/// name and nothing less; `mode` reaches the child in [`PROBE_MODE_ENV`].
///
/// libtest captures `print!` on the test thread and on every thread it
/// spawns, so a test can only read what a display function printed by running
/// it in a process of its own started with `--nocapture`. libtest writes its
/// own text around that output, and its progress line ends without a newline,
/// so the test's first printed line used to come glued to `test <name> ... `
/// and no whole line could be compared; the markers say where the test's own
/// output starts and ends.
///
/// The child's output goes to files, never to a pipe: a pipe nobody drains
/// while the parent polls deadlocks as soon as the child fills it. A child
/// still running after [`PROBE_TIMEOUT`] is killed, and the failure carries
/// its stderr so a hung probe can be read instead of guessed at.
#[cfg(unix)]
pub(crate) fn probe_stdout(test_name: &str, mode: Option<&str>) -> String {
	use std::process::{Command, Stdio};

	let test_path = format!("{PROBE_MODULE}::{test_name}");
	let stdout_file = tempfile::NamedTempFile::new().expect("stdout file");
	let stderr_file = tempfile::NamedTempFile::new().expect("stderr file");
	let mut command = Command::new(std::env::current_exe().expect("test binary path"));
	command
		.args(["--exact", test_path.as_str(), "--nocapture", "--test-threads", "1"])
		.env(PROBE_ENV, test_path.as_str())
		// Colors wrap the rail and the key in escapes, so a whole row could
		// not be compared as text.
		.env("NO_COLOR", "1")
		.env("CLICOLOR_FORCE", "0")
		.stdout(Stdio::from(stdout_file.reopen().expect("reopen stdout")))
		.stderr(Stdio::from(stderr_file.reopen().expect("reopen stderr")));
	// The child sees only the mode this call asks for, never the caller's own.
	command.env_remove(PROBE_MODE_ENV);
	if let Some(mode) = mode {
		command.env(PROBE_MODE_ENV, mode);
	}

	let mut child = command.spawn().expect("spawn the probe child");
	let deadline = std::time::Instant::now() + PROBE_TIMEOUT;
	let status = loop {
		match child.try_wait().expect("poll the probe child") {
			Some(status) => break status,
			None if std::time::Instant::now() >= deadline => {
				child.kill().expect("kill the probe child that hung");
				child.wait().expect("reap the probe child that hung");
				panic!(
					"probe child {test_path} did not finish within {PROBE_TIMEOUT:?}: {}",
					read_probe_file(&stderr_file)
				);
			}
			// Polling, not `wait()`: the parent must stay free to kill the
			// child once the deadline passes.
			None => std::thread::sleep(PROBE_POLL),
		}
	};
	let stderr = read_probe_file(&stderr_file);
	let stdout = read_probe_file(&stdout_file);
	assert!(status.success(), "probe child {test_path} failed: {stderr}\n{stdout}");
	// Only the test prints the begin marker, so finding it proves the test ran:
	// libtest exits 0 when `--exact` matches nothing, and a renamed test or a
	// wrong path would hand back an empty run that every negative assertion
	// passes on. The marker is glued to libtest's progress line, so the split
	// takes the newline with it and leaves the test's first line whole.
	let Some((_, rest)) = stdout.split_once(&format!("{PROBE_BEGIN}\n")) else {
		panic!("probe child {test_path} printed no begin marker: {stdout}");
	};
	let Some((printed, _)) = rest.split_once(PROBE_END) else {
		panic!("probe child {test_path} printed no end marker: {stdout}");
	};
	printed.to_string()
}
