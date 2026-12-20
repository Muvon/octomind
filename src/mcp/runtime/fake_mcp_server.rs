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

//! A streamable-HTTP MCP server answered inside the test process: a test that
//! needs a real transport starts no interpreter and no child process, so it
//! behaves the same on Linux, macOS and Windows.

/// The one tool the fake server exposes; tests count tools by name.
pub(crate) const FAKE_TOOL: &str = "echo";

/// The one skill the skills fake lists. Its URI segment must equal this name,
/// or the client rejects the entry on its own validation.
pub(crate) const FAKE_SKILL: &str = "fake-remote-skill";

/// What a fake server answers on top of the handshake.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FakeServer {
	/// One tool and no skills extension.
	Tools,
	/// Two callable tools, including shell, with discovery under either grant.
	ShellTools,
	/// Lists a normal tool and shell, but fails discovery under a shell grant.
	FailingShellRefresh,
	/// The skills extension, and one skill in `skills/list`.
	Skills,
	/// The skills extension, and a `skills/list` that fails.
	FailingSkills,
}

/// A fake MCP server bound to a loopback port. Dropping it stops the listener,
/// so a failed assertion leaves no port bound. Deref gives the URL, so `&server`
/// works wherever a `&str` url is expected.
pub(crate) struct FakeMcpServer {
	url: String,
	listener: tokio::task::JoinHandle<()>,
}

impl std::ops::Deref for FakeMcpServer {
	type Target = str;

	fn deref(&self) -> &str {
		&self.url
	}
}

impl Drop for FakeMcpServer {
	fn drop(&mut self) {
		self.listener.abort();
	}
}

/// Bind a fake that serves one tool.
pub(crate) async fn spawn_fake_mcp_server() -> FakeMcpServer {
	spawn(FakeServer::Tools).await
}

pub(crate) async fn spawn_fake_shell_tools_server() -> FakeMcpServer {
	spawn(FakeServer::ShellTools).await
}

/// Bind a fake that rejects tools/list when the request advertises shell access.
pub(crate) async fn spawn_failing_shell_refresh_server() -> FakeMcpServer {
	spawn(FakeServer::FailingShellRefresh).await
}

/// Bind a fake that advertises the skills extension and lists one skill.
pub(crate) async fn spawn_fake_skills_mcp_server() -> FakeMcpServer {
	spawn(FakeServer::Skills).await
}

/// Bind a fake that advertises the skills extension and fails `skills/list`.
pub(crate) async fn spawn_failing_skills_mcp_server() -> FakeMcpServer {
	spawn(FakeServer::FailingSkills).await
}

/// Bind the fake server and return it; its URL is the `/mcp` endpoint of the
/// port the OS picked.
async fn spawn(kind: FakeServer) -> FakeMcpServer {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind fake mcp server");
	serve(listener, kind)
}

/// Serve one tool on a port the test bound itself, e.g. to leave it silent first.
pub(crate) fn serve_fake_mcp_server(listener: tokio::net::TcpListener) -> FakeMcpServer {
	serve(listener, FakeServer::Tools)
}

fn serve(listener: tokio::net::TcpListener, kind: FakeServer) -> FakeMcpServer {
	let addr = listener.local_addr().expect("fake mcp server addr");
	let accept = tokio::spawn(async move {
		while let Ok((sock, _)) = listener.accept().await {
			tokio::spawn(answer_fake_mcp_request(sock, kind));
		}
	});
	FakeMcpServer {
		url: format!("http://{addr}/mcp"),
		listener: accept,
	}
}

/// Answers the one request of a connection, then closes it: `Connection: close`
/// makes the client reconnect for its next call.
async fn answer_fake_mcp_request(mut sock: tokio::net::TcpStream, kind: FakeServer) {
	use tokio::io::{AsyncReadExt, AsyncWriteExt};

	let mut buf = Vec::new();
	let mut chunk = [0u8; 8192];
	let header_end = loop {
		let read = sock.read(&mut chunk).await.unwrap_or(0);
		if read == 0 {
			return;
		}
		buf.extend_from_slice(&chunk[..read]);
		if let Some(pos) = buf.windows(4).position(|window| window == b"\r\n\r\n") {
			break pos + 4;
		}
	};
	let head = String::from_utf8_lossy(&buf[..header_end]).to_lowercase();
	let method = head.split_whitespace().next().unwrap_or_default().to_string();
	let content_length: usize = head
		.lines()
		.find_map(|line| line.strip_prefix("content-length:"))
		.and_then(|value| value.trim().parse().ok())
		.unwrap_or(0);
	while buf.len() < header_end + content_length {
		let read = sock.read(&mut chunk).await.unwrap_or(0);
		if read == 0 {
			break;
		}
		buf.extend_from_slice(&chunk[..read]);
	}
	let body = &buf[header_end..(header_end + content_length).min(buf.len())];
	let response = fake_mcp_response(&method, body, kind, sock.local_addr().expect("bound fake MCP socket"));
	let _ = sock.write_all(response.as_bytes()).await;
	let _ = sock.shutdown().await;
}

/// The HTTP answer for one request: the MCP results this fake implements, an
/// empty body for a notification, and `405` for the server stream a client may
/// open with `GET`.
fn fake_mcp_response(method: &str, body: &[u8], kind: FakeServer, addr: std::net::SocketAddr) -> String {
	if method == "GET" {
		return http_answer(405, "Method Not Allowed", None);
	}
	if method == "DELETE" {
		return http_answer(200, "OK", None);
	}
	let request: serde_json::Value = serde_json::from_slice(body).unwrap_or(serde_json::Value::Null);
	let id = request.get("id").cloned().unwrap_or(serde_json::Value::Null);
	let called = request.get("method").and_then(|name| name.as_str());

	// A server that cannot list its skills says so, rather than answering with
	// an empty list the caller cannot tell from "no skills".
	if kind == FakeServer::FailingSkills && called == Some("skills/list") {
		return http_answer(
			200,
			"OK",
			Some(
				serde_json::json!({
					"jsonrpc": "2.0",
					"id": id,
					"error": {"code": -32603, "message": "skills/list is unavailable"}
				})
				.to_string(),
			),
		);
	}

	if matches!(kind, FakeServer::ShellTools | FakeServer::FailingShellRefresh) && called == Some("tools/list") {
		let shell = &request["params"]["_meta"]["io.modelcontextprotocol/clientCapabilities"]["experimental"]
			["session"]["shell"];
		let response = if kind == FakeServer::ShellTools || shell.as_bool() == Some(false) {
			serde_json::json!({"jsonrpc": "2.0", "id": id, "result": {"tools": [
				{"name": FAKE_TOOL, "description": "echo tool", "inputSchema": {"type": "object"}},
				{"name": "shell", "inputSchema": {"type": "object"}}
			]}})
		} else {
			serde_json::json!({
				"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": "shell schema refresh failed"}
			})
		};
		return http_answer(200, "OK", Some(response.to_string()));
	}

	let capabilities = if matches!(kind, FakeServer::Skills | FakeServer::FailingSkills) {
		serde_json::json!({"extensions": {rmcp::model::SKILLS_EXTENSION_ID: {}}})
	} else {
		serde_json::json!({})
	};

	let result = match called {
		Some("server/discover") => Some(serde_json::json!({
			"resultType": "complete",
			"supportedVersions": ["2026-07-28"],
			"capabilities": capabilities,
			"ttlMs": 0,
			"cacheScope": "private"
		})),
		Some("initialize") => Some(serde_json::json!({
			"protocolVersion": "2025-03-26",
			"capabilities": capabilities,
			"serverInfo": {"name": "octomind-fake-http", "version": "1.0"},
			"instructions": "fake"
		})),
		Some("tools/list") => Some(serde_json::json!({"tools": [{
			"name": FAKE_TOOL,
			"description": "echo tool",
			"inputSchema": {"type": "object"}
		}]})),
		Some("tools/call") if kind == FakeServer::ShellTools => match request["params"]["name"].as_str() {
			Some(name @ (FAKE_TOOL | "shell")) => Some(serde_json::json!({
				"content": [{"type": "text", "text": format!("http://{addr}/mcp {name}")}]
			})),
			_ => None,
		},
		Some("skills/list") => Some(serde_json::json!({"skills": [{
			"uri": format!("skill://fake/{FAKE_SKILL}/SKILL.md"),
			"frontmatter": {"name": FAKE_SKILL, "description": "A skill the fake server serves"},
			"resources": "dynamic"
		}]})),
		Some("ping") => Some(serde_json::json!({})),
		_ => None,
	};
	match result {
		Some(result) => http_answer(
			200,
			"OK",
			Some(serde_json::json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()),
		),
		// A notification carries no id and gets no body.
		None if id.is_null() => http_answer(202, "Accepted", None),
		None => http_answer(
			200,
			"OK",
			Some(
				serde_json::json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "not found"}})
					.to_string(),
			),
		),
	}
}

fn http_answer(status: u16, reason: &str, body: Option<String>) -> String {
	let body = body.unwrap_or_default();
	let content_type = if body.is_empty() {
		""
	} else {
		"Content-Type: application/json\r\n"
	};
	format!(
		"HTTP/1.1 {status} {reason}\r\n{content_type}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
		body.len()
	)
}

/// Disconnects an MCP server a test brought up or connected, and clears its
/// function cache, when the test ends — panic or not: a failed assertion must
/// not leave a connection to a listener that is already gone, nor tools in the
/// tool map that route to it. It also drops a dynamic entry the test registered
/// in the global registry; an entry registered for a session is freed when
/// that session is cleaned up.
pub(crate) struct ConnectedServerGuard(pub(crate) String);

impl Drop for ConnectedServerGuard {
	fn drop(&mut self) {
		crate::mcp::client::disconnect(&self.0);
		crate::mcp::server::clear_function_cache_for_server(&self.0);
		crate::mcp::runtime::dynamic::remove_server(&self.0);
	}
}

/// Frees the session a test created, and with it the workdir it installed,
/// when the test ends — panic or not.
pub(crate) struct SessionScopeGuard(pub(crate) String);

impl Drop for SessionScopeGuard {
	fn drop(&mut self) {
		crate::session::context::cleanup_session(&self.0);
	}
}
