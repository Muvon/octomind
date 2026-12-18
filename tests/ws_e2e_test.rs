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

//! WebSocket end-to-end: run the real `WebSocketServer` in-process (the same
//! code path `octomind server` executes), connect as a real client over
//! tokio-tungstenite, create a session, send a message and a command, and
//! read the streamed server events — against the fake ollama provider.
//!
//! In-process (not a spawned binary) so the server has no shutdown problem:
//! the accept loop runs forever by design, and killing a child would lose
//! its coverage profile. HOME is redirected to a tempdir before any session
//! I/O happens; only the in-process test mutates env, so its process-wide
//! mutation races with nothing. The Unix reload test starts its own child with a separate environment.

// The server's connection future is laid out in this crate: it needs the
// library's own limit (src/lib.rs).
#![recursion_limit = "1024"]
// Only builds with the WebSocket server have one to test.
#![cfg(feature = "server")]

#[path = "fixtures/template_with_assistant_role.rs"]
mod template_with_assistant_role;

use std::time::Duration;

use futures::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, Message as WsMessage};

const MARKER: &str = "WS-E2E-MARKER";

type StubRequest = (serde_json::Value, tokio::sync::oneshot::Sender<()>);

async fn spawn_openai_stub(requests: Option<tokio::sync::mpsc::Sender<StubRequest>>) -> String {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind stub");
	let addr = listener.local_addr().expect("addr");

	tokio::spawn(async move {
		while let Ok((mut sock, _)) = listener.accept().await {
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
						return;
					}
					buf.extend_from_slice(&tmp[..n]);
				}
				if let Some(requests) = requests {
					let body = serde_json::from_slice(&buf[header_end..header_end + content_length])
						.expect("parse provider request");
					let (release, held) = tokio::sync::oneshot::channel();
					if requests.send((body, release)).await.is_err() || held.await.is_err() {
						return;
					}
				}
				let body = serde_json::json!({
					"choices": [{
						"message": {"role": "assistant", "content": format!("{MARKER}: ws answer")},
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

fn sandbox_config() -> octomind::config::Config {
	let mut config: octomind::config::Config =
		toml::from_str(&template_with_assistant_role::template_with_assistant_role())
			.expect("parse default config template");
	config.model = "ollama:fake-model".to_string();
	config.default = "assistant".to_string();
	config.telemetry = false;
	config.auto_capabilities = false;
	config.skills.auto_activation = false;
	config.skills.auto_validation = false;
	config.build_role_map();
	config
}

async fn free_port() -> u16 {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("probe port");
	let port = listener.local_addr().expect("addr").port();
	drop(listener);
	port
}

/// Read text frames until one satisfies `pred` (returned) or the deadline
/// passes (panics with everything seen).
async fn read_until<S>(socket: &mut S, what: &str, secs: u64, pred: impl Fn(&str) -> bool) -> String
where
	S: StreamExt<Item = Result<WsMessage, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
	let mut seen = Vec::new();
	let deadline = tokio::time::Instant::now() + Duration::from_secs(secs);
	while tokio::time::Instant::now() < deadline {
		match tokio::time::timeout_at(deadline, socket.next()).await {
			Ok(Some(Ok(WsMessage::Text(text)))) => {
				let owned = text.to_string();
				if pred(&owned) {
					return owned;
				}
				seen.push(owned);
			}
			Ok(Some(Ok(_))) => continue,
			Ok(Some(Err(e))) => panic!("ws error while waiting for {what}: {e}; seen: {seen:?}"),
			Ok(None) => panic!("server closed connection while waiting for {what}; seen: {seen:?}"),
			Err(_) => break,
		}
	}
	panic!("{what} never arrived; seen: {seen:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_ws_session_message_roundtrip() {
	let stub_url = spawn_openai_stub(None).await;
	let home = tempfile::tempdir().expect("temp home");
	// Redirect all session/data I/O into the sandbox before the server does
	// any of it. Sole test in this binary — no other thread reads env.
	std::env::set_var("HOME", home.path());
	std::env::set_var("OCTOMIND_DATA_DIR", home.path().join(".local/share/octomind"));
	std::env::set_var("OLLAMA_API_URL", &stub_url);
	std::env::set_var("DO_NOT_TRACK", "1");

	let port = free_port().await;
	let server = octomind::websocket::WebSocketServer::new(
		"127.0.0.1",
		port,
		sandbox_config(),
		"assistant".to_string(),
		Vec::new(),
	)
	.expect("create server");
	tokio::spawn(async move {
		let _ = server.start().await;
	});

	// Retry until the server accepts websocket connections
	let url = format!("ws://127.0.0.1:{port}");
	let mut socket = None;
	for _ in 0..100 {
		match tokio_tungstenite::connect_async(&url).await {
			Ok((ws, _)) => {
				socket = Some(ws);
				break;
			}
			Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
		}
	}
	let mut socket = socket.expect("websocket connects");

	// Create-or-resume a session, then send a user message
	socket
		.send(WsMessage::Text(
			serde_json::json!({"type": "session", "session_id": "ws-e2e"})
				.to_string()
				.into(),
		))
		.await
		.expect("send session");
	socket
		.send(WsMessage::Text(
			serde_json::json!({
				"type": "message",
				"session_id": "ws-e2e",
				"content": "answer with the marker"
			})
			.to_string()
			.into(),
		))
		.await
		.expect("send message");
	read_until(&mut socket, "assistant marker", 60, |t| t.contains(MARKER)).await;

	// Command channel: /help must come back as command output, not a model turn
	socket
		.send(WsMessage::Text(
			serde_json::json!({
				"type": "command",
				"session_id": "ws-e2e",
				"command": "help",
				"request_id": "cmd-1"
			})
			.to_string()
			.into(),
		))
		.await
		.expect("send command");
	read_until(&mut socket, "help command ack", 30, |t| t.contains("cmd-1")).await;

	// Bare model command: renders the current model back to the client
	socket
		.send(WsMessage::Text(
			serde_json::json!({
				"type": "command",
				"session_id": "ws-e2e",
				"command": "model",
				"request_id": "cmd-2"
			})
			.to_string()
			.into(),
		))
		.await
		.expect("send model command");
	read_until(&mut socket, "model command ack", 30, |t| t.contains("cmd-2")).await;

	// Exercise the remaining read-only/session-local command surfaces through
	// the production WebSocket dispatcher. Each command must acknowledge its
	// request id; rendering details are covered by command unit tests.
	for (index, (command, args)) in [
		("info", serde_json::json!([])),
		("context", serde_json::json!(["all"])),
		("agents", serde_json::json!([])),
		("learning", serde_json::json!([])),
		("plan", serde_json::json!([])),
		("mcp", serde_json::json!(["list"])),
		("effort", serde_json::json!(["low"])),
		("loglevel", serde_json::json!(["none"])),
		("report", serde_json::json!([])),
	]
	.into_iter()
	.enumerate()
	{
		let request_id = format!("cmd-extra-{index}");
		socket
			.send(WsMessage::Text(
				serde_json::json!({
					"type": "command",
					"session_id": "ws-e2e",
					"command": command,
					"args": args,
					"request_id": request_id,
				})
				.to_string()
				.into(),
			))
			.await
			.expect("send command");
		read_until(&mut socket, command, 30, |text| text.contains(&request_id)).await;
	}

	// Re-sending the same session id takes the resume arm of create-or-resume
	socket
		.send(WsMessage::Text(
			serde_json::json!({"type": "session", "session_id": "ws-e2e", "request_id": "sess-2"})
				.to_string()
				.into(),
		))
		.await
		.expect("resume session");
	read_until(&mut socket, "session resume ack", 30, |t| t.contains("sess-2")).await;

	// Inbox injection: a queued message for this session is surfaced to the
	// client as an Injected frame before the AI answers it.
	octomind::session::inbox::push_inbox_message_for_session(
		"ws-e2e",
		octomind::session::inbox::InboxMessage {
			source: octomind::session::inbox::InboxSource::Schedule {
				id: "sched-1".to_string(),
			},
			content: "INBOX-INJECTED-MARKER: check the queue".to_string(),
		},
	);
	socket
		.send(WsMessage::Text(
			serde_json::json!({
				"type": "message",
				"session_id": "ws-e2e",
				"content": "and now answer again"
			})
			.to_string()
			.into(),
		))
		.await
		.expect("send post-inbox message");
	read_until(&mut socket, "injected frame", 60, |t| {
		t.contains("INBOX-INJECTED-MARKER")
	})
	.await;
	read_until(&mut socket, "post-inbox answer", 60, |t| t.contains(MARKER)).await;

	// A structured error for a bogus session must come back, not a hang
	socket
		.send(WsMessage::Text(
			serde_json::json!({
				"type": "message",
				"session_id": "no-such-session-e2e",
				"content": "hello?"
			})
			.to_string()
			.into(),
		))
		.await
		.expect("send bogus");
	read_until(&mut socket, "unknown-session error", 30, |t| {
		t.contains("error") || t.contains("not")
	})
	.await;

	// Malformed JSON must produce an error response, not kill the connection
	socket
		.send(WsMessage::Text("{not json".to_string().into()))
		.await
		.expect("send malformed");
	read_until(&mut socket, "malformed-input error", 30, |t| {
		t.to_lowercase().contains("error") || t.to_lowercase().contains("invalid")
	})
	.await;

	// The session was persisted inside the sandbox HOME
	let sessions_dir = home.path().join(".local/share/octomind/sessions");
	let persisted = std::fs::read_dir(&sessions_dir)
		.map(|entries| entries.count())
		.unwrap_or(0);
	assert!(persisted > 0, "no session file written in sandbox");

	// Browser-origin handshakes are refused when no --allow-origin is set:
	// a connection carrying an Origin header must fail at the handshake.
	let mut request = url.clone().into_client_request().expect("request");
	request
		.headers_mut()
		.insert("Origin", "http://evil.example".parse().expect("header value"));
	assert!(
		tokio_tungstenite::connect_async(request).await.is_err(),
		"handshake with a browser Origin must be refused"
	);

	let _ = socket.close(None).await;
}

// SIGHUP is Unix-only. Exercise the binary so signaling the child never
// changes the test harness's process-wide signal handlers.
#[cfg(unix)]
#[tokio::test]
async fn sighup_reloads_connected_and_new_websocket_sessions() {
	use std::process::Stdio;
	use tokio::io::{AsyncBufReadExt, BufReader};

	async fn line_matching<R: tokio::io::AsyncRead + Unpin>(
		lines: &mut tokio::io::Lines<BufReader<R>>,
		prefix: &str,
	) -> String {
		tokio::time::timeout(Duration::from_secs(30), async {
			loop {
				let line = lines
					.next_line()
					.await
					.expect("read child output")
					.expect("child is still running");
				if line.contains(prefix) {
					return line;
				}
			}
		})
		.await
		.expect("child reported status")
	}

	async fn reload_diagnostic(log: &std::path::Path, cursor: &mut usize, expected: &str) -> String {
		tokio::time::timeout(Duration::from_secs(30), async {
			loop {
				let text = std::fs::read_to_string(log).expect("read WebSocket log");
				// Consume only complete new lines so repeated HUPs cannot match earlier diagnostics.
				for line in text[*cursor..].split_inclusive('\n') {
					if !line.ends_with('\n') {
						break;
					}
					*cursor += line.len();
					if let Some(start) = line.find("SIGHUP: configuration reload") {
						let diagnostic = line[start..].trim_end_matches('\n');
						if diagnostic.contains(expected) {
							return diagnostic.to_owned();
						}
					}
				}
				tokio::time::sleep(Duration::from_millis(20)).await;
			}
		})
		.await
		.unwrap_or_else(|_| panic!("WebSocket log missing {expected}: {:?}", std::fs::read_to_string(log)))
	}

	async fn send(
		ws: &mut (impl SinkExt<WsMessage, Error = tokio_tungstenite::tungstenite::Error> + Unpin),
		value: serde_json::Value,
	) {
		ws.send(WsMessage::text(value.to_string()))
			.await
			.expect("send WebSocket frame");
	}

	async fn current_model<S>(ws: &mut S, session: &str) -> String
	where
		S: SinkExt<WsMessage, Error = tokio_tungstenite::tungstenite::Error>
			+ StreamExt<Item = Result<WsMessage, tokio_tungstenite::tungstenite::Error>>
			+ Unpin,
	{
		send(
			ws,
			serde_json::json!({"type":"command", "session_id":session, "command":"model"}),
		)
		.await;
		read_until(ws, "model command result", 10, |line| line.contains("new_model")).await
	}

	async fn assert_model<S>(ws: &mut S, session: &str, expected: &str)
	where
		S: SinkExt<WsMessage, Error = tokio_tungstenite::tungstenite::Error>
			+ StreamExt<Item = Result<WsMessage, tokio_tungstenite::tungstenite::Error>>
			+ Unpin,
	{
		let result = current_model(ws, session).await;
		assert!(result.contains(expected), "{result}");
	}

	async fn expect_request(
		requests: &mut tokio::sync::mpsc::Receiver<StubRequest>,
		model: &str,
	) -> tokio::sync::oneshot::Sender<()> {
		let (request, release) = tokio::time::timeout(Duration::from_secs(15), requests.recv())
			.await
			.expect("provider received a request")
			.expect("provider stub is still running");
		assert_eq!(request["model"], model);
		assert_eq!(request["max_tokens"], 8192);
		release
	}

	let (requests, mut incoming) = tokio::sync::mpsc::channel(1);
	let stub_url = spawn_openai_stub(Some(requests)).await;
	let home = tempfile::tempdir().expect("temp home");
	let config_dir = home.path().join("config");
	std::fs::create_dir(&config_dir).expect("config directory");
	let path = config_dir.join("config.toml");
	let mut config = sandbox_config();
	config.plugins.clear();
	let mut pinned = config.role_map["assistant"].clone();
	pinned.name = "pinned".into();
	config.roles.push(pinned);
	const MISSING_KEY_MODEL: &str = "deepseek:deepseek-v4-flash";
	let mut unused = config.roles.last().unwrap().clone();
	unused.name = "unused".into();
	unused.config.model.model = Some(MISSING_KEY_MODEL.into());
	config.roles.push(unused);
	let write_base = |config: &octomind::Config| {
		std::fs::write(&path, toml::to_string(config).expect("serialize config")).expect("write config");
	};
	write_base(&config);
	let fragment = config_dir.join("model.toml");
	let write_model = |model: &str| {
		std::fs::write(&fragment, format!("[model]\nname = \"{model}\"\nmax_tokens = 2048\n"))
			.expect("write model fragment");
	};
	write_model("ollama:reload-before");
	let data = home.path().join("data");
	let log = data.join("logs/websocket-debug.log");
	let mut cursor = 0;
	let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_octomind"))
		.args(["-c", "model.max_tokens=8192", "server", "assistant", "--port", "0"])
		.env("OCTOMIND_CONFIG_PATH", "config/config.toml")
		.env("OLLAMA_API_URL", stub_url)
		.env("OCTOMIND_DATA_DIR", &data)
		.env("HOME", home.path())
		.env("DO_NOT_TRACK", "1")
		.env_remove("OCTOMIND_SERVER_TOKEN")
		.env_remove("DEEPSEEK_API_KEY")
		.env_remove("RUST_LOG")
		.current_dir(home.path())
		.stdin(Stdio::null())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.kill_on_drop(true)
		.spawn()
		.expect("spawn server");
	let mut stdout = BufReader::new(child.stdout.take().unwrap()).lines();
	let stderr = child.stderr.take().unwrap();
	let address = line_matching(&mut stdout, "WebSocket server started on ").await;
	let url = address.split_whitespace().last().unwrap();
	let (mut ws, _) = tokio_tungstenite::connect_async(url).await.expect("connect");
	let bind = |session| serde_json::json!({"type":"session", "session_id":session, "role":"pinned"});
	send(&mut ws, bind("hup-existing")).await;
	read_until(&mut ws, "bound session", 10, |frame| {
		frame.contains("hup-existing") && frame.contains("status")
	})
	.await;
	assert_model(&mut ws, "hup-existing", "ollama:reload-before").await;

	let pid = child.id().expect("server PID").to_string();
	let signal = || async {
		assert!(tokio::process::Command::new("kill")
			.args(["-HUP", &pid])
			.status()
			.await
			.unwrap()
			.success());
	};
	let message = |content| serde_json::json!({"type":"message", "session_id":"hup-existing", "content":content});
	send(&mut ws, message("start the held request")).await;
	let release = expect_request(&mut incoming, "reload-before").await;
	write_model("ollama:reload-after");
	signal().await;
	reload_diagnostic(&log, &mut cursor, "SIGHUP: configuration reloaded").await;
	release.send(()).expect("release the in-flight provider response");
	read_until(&mut ws, "in-flight reply after reload", 30, |frame| {
		frame.contains(MARKER)
	})
	.await;
	assert_model(&mut ws, "hup-existing", "ollama:reload-after").await;
	send(&mut ws, message("use the reloaded model")).await;
	expect_request(&mut incoming, "reload-after")
		.await
		.send(())
		.expect("release the next provider response");
	read_until(&mut ws, "next reply after reload", 30, |frame| frame.contains(MARKER)).await;

	std::fs::write(&fragment, "invalid = [\"do-not-log-this-value\"").unwrap();
	signal().await;
	let diagnostic = reload_diagnostic(&log, &mut cursor, "SIGHUP: configuration reload rejected").await;
	assert!(!diagnostic.contains("do-not-log-this-value"), "{diagnostic}");
	assert_model(&mut ws, "hup-existing", "ollama:reload-after").await;

	write_model(MISSING_KEY_MODEL);
	signal().await;
	let diagnostic = reload_diagnostic(&log, &mut cursor, "SIGHUP: configuration reload").await;
	assert_eq!(
		diagnostic,
		"SIGHUP: configuration reload rejected; changed model selection failed local provider credential validation"
	);

	let (mut fresh, _) = tokio_tungstenite::connect_async(url).await.expect("new connection");
	send(&mut fresh, bind("hup-rejected")).await;
	read_until(&mut fresh, "new session after rejection", 10, |frame| {
		frame.contains("hup-rejected") && frame.contains("status")
	})
	.await;
	assert_model(&mut fresh, "hup-rejected", "ollama:reload-after").await;

	write_model("ollama:reload-recovered");
	config.mcp.code_mode = !config.mcp.code_mode;
	write_base(&config);
	signal().await;
	reload_diagnostic(&log, &mut cursor, "restart required").await;
	assert_model(&mut ws, "hup-existing", "ollama:reload-after").await;

	config.mcp.code_mode = !config.mcp.code_mode;
	config.roles.last_mut().unwrap().config.model.model = Some("ollama:role-recovered".into());
	write_base(&config);
	signal().await;
	reload_diagnostic(&log, &mut cursor, "SIGHUP: configuration reloaded").await;
	assert_model(&mut ws, "hup-existing", "ollama:reload-recovered").await;

	send(&mut ws, bind("hup-new")).await;
	read_until(&mut ws, "new session on existing connection", 10, |frame| {
		frame.contains("hup-new") && frame.contains("status")
	})
	.await;
	assert_model(&mut ws, "hup-new", "ollama:reload-recovered").await;
	assert_model(&mut fresh, "hup-rejected", "ollama:reload-recovered").await;

	// The unused role's original selection was allowed to stay unchanged,
	// but reverting to it after an accepted change must now be rejected.
	config.roles.last_mut().unwrap().config.model.model = Some(MISSING_KEY_MODEL.into());
	write_base(&config);
	signal().await;
	let diagnostic = reload_diagnostic(&log, &mut cursor, "SIGHUP: configuration reload").await;
	assert!(
		diagnostic.contains("failed local provider credential validation"),
		"{diagnostic}"
	);

	config.roles.last_mut().unwrap().config.model.model = Some("ollama:role-recovered".into());
	write_base(&config);
	// Two more HUPs verify that the listener keeps reloading after stderr closes.
	drop(stderr);
	for model in ["broken-stderr-first", "broken-stderr-second"] {
		write_model(&format!("ollama:{model}"));
		signal().await;
		tokio::time::timeout(Duration::from_secs(10), async {
			while !current_model(&mut ws, "hup-existing").await.contains(model) {
				tokio::time::sleep(Duration::from_millis(50)).await;
			}
		})
		.await
		.unwrap_or_else(|_| panic!("model {model} did not reload with a broken stderr pipe"));
	}
	child.kill().await.expect("stop test server");
}
