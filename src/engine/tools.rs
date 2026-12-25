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

//! The session's own tools, served to an outside engine.
//!
//! Every engine can start a local MCP program, so each gets the same one:
//! `octomind engine-tools`, a plain pipe back to this server. The server is the MCP
//! server behind it and makes the calls itself, inside the session. So an engine
//! never holds this server's keys, and whoever answers a call sees the session it
//! belongs to.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader, Lines};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

use crate::config::Config;

/// The hidden subcommand engines start.
pub const COMMAND: &str = "engine-tools";

/// The name engines know this MCP server under. Short, because they put it in front
/// of every tool name.
pub(super) const SERVER_NAME: &str = "octo";

const ADDRESS_VARIABLE: &str = "OCTOMIND_ENGINE_TOOLS_ADDRESS";
const TOKEN_VARIABLE: &str = "OCTOMIND_ENGINE_TOOLS_TOKEN";

/// Longest wait for a new connection to say who it is.
const GREETING_TIMEOUT: Duration = Duration::from_secs(10);

/// Protocol version offered to a client that names none.
const PROTOCOL_VERSION: &str = "2025-06-18";

const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const INTERNAL_ERROR: i64 = -32603;

/// How an engine starts the pipe to one session's tools.
#[derive(Debug, Clone)]
pub(crate) struct PipeCommand {
	pub command: String,
	pub args: Vec<String>,
	pub env: Vec<(String, String)>,
}

/// Serves one session's tools until it is dropped.
pub(crate) struct ToolServer {
	pub pipe: PipeCommand,
	/// The MCP server each tool comes from, by tool name.
	pub server_by_tool: HashMap<String, String>,
	task: tokio::task::JoinHandle<()>,
}

impl Drop for ToolServer {
	fn drop(&mut self) {
		self.task.abort();
	}
}

/// What a connection needs to answer: the session's tools and the scope they run in.
struct Session {
	id: String,
	config: Config,
	token: String,
	/// The `tools/list` answer.
	tools: Value,
	/// What the tools' own servers say about using them.
	instructions: String,
}

impl ToolServer {
	/// Serve what the role of `config` allows from its MCP servers. octomind's own
	/// tools stay out: they work on octomind's model loop, which does not run here.
	/// Call it in the session's scope, with the role's servers started.
	pub async fn start(session_id: String, config: Config) -> Result<Self> {
		let mut server_by_tool = HashMap::new();
		let mut tools = Vec::new();
		for (server, function) in crate::mcp::sourced_functions(&config).await {
			let Some(server) = server else { continue };
			let mut tool = json!({
				"name": function.name,
				"description": function.description,
				"inputSchema": function.parameters,
			});
			if let Some(annotations) = &function.annotations {
				tool["annotations"] = serde_json::to_value(annotations)?;
			}
			tools.push(tool);
			server_by_tool.insert(function.name, server);
		}
		let instructions = config
			.mcp
			.servers
			.iter()
			.filter_map(|server| crate::mcp::process::get_server_instructions(server.name()))
			.collect::<Vec<_>>()
			.join("\n\n");

		// Loopback TCP works the same on every platform. The token keeps other local
		// users out.
		let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
		let address = listener.local_addr()?;
		let token = uuid::Uuid::new_v4().simple().to_string();
		let pipe = PipeCommand {
			command: std::env::current_exe()?
				.into_os_string()
				.into_string()
				.map_err(|path| anyhow::anyhow!("the path of octomind is not valid Unicode: {path:?}"))?,
			args: vec![COMMAND.to_string()],
			env: vec![
				(ADDRESS_VARIABLE.to_string(), address.to_string()),
				(TOKEN_VARIABLE.to_string(), token.clone()),
			],
		};
		let session = Arc::new(Session {
			id: session_id,
			config,
			token,
			tools: json!({ "tools": tools }),
			instructions,
		});
		Ok(Self {
			pipe,
			server_by_tool,
			task: tokio::spawn(accept(listener, session)),
		})
	}
}

async fn accept(listener: TcpListener, session: Arc<Session>) {
	// Dropped with this task, which ends every connection and the calls it runs.
	let mut connections = tokio::task::JoinSet::new();
	loop {
		tokio::select! {
			Some(_) = connections.join_next() => {}
			accepted = listener.accept() => match accepted {
				Ok((stream, _)) => {
					let session = Arc::clone(&session);
					connections.spawn(async move {
						if let Err(error) = serve(stream, session).await {
							crate::log_debug!("Engine tools connection ended: {:#}", error);
						}
					});
				}
				Err(error) => {
					crate::log_error!("Engine tools cannot accept a connection: {}", error);
					tokio::time::sleep(Duration::from_millis(100)).await;
				}
			}
		}
	}
}

/// One connection: its token on the first line, then MCP, a message per line.
async fn serve(stream: TcpStream, session: Arc<Session>) -> Result<()> {
	let (reader, mut writer) = stream.into_split();
	let mut reader = BufReader::new(reader);
	let mut greeting = String::new();
	// A stranger's line may have no end, so no more is read than a token and its newline.
	let mut first_line = (&mut reader).take(session.token.len() as u64 + 1);
	tokio::time::timeout(GREETING_TIMEOUT, first_line.read_line(&mut greeting))
		.await
		.context("no token arrived")??;
	anyhow::ensure!(greeting.trim_end() == session.token, "wrong token");
	let mut lines = reader.lines();

	let (answers, mut outgoing) = tokio::sync::mpsc::unbounded_channel::<Value>();
	let calls = ToolCalls {
		session,
		answers,
		running: Arc::default(),
	};
	let written = async {
		while let Some(answer) = outgoing.recv().await {
			writer.write_all(format!("{answer}\n").as_bytes()).await?;
		}
		Ok::<(), anyhow::Error>(())
	};
	tokio::select! {
		read = calls.read(&mut lines) => read,
		written = written => written,
	}
}

struct ToolCalls {
	session: Arc<Session>,
	answers: tokio::sync::mpsc::UnboundedSender<Value>,
	/// Cancel triggers of the calls that run now, by request id.
	running: Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
}

/// The engine is gone or does not want the answers any more.
impl Drop for ToolCalls {
	fn drop(&mut self) {
		for (_, cancel) in self.running.lock().unwrap().drain() {
			cancel.send_replace(true);
		}
	}
}

impl ToolCalls {
	async fn read<R: AsyncRead + Unpin>(&self, lines: &mut Lines<BufReader<R>>) -> Result<()> {
		while let Some(line) = lines.next_line().await? {
			let message: Value = serde_json::from_str(&line).context("not a JSON message")?;
			let method = message["method"].as_str().unwrap_or_default();
			let params = &message["params"];
			let Some(id) = message.get("id").filter(|id| !id.is_null()) else {
				if method == "notifications/cancelled" {
					if let Some(cancel) = self.running.lock().unwrap().remove(&params["requestId"].to_string()) {
						cancel.send_replace(true);
					}
				}
				continue;
			};
			let answer = match method {
				"initialize" => Ok(json!({
					"protocolVersion": params["protocolVersion"].as_str().unwrap_or(PROTOCOL_VERSION),
					"capabilities": { "tools": {} },
					"serverInfo": { "name": "octomind", "version": env!("CARGO_PKG_VERSION") },
					"instructions": self.session.instructions,
				})),
				"ping" => Ok(json!({})),
				"tools/list" => Ok(self.session.tools.clone()),
				"tools/call" => {
					self.start(id.clone(), params);
					continue;
				}
				_ => Err((METHOD_NOT_FOUND, format!("method not found: {method}"))),
			};
			self.answers.send(answer_frame(id, answer))?;
		}
		Ok(())
	}

	/// Run a call on its own task, so a long one holds up neither the other calls nor
	/// its own cancellation.
	fn start(&self, id: Value, params: &Value) {
		let (cancel, cancelled) = watch::channel(false);
		let key = id.to_string();
		self.running.lock().unwrap().insert(key.clone(), cancel);
		let call = crate::mcp::McpToolCall {
			tool_name: params["name"].as_str().unwrap_or_default().to_string(),
			parameters: params.get("arguments").cloned().unwrap_or_else(|| json!({})),
			tool_id: uuid::Uuid::new_v4().to_string(),
		};
		let session = Arc::clone(&self.session);
		let answers = self.answers.clone();
		let running = Arc::clone(&self.running);
		tokio::spawn(async move {
			let answer = session.call(&call, cancelled).await;
			running.lock().unwrap().remove(&key);
			// Refused when the connection closed meanwhile: nobody waits for it.
			if answers.send(answer_frame(&id, answer)).is_err() {
				crate::log_debug!("The engine left before its call of {} ended", call.tool_name);
			}
		});
	}
}

impl Session {
	async fn call(
		&self,
		call: &crate::mcp::McpToolCall,
		cancelled: watch::Receiver<bool>,
	) -> std::result::Result<Value, (i64, String)> {
		let offered = self.tools["tools"]
			.as_array()
			.is_some_and(|tools| tools.iter().any(|tool| tool["name"] == call.tool_name.as_str()));
		if !offered {
			return Err((INVALID_PARAMS, format!("unknown tool: {}", call.tool_name)));
		}
		let executed = crate::session::context::with_session_id(
			self.id.clone(),
			crate::mcp::execute_tool_call(call, &self.config, Some(cancelled)),
		)
		.await;
		match executed {
			Ok((result, _)) => serde_json::to_value(result.result).map_err(|error| (INTERNAL_ERROR, error.to_string())),
			// The model can act on a failed tool, so it is a result and no protocol error.
			Err(error) => Ok(json!({
				"content": [{ "type": "text", "text": format!("{error:#}") }],
				"isError": true,
			})),
		}
	}
}

fn answer_frame(id: &Value, answer: std::result::Result<Value, (i64, String)>) -> Value {
	match answer {
		Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
		Err((code, message)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }),
	}
}

/// `octomind engine-tools`: carry an engine's MCP messages to the server that
/// started it, and the answers back.
pub async fn pipe() -> Result<()> {
	let address = std::env::var(ADDRESS_VARIABLE).with_context(|| format!("{ADDRESS_VARIABLE} is not set"))?;
	let token = std::env::var(TOKEN_VARIABLE).with_context(|| format!("{TOKEN_VARIABLE} is not set"))?;
	let mut server = TcpStream::connect(&address)
		.await
		.with_context(|| format!("no octomind server at {address}"))?;
	server.write_all(format!("{token}\n").as_bytes()).await?;
	let (mut from_server, mut to_server) = server.split();
	tokio::select! {
		sent = carry(tokio::io::stdin(), &mut to_server) => sent,
		received = carry(&mut from_server, tokio::io::stdout()) => received,
	}
}

/// Copy as the bytes come: a buffered copy would hold a message back.
async fn carry(mut from: impl AsyncRead + Unpin, mut to: impl AsyncWrite + Unpin) -> Result<()> {
	const CHUNK: usize = 16 * 1024;
	let mut chunk = vec![0; CHUNK];
	loop {
		let read = from.read(&mut chunk).await?;
		if read == 0 {
			return Ok(());
		}
		to.write_all(&chunk[..read]).await?;
		to.flush().await?;
	}
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;
