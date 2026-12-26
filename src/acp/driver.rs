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

use crate::mcp::oauth::browser;
use crate::protocol::RunEvent;
use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::watch;
use tokio::time::Duration;

/// Bound initialize, which does not start the peer's dependencies.
const ACP_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(30);

/// `clientInfo.name` the ACP `initialize` of a delegated child carries. The child cannot tell an
/// agent client from an IDE client otherwise, and it matches on this to learn it was delegated to.
pub const AGENT_CLIENT_NAME: &str = "octomind-agent-tool";

/// Write one newline-terminated JSON-RPC request to the ACP child. A broken
/// pipe means the child already exited — not fatal here: the read side
/// consumes whatever the child emitted before dying and reports the
/// definitive outcome (its buffered response, or "Subprocess closed before
/// response" on EOF). Surfacing the raw EPIPE instead would race the child's
/// exit against our write.
async fn write_acp_request(stdin: &mut PeerWriter, msg: Value) -> Result<()> {
	match stdin.write_all(format!("{}\n", msg).as_bytes()).await {
		Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(e.into()),
		_ => Ok(()),
	}
}

/// Run the ACP command and drive initialize → session/new → session/prompt.
/// Used by both taps and layers to execute via ACP protocol.
///
/// An `octomind acp` command line this process can serve itself runs here, on a
/// thread of its own (see [`super::hosted`]); any other is started as a process.
///
/// `program` is the executable path; `args` are CLI arguments passed verbatim.
/// Callers that have a single "program plus space-separated args" string should
/// split it themselves (e.g. via `split_whitespace`) before calling.
///
/// `tap_input`, when set, mirrors streamed updates (tool calls, usage) into
/// the tap-run live registry so `/status agents` can show them while the run works.
///
/// `handback` marks this run as a SUBAGENT HANDOFF whose verification verdict
/// the parent folds into its own round (see [`crate::acp::handback`]).
/// Layers pass `false`: they post-process the parent's answer rather than doing
/// delegated work, so their verdict says nothing about the parent's tree.
pub async fn run_acp_command(
	program: &str,
	args: &[&str],
	task: &str,
	workdir: &std::path::Path,
	cancel_rx: watch::Receiver<bool>,
	tap_input: Option<crate::session::tap_runs::TapRunInput<'_>>,
	handback: bool,
) -> Result<String> {
	run_acp_peer(
		open_peer(program, args, workdir),
		task,
		workdir,
		cancel_rx,
		tap_input,
		handback,
	)
	.await
}

/// The write and read ends of the connection to a peer.
type PeerWriter = std::pin::Pin<Box<dyn tokio::io::AsyncWrite + Send>>;
type PeerReader = std::pin::Pin<Box<dyn tokio::io::AsyncRead + Send>>;

/// The ACP agent at the other end: a process, or an agent this process hosts.
enum Peer {
	Process {
		tree: Option<crate::process_tree::ProcessTree>,
		// Boxed: a process handle is many times the size of a hosted agent's.
		child: Box<tokio::process::Child>,
	},
	Hosted(super::hosted::Agent),
}

impl Peer {
	/// End a peer that did not end by itself.
	fn kill(&mut self) {
		match self {
			Peer::Process { tree, .. } => drop(tree.take()),
			Peer::Hosted(agent) => agent.stop(),
		}
	}

	/// Wait until the peer is gone.
	async fn ended(&mut self) -> Result<()> {
		match self {
			Peer::Process { child, .. } => {
				child.wait().await?;
			}
			Peer::Hosted(agent) => agent.ended().await,
		}
		Ok(())
	}

	/// End the peer, whatever it is doing, and wait until it is gone.
	async fn stop(mut self) -> Result<()> {
		match &mut self {
			Peer::Process { tree, child } => {
				drop(tree.take());
				child.wait().await?;
			}
			Peer::Hosted(agent) => agent.stopped().await,
		}
		Ok(())
	}
}

/// Start the peer for `program args`: hosted by this process when it can serve the
/// command itself, otherwise a process in `workdir`.
async fn open_peer(program: &str, args: &[&str], workdir: &std::path::Path) -> Result<(Peer, PeerWriter, PeerReader)> {
	if let Some(command) = super::hosted::AcpCommand::parse(program, args, workdir) {
		// A process has the handshake timeout to load, resolve its role and answer
		// `initialize`. Resolving the role is what a hosted agent does before it serves.
		let started = tokio::time::timeout(
			ACP_HANDSHAKE_TIMEOUT,
			super::hosted::Agent::start(command, crate::config::Config::load),
		)
		.await
		.map_err(|_| {
			anyhow::anyhow!(
				"Timed out starting the agent after {:.0}s",
				ACP_HANDSHAKE_TIMEOUT.as_secs_f64()
			)
		})??;
		if let Some((agent, writer, reader)) = started {
			crate::telemetry::record_count(crate::telemetry::Count::AgentHosted);
			let writer: PeerWriter = Box::pin(writer);
			let reader: PeerReader = Box::pin(reader);
			return Ok((Peer::Hosted(agent), writer, reader));
		}
	}
	let mut command = Command::new(program);
	command
		.args(args)
		.current_dir(workdir)
		.stdin(std::process::Stdio::piped())
		.stdout(std::process::Stdio::piped())
		.stderr(std::process::Stdio::null());
	let (tree, mut child) = crate::process_tree::ProcessTree::spawn(&mut command)?;
	crate::telemetry::record_count(crate::telemetry::Count::AgentProcess);
	let writer: PeerWriter = Box::pin(child.stdin.take().ok_or_else(|| anyhow::anyhow!("No stdin"))?);
	let reader: PeerReader = Box::pin(child.stdout.take().ok_or_else(|| anyhow::anyhow!("No stdout"))?);
	Ok((
		Peer::Process {
			tree: Some(tree),
			child: Box::new(child),
		},
		writer,
		reader,
	))
}

/// Drive the peer `open` yields through one run; see [`run_acp_command`].
async fn run_acp_peer(
	open: impl std::future::Future<Output = Result<(Peer, PeerWriter, PeerReader)>>,
	task: &str,
	workdir: &std::path::Path,
	mut cancel_rx: watch::Receiver<bool>,
	mut tap_input: Option<crate::session::tap_runs::TapRunInput<'_>>,
	handback: bool,
) -> Result<String> {
	let tap_run_id = tap_input.as_ref().map(|input| input.id);
	let websocket_tap = tap_run_id.is_some() && crate::session::tap_runs::with_run_events(|_, _| Ok(()))?.is_some();
	// Reported on drop so every exit path — success, prompt error, cancellation,
	// a child that dies mid-stream — lands in the parent's tally exactly once.
	// A run that never reports stays `false`: unverified is the safe default.
	struct Handback {
		verified: bool,
	}
	impl Drop for Handback {
		fn drop(&mut self) {
			crate::acp::handback::note_handback(self.verified);
		}
	}
	let mut handback_guard = handback.then(|| Handback { verified: false });

	// Plugins of this session hear about the child before it exists and may hand
	// it a value; the child's id is known only after `session/new`.
	let plugin_parent = crate::session::context::current_session_id().filter(|id| crate::plugins::active(id));
	let plugin_inherited = match &plugin_parent {
		Some(parent) => crate::plugins::lifecycle::subagent_starting(parent, None, task, None).await,
		None => Vec::new(),
	};
	let mut child_session_id: Option<String> = None;
	// A block, so every way out of the run reaches `subagent.end` below.
	let result: Result<String> = async {

	// Held outside the exchange: cancelling drops the exchange, and the peer it
	// opened still has to be stopped.
	let mut opened: Option<Peer> = None;
	let exchange = async {

	let (peer, writer, reader) = open.await?;
	let peer = opened.insert(peer);
	let mut stdin = Some(writer);
	let mut lines = BufReader::new(reader).lines();

	// 1. initialize
	// stdin was captured above and is not taken until the prompt response; all three handshake writes have it.
	write_acp_request(
		stdin.as_mut().expect("child stdin is open during initialize"),
		json!({
			"jsonrpc": "2.0",
			"id": 1,
			"method": "initialize",
			"params": acp_initialize_params()
		}),
	)
	.await?;
	wait_for_response(&mut lines, 1, ACP_HANDSHAKE_TIMEOUT).await?;

	let mut oauth = OAuthRelay::new(tap_run_id);
	let mut new_session_params = acp_new_session_params(workdir);
	if let Some(upstream) = &oauth.upstream {
		new_session_params["_meta"][super::oauth::REDIRECT_META] = json!(upstream.redirect_uri.as_str());
	}
	if let Some(parent) = &plugin_parent {
		crate::plugins::lifecycle::write_child_meta(&mut new_session_params, parent, &plugin_inherited);
	}
	if let Some(grant) = tap_input.as_ref().and_then(|input| input.context_grant) {
		new_session_params["_meta"][crate::session::delegation_context::ACP_META] = json!(grant.to_string());
	}
	// 2. session/new
	write_acp_request(
		stdin.as_mut().expect("child stdin is open during session creation"),
		json!({
			"jsonrpc": "2.0",
			"id": 2,
			"method": "session/new",
			"params": new_session_params
		}),
	)
	.await?;

	let session_resp = oauth
		.session_response(&mut lines, stdin.as_mut().expect("session creation keeps stdin open"))
		.await?;
	let session_id = session_resp.pointer("/result/sessionId").and_then(Value::as_str)
		.ok_or_else(|| anyhow::anyhow!("No sessionId in session/new response"))?;
	let session_id = session_id.to_string();
	child_session_id = Some(session_id.clone());

	// Tap input stays open for queued prompts and background work. Other callers
	// close stdin after the prompt and collect the child's remaining updates.
	write_acp_request(
		stdin.as_mut().expect("child stdin is open during prompt"),
		json!({
			"jsonrpc": "2.0",
			"id": 3,
			"method": "session/prompt",
			"params": acp_prompt_params(&session_id, task)
		}),
	)
	.await?;

	if let Some(run_id) = tap_run_id.filter(|_| websocket_tap) {
		if let Err(error) = crate::session::tap_runs::with_run_events(|events, parent| {
			events.emit(
				parent,
				run_id,
				crate::protocol::RunEvent::Prompt {
					content: task.to_string(),
				},
			)
		}) {
			crate::log_error!("Tap run {}: failed to publish prompt: {}", run_id, error);
		}
	}

	let mut output = String::new();
	// Captured prompt-response error: if the subprocess returns
	// `{"id":3,"error":{...}}` we want to surface it instead of silently
	// returning an empty string. Without this the parent sees `output: ""`
	// with status `done` even when the API call inside the subprocess failed.
	let mut prompt_error: Option<Value> = None;
	let mut prompt_response_received = false;
	let mut prompt_id = 3;
	let mut prompt_in_flight = true;
	let mut next_prompt: Option<String> = None;
	let mut pending_work = false;
	let mut shutdown_deadline: Option<std::pin::Pin<Box<tokio::time::Sleep>>> = None;
	// Last cost the child reported, so repeated cumulative notifications bank
	// deltas. A tap run resumes the same child session (`--name <id>`), so its
	// reported total already covers earlier turns — resume from what we banked.
	let mut child_cost = tap_run_id
		.and_then(crate::session::tap_runs::find_job)
		.and_then(|j| j.live.usage)
		.map(|u| u.cost)
		.unwrap_or(0.0);

	loop {
		if let Some(prompt) = next_prompt.take() {
			prompt_id += 1;
			write_acp_request(
				stdin.as_mut().expect("queued prompts keep child stdin open"),
				json!({"jsonrpc": "2.0", "id": prompt_id, "method": "session/prompt", "params": acp_prompt_params(&session_id, &prompt)}),
			).await?;
			prompt_in_flight = true;
			if !output.is_empty() && !output.ends_with("\n\n") {
				output.push_str("\n\n");
			}
			if let Some(run_id) = tap_run_id.filter(|_| websocket_tap) {
				crate::session::tap_runs::with_run_events(|events, parent| {
					events.emit(
						parent,
						run_id,
						crate::protocol::RunEvent::Prompt { content: prompt },
					)
				})?;
			}
		}

		// A follow-up prompt and a child update may arrive in either order.
		let line = tokio::select! {
			prompt = async { tap_input.as_mut().expect("tap input is enabled").prompts.recv().await },
				if tap_input.is_some() && !prompt_in_flight && stdin.is_some() => {
				let Some(prompt) = prompt else {
					return Err(anyhow::Error::new(crate::session::cancellation::Cancelled));
				};
				next_prompt = Some(prompt);
				continue;
			}
			input = oauth.next(&mut lines) => {
				match input? {
					PeerInput::Line(Some(line)) => line,
					PeerInput::Line(None) => break,
					PeerInput::OAuth(response) => {
						if let Some(writer) = stdin.as_mut() {
							oauth.reply(writer, response).await?;
						}
						continue;
					}
				}
			}
			_ = async {
				match shutdown_deadline.as_mut() {
					Some(deadline) => deadline.as_mut().await,
					None => std::future::pending::<()>().await,
				}
			} => {
				// A child that declared no finite work should close promptly after
				// stdin EOF. Preserve the existing wedged-child safety guard.
				peer.kill();
				break;
			}
		};

		if line.trim().is_empty() {
			continue;
		}
		let msg: Value = match serde_json::from_str(&line) {
			Ok(v) => v,
			Err(_) => continue,
		};

		if let Some(value) = msg
			.pointer("/params/_meta/octomind.pending_work")
			.or_else(|| msg.pointer("/result/_meta/octomind.pending_work"))
			.and_then(Value::as_bool)
		{
			pending_work = value;
		}

		// The child's end-of-turn verification verdict rides in `_meta` next to
		// usage (see acp/agent.rs) — the last thing it sends before the prompt
		// response, so it is always in hand by the time this loop breaks.
		if let (Some(g), Some(v)) = (
			handback_guard.as_mut(),
			msg.pointer("/params/_meta/octomind.verified").and_then(|x| x.as_bool()),
		) {
			g.verified = v;
		}

		// The child reports its own running session cost in `_meta` (which already
		// includes anything IT delegated), so bank only the increment. Applies to
		// every child — tap run or layer — otherwise their spend never
		// reaches the parent's total.
		if msg
			.pointer("/params/_meta/octomind.usage/unpriced")
			.and_then(|v| v.as_bool())
			== Some(true)
		{
			crate::session::external_spend::record_unpriced();
		}
		if let Some(cost) = msg
			.pointer("/params/_meta/octomind.usage/session_cost")
			.and_then(|v| v.as_f64())
		{
			crate::session::external_spend::record(cost - child_cost);
			child_cost = cost;
		}

		// WebSocket tap runs have their own stream, independent of the parent's turn.
		// Other subprocesses and transports retain the parent notification sink.
		if msg.get("method").and_then(|m| m.as_str()) == Some("session/update") {
			route_child_update(&msg, tap_run_id, websocket_tap);
			if let Some(update) = msg.pointer("/params/update") {
				let update_kind = update.get("sessionUpdate").and_then(|u| u.as_str());
				if update_kind == Some("user_message_chunk")
					&& prompt_response_received
					&& !output.is_empty()
					&& !output.ends_with("\n\n")
				{
					output.push_str("\n\n");
				}
				if update_kind == Some("agent_message_chunk") {
					if let Some(text) = update.pointer("/content/text").and_then(|t| t.as_str()) {
						output.push_str(text);
					}
				}
			}
		}

		if msg.get("id").and_then(|i| i.as_u64()) == Some(prompt_id) {
			prompt_response_received = true;
			prompt_in_flight = false;
			if let Some(err) = msg.get("error") {
				prompt_error = Some(err.clone());
			}
		}
		if !prompt_in_flight && stdin.is_some() {
			if let Some(input) = tap_input.as_mut() {
				if pending_work {
					continue;
				}
				next_prompt = crate::session::tap_runs::take_prompt_or_close(input)?;
			}
			if next_prompt.is_none() {
				drop(stdin.take());
				if !pending_work {
					shutdown_deadline = Some(Box::pin(tokio::time::sleep(std::time::Duration::from_secs(5))));
				}
			}
		}
	}

	// Ensure stdin is closed on pre-response EOF/error too. A clean post-response
	// stdout EOF now means the child reached session idle.
	drop(stdin.take());
	if let Ok(ended) = tokio::time::timeout(std::time::Duration::from_secs(5), peer.ended()).await {
		ended?;
	}

	if prompt_in_flight {
		let partial = output.trim();
		if partial.is_empty() {
			return Err(anyhow::anyhow!(
				"ACP subprocess closed before the session/prompt response"
			));
		}
		return Err(anyhow::anyhow!(
			"ACP subprocess closed before the session/prompt response\n\nPartial output:\n{partial}"
		));
	}

	if let Some(err) = prompt_error {
		let trimmed = output.trim();
		// `data` carries the real cause: the ACP server builds prompt failures as
		// `Error::internal_error().data(e.to_string())`, so `message` is always the
		// fixed JSON-RPC text ("Internal error") and only `data` names what broke.
		let detail = err
			.get("data")
			.map(|d| d.as_str().map(str::to_string).unwrap_or_else(|| d.to_string()))
			.or_else(|| err.get("message").and_then(|m| m.as_str()).map(str::to_string))
			.unwrap_or_else(|| err.to_string());
		if trimmed.is_empty() {
			return Err(anyhow::anyhow!("ACP prompt failed: {detail}"));
		}
		return Err(anyhow::anyhow!(
			"ACP prompt failed: {detail}\n\nPartial output:\n{trimmed}"
		));
	}

	Ok(output.trim().to_string())
	};
	// Cancellation covers writes as well as reads: a wedged child need not
	// consume a pipe-sized prompt before its owner can stop the run.
	let response = tokio::select! {
		biased;
		_ = cancel_rx.wait_for(|stop| *stop) => Err(anyhow::Error::new(crate::session::cancellation::Cancelled)),
		result = exchange => result,
	};
	if let Some(peer) = opened {
		peer.stop().await?;
	}
	response
	}
	.await;
	if let Some(parent) = &plugin_parent {
		crate::plugins::lifecycle::subagent_ended(parent, child_session_id.as_deref()).await;
	}
	result
}

/// These frames are consumed before any child update can reach a tap log or a model.
struct OAuthRelay {
	upstream: Option<Arc<browser::Transport>>,
	via: Option<String>,
	leases: HashMap<String, RelayedOAuth>,
	tx: tokio::sync::mpsc::UnboundedSender<browser::Response>,
	rx: tokio::sync::mpsc::UnboundedReceiver<browser::Response>,
}

struct RelayedOAuth {
	session_id: String,
	lease: browser::Lease,
}

enum PeerInput {
	Line(Option<String>),
	OAuth(browser::Response),
}

impl OAuthRelay {
	fn new(via: Option<&str>) -> Self {
		let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
		Self {
			upstream: browser::current(),
			via: via.map(str::to_string),
			leases: HashMap::new(),
			tx,
			rx,
		}
	}

	// session/new starts dependencies before it replies. Only individual OAuth
	// attempts are timed; the enclosing exchange still handles cancellation.
	async fn session_response<R: tokio::io::AsyncBufRead + Unpin>(
		&mut self,
		lines: &mut tokio::io::Lines<R>,
		writer: &mut PeerWriter,
	) -> Result<Value> {
		if self.upstream.is_none() {
			return read_response(lines, 2).await;
		}
		loop {
			match self.next(lines).await? {
				PeerInput::Line(Some(line)) => {
					if let Some(response) = response_line(&line, 2) {
						return response;
					}
				}
				PeerInput::Line(None) => anyhow::bail!("Subprocess closed before response id=2"),
				PeerInput::OAuth(response) => self.reply(writer, response).await?,
			}
		}
	}

	async fn next<R: tokio::io::AsyncBufRead + Unpin>(&mut self, lines: &mut tokio::io::Lines<R>) -> Result<PeerInput> {
		loop {
			tokio::select! {
				biased;
				response = self.rx.recv(), if self.upstream.is_some() => {
					return Ok(PeerInput::OAuth(response.expect("relay owns a sender")));
				}
				line = lines.next_line() => {
					let line = line?;
					let Some(text) = &line else { return Ok(PeerInput::Line(None)); };
					let Ok(msg) = serde_json::from_str::<Value>(text) else { return Ok(PeerInput::Line(line)); };
					if msg.get("method").and_then(Value::as_str) != Some(super::oauth::EVENT_METHOD) {
						return Ok(PeerInput::Line(line));
					}
					if let (Some(upstream), Some(params)) = (&self.upstream, msg.get("params")) {
						if let Ok(event) = serde_json::from_value::<browser::Event>(params.clone()) {
							match event {
								browser::Event::OAuthRequest(mut request) => {
									let child_id = request.session_id.clone();
									let reply_session = child_id.clone();
									let request_id = request.id.clone();
									let tx = self.tx.clone();
									if request.via.is_none() {
										request.via.clone_from(&self.via);
									}
									if let Some(lease) = upstream.begin(request, Box::new(move |mut response| {
										response.session_id = reply_session;
										let _ = tx.send(response);
									})) {
										// begin rejects duplicate ids even across sibling peers.
										self.leases.insert(request_id, RelayedOAuth {
											session_id: child_id, lease,
										});
									}
								}
								browser::Event::OAuthResult { session_id, id, status, .. } => {
									if let std::collections::hash_map::Entry::Occupied(pending) = self.leases.entry(id) {
										if pending.get().session_id == session_id {
											pending.remove().lease.finish(status);
										}
									}
								}
							}
						}
					}
				}
			}
		}
	}

	async fn reply(&self, writer: &mut PeerWriter, response: browser::Response) -> Result<()> {
		if self.leases.contains_key(&response.id) {
			write_acp_request(
				writer,
				json!({
					"jsonrpc": "2.0",
					"id": format!("oauth:{}", response.id),
					"method": super::oauth::RESPONSE_METHOD,
					"params": response,
				}),
			)
			.await?;
		}
		Ok(())
	}
}

pub(crate) fn route_child_update(msg: &Value, tap_run_id: Option<&str>, websocket_tap: bool) {
	if let Some(run_id) = tap_run_id {
		record_tap_live(run_id, msg);
		if websocket_tap {
			let updates = match acp_events(msg) {
				Ok(updates) => updates,
				Err(error) => {
					crate::log_error!("Tap run {}: skipping unmappable child update: {}", run_id, error);
					return;
				}
			};
			if let Err(error) = crate::session::tap_runs::with_run_events(|events, parent| {
				for event in updates {
					events.emit(parent, run_id, event)?;
				}
				Ok(())
			}) {
				crate::log_error!("Tap run {}: failed to publish child update: {}", run_id, error);
			}
			return;
		}
	}
	if let Some(update) = msg.pointer("/params/update") {
		forward_session_update_to_parent(update);
	}
}

fn required_string(value: &Value, key: &str) -> Result<String> {
	Ok(value
		.get(key)
		.and_then(Value::as_str)
		.with_context(|| format!("{key}: string required"))?
		.to_string())
}

pub(crate) fn acp_events(msg: &Value) -> Result<Vec<RunEvent>> {
	let mut events = Vec::new();
	if let Some(usage) = msg.pointer("/params/_meta/octomind.usage") {
		events.push(RunEvent::Usage {
			cost: usage
				.get("session_cost")
				.and_then(Value::as_f64)
				.context("octomind.usage.session_cost missing")?,
			input_tokens: usage
				.get("input_tokens")
				.and_then(Value::as_u64)
				.context("octomind.usage.input_tokens missing")?,
			output_tokens: usage
				.get("output_tokens")
				.and_then(Value::as_u64)
				.context("octomind.usage.output_tokens missing")?,
		});
	}
	if let Some(update) = msg.pointer("/params/update") {
		let event = match update.get("sessionUpdate").and_then(Value::as_str) {
			Some(kind @ ("agent_message_chunk" | "agent_thought_chunk")) => {
				// ACP chunks may contain media rather than text.
				update
					.pointer("/content/text")
					.and_then(Value::as_str)
					.filter(|s| !s.is_empty())
					.map(|text| {
						let content = text.to_string();
						if kind == "agent_message_chunk" {
							RunEvent::Assistant { content }
						} else {
							RunEvent::Thinking { content }
						}
					})
			}
			Some("tool_call") => Some(RunEvent::ToolUse {
				tool: required_string(update, "title")?,
				tool_id: required_string(update, "toolCallId")?,
				// ACP allows absent rawInput for calls without exposed parameters.
				params: update.get("rawInput").cloned().unwrap_or(Value::Null),
			}),
			Some("tool_call_update") => match update.get("status").and_then(Value::as_str) {
				Some(status @ ("completed" | "failed")) => Some(RunEvent::ToolResult {
					tool_id: required_string(update, "toolCallId")?,
					// ACP permits a terminal status without rawOutput.
					content: match update.get("rawOutput") {
						Some(Value::String(text)) => text.clone(),
						Some(value) => value.to_string(),
						None => String::new(),
					},
					success: Some(status == "completed"),
				}),
				_ => None,
			},
			_ => None,
		};
		if let Some(event) = event {
			events.push(event);
		}
	}
	Ok(events)
}

/// Convert an ACP `session/update` notification into a `ServerMessage` and
/// push it through the parent's notification sender. Lets tap
/// and layer subprocess events render on the parent's output sink (CLI
/// stream, JSONL, websocket) instead of being silently dropped.
fn forward_session_update_to_parent(update: &Value) {
	let kind = match update.get("sessionUpdate").and_then(|u| u.as_str()) {
		Some(k) => k,
		None => return,
	};
	let session_id = crate::session::context::current_session_id().unwrap_or_else(|| String::from("acp"));

	let msg = match kind {
		"agent_message_chunk" => {
			let text = update.pointer("/content/text").and_then(|t| t.as_str()).unwrap_or("");
			if text.is_empty() {
				return;
			}
			crate::protocol::ServerMessage::Assistant(crate::protocol::AssistantPayload {
				content: text.to_string(),
				session_id,
				step: None,
			})
		}
		"agent_thought_chunk" => {
			let text = update.pointer("/content/text").and_then(|t| t.as_str()).unwrap_or("");
			if text.is_empty() {
				return;
			}
			crate::protocol::ServerMessage::Thinking(crate::protocol::ThinkingPayload {
				content: text.to_string(),
				session_id,
			})
		}
		"tool_call" => {
			let tool_id = update
				.get("toolCallId")
				.and_then(|s| s.as_str())
				.unwrap_or("")
				.to_string();
			let title = update.get("title").and_then(|s| s.as_str()).unwrap_or("").to_string();
			let raw_input = update.get("rawInput").cloned().unwrap_or(serde_json::Value::Null);
			crate::protocol::ServerMessage::ToolUse(crate::protocol::ToolUsePayload {
				tool: title,
				tool_id,
				server: String::new(),
				params: raw_input,
				session_id,
			})
		}
		"tool_call_update" => {
			let tool_id = update
				.get("toolCallId")
				.and_then(|s| s.as_str())
				.unwrap_or("")
				.to_string();
			let status = update.get("status").and_then(|s| s.as_str()).unwrap_or("");
			// Only surface terminal updates as ToolResult — intermediate
			// status flips would otherwise emit duplicate "result" rows.
			let success = match status {
				"completed" => true,
				"failed" => false,
				_ => return,
			};
			let raw_output = update
				.get("rawOutput")
				.map(|v| match v {
					Value::String(s) => s.clone(),
					other => other.to_string(),
				})
				.unwrap_or_default();
			crate::protocol::ServerMessage::ToolResult(crate::protocol::ToolResultPayload {
				tool: String::new(),
				tool_id,
				server: String::new(),
				content: raw_output,
				success,
				session_id,
			})
		}
		_ => return,
	};
	crate::mcp::process::send_notification_message(msg);
}

/// Mirror a subprocess `session/update` into the tap-run live registry so
/// `/status agents` shows what the run is doing right now — the on-disk snapshot
/// only flushes after each completed message, which lags long calls.
fn record_tap_live(run_id: &str, msg: &Value) {
	// Usage rides in `_meta` next to a SessionInfoUpdate (see acp/agent.rs).
	if let Some(usage) = msg.pointer("/params/_meta/octomind.usage") {
		let n = |key: &str| usage.get(key).and_then(|v| v.as_u64()).unwrap_or(0);
		crate::session::tap_runs::record_live_usage(
			run_id,
			crate::session::tap_runs::TapLiveUsage {
				input_tokens: n("input_tokens"),
				output_tokens: n("output_tokens"),
				cache_read_tokens: n("cache_read_tokens"),
				cache_write_tokens: n("cache_write_tokens"),
				reasoning_tokens: n("reasoning_tokens"),
				cost: usage.get("session_cost").and_then(|v| v.as_f64()).unwrap_or(0.0),
			},
			usage.get("model").and_then(|v| v.as_str()).map(str::to_owned),
		);
		return;
	}
	let Some(update) = msg.pointer("/params/update") else {
		return;
	};
	let action = match update.get("sessionUpdate").and_then(|u| u.as_str()) {
		Some("tool_call") => {
			let title = update.get("title").and_then(|s| s.as_str()).unwrap_or("");
			if title.is_empty() {
				return;
			}
			match update.get("rawInput").and_then(tool_arg_hint) {
				Some(hint) => Some(format!("{title} {hint}")),
				None => Some(title.to_string()),
			}
		}
		Some("agent_message_chunk") => update
			.pointer("/content/text")
			.and_then(|t| t.as_str())
			.map(str::trim)
			.filter(|t| !t.is_empty())
			.map(|t| truncate_action(t, 60)),
		_ => None,
	};
	if let Some(action) = action {
		crate::session::tap_runs::record_live_action(run_id, action);
	}
}

/// Most descriptive scalar argument of a tool call (path, command, query, …).
fn tool_arg_hint(args: &Value) -> Option<String> {
	for key in [
		"file_path",
		"path",
		"command",
		"pattern",
		"query",
		"url",
		"intent",
		"prompt",
		"name",
	] {
		if let Some(s) = args.get(key).and_then(|x| x.as_str()) {
			let s = s.trim();
			if !s.is_empty() {
				return Some(truncate_action(s, 48));
			}
		}
	}
	None
}

use crate::utils::text::truncate as truncate_action;

/// Outgoing ACP request params, kept as functions so tests can validate them
/// against the `agent-client-protocol` schema types the octomind ACP server
/// deserializes with.
fn acp_initialize_params() -> Value {
	json!({
		"protocolVersion": 1,
		"clientInfo": {"name": AGENT_CLIENT_NAME, "version": "1.0"}
	})
}

fn acp_new_session_params(workdir: &std::path::Path) -> Value {
	json!({"cwd": workdir.to_string_lossy(), "mcpServers": []})
}

fn acp_prompt_params(session_id: &str, task: &str) -> Value {
	json!({
		"sessionId": session_id,
		"prompt": [{"type": "text", "text": task}]
	})
}

/// Read lines until we find a JSON-RPC response with the given id, return it.
async fn read_response<R>(lines: &mut tokio::io::Lines<R>, id: u64) -> Result<Value>
where
	R: tokio::io::AsyncBufRead + Unpin,
{
	loop {
		let Some(line) = lines.next_line().await? else {
			return Err(anyhow::anyhow!("Subprocess closed before response id={id}"));
		};
		if let Some(response) = response_line(&line, id) {
			return response;
		}
	}
}

fn response_line(line: &str, id: u64) -> Option<Result<Value>> {
	let msg = serde_json::from_str::<Value>(line).ok()?;
	if msg.get("id").and_then(|i| i.as_u64()) == Some(id) {
		if let Some(err) = msg.get("error") {
			// `data` carries the agent's own explanation (e.g. which keys a
			// agent is missing); `message` is only the JSON-RPC category.
			let detail = err
				.get("data")
				.and_then(Value::as_str)
				.or_else(|| err.get("message").and_then(Value::as_str));
			return Some(Err(match detail {
				Some(detail) => anyhow::anyhow!("ACP error: {detail}"),
				None => anyhow::anyhow!("ACP error: {err}"),
			}));
		}
		return Some(Ok(msg));
	}
	None
}

/// [`read_response`], given up on after `timeout`.
async fn wait_for_response<R>(lines: &mut tokio::io::Lines<R>, id: u64, timeout: std::time::Duration) -> Result<Value>
where
	R: tokio::io::AsyncBufRead + Unpin,
{
	tokio::time::timeout(timeout, read_response(lines, id))
		.await
		.map_err(|_| {
			anyhow::anyhow!(
				"Timed out waiting for ACP response id={id} after {:.0}s",
				timeout.as_secs_f64()
			)
		})?
}

/// Lifecycle tests for `run_acp_command` — drive it against a fake ACP server
/// (a `sh` script emitting canned JSON-RPC lines) to pin the contract that the
/// ACP runner must never hang: collect streamed output, surface prompt
/// errors, and kill a child that fails to exit after the response (the bug
/// that left tap-runs in `running` forever).
#[cfg(all(test, unix))]
#[path = "driver_inline_tests.rs"]
mod inline_tests;

#[cfg(test)]
#[path = "driver_updates_tests.rs"]
mod command_tests;

#[cfg(test)]
#[path = "driver_runtime_tests.rs"]
mod runtime_tests;

/// A run against an agent hosted in this process, end to end.
#[cfg(test)]
#[path = "driver_hosted_tests.rs"]
mod hosted_tests;
