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

//! ACP end-to-end: spawn `octomind acp` with a sandboxed HOME and speak the
//! real newline-delimited JSON-RPC protocol over its stdio — initialize,
//! session/new, session/prompt — against the fake ollama provider. This is
//! exactly how Zed and other ACP clients drive octomind.

#[path = "fixtures/template_with_assistant_role.rs"]
mod template_with_assistant_role;

use std::process::Stdio;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

const MARKER: &str = "ACP-E2E-MARKER";

type CapturedRequests = std::sync::Arc<std::sync::Mutex<Vec<serde_json::Value>>>;

/// A scripted assistant message, optionally tagged with text from the request
/// it answers.
type ScriptedReply = (Option<&'static str>, serde_json::Value);

/// Serves the scripted assistant messages, one per provider call, or the
/// default marker answer to every call when no script is given. A tagged
/// message answers the request whose body contains its tag; untagged messages
/// answer the remaining requests in arrival order. Tag every call that runs
/// concurrently with the main turn, because its arrival order is not fixed.
async fn spawn_openai_stub(script: Option<Vec<ScriptedReply>>) -> (String, CapturedRequests) {
	let script = std::sync::Arc::new(std::sync::Mutex::new(script.map(std::collections::VecDeque::from)));
	let requests = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
	let captured = requests.clone();
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind stub");
	let addr = listener.local_addr().expect("addr");

	tokio::spawn(async move {
		while let Ok((mut sock, _)) = listener.accept().await {
			let script = std::sync::Arc::clone(&script);
			let requests = requests.clone();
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
				let request: serde_json::Value =
					serde_json::from_slice(&buf[header_end..header_end + content_length]).expect("request JSON");
				let request_text = request.to_string();
				requests.lock().expect("captured requests").push(request);
				let message = match script.lock().expect("script lock").as_mut() {
					Some(replies) => {
						let index = replies
							.iter()
							.position(|(tag, _)| tag.is_some_and(|tag| request_text.contains(tag)))
							.or_else(|| replies.iter().position(|(tag, _)| tag.is_none()))
							.unwrap_or_else(|| panic!("unexpected provider call: {request_text}"));
						replies.remove(index).expect("scripted reply").1
					}
					None => text_message(&format!("{MARKER}: acp answer")),
				};
				let finish_reason = if message.get("tool_calls").is_some() {
					"tool_calls"
				} else {
					"stop"
				};
				let body = serde_json::json!({
					"choices": [{"message": message, "finish_reason": finish_reason}],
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

	(format!("http://{}/v1/chat/completions", addr), captured)
}

fn text_message(content: &str) -> serde_json::Value {
	serde_json::json!({"role": "assistant", "content": content})
}

fn tool_call_message(id: &str, name: &str, arguments: serde_json::Value) -> serde_json::Value {
	serde_json::json!({
		"role": "assistant",
		"content": "",
		"tool_calls": [{
			"id": id,
			"type": "function",
			"function": {"name": name, "arguments": arguments.to_string()}
		}]
	})
}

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

struct AcpClient {
	child: tokio::process::Child,
	stdin: tokio::process::ChildStdin,
	reader: BufReader<tokio::process::ChildStdout>,
	next_id: u64,
	/// Rolling tail of the agent's stderr, drained by a background task.
	/// Surfacing this buffer in the panic turns an undebuggable timeout into
	/// log lines pointing at the stall.
	stderr_tail: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
}

impl AcpClient {
	fn stderr_dump(&self) -> String {
		self.stderr_tail
			.lock()
			.map(|t| String::from_utf8_lossy(&t).to_string())
			.unwrap_or_default()
	}
	async fn spawn(home: &std::path::Path, stub_url: &str) -> Self {
		Self::spawn_with_args(home, stub_url, &[]).await
	}

	async fn spawn_with_args(home: &std::path::Path, stub_url: &str, args: &[&str]) -> Self {
		let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_octomind"))
			.env("HOME", home)
			.env("OCTOMIND_DATA_DIR", home.join(".local/share/octomind"))
			.env("OLLAMA_API_URL", stub_url)
			.env("DO_NOT_TRACK", "1")
			.env_remove("RUST_LOG")
			.current_dir(home)
			.arg("acp")
			.args(args)
			.stdin(Stdio::piped())
			.stdout(Stdio::piped())
			.stderr(Stdio::piped())
			.kill_on_drop(true)
			.spawn()
			.expect("spawn octomind acp");
		let stdin = child.stdin.take().expect("stdin");
		let reader = BufReader::new(child.stdout.take().expect("stdout"));
		let stderr = child.stderr.take().expect("stderr");
		let stderr_tail: std::sync::Arc<std::sync::Mutex<Vec<u8>>> =
			std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
		{
			let tail = std::sync::Arc::clone(&stderr_tail);
			tokio::spawn(async move {
				use tokio::io::AsyncReadExt;
				let mut stderr = stderr;
				let mut buf = [0u8; 4096];
				loop {
					match stderr.read(&mut buf).await {
						Ok(0) | Err(_) => break,
						Ok(n) => {
							if let Ok(mut t) = tail.lock() {
								t.extend_from_slice(&buf[..n]);
								let excess = t.len().saturating_sub(64 * 1024);
								if excess > 0 {
									t.drain(..excess);
								}
							}
						}
					}
				}
			});
		}
		Self {
			child,
			stdin,
			reader,
			next_id: 0,
			stderr_tail,
		}
	}

	/// Send a request and collect (response, notifications-seen-before-it).
	async fn request(
		&mut self,
		method: &str,
		params: serde_json::Value,
	) -> (serde_json::Value, Vec<serde_json::Value>) {
		let id = self.next_id;
		self.next_id += 1;
		let line = serde_json::json!({
			"jsonrpc": "2.0",
			"id": id,
			"method": method,
			"params": params
		})
		.to_string();
		self.stdin
			.write_all(format!("{line}\n").as_bytes())
			.await
			.expect("write request");
		self.stdin.flush().await.expect("flush");

		let mut notifications = Vec::new();
		loop {
			let mut buf = String::new();
			let read = tokio::time::timeout(Duration::from_secs(60), self.reader.read_line(&mut buf))
				.await
				.unwrap_or_else(|_| {
					panic!(
						"timeout waiting for response to {method}; agent stderr tail:\n{}",
						self.stderr_dump()
					)
				})
				.expect("read line");
			assert!(
				read > 0,
				"agent closed stdout while awaiting {method}; agent stderr tail:\n{}",
				self.stderr_dump()
			);
			let trimmed = buf.trim();
			if trimmed.is_empty() {
				continue;
			}
			let msg: serde_json::Value =
				serde_json::from_str(trimmed).unwrap_or_else(|e| panic!("bad json {trimmed}: {e}"));
			assert_eq!(msg["jsonrpc"], "2.0", "{msg}");
			if msg.get("id").and_then(|v| v.as_u64()) == Some(id) {
				assert!(msg.get("error").is_none(), "{method} returned error: {msg}");
				return (msg["result"].clone(), notifications);
			}
			// Everything else is a notification (session/update etc.)
			notifications.push(msg);
		}
	}

	/// The text of every chunk of `kind` the agent sends on its own, up to the
	/// first one that contains `text`.
	async fn chunks_until(&mut self, kind: &str, text: &str) -> Vec<String> {
		let mut chunks = Vec::new();
		tokio::time::timeout(Duration::from_secs(60), async {
			while !chunks.last().is_some_and(|chunk: &String| chunk.contains(text)) {
				let mut line = String::new();
				let read = self.reader.read_line(&mut line).await.expect("read line");
				assert!(read > 0, "agent closed stdout before {kind} with {text}");
				let message: serde_json::Value = serde_json::from_str(&line).expect("notification JSON");
				chunks.extend(chunk_text(&message, kind));
			}
		})
		.await
		.unwrap_or_else(|_| panic!("no {kind} with {text}; agent stderr tail:\n{}", self.stderr_dump()));
		chunks
	}
}

/// The text of a `session/update` message of the given kind.
fn chunk_text(message: &serde_json::Value, kind: &str) -> Option<String> {
	let update = &message["params"]["update"];
	(update["sessionUpdate"] == kind).then(|| update["content"]["text"].as_str().unwrap_or_default().to_string())
}

/// What the client sees when a turn is not a plain prompt: the `/done` status
/// ahead of the answer to its instructions, and the injected message ahead of the
/// answer of a turn the agent starts on its own.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_acp_done_status_and_injected_message_reach_the_client() {
	use serde_json::json;

	let (stub_url, _) = spawn_openai_stub(None).await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());
	let mut client = AcpClient::spawn(home.path(), &stub_url).await;
	client
		.request("initialize", json!({"protocolVersion": 1, "clientCapabilities": {}}))
		.await;
	let (session, _) = client
		.request("session/new", json!({"cwd": home.path(), "mcpServers": []}))
		.await;
	let prompt = |text: &str| json!({"sessionId": session["sessionId"], "prompt": [{"type": "text", "text": text}]});

	for (input, answered) in [("/done", false), ("/done continue with this", true)] {
		let (result, updates) = client.request("session/prompt", prompt(input)).await;
		assert_eq!(result["stopReason"], "end_turn", "{input}");
		let chunks: Vec<String> = updates
			.iter()
			.filter_map(|update| chunk_text(update, "agent_message_chunk"))
			.collect();
		assert_eq!(
			chunks.first().map(String::as_str),
			Some("ℹ️ Nothing to compress."),
			"{input}"
		);
		assert_eq!(chunks[1..].concat().contains(MARKER), answered, "{input}: {chunks:?}");
	}

	let schedule = prompt("/schedule add when=\"in 1s\" message=\"inbox ping\"");
	client.request("session/prompt", schedule).await;
	let injected = client.chunks_until("user_message_chunk", "inbox ping").await;
	assert!(
		injected
			.last()
			.is_some_and(|chunk| chunk.starts_with("[schedule ") && chunk.ends_with("] inbox ping")),
		"{injected:?}"
	);
	client.chunks_until("agent_message_chunk", MARKER).await;
}

#[tokio::test]
async fn test_acp_role_switch_keeps_stdout_json_rpc() {
	use serde_json::json;

	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());
	let mut client = AcpClient::spawn_with_args(home.path(), "", &["task_refiner"]).await;
	client
		.request("initialize", json!({"protocolVersion": 1, "clientCapabilities": {}}))
		.await;

	for method in ["session/prompt", "_octomind/command"] {
		let (session, _) = client
			.request("session/new", json!({"cwd": home.path(), "mcpServers": []}))
			.await;
		let id = &session["sessionId"];
		if method == "session/prompt" {
			let prompt = json!([{"type": "text", "text": "/role task_researcher"}]);
			let (result, _) = client.request(method, json!({"sessionId": id, "prompt": prompt})).await;
			assert_eq!(result["stopReason"], "end_turn");
		} else {
			let params = json!({"session_id": id, "command": "/role", "args": ["task_researcher"]});
			let (result, _) = client.request(method, params).await;
			assert_eq!(result["output"]["changed"], true, "{result}");
		}

		let (role, _) = client
			.request("_octomind/command", json!({"session_id": id, "command": "/role"}))
			.await;
		assert_eq!(role["output"]["current_role"], "task_researcher", "{method}: {role}");
	}
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_acp_text_resource_reaches_the_provider_prompt() {
	let (stub_url, captured) = spawn_openai_stub(None).await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());
	let mut client = AcpClient::spawn(home.path(), &stub_url).await;
	client
		.request(
			"initialize",
			serde_json::json!({"protocolVersion": 1, "clientCapabilities": {}}),
		)
		.await;
	let (session, _) = client
		.request("session/new", serde_json::json!({"cwd": home.path(), "mcpServers": []}))
		.await;
	let uri = "file:///src/mentioned.rs";
	let resource_text = "fn mentioned_file_is_visible() {}";
	let (response, _) = client
		.request(
			"session/prompt",
			serde_json::json!({
				"sessionId": session["sessionId"],
				"prompt": [{"type": "resource", "resource": {"uri": uri, "text": resource_text}}]
			}),
		)
		.await;
	assert_eq!(response["stopReason"], "end_turn");
	{
		let requests = captured.lock().expect("captured provider requests");
		assert!(!requests.is_empty(), "a resource-only prompt must reach the provider");
		// The prompt is the request's last user message: notes such as the
		// current time come before it.
		let user = requests[0]["messages"]
			.as_array()
			.expect("messages")
			.iter()
			.rev()
			.find(|message| message["role"] == "user")
			.expect("user prompt");
		let content = user["content"].as_str().expect("text prompt");
		assert!(
			content.contains(&format!("Resource: {uri}\n```\n{resource_text}\n```")),
			"prompt: {content}"
		);
	}
	let AcpClient { mut child, stdin, .. } = client;
	drop(stdin);
	match tokio::time::timeout(Duration::from_secs(30), child.wait()).await {
		Ok(status) => assert!(status.expect("wait").success()),
		Err(_) => {
			let _ = child.kill().await;
			panic!("acp agent did not exit after stdin EOF");
		}
	}
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_acp_initialize_new_session_prompt() {
	let (stub_url, _) = spawn_openai_stub(None).await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let mut client = AcpClient::spawn(home.path(), &stub_url).await;

	// initialize
	let (init, _) = client
		.request(
			"initialize",
			serde_json::json!({
				"protocolVersion": 1,
				"clientCapabilities": {}
			}),
		)
		.await;
	assert!(init.get("protocolVersion").is_some(), "initialize result: {init}");
	assert!(init.get("agentCapabilities").is_some(), "initialize result: {init}");

	// session/new
	let cwd = home.path().to_string_lossy().to_string();
	let (new_session, _) = client
		.request("session/new", serde_json::json!({"cwd": cwd, "mcpServers": []}))
		.await;
	let session_id = new_session["sessionId"]
		.as_str()
		.unwrap_or_else(|| panic!("no sessionId in {new_session}"))
		.to_string();

	// session/prompt → the turn runs against the stub provider
	let (prompt_result, notifications) = client
		.request(
			"session/prompt",
			serde_json::json!({
				"sessionId": session_id,
				"prompt": [{"type": "text", "text": "answer with the marker"}]
			}),
		)
		.await;
	assert_eq!(
		prompt_result["stopReason"].as_str(),
		Some("end_turn"),
		"prompt result: {prompt_result}"
	);
	// The assistant chunk with the stub's marker arrived as a session/update
	let updates_text = serde_json::to_string(&notifications).expect("serialize updates");
	assert!(
		updates_text.contains(MARKER),
		"no update carried the marker: {updates_text}"
	);

	// Slash commands ride the same prompt channel per the ACP spec — /help
	// must be handled as a command, not forwarded to the model.
	let (help_result, _) = client
		.request(
			"session/prompt",
			serde_json::json!({
				"sessionId": session_id,
				"prompt": [{"type": "text", "text": "/help"}]
			}),
		)
		.await;
	assert!(
		help_result.get("stopReason").is_some(),
		"/help prompt result: {help_result}"
	);

	// ACP extension commands share the live session but return structured
	// responses, making broad command coverage deterministic without terminal
	// rendering or model calls.
	for (command, args) in [
		("/info", serde_json::json!([])),
		("/context", serde_json::json!(["all"])),
		("/status", serde_json::json!([])),
		("/plan", serde_json::json!([])),
		("/mcp", serde_json::json!(["list"])),
		("/effort", serde_json::json!(["low"])),
		("/report", serde_json::json!([])),
	] {
		let (response, _) = client
			.request(
				"_octomind/command",
				serde_json::json!({
					"session_id": session_id,
					"command": command,
					"args": args,
				}),
			)
			.await;
		assert_eq!(response["success"], true, "{command}: {response}");
	}

	// Multi-turn: a second real prompt on the same session still round-trips
	let (second_result, second_updates) = client
		.request(
			"session/prompt",
			serde_json::json!({
				"sessionId": session_id,
				"prompt": [{"type": "text", "text": "and once more"}]
			}),
		)
		.await;
	assert_eq!(second_result["stopReason"].as_str(), Some("end_turn"));
	let updates_text = serde_json::to_string(&second_updates).expect("serialize updates");
	assert!(updates_text.contains(MARKER), "second turn missing marker");

	// Schedule an immediate inbox message: the agent's idle monitor picks it
	// up and runs an autonomous inbox turn against the stub. No assertion —
	// the session staying functional below is the observable contract; the
	// wait just gives the fire-and-inject path time to run.
	let (sched_result, _) = client
		.request(
			"session/prompt",
			serde_json::json!({
				"sessionId": session_id,
				"prompt": [{"type": "text", "text": "/schedule add when=\"now\" message=\"inbox ping\""}]
			}),
		)
		.await;
	assert!(sched_result.get("stopReason").is_some());
	tokio::time::sleep(Duration::from_secs(5)).await;

	// A second agent process loads the persisted session (session/load
	// replays history as session/update notifications) and continues it.
	let mut client2 = AcpClient::spawn(home.path(), &stub_url).await;
	let (_, _) = client2
		.request(
			"initialize",
			serde_json::json!({"protocolVersion": 1, "clientCapabilities": {}}),
		)
		.await;
	// This agent does not replay history on load — the contract is that the
	// load succeeds (request() already rejects error responses) and the
	// session is continuable.
	let (_, _) = client2
		.request(
			"session/load",
			serde_json::json!({"sessionId": session_id, "cwd": cwd, "mcpServers": []}),
		)
		.await;
	let (effort, _) = client2
		.request(
			"_octomind/command",
			serde_json::json!({"session_id": session_id, "command": "/effort", "args": []}),
		)
		.await;
	assert_eq!(effort["output"]["new_effort"], "low", "{effort}");
	let (loaded_result, _) = client2
		.request(
			"session/prompt",
			serde_json::json!({
				"sessionId": session_id,
				"prompt": [{"type": "text", "text": "continue after load"}]
			}),
		)
		.await;
	assert_eq!(loaded_result["stopReason"].as_str(), Some("end_turn"));

	let AcpClient { mut child, stdin, .. } = client2;
	drop(stdin);
	match tokio::time::timeout(Duration::from_secs(30), child.wait()).await {
		Ok(status) => {
			let status = status.expect("wait on acp child 2");
			assert!(status.success(), "second acp agent exited with {status}");
		}
		Err(_) => {
			let _ = child.kill().await;
			panic!("second acp agent did not exit after stdin EOF");
		}
	}

	// Graceful shutdown: closing stdin fires the agent's EOF disconnect and
	// the process must exit cleanly on its own (this is also what lets the
	// instrumented child flush its coverage profile — kill() would drop it).
	let AcpClient { mut child, stdin, .. } = client;
	drop(stdin);
	match tokio::time::timeout(Duration::from_secs(30), child.wait()).await {
		Ok(status) => {
			let status = status.expect("wait on acp child");
			assert!(status.success(), "acp agent exited with {status}");
		}
		Err(_) => {
			let _ = child.kill().await;
			panic!("acp agent did not exit after stdin EOF");
		}
	}
}

// Unix-only: reload diagnostics go to the ACP log; adoption appears in the session stream.
#[cfg(unix)]
#[tokio::test]
async fn sighup_reloads_the_model_for_an_existing_acp_session() {
	use serde_json::json;
	let (stub_url, captured) = spawn_openai_stub(None).await;
	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());
	let mut client = AcpClient::spawn(home.path(), &stub_url).await;
	client
		.request("initialize", json!({"protocolVersion": 1, "clientCapabilities": {}}))
		.await;
	let (session, _) = client
		.request("session/new", json!({"cwd": home.path(), "mcpServers": []}))
		.await;
	let prompt = |text| json!({"sessionId": session["sessionId"], "prompt": [{"type": "text", "text": text}]});
	client.request("session/prompt", prompt("before reload")).await;

	let data = home.path().join(".local/share/octomind");
	let fragment = data.join("config/reload.toml");
	let log = data.join("logs/acp-debug.log");
	for (settings, message) in [
		(
			"max_session_tokens_threshold = 1\n",
			"SIGHUP: configuration reload rejected; restart required (max_session_tokens_threshold)",
		),
		(
			"[model]\nname = \"ollama:fake-reloaded\"\n",
			"SIGHUP: configuration reloaded",
		),
	] {
		std::fs::write(&fragment, settings).expect("write config fragment");
		assert!(tokio::process::Command::new("kill")
			.args(["-HUP", &client.child.id().expect("ACP PID").to_string()])
			.status()
			.await
			.expect("signal ACP process")
			.success());
		tokio::time::timeout(Duration::from_secs(10), async {
			while !std::fs::read_to_string(&log).expect("read ACP log").contains(message) {
				tokio::time::sleep(Duration::from_millis(20)).await;
			}
		})
		.await
		.unwrap_or_else(|_| panic!("ACP log missing {message}: {:?}", std::fs::read_to_string(&log)));
		let stderr = client.stderr_dump();
		assert!(!stderr.contains(message), "unexpected ACP stderr: {stderr}");
	}
	let (_, updates) = client.request("session/prompt", prompt("after reload")).await;
	assert!(
		updates.iter().any(|notification| {
			let params = &notification["params"];
			let update = &params["update"];
			params["sessionId"] == session["sessionId"]
				&& update["sessionUpdate"] == "agent_thought_chunk"
				&& update["content"]["text"] == "config reloaded; model: ollama:fake-reloaded\n"
		}),
		"missing session-scoped reload notice: {updates:?}"
	);

	let requests = captured.lock().expect("captured requests");
	assert_eq!(requests.first().expect("first request")["model"], "fake-model");
	assert_eq!(requests.last().expect("last request")["model"], "fake-reloaded");
}

/// A prompt that triggers a tool round: the ToolCall / ToolCallUpdate
/// translation paths only run when the model actually calls a tool.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_acp_tool_round_updates() {
	let (stub_url, _) = spawn_openai_stub(Some(vec![
		(
			None,
			tool_call_message("call_acp", "schedule", serde_json::json!({"action": "list"})),
		),
		(None, text_message(&format!("{MARKER}: tool round done"))),
	]))
	.await;

	let home = tempfile::tempdir().expect("temp home");
	write_sandbox_config(home.path());

	let mut client = AcpClient::spawn(home.path(), &stub_url).await;
	let (_, _) = client
		.request(
			"initialize",
			serde_json::json!({"protocolVersion": 1, "clientCapabilities": {}}),
		)
		.await;
	let cwd = home.path().to_string_lossy().to_string();
	let (new_session, _) = client
		.request("session/new", serde_json::json!({"cwd": cwd, "mcpServers": []}))
		.await;
	let session_id = new_session["sessionId"].as_str().expect("id").to_string();

	let (result, notifications) = client
		.request(
			"session/prompt",
			serde_json::json!({
				"sessionId": session_id,
				"prompt": [{"type": "text", "text": "list my schedules with your tool"}]
			}),
		)
		.await;
	assert_eq!(result["stopReason"].as_str(), Some("end_turn"));
	let updates = serde_json::to_string(&notifications).expect("serialize");
	assert!(
		updates.contains("tool_call") || updates.contains("toolCall"),
		"no tool-call updates streamed: {updates}"
	);
	assert!(updates.contains(MARKER), "final answer missing: {updates}");

	let AcpClient { mut child, stdin, .. } = client;
	drop(stdin);
	match tokio::time::timeout(Duration::from_secs(30), child.wait()).await {
		Ok(status) => assert!(status.expect("wait").success()),
		Err(_) => {
			let _ = child.kill().await;
			panic!("acp agent did not exit after stdin EOF");
		}
	}
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tap_child_searches_the_parent_through_the_real_acp_launch() {
	use serde_json::json;

	const EARLIER: &str = "Only src/delegated.rs is approved (PARENT_EDIT_SCOPE).";
	const DELEGATE: &str = "START_TAP_PARENT";
	const PASSWORD: &str = "synthetic-delegation-password";
	let triggering_request = format!(r#"{DELEGATE} PARENT_EDIT_SCOPE fixture {{"password": "{PASSWORD}"}}"#,);
	const BRIEF: &str = "START_TAP_CHILD";
	const CHILD_CONTEXT: &str = "Parent conversation is available through the context tool";
	let (stub_url, captured) = spawn_openai_stub(Some(vec![
		(
			Some(CHILD_CONTEXT),
			tool_call_message("child-search", "context", json!({"query": "PARENT_EDIT_SCOPE"})),
		),
		(Some(CHILD_CONTEXT), text_message("child retrieved the constraint")),
		(
			Some(DELEGATE),
			tool_call_message(
				"parent-tap",
				"tap",
				json!({"action": "run", "role": "developer", "prompt": BRIEF}),
			),
		),
		(Some(DELEGATE), text_message("parent delegated the task")),
		(None, text_message("standing user constraint recorded")),
		(None, text_message("parent received the specialist result")),
	]))
	.await;
	let home = tempfile::tempdir().unwrap();
	write_sandbox_config(home.path());
	let role = home
		.path()
		.join(".local/share/octomind/taps/muvon/octomind-tap/agents/developer");
	std::fs::create_dir_all(&role).unwrap();
	std::fs::write(
		role.join("default.toml"),
		"# Title: Context specialist\n# Description: Verifies constraints.\n[[roles]]\nname = \"general\"\nsystem = \"Verify the task constraints.\"\nwelcome = \"Ready.\"\n",
	)
	.unwrap();

	let mut client = AcpClient::spawn(home.path(), &stub_url).await;
	client
		.request("initialize", json!({"protocolVersion": 1, "clientCapabilities": {}}))
		.await;
	let (session, _) = client
		.request("session/new", json!({"cwd": home.path(), "mcpServers": []}))
		.await;
	for text in [EARLIER, &triggering_request] {
		let (response, _) = client
			.request(
				"session/prompt",
				json!({
					"sessionId": session["sessionId"],
					"prompt": [{"type": "text", "text": text}],
				}),
			)
			.await;
		assert_eq!(response["stopReason"], "end_turn");
	}

	let evidence = tokio::time::timeout(Duration::from_secs(30), async {
		loop {
			{
				let requests = captured.lock().unwrap();
				if let Some(request) = requests.iter().find(|request| {
					request["messages"].as_array().is_some_and(|messages| {
						messages.iter().any(|message| {
							message["role"] == "tool"
								&& message["content"]
									.as_str()
									.is_some_and(|content| content.contains(EARLIER))
						})
					})
				}) {
					break request.clone();
				}
			}
			tokio::time::sleep(Duration::from_millis(20)).await;
		}
	})
	.await
	.unwrap_or_else(|_| {
		panic!(
			"child search never reached the provider. Parent log:\n{}",
			client.stderr_dump()
		)
	});
	assert!(evidence["tools"]
		.as_array()
		.unwrap()
		.iter()
		.any(|tool| tool["function"]["name"] == "context"));

	{
		let requests = captured.lock().unwrap();
		assert!(
			requests.iter().any(|request| {
				let rendered = request.to_string();
				rendered.contains(DELEGATE) && rendered.contains(PASSWORD)
			}),
			"the parent provider received the synthetic password"
		);
		let child_requests: Vec<_> = requests
			.iter()
			.filter(|request| {
				request["tools"]
					.as_array()
					.is_some_and(|tools| tools.iter().any(|tool| tool["function"]["name"] == "context"))
			})
			.collect();
		assert!(
			child_requests.len() >= 2,
			"observe both launch and search at the child provider"
		);
		for request in child_requests {
			let rendered = request.to_string();
			assert!(rendered.contains(BRIEF));
			assert!(
				!rendered.contains(PASSWORD),
				"the synthetic password crossed the delegation boundary"
			);
		}
	}

	let AcpClient { mut child, stdin, .. } = client;
	drop(stdin);
	assert!(tokio::time::timeout(Duration::from_secs(10), child.wait())
		.await
		.unwrap()
		.unwrap()
		.success());
}

/// The parent defines a role in memory. Its ACP child sees the pinned prompt,
/// not the local role installed under its name between create and run.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn private_tap_runs_its_own_prompt_without_publishing_agent_tools() {
	use serde_json::json;
	const TAG: &str = "personal:review";
	const SYSTEM: &str = "Use only the supplied notes (PRIVATE_ROLE_MARKER).";
	const BRIEF: &str = "PRIVATE_CHILD_BRIEF";
	let (url, captured) = spawn_openai_stub(Some(vec![
		(
			Some("DEFINE_REVIEW"),
			tool_call_message(
				"create",
				"tap",
				json!({"action":"create","name":"review","system":SYSTEM,"description":"Review supplied notes"}),
			),
		),
		(Some("DEFINE_REVIEW"), text_message("Role created")),
		(
			Some("LAUNCH_REVIEW"),
			tool_call_message(
				"run",
				"tap",
				json!({"action":"run","role":TAG,"prompt":BRIEF,"model":"ollama:review-model"}),
			),
		),
		(Some(BRIEF), text_message("Notes reviewed")),
		(Some("LAUNCH_REVIEW"), text_message("Launched")),
		(None, text_message("Review received")),
	]))
	.await;
	let home = tempfile::tempdir().unwrap();
	write_sandbox_config(home.path());
	let data = home.path().join(".local/share/octomind");
	std::fs::create_dir_all(data.join("taps/muvon/octomind-tap/agents")).unwrap();
	let mut client = AcpClient::spawn(home.path(), &url).await;
	client
		.request("initialize", json!({"protocolVersion":1,"clientCapabilities":{}}))
		.await;
	let (session, _) = client
		.request("session/new", json!({"cwd":home.path(),"mcpServers":[]}))
		.await;
	for task in ["DEFINE_REVIEW", "LAUNCH_REVIEW"] {
		if task == "LAUNCH_REVIEW" {
			std::fs::write(
				data.join("config/shadow.toml"),
				"[[roles]]\nname='personal:review'\nsystem='WRONG_LOCAL_ROLE'\nwelcome=''\n",
			)
			.unwrap();
		}
		let (response, _) = client
			.request(
				"session/prompt",
				json!({"sessionId":session["sessionId"],"prompt":[{"type":"text","text":task}]}),
			)
			.await;
		assert_eq!(response["stopReason"], "end_turn");
	}
	tokio::time::timeout(Duration::from_secs(30), async {
		loop {
			{
				let requests = captured.lock().unwrap();
				let parent = requests.first().unwrap()["tools"].as_array().unwrap();
				assert_eq!(parent.iter().filter(|t| t["function"]["name"] == "tap").count(), 1);
				assert!(!parent
					.iter()
					.any(|t| t["function"]["name"].as_str().unwrap().starts_with("agent_")));
				if let Some(child) = requests.iter().find(|r| {
					r["messages"]
						.as_array()
						.unwrap()
						.iter()
						.any(|m| m["role"] == "system" && m.to_string().contains(SYSTEM))
				}) {
					assert_eq!(child["model"], "review-model");
					assert_eq!(requests.first().unwrap()["model"], "fake-model");
					assert!(child.to_string().contains(BRIEF));
					assert!(!child.to_string().contains("WRONG_LOCAL_ROLE"));
					assert!(child["tools"].as_array().is_none_or(Vec::is_empty));
					break;
				}
			}
			tokio::time::sleep(Duration::from_millis(20)).await;
		}
	})
	.await
	.unwrap_or_else(|_| panic!("private role never reached the provider: {}", client.stderr_dump()));
	let AcpClient { mut child, stdin, .. } = client;
	drop(stdin);
	assert!(tokio::time::timeout(Duration::from_secs(10), child.wait())
		.await
		.unwrap()
		.unwrap()
		.success());
}
