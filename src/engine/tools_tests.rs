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
use crate::config::McpServerConfig;

/// Python's name on this platform.
#[cfg(windows)]
const PYTHON: &str = "python";
#[cfg(not(windows))]
const PYTHON: &str = "python3";

/// One engine's connection, speaking MCP by hand.
struct Client {
	lines: Lines<BufReader<tokio::net::tcp::OwnedReadHalf>>,
	writer: tokio::net::tcp::OwnedWriteHalf,
}

impl Client {
	async fn connect(server: &ToolServer, token: &str) -> Self {
		let address = &server.pipe.env[0].1;
		let (reader, writer) = TcpStream::connect(address).await.unwrap().into_split();
		let mut client = Self {
			lines: BufReader::new(reader).lines(),
			writer,
		};
		client.write(token).await;
		client
	}

	async fn write(&mut self, line: &str) {
		self.writer.write_all(format!("{line}\n").as_bytes()).await.unwrap();
	}

	async fn send(&mut self, id: u32, method: &str, params: Value) {
		let request = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
		self.write(&request.to_string()).await;
	}

	/// The next message, `None` when the server hung up.
	async fn read(&mut self) -> Option<Value> {
		let line = tokio::time::timeout(Duration::from_secs(10), self.lines.next_line())
			.await
			.expect("an answer in time");
		line.ok().flatten().map(|line| serde_json::from_str(&line).unwrap())
	}

	async fn ask(&mut self, id: u32, method: &str, params: Value) -> Value {
		self.send(id, method, params).await;
		let answer = self.read().await.expect("an answer");
		assert_eq!(answer["id"], id, "got: {answer}");
		answer
	}
}

/// Serve the stub's tools for a session of its own, from a server of the same name:
/// a connection ends with the runtime of the test that opened it.
async fn serve_stub(session_id: &str) -> ToolServer {
	let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/mcp_stub_server.py");
	let mut config = crate::session::chat::test_support::fake_provider_config();
	config.mcp.servers = vec![
		McpServerConfig::builtin("core", 30, Vec::new()),
		McpServerConfig::stdin(session_id, PYTHON, vec![script.to_string()], 30, Vec::new()),
	];
	config.mcp.allowed_tools = vec!["core:*".to_string(), format!("{session_id}:*")];
	crate::session::context::set_session_mode(&session_id.to_string(), Default::default());
	crate::session::context::with_session_id(session_id.to_string(), async {
		crate::mcp::initialize_servers_for_role(&config).await.unwrap();
		crate::mcp::tool_map::initialize_tool_map(&config).await.unwrap();
		ToolServer::start(session_id.to_string(), config).await.unwrap()
	})
	.await
}

#[tokio::test]
#[serial_test::serial]
async fn engines_get_the_tools_of_the_roles_servers_and_nothing_else() {
	let server = serve_stub("engine-tools-1").await;
	assert_eq!(
		server.server_by_tool,
		HashMap::from([("echo".to_string(), "engine-tools-1".to_string())])
	);
	assert_eq!(server.pipe.args, [COMMAND]);
	let token = server.pipe.env[1].1.clone();
	let mut client = Client::connect(&server, &token).await;

	// Codex tries this one first and goes on only after "method not found".
	let discovered = client.ask(1, "server/discover", json!({})).await;
	assert_eq!(discovered["error"]["code"], METHOD_NOT_FOUND);
	let initialized = client
		.ask(2, "initialize", json!({ "protocolVersion": "2025-03-26" }))
		.await;
	assert_eq!(initialized["result"]["protocolVersion"], "2025-03-26");
	assert_eq!(initialized["result"]["instructions"], "stub server instructions");
	client
		.write(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
		.await;
	assert_eq!(client.ask(3, "ping", json!({})).await["result"], json!({}));

	let listed = client.ask(4, "tools/list", json!({})).await;
	let tools = listed["result"]["tools"].as_array().unwrap();
	assert_eq!(tools.len(), 1, "got: {listed}");
	assert_eq!(tools[0]["name"], "echo");
	assert_eq!(tools[0]["inputSchema"]["required"], json!(["msg"]));

	let called = client
		.ask(
			5,
			"tools/call",
			json!({ "name": "echo", "arguments": { "msg": "hello" } }),
		)
		.await;
	assert_eq!(called["result"]["content"][0]["text"], "hello", "got: {called}");
	let unknown = client
		.ask(6, "tools/call", json!({ "name": "shell", "arguments": {} }))
		.await;
	assert_eq!(unknown["error"]["code"], INVALID_PARAMS, "got: {unknown}");
	crate::mcp::client::disconnect("engine-tools-1");
	crate::session::context::cleanup_session(&"engine-tools-1".to_string());
}

#[tokio::test]
#[serial_test::serial]
async fn a_connection_without_the_token_is_dropped() {
	let server = serve_stub("engine-tools-2").await;
	let mut stranger = Client::connect(&server, "guess").await;
	stranger
		.write(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#)
		.await;
	assert!(stranger.read().await.is_none());
	crate::mcp::client::disconnect("engine-tools-2");
	crate::session::context::cleanup_session(&"engine-tools-2".to_string());
}

#[tokio::test]
#[serial_test::serial]
async fn dropping_the_server_ends_its_connections() {
	let server = serve_stub("engine-tools-3").await;
	let token = server.pipe.env[1].1.clone();
	let mut client = Client::connect(&server, &token).await;
	client.ask(1, "ping", json!({})).await;
	drop(server);
	assert!(client.read().await.is_none());
	crate::mcp::client::disconnect("engine-tools-3");
	crate::session::context::cleanup_session(&"engine-tools-3".to_string());
}
