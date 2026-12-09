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

/// Bind the fake server and return it; its URL is the `/mcp` endpoint of the
/// port the OS picked.
pub(crate) async fn spawn_fake_mcp_server() -> FakeMcpServer {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind fake mcp server");
	let addr = listener.local_addr().expect("fake mcp server addr");
	let accept = tokio::spawn(async move {
		while let Ok((sock, _)) = listener.accept().await {
			tokio::spawn(answer_fake_mcp_request(sock));
		}
	});
	FakeMcpServer {
		url: format!("http://{addr}/mcp"),
		listener: accept,
	}
}

/// Answers the one request of a connection, then closes it: `Connection: close`
/// makes the client reconnect for its next call.
async fn answer_fake_mcp_request(mut sock: tokio::net::TcpStream) {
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
	let _ = sock.write_all(fake_mcp_response(&method, body).as_bytes()).await;
	let _ = sock.shutdown().await;
}

/// The HTTP answer for one request: the MCP results this fake implements, an
/// empty body for a notification, and `405` for the server stream a client may
/// open with `GET`.
fn fake_mcp_response(method: &str, body: &[u8]) -> String {
	if method == "GET" {
		return http_answer(405, "Method Not Allowed", None);
	}
	if method == "DELETE" {
		return http_answer(200, "OK", None);
	}
	let request: serde_json::Value = serde_json::from_slice(body).unwrap_or(serde_json::Value::Null);
	let id = request.get("id").cloned().unwrap_or(serde_json::Value::Null);
	let result = match request.get("method").and_then(|name| name.as_str()) {
		Some("server/discover") => Some(serde_json::json!({
			"resultType": "complete",
			"supportedVersions": ["2026-07-28"],
			"capabilities": {},
			"ttlMs": 0,
			"cacheScope": "private"
		})),
		Some("initialize") => Some(serde_json::json!({
			"protocolVersion": "2025-03-26",
			"capabilities": {},
			"serverInfo": {"name": "octomind-fake-http", "version": "1.0"},
			"instructions": "fake"
		})),
		Some("tools/list") => Some(serde_json::json!({"tools": [{
			"name": FAKE_TOOL,
			"description": "echo tool",
			"inputSchema": {"type": "object"}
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
