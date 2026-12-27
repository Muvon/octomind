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

//! OctomindAgent — implements the ACP Agent trait over Octomind's session infrastructure.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::schema::{
	AgentCapabilities, AuthMethod, AuthMethodAgent, AuthenticateRequest, AuthenticateResponse, AvailableCommand,
	AvailableCommandInput, AvailableCommandsUpdate, BlobResourceContents, CancelNotification, ClientRequest,
	ContentBlock, ContentChunk, CreateElicitationRequest, CreateElicitationResponse, Diff, ElicitationAction,
	ElicitationCapabilities, ElicitationFormMode, ElicitationSchema, ElicitationSessionScope, ElicitationUrlMode,
	EmbeddedResourceResource, ExtRequest, ExtResponse, Implementation, InitializeRequest, InitializeResponse,
	LoadSessionRequest, LoadSessionResponse, McpCapabilities, McpServer, Meta, NewSessionRequest, NewSessionResponse,
	PromptCapabilities, PromptRequest, PromptResponse, SessionInfoUpdate, SessionNotification, SessionUpdate,
	StopReason, ToolCall, ToolCallContent, ToolCallId, ToolCallLocation, ToolCallStatus, ToolCallUpdate,
	ToolCallUpdateFields, ToolKind, UnstructuredCommandInput,
};
use agent_client_protocol::v1::{ConnectionTo, Responder};
use agent_client_protocol::{ByteStreams, Client};
use base64::Engine as _;
use tokio::io::AsyncReadExt;
use tokio::sync::{mpsc, oneshot};
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};
use tokio_util::task::TaskTracker;

use crate::config::mcp::McpServerConfig;
use crate::config::{Config, ReasoningEffortConfig};
use crate::mcp::elicitation::Answerer;
use crate::protocol::ServerMessage;
use crate::session::cache_keepalive::{KeepaliveHandle, WaitKind};
use crate::session::cancellation::SessionCancellation;
use crate::session::chat::session::commands::CopyScope;
use crate::session::chat::session::{
	execute_api_call_and_process_response, prepare_for_api_call, run_pipe_if_enabled, setup_and_initialize_session,
	setup_system_prompt_and_cache, ChatSession, GenericSessionArgs,
};
use crate::session::output::{OutputMode, WebSocketSink};
use crate::{log_debug, log_error, log_info};

/// The one auth method we advertise: the `octomind login` device flow, driven
/// from `authenticate` because stdout carries JSON-RPC, not a terminal.
const LOGIN_AUTH_METHOD: &str = "octomind-login";

struct PromptInput {
	text: String,
	images: Vec<crate::session::image::ImageAttachment>,
	videos: Vec<crate::session::video::VideoAttachment>,
}

/// Bytes read from a linked file per token of remaining budget. It only bounds
/// the read before token truncation; tokenizer tokens rarely span more bytes.
const LINK_READ_BYTES_PER_TOKEN: usize = 16;

/// Embedded and linked resource text shares the cap every tool result gets
/// (`mcp_response_tokens_threshold`), so many small resources cannot bypass it.
fn inline_resource(uri: &str, text: &str, remaining_tokens: &mut usize, truncated: bool) -> String {
	let tokens = crate::session::estimate_tokens(text);
	let (shown, cut) = if tokens <= *remaining_tokens {
		*remaining_tokens -= tokens;
		(text.to_string(), truncated)
	} else {
		let shown = crate::session::truncate_to_tokens(text, *remaining_tokens);
		*remaining_tokens = 0;
		(shown, true)
	};
	// A resource can itself contain Markdown fences. Keep its contents inside ours.
	let fence = "`".repeat(shown.split(|c| c != '`').map(str::len).max().unwrap_or(0).max(2) + 1);
	let notice = if cut {
		"\n[ACP resource text truncated: mcp_response_tokens_threshold reached]"
	} else {
		""
	};
	format!("Resource: {uri}\n{fence}\n{shown}\n{fence}{notice}")
}

async fn read_resource_link(uri: &str, cwd: &Path, remaining_tokens: &mut usize) -> String {
	let result: anyhow::Result<String> = async {
		let url = url::Url::parse(uri)?;
		anyhow::ensure!(
			url.scheme() == "file"
				&& url.host_str().is_none_or(|host| host == "localhost")
				&& url.query().is_none()
				&& url.fragment().is_none(),
			"only local file:// links are supported"
		);
		let path = url.to_file_path().map_err(|_| anyhow::anyhow!("invalid file URI"))?;
		let root = tokio::fs::canonicalize(cwd).await?;
		let path = tokio::fs::canonicalize(path).await?;
		anyhow::ensure!(path.starts_with(root), "outside the session working directory");
		anyhow::ensure!(tokio::fs::metadata(&path).await?.is_file(), "not a regular file");
		if *remaining_tokens == 0 {
			return Ok(inline_resource(uri, "", remaining_tokens, true));
		}
		let max_bytes = remaining_tokens.saturating_mul(LINK_READ_BYTES_PER_TOKEN);
		let file = tokio::fs::File::open(path).await?;
		let mut bytes = Vec::new();
		file.take(max_bytes.saturating_add(1) as u64)
			.read_to_end(&mut bytes)
			.await?;
		let truncated = bytes.len() > max_bytes;
		// The bounded read may end partway through a UTF-8 character. Drop only
		// that incomplete suffix; malformed text within the prefix is rejected.
		let text = match std::str::from_utf8(&bytes) {
			Ok(text) => text,
			Err(error) if truncated && error.error_len().is_none() => {
				std::str::from_utf8(&bytes[..error.valid_up_to()])?
			}
			Err(error) => return Err(error.into()),
		};
		Ok(inline_resource(uri, text, remaining_tokens, truncated))
	}
	.await;
	match result {
		Ok(text) => text,
		Err(error) => format!("[ACP resource {uri} not included: {error}]"),
	}
}

async fn map_prompt_content(blocks: &[ContentBlock], cwd: &Path, max_tokens: usize) -> PromptInput {
	let mut text_parts = Vec::new();
	let mut images = Vec::new();
	let mut videos = Vec::new();
	// 0 disables the cap, as it does for tool results.
	let mut remaining_tokens = if max_tokens == 0 { usize::MAX } else { max_tokens };
	for block in blocks {
		match block {
			ContentBlock::Text(text) => text_parts.push(text.text.clone()),
			ContentBlock::Image(image) => {
				// Decoded only to read the header: the sent size is what the token
				// estimate prices. A header we cannot read keeps the cap estimate.
				let bytes = base64::engine::general_purpose::STANDARD.decode(&image.data).ok();
				images.push(crate::session::image::ImageAttachment {
					data: crate::session::image::ImageData::Base64(image.data.clone()),
					media_type: image.mime_type.clone(),
					source_type: crate::session::image::SourceType::Url,
					dimensions: bytes.as_deref().and_then(crate::session::image::dimensions_from_bytes),
					size_bytes: bytes.as_deref().map(|bytes| bytes.len() as u64),
				})
			}
			ContentBlock::Resource(resource) => match &resource.resource {
				EmbeddedResourceResource::TextResourceContents(text) => {
					text_parts.push(inline_resource(&text.uri, &text.text, &mut remaining_tokens, false));
				}
				EmbeddedResourceResource::BlobResourceContents(BlobResourceContents {
					blob,
					mime_type: Some(mime),
					..
				}) if mime.starts_with("video/") => videos.push(crate::session::video::VideoAttachment {
					data: crate::session::video::VideoData::Base64(blob.clone()),
					media_type: mime.clone(),
					source_type: crate::session::video::SourceType::Url,
					dimensions: None,
					size_bytes: None,
					duration_secs: None,
				}),
				_ => {}
			},
			ContentBlock::ResourceLink(link) => {
				text_parts.push(read_resource_link(&link.uri, cwd, &mut remaining_tokens).await);
			}
			_ => {} // Audio and non-video blobs remain unsupported.
		}
	}
	PromptInput {
		text: text_parts.join("\n"),
		images,
		videos,
	}
}

/// ACP agent implementation wrapping Octomind's session infrastructure.
///
/// Single-threaded (runs inside a `tokio::task::LocalSet`), so `Rc<RefCell<...>>` is safe.
pub struct OctomindAgent {
	/// Mutable: client-injected MCP servers are merged in on first new_session/load_session.
	config: Rc<RefCell<Config>>,
	role: String,
	/// Active sessions keyed by ACP session_id, paired with their working directory.
	sessions: Rc<RefCell<HashMap<String, (ChatSession, PathBuf)>>>,
	/// Per-session async exclusion locks. Both `prompt()` and the inbox monitor
	/// acquire this lock before removing the session from `sessions` for exclusive
	/// processing — otherwise a user prompt arriving while the inbox monitor is
	/// mid-API-call (or vice versa) would find the map empty and respond with
	/// `session not found`, which the client interprets as a disconnect.
	session_locks: super::SessionLocks,
	/// Active cancellation handles keyed by ACP session_id
	cancellations: Rc<RefCell<HashMap<String, SessionCancellation>>>,
	/// Prompt-cache keepalives for sessions idle in `sessions`, keyed by ACP
	/// session_id. Finished (with the session taken out of the map) before the
	/// next AI turn and on connection end.
	keepalives: Rc<RefCell<HashMap<String, KeepaliveHandle>>>,
	/// Connection back to the client — used to send session/update notifications.
	/// `ConnectionTo<Client>` is `Clone` and channel-backed, so notifications can be
	/// emitted from any task on the LocalSet (streaming forwarders, inbox monitor).
	conn: Rc<RefCell<Option<ConnectionTo<Client>>>>,
	oauth: std::sync::Arc<super::oauth::Peer>,
	/// Wakes graceful EOF shutdown after an inbox-driven turn changes whether
	/// the served sessions still own asynchronous work.
	idle_notify: Rc<tokio::sync::Notify>,
	/// Preferred session name for the next `new_session` (consumed once).
	pending_name: RefCell<Option<String>>,
	/// Resume target for the next `new_session` (consumed once).
	pending_resume: RefCell<Option<String>>,
	/// Whether the next `new_session` should resume the most recent session (consumed once).
	pending_resume_recent: RefCell<bool>,
	/// Model override applied to every session (new and loaded).
	model: Option<String>,
	/// Reasoning effort override applied to every session (new and loaded).
	reasoning_effort: Option<crate::config::ReasoningEffortConfig>,
	/// Read-only and copy flags of every session this process creates.
	mode: crate::session::context::SessionMode,
	/// The role's dependency scripts until they have run. They run with the first session, not
	/// before `initialize` is answered: an install can take minutes.
	pending_deps: tokio::sync::Mutex<Option<crate::agent::deps::RoleDeps>>,
	/// Set when the role failed to start; every session request answers with it.
	startup_error: Option<String>,
	/// What the client advertised for elicitation in `initialize`; default until then.
	elicitation_support: Cell<ElicitationSupport>,
}

impl OctomindAgent {
	pub fn new(config: Config, role: String, options: crate::acp::AcpRunOptions) -> Self {
		Self {
			config: Rc::new(RefCell::new(config)),
			role,
			sessions: Rc::new(RefCell::new(HashMap::new())),
			session_locks: Rc::new(RefCell::new(HashMap::new())),
			cancellations: Rc::new(RefCell::new(HashMap::new())),
			keepalives: Rc::new(RefCell::new(HashMap::new())),
			conn: Rc::new(RefCell::new(None)),
			oauth: Default::default(),
			idle_notify: Rc::new(tokio::sync::Notify::new()),
			pending_name: RefCell::new(options.name),
			pending_resume: RefCell::new(options.resume),
			pending_resume_recent: RefCell::new(options.resume_recent),
			model: options.model,
			reasoning_effort: options.reasoning_effort,
			mode: options.mode,
			pending_deps: tokio::sync::Mutex::new(Some(options.deps)),
			startup_error: options.startup_error,
			elicitation_support: Cell::new(ElicitationSupport::default()),
		}
	}

	/// One telemetry row per session this agent served, recorded when the client
	/// disconnects — an ACP session lives as long as the editor keeps us open, so
	/// that disconnect is its only real end boundary.
	///
	/// Each row has what was counted under its session's id. An agent process ends
	/// with its sessions, so its last row is the process's: it also takes what was
	/// counted outside any session. A hosted agent leaves that to its host's row.
	pub fn record_telemetry(&self) {
		let (sandbox, mcp_servers) = {
			let config = self.config.borrow();
			(config.sandbox, config.mcp.servers.len() as u32)
		};
		let sessions = self.sessions.borrow();
		let process_row = (!super::hosted::on_agent_thread()).then(|| sessions.len().saturating_sub(1));
		for (index, (session_id, (chat_session, _))) in sessions.iter().enumerate() {
			crate::telemetry::record_session(crate::telemetry::SessionEnd {
				kind: "acp",
				failure: None,
				spending_stop: chat_session.spending_stop.is_some(),
				resumed: chat_session.was_resumed,
				sandbox,
				mcp_servers,
				info: &chat_session.session.info,
				scope: if process_row == Some(index) {
					crate::telemetry::SessionScope::Process { since: None }
				} else {
					crate::telemetry::SessionScope::Served {
						session_id,
						since: chat_session.loaded_at,
					}
				},
			});
		}
	}

	/// Stop whatever each session is running. A hosted agent calls this when it ends:
	/// the process lives on, and work a session started on another thread would too.
	pub(super) fn cancel_sessions(&self) {
		for cancellation in self.cancellations.borrow().values() {
			cancellation.shutdown();
		}
	}

	/// Connection ended: stop every idle-session keepalive and bill its pings to
	/// the session before telemetry reads them. The wait never got its answer,
	/// so it is not recorded.
	async fn finish_keepalives(&self) {
		let handles: Vec<_> = self.keepalives.borrow_mut().drain().collect();
		for (session_id, handle) in handles {
			// A handle exists only while its session sits idle in the map.
			let entry = self.sessions.borrow_mut().remove(&session_id);
			let Some((mut chat_session, cwd)) = entry else {
				log_debug!("ACP: keepalive for {} outlived its session", session_id);
				continue;
			};
			handle.finish(&mut chat_session, false).await;
			if let Err(e) = chat_session.save() {
				log_debug!("ACP: failed to save session after keepalive: {}", e);
			}
			self.sessions.borrow_mut().insert(session_id, (chat_session, cwd));
		}
	}

	/// Connection ended: tell each session's plugins, as the interactive path
	/// does when it exits. The session is saved after their answer is booked.
	async fn end_plugin_sessions(&self) {
		let session_ids: Vec<String> = self.sessions.borrow().keys().cloned().collect();
		for session_id in session_ids {
			let entry = self.sessions.borrow_mut().remove(&session_id);
			let Some((mut chat_session, cwd)) = entry else {
				continue;
			};
			crate::plugins::lifecycle::session_ended(&mut chat_session, crate::plugins::lifecycle::REASON_EXIT).await;
			self.sessions.borrow_mut().insert(session_id, (chat_session, cwd));
		}
	}

	/// Inject the client connection once the ACP event loop starts serving. Supplied
	/// by the `with_spawned` runner, which hands us a long-lived `ConnectionTo<Client>`.
	pub fn set_connection(&self, conn: ConnectionTo<Client>) {
		*self.conn.borrow_mut() = Some(conn);
	}

	/// Wait until every served session has delivered all asynchronous
	/// work. Called only after stdin EOF, so no new client prompt can race the
	/// idle decision; inbox-driven turns remain active through their monitors.
	async fn wait_until_idle(&self) {
		loop {
			let notified = self.idle_notify.notified();
			tokio::pin!(notified);
			notified.as_mut().enable();

			// An active prompt temporarily removes its ChatSession from `sessions`
			// while holding its lock. Include lock keys so EOF can never declare the
			// whole process idle in that interval.
			let mut session_ids: Vec<String> = self.sessions.borrow().keys().cloned().collect();
			for session_id in self.session_locks.borrow().keys() {
				if !session_ids.contains(session_id) {
					session_ids.push(session_id.clone());
				}
			}
			let mut all_idle = true;
			for session_id in session_ids {
				let lock = self
					.session_locks
					.borrow_mut()
					.entry(session_id.clone())
					.or_default()
					.clone();
				let _guard = lock.lock().await;
				let pending = crate::session::context::with_session_id(session_id, async {
					crate::session::has_pending_async_work()
				})
				.await;
				if pending {
					all_idle = false;
					break;
				}
			}

			if all_idle {
				return;
			}
			notified.await;
		}
	}

	/// Get or create the exclusion lock for a session.
	/// Returns an `Rc<Mutex>` so callers can `lock().await` outside the RefCell borrow.
	fn session_lock(&self, session_id: &str) -> Rc<tokio::sync::Mutex<()>> {
		self.session_locks
			.borrow_mut()
			.entry(session_id.to_string())
			.or_default()
			.clone()
	}

	/// The role's startup failure as a protocol error, if it failed.
	fn startup_failure(&self) -> agent_client_protocol::Result<()> {
		match &self.startup_error {
			Some(message) => Err(agent_client_protocol::Error::internal_error().data(message.clone())),
			None => Ok(()),
		}
	}

	/// Run the role's dependency scripts unless they already ran. A failed install refuses this
	/// session request with the reason and is tried again by the next one: the scripts are
	/// idempotent, and what failed may have been the network.
	async fn install_deps(&self) -> agent_client_protocol::Result<()> {
		let mut pending = self.pending_deps.lock().await;
		let Some(deps) = pending.as_ref() else {
			return Ok(());
		};
		deps.run(None).await.map_err(|error| {
			agent_client_protocol::Error::internal_error()
				.data(format!("Agent '{}' cannot start: {error:#}", self.role))
		})?;
		*pending = None;
		Ok(())
	}

	/// Build session args for a new ACP session, consuming the one-shot CLI overrides.
	fn build_new_session_args(&self) -> GenericSessionArgs {
		GenericSessionArgs {
			role: self.role.clone(),
			mode: "websocket".into(),
			name: self.pending_name.borrow_mut().take(),
			resume: self.pending_resume.borrow_mut().take(),
			resume_recent: std::mem::replace(&mut *self.pending_resume_recent.borrow_mut(), false),
			model: self.model.clone(),
			reasoning_effort: self.reasoning_effort,
			readonly: self.mode.readonly,
			..Default::default()
		}
	}

	/// Build session args for an explicit `load_session` (resume by client-supplied id).
	fn build_load_session_args(&self, session_id: String) -> GenericSessionArgs {
		GenericSessionArgs {
			resume: Some(session_id),
			role: self.role.clone(),
			mode: "websocket".into(),
			model: self.model.clone(),
			reasoning_effort: self.reasoning_effort,
			readonly: self.mode.readonly,
			..Default::default()
		}
	}
}

/// Run `work` under the session id `scope` when there is one. A hosted agent knows the
/// id of its session before the session exists (see [`super::hosted`]), and what is set
/// up first — the role's tool map, the session's directory — is kept by session id. Left
/// outside a session, it would land in the process-wide state of the host.
async fn in_scope<T>(scope: Option<&String>, work: impl std::future::Future<Output = T>) -> T {
	match scope {
		Some(scope) => crate::session::context::with_session_id(scope.clone(), work).await,
		None => work.await,
	}
}

// Keep the session's MCP overlay, but honor the agent-wide /loglevel command.
pub(super) fn request_config(shared: &Config, session: Option<&Config>, role: &str) -> Config {
	let base = session.unwrap_or(shared);
	let mut config = base.reloaded(role).unwrap_or_else(|| base.clone());
	if let Some(level) = &shared.runtime_log_level {
		config.set_log_level_override(level.clone());
	}
	config
}

/// Convert ACP MCP server list into McpServerConfig entries and inject them into a config snapshot.
///
/// Returns a modified clone of `base_config` with the injected servers merged in.
/// `self.config` is never mutated — injected servers are scoped to the session only.
fn build_config_with_injected_servers(base_config: &Config, role: &str, servers: &[McpServer]) -> Config {
	let mut config = base_config.clone();
	for server in servers {
		let server_config = match server {
			McpServer::Stdio(s) => {
				let args: Vec<String> = s.args.iter().map(|a| a.to_string()).collect();
				McpServerConfig::stdin(&s.name, s.command.to_string_lossy().as_ref(), args, 30, vec![])
			}
			McpServer::Http(s) => McpServerConfig::http(&s.name, &s.url, 30, vec![]),
			McpServer::Sse(s) => {
				// SSE is not a supported transport in our MCP stack — skip
				log_info!("ACP: skipping SSE MCP server '{}' (not supported)", s.name);
				continue;
			}
			_ => {
				log_info!("ACP: skipping unknown MCP server transport (not supported)");
				continue;
			}
		};
		let name = server_config.name().to_string();
		if !config.mcp.servers.iter().any(|s| s.name() == name) {
			config.mcp.servers.push(server_config);
		}
		if let Some(role_entry) = config.role_map.get_mut(role) {
			if !role_entry.mcp.server_refs.contains(&name) {
				role_entry.mcp.server_refs.push(name);
			}
		}
	}
	config
}

fn usage_notification(session: &mut ChatSession, session_id: &str) -> SessionNotification {
	let usage = crate::session::chat::response::session_cost_payload(session, session_id.to_owned());
	let model = session.session.info.model.clone();
	let mut meta = serde_json::Map::new();
	meta.insert(
		"octomind.usage".to_owned(),
		serde_json::json!({
			"session_tokens": usage.session_tokens,
			"session_cost": usage.session_cost,
			"unpriced": usage.unpriced,
			"input_tokens": usage.input_tokens,
			"output_tokens": usage.output_tokens,
			"cache_read_tokens": usage.cache_read_tokens,
			"cache_write_tokens": usage.cache_write_tokens,
			"reasoning_tokens": usage.reasoning_tokens,
			"supervisor_accounting": usage.supervisor_accounting,
			"model": model,
		}),
	);
	SessionNotification::new(
		std::sync::Arc::<str>::from(session_id),
		SessionUpdate::SessionInfoUpdate(SessionInfoUpdate::new()),
	)
	.meta(meta)
}

pub(super) fn notify_usage(conn: Option<&ConnectionTo<Client>>, session_id: &str, session: &mut ChatSession) {
	let notification = usage_notification(session, session_id);
	if let Some(conn) = conn {
		if let Err(error) = conn.send_notification(notification) {
			log_error!("ACP: failed to send usage notification: {}", error);
		}
	}
}

fn reload_notification(session_id: &str, text: String) -> SessionNotification {
	SessionNotification::new(
		std::sync::Arc::<str>::from(session_id),
		SessionUpdate::AgentThoughtChunk(ContentChunk::new(format!("{text}\n").into())),
	)
}

pub(super) fn notify_reload(conn: Option<&ConnectionTo<Client>>, session_id: &str, notice: Option<String>) {
	if let (Some(conn), Some(text)) = (conn, notice) {
		if let Err(error) = conn.send_notification(reload_notification(session_id, text)) {
			log_error!("ACP: failed to send config reload notification: {}", error);
		}
	}
}

/// Parameter names tools use for the file a call works on.
const PATH_KEYS: &[&str] = &["path", "file", "filepath", "file_path", "filename", "file_name"];
/// Parameter names for a list of such files.
const PATH_LIST_KEYS: &[&str] = &["paths", "files"];
/// Parameter names for a line in that file.
const LINE_KEYS: &[&str] = &["line", "start_line", "startLine", "offset", "line_number", "lineNumber"];
/// Parameter names for the text an edit removes. `old_text` is octofs's name before its
/// 2026-12 rename to `old_str`: deprecated, kept for servers and sessions that still send it.
const OLD_TEXT_KEYS: &[&str] = &["old_str", "old_string", "old_text"];
/// Parameter names for the text an edit puts in its place; `new_text` is deprecated the same way.
const NEW_TEXT_KEYS: &[&str] = &["new_str", "new_string", "new_text"];

/// ACP `ToolKind` of one call, from metadata the runtime already holds: the
/// command shape read off the tool's schema and its MCP `readOnlyHint`. No
/// tool names. A tool that may write counts as an edit only when the call
/// names a file: `readOnlyHint: false` also covers tools that send, schedule
/// or store, and those edit no file.
fn tool_kind(tool_name: &str, names_file: bool) -> ToolKind {
	if crate::mcp::tool_shape::executes_free_form_command(tool_name) {
		return ToolKind::Execute;
	}
	match crate::mcp::tool_shape::tool_read_only_hint(tool_name) {
		Some(true) => ToolKind::Read,
		Some(false) if names_file => ToolKind::Edit,
		_ => ToolKind::Other,
	}
}

/// First string found under any of `keys`.
fn string_param<'a>(params: &'a serde_json::Value, keys: &[&str]) -> Option<&'a str> {
	keys.iter().find_map(|key| params.get(*key)?.as_str())
}

/// ACP file paths are absolute, while tools take them relative to the
/// session's working directory. A session with no registered directory leaves
/// the path as the tool received it.
fn absolute_path(path: &str, session_id: &str) -> PathBuf {
	let path = Path::new(path);
	if path.is_absolute() {
		return path.to_path_buf();
	}
	match crate::session::context::get_current_workdir(&session_id.to_string()) {
		Some(workdir) => workdir.join(path),
		None => path.to_path_buf(),
	}
}

/// Files a call's input names, with the line when the input gives one.
fn extract_locations(params: &serde_json::Value, session_id: &str) -> Vec<ToolCallLocation> {
	let line = LINE_KEYS.iter().find_map(|key| {
		let value = params.get(*key)?;
		let line = value.as_u64().or_else(|| value.as_str()?.parse().ok())?;
		u32::try_from(line).ok()
	});
	let single = PATH_KEYS.iter().filter_map(|key| params.get(*key)?.as_str());
	let listed = PATH_LIST_KEYS
		.iter()
		.filter_map(|key| params.get(*key)?.as_array())
		.flatten()
		.filter_map(|item| item.as_str());
	// Edit lists name their file once per item instead of at the top level, so
	// the call's locations — and with them its kind — must come from the items.
	let item_paths = params
		.as_object()
		.into_iter()
		.flat_map(|fields| fields.values())
		.filter_map(|value| value.as_array())
		.flatten()
		.filter_map(|item| item.as_object())
		.flat_map(|item| PATH_KEYS.iter().filter_map(move |key| item.get(*key)?.as_str()));
	let mut seen = std::collections::HashSet::new();
	single
		.chain(listed)
		.chain(item_paths)
		.filter(|path| !path.is_empty())
		.filter(|path| seen.insert((*path).to_string()))
		.map(|path| ToolCallLocation::new(absolute_path(path, session_id)).line(line))
		.collect()
}

/// Diffs an edit call spells out in its input: the text to remove and the text
/// that replaces it, beside the file they apply to. The pair sits at the top
/// level or once per item in a list of edits; an item that names no file uses
/// the call's. A call without such a pair (a line-addressed edit, a whole-file
/// write) yields none, because a diff with no old text tells the client the
/// file is new.
fn edit_diffs(params: &serde_json::Value, session_id: &str) -> Vec<ToolCallContent> {
	let call_path = string_param(params, PATH_KEYS);
	let listed = params
		.as_object()
		.into_iter()
		.flat_map(|fields| fields.values())
		.filter_map(|value| value.as_array())
		.flatten();
	std::iter::once(params)
		.chain(listed)
		.filter_map(|edit| {
			let path = string_param(edit, PATH_KEYS)
				.or(call_path)
				.filter(|path| !path.is_empty())?;
			let old_text = string_param(edit, OLD_TEXT_KEYS)?;
			let new_text = string_param(edit, NEW_TEXT_KEYS)?;
			Some(ToolCallContent::Diff(
				Diff::new(absolute_path(path, session_id), new_text).old_text(old_text.to_string()),
			))
		})
		.collect()
}

/// The ACP tool call that announces a tool use. Beside the raw input it tells
/// the client what the call is (`kind`), which files it works on (`locations`)
/// and, for an edit, what changes (`content`). The diff comes from the input:
/// a tool result is the tool's own report, not the text it wrote.
fn tool_call_for(tool_use: &crate::protocol::ToolUsePayload) -> ToolCall {
	let locations = extract_locations(&tool_use.params, &tool_use.session_id);
	let kind = tool_kind(&tool_use.tool, !locations.is_empty());
	let content = if kind == ToolKind::Edit {
		edit_diffs(&tool_use.params, &tool_use.session_id)
	} else {
		Vec::new()
	};
	ToolCall::new(tool_use.tool_id.clone(), tool_use.tool.clone())
		.kind(kind)
		.status(ToolCallStatus::InProgress)
		.raw_input(tool_use.params.clone())
		.locations(locations)
		.content(content)
}

/// Translate an internal `ServerMessage` (the protocol shared with the WebSocket
/// server) into an ACP `SessionUpdate` for forwarding to the client. Returns
/// `None` for messages that have no ACP equivalent (e.g. Cost — sent separately).
fn translate_server_message_to_acp(msg: ServerMessage) -> Option<SessionUpdate> {
	match msg {
		ServerMessage::Assistant(p) => Some(SessionUpdate::AgentMessageChunk(ContentChunk::new(p.content.into()))),
		ServerMessage::Thinking(p) => Some(SessionUpdate::AgentThoughtChunk(ContentChunk::new(p.content.into()))),
		ServerMessage::ToolUse(p) => Some(SessionUpdate::ToolCall(tool_call_for(&p))),
		ServerMessage::ToolResult(p) => {
			let status = if p.success {
				ToolCallStatus::Completed
			} else {
				ToolCallStatus::Failed
			};
			// Restore the title: a progress heartbeat may have replaced it with
			// its liveness message while the call was running.
			let upd = ToolCallUpdate::new(
				p.tool_id.clone(),
				ToolCallUpdateFields::new()
					.status(status)
					.title(p.tool.clone())
					.raw_output(
						serde_json::from_str::<serde_json::Value>(&p.content)
							.unwrap_or(serde_json::Value::String(p.content)),
					),
			);
			Some(SessionUpdate::ToolCallUpdate(upd))
		}
		// ACP has no progress primitive — liveness belongs to the tool call the
		// notification came from, so it renders as a title patch on that call.
		ServerMessage::McpNotification(p) => {
			let tool_id = p.tool_id?;
			let message = p.params.get("message").and_then(|m| m.as_str())?;
			let upd = ToolCallUpdate::new(
				tool_id,
				ToolCallUpdateFields::new().title(format!("[{}] {}", p.server, message)),
			);
			Some(SessionUpdate::ToolCallUpdate(upd))
		}
		// ACP has no notice primitive either; a provider retry is the agent's own
		// progress, so it reads as a thought rather than vanishing.
		ServerMessage::Retry(p) => Some(SessionUpdate::AgentThoughtChunk(ContentChunk::new(
			format!("{}\n", p.message).into(),
		))),
		_ => None,
	}
}

/// Which MCP elicitation modes the connected client can render, fixed by its `initialize` capabilities.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ElicitationSupport {
	form: bool,
	url: bool,
}

impl ElicitationSupport {
	fn from_capabilities(capabilities: Option<&ElicitationCapabilities>) -> Self {
		Self {
			form: capabilities.is_some_and(|c| c.form.is_some()),
			url: capabilities.is_some_and(|c| c.url.is_some()),
		}
	}

	/// Without form rendering nobody can answer, so the session declines elicitations.
	fn answerer(self) -> Option<Answerer> {
		self.form.then_some(Answerer::Client)
	}
}

/// MCP elicitation params -> ACP `elicitation/create`, scoped to the session and (when known) the tool call;
/// ACP tool-call ids are octomind tool ids (see `translate_server_message_to_acp`).
/// `Err` is the action to answer with at once: a mode the client cannot render is declined, a schema that does not
/// convert cancels the call.
fn elicitation_request(
	session_id: &str,
	tool_id: Option<String>,
	params: rmcp::model::ElicitRequestParams,
	support: ElicitationSupport,
) -> Result<CreateElicitationRequest, rmcp::model::ElicitationAction> {
	use rmcp::model::{ElicitRequestParams, ElicitationAction as McpAction};
	let scope = ElicitationSessionScope::new(session_id.to_owned()).tool_call_id(tool_id.map(ToolCallId::new));
	match params {
		ElicitRequestParams::FormElicitationParams {
			message,
			requested_schema,
			..
		} if support.form => {
			// Both sides model the same JSON Schema subset, so the wire form is the bridge.
			let schema = serde_json::to_value(&requested_schema)
				.and_then(serde_json::from_value::<ElicitationSchema>)
				.map_err(|e| {
					log_error!("ACP: elicitation schema not representable: {}", e);
					McpAction::Cancel
				})?;
			Ok(CreateElicitationRequest::new(
				ElicitationFormMode::new(scope, schema),
				message,
			))
		}
		ElicitRequestParams::UrlElicitationParams {
			message,
			url,
			elicitation_id,
			..
		} if support.url => Ok(CreateElicitationRequest::new(
			ElicitationUrlMode::new(scope, elicitation_id, url),
			message,
		)),
		_ => Err(McpAction::Decline),
	}
}

/// ACP response -> MCP result. Accepted content passes through; an action we do not know is not an answer,
/// so it ends the call like a cancel.
fn elicitation_result(response: CreateElicitationResponse) -> rmcp::model::ElicitResult {
	use rmcp::model::{ElicitResult, ElicitationAction as McpAction};
	match response.action {
		ElicitationAction::Accept(accept) => {
			let result = ElicitResult::new(McpAction::Accept);
			match accept.content {
				Some(content) => {
					result.with_content(serde_json::to_value(content).expect("form content is plain JSON"))
				}
				None => result,
			}
		}
		ElicitationAction::Decline => ElicitResult::new(McpAction::Decline),
		_ => ElicitResult::new(McpAction::Cancel),
	}
}

fn answer_elicitation(session_id: &str, id: &str, result: rmcp::model::ElicitResult) {
	if !crate::mcp::elicitation::resolve(session_id, id, result) {
		log_debug!(
			"ACP: elicitation {} for session {} is no longer pending",
			id,
			session_id
		);
	}
}

/// Forward-task hook run before translation: an elicitation is not a `session/update`, it is a request the
/// client must answer. It goes out on its own task so the forward loop keeps streaming while the user
/// answers. Returns the message back when it is anything else.
fn intercept_elicitation(
	msg: ServerMessage,
	conn: Option<&ConnectionTo<Client>>,
	support: ElicitationSupport,
) -> Option<ServerMessage> {
	use rmcp::model::{ElicitResult, ElicitationAction as McpAction};
	let ServerMessage::Elicitation(payload) = msg else {
		return Some(msg);
	};
	let (session_id, id) = (payload.session_id, payload.id);
	let Some(conn) = conn else {
		answer_elicitation(&session_id, &id, ElicitResult::new(McpAction::Decline));
		return None;
	};
	let request = match elicitation_request(&session_id, payload.tool_id, payload.params, support) {
		Ok(request) => request,
		Err(action) => {
			answer_elicitation(&session_id, &id, ElicitResult::new(action));
			return None;
		}
	};
	let conn = conn.clone();
	tokio::task::spawn_local(async move {
		let result = match conn.send_request(request).block_task().await {
			Ok(response) => elicitation_result(response),
			Err(e) => {
				log_error!("ACP: elicitation request failed: {}", e);
				ElicitResult::new(McpAction::Cancel)
			}
		};
		answer_elicitation(&session_id, &id, result);
	});
	None
}

#[cfg(test)]
#[path = "agent_tests.rs"]
mod tests;

/// Build the list of available slash commands to advertise to ACP clients.
///
/// Command names are sent WITHOUT the leading `/` — the client prepends it when displaying.
fn build_available_commands() -> Vec<AvailableCommand> {
	let unstructured = |hint: &str| AvailableCommandInput::Unstructured(UnstructuredCommandInput::new(hint));

	// Derived from the parsers' own lists so the hints cannot drift from what
	// the handlers accept.
	let copy_hint = format!("[{}]", CopyScope::ALL.map(CopyScope::name).join("|"));
	let effort_hint = format!("[{}]", ReasoningEffortConfig::ALL.map(|level| level.as_str()).join("|"));
	let context_hint = format!("[{}]", crate::session::chat::context_filters().join("|"));

	vec![
		AvailableCommand::new("help", "Show available commands"),
		AvailableCommand::new("role", "View or change current role").input(unstructured("<role_name>")),
		AvailableCommand::new("model", "View or change current AI model").input(unstructured("<provider:model>")),
		AvailableCommand::new("done", "Compress the conversation now to free up context"),
		AvailableCommand::new("info", "Display token and cost breakdown for this session"),
		AvailableCommand::new("clear", "Clear the screen"),
		AvailableCommand::new("copy", "Copy last response to clipboard").input(unstructured(&copy_hint)),
		AvailableCommand::new("context", "Display session context").input(unstructured(&context_hint)),
		AvailableCommand::new("list", "List all available sessions").input(unstructured("[page]")),
		AvailableCommand::new("new", "Start a new session").input(unstructured("[title]")),
		AvailableCommand::new("rename", "Rename the current session").input(unstructured("[title]")),
		AvailableCommand::new("reply", "Re-send a previous user message").input(unstructured("[N|words]")),
		AvailableCommand::new("run", "Execute a command layer").input(unstructured("<command_name>")),
		AvailableCommand::new("workflow", "Execute a workflow").input(unstructured("<workflow_name> [input]")),
		AvailableCommand::new("mcp", "MCP server management")
			.input(unstructured("[info|list|full|health|dump|validate]")),
		AvailableCommand::new("plan", "Display current supervisor-owned plan"),
		AvailableCommand::new("prompt", "Manage prompt templates").input(unstructured("[template_name]")),
		AvailableCommand::new("image", "Attach image to next message").input(unstructured("<path>")),
		AvailableCommand::new("video", "Attach video to next message").input(unstructured("<path>")),
		AvailableCommand::new("loglevel", "Set logging level").input(unstructured("[none|info|debug]")),
		AvailableCommand::new("report", "Generate detailed usage report for this session")
			.input(unstructured("[day|week|month] [here]")),
		AvailableCommand::new("skill", "List, filter, or toggle skills").input(unstructured("[name|pattern|page]")),
		AvailableCommand::new("effort", "View or change reasoning effort level").input(unstructured(&effort_hint)),
		AvailableCommand::new("schedule", "Schedule a message to be injected at a future time").input(unstructured(
			"[list|add|remove|edit] [<id>] [when=...] [message=...] [every=...]",
		)),
		AvailableCommand::new("status", "Show session status and diagnostics")
			.input(unstructured("[agents|monitors|jobs]")),
		AvailableCommand::new("share", "Share the current session"),
		AvailableCommand::new("analyze", "Analyze the current session"),
		AvailableCommand::new("usage", "Show spend and quotas for your Octomind account"),
		AvailableCommand::new("login", "Sign in to your Octomind account"),
		AvailableCommand::new("exit", "Exit the session"),
	]
}

/// Send the available commands list to the ACP client for the given session.
async fn send_available_commands(conn: Option<ConnectionTo<Client>>, session_id: &str) {
	if let Some(conn) = conn {
		// The plugins' commands are known only after their handshake, so this goes
		// out after `session.start` was answered.
		let mut commands = build_available_commands();
		commands.extend(super::commands::plugin_available_commands(session_id));
		let update = SessionUpdate::AvailableCommandsUpdate(AvailableCommandsUpdate::new(commands));
		let notif = SessionNotification::new(std::sync::Arc::<str>::from(session_id), update);
		if let Err(e) = conn.send_notification(notif) {
			log_error!("ACP: failed to send available_commands_update: {}", e);
		}
	}
}

/// Spawn a background task that monitors schedules and inbox for a session.
///
/// Runs independently of user prompts — when a scheduled entry fires or an inbox
/// message arrives, the task takes the session from the map, processes the message
/// through the full AI pipeline, streams results to the ACP client, and puts the
/// session back. Exits when the session is removed from the map.
impl OctomindAgent {
	fn spawn_inbox_monitor(&self, session_id: String) {
		let sessions = Rc::clone(&self.sessions);
		let session_locks = Rc::clone(&self.session_locks);
		let cancellations = Rc::clone(&self.cancellations);
		let config = Rc::clone(&self.config);
		let conn = Rc::clone(&self.conn);
		let support = self.elicitation_support.get();
		let idle_notify = Rc::clone(&self.idle_notify);
		let keepalives = Rc::clone(&self.keepalives);

		tokio::task::spawn_local(async move {
			log_debug!("ACP: inbox monitor started for session: {}", session_id);
			loop {
				// Process phase: flush due schedules into inbox, then drain.
				// Returns true to exit the monitor loop.
				let should_exit = crate::session::context::with_session_id(session_id.clone(), async {
					let Some(schedule_role) = crate::session::context::get_session_role(&session_id) else {
						return true;
					};
					let schedule_config = {
						let sessions = sessions.borrow();
						let cached = sessions
							.get(&session_id)
							.and_then(|(session, _)| session.acp_config.as_deref());
						request_config(&config.borrow(), cached, &schedule_role)
							.get_merged_config_for_role(&schedule_role)
					};
					crate::mcp::orchestration::flush_due_to_inbox(&schedule_config);
					// Unlike messages, idle tool calls start immediately, so do not launch during a parent turn.
					let lock = session_locks
						.borrow_mut()
						.entry(session_id.clone())
						.or_default()
						.clone();
					if let Ok(_guard) = lock.try_lock() {
						crate::mcp::orchestration::flush_idle_to_inbox(&schedule_config);
					}

					// Drain inbox while there are messages. Acquire the per-session
					// exclusion lock before POPPING the message: graceful shutdown also
					// takes this lock when checking for idle, so it can never mistake a
					// popped-but-not-yet-processed completion for an empty inbox.
					while crate::session::inbox::has_inbox_messages() && sessions.borrow().contains_key(&session_id) {
						// Acquire exclusion lock for this session. If prompt() is
						// currently holding it (mid-API-call), we wait here until it
						// releases — instead of removing an empty entry and racing.
						let lock = session_locks
							.borrow_mut()
							.entry(session_id.clone())
							.or_default()
							.clone();
						let _guard = lock.lock().await;
						if !sessions.borrow().contains_key(&session_id) {
							break;
						}
						let batch = crate::session::inbox::drain_inbox_batch();
						if batch.is_empty() {
							break;
						}

						for inbox_msg in &batch {
							log_debug!(
								"ACP monitor: processing inbox message from {:?} for {}",
								inbox_msg.source,
								session_id
							);
						}

						// Take session for exclusive access.
						let entry = sessions.borrow_mut().remove(&session_id);
						let (mut chat_session, session_cwd) = match entry {
							Some(s) => s,
							None => {
								// Session truly gone (cleanup_session). Preserve the batch
								// only if its inbox still exists.
								for inbox_msg in batch {
									crate::session::inbox::push_inbox_message(inbox_msg);
								}
								break;
							}
						};

						// Restore working directory for tool calls.
						crate::mcp::set_session_working_directory(session_cwd.clone());
						let refreshed =
							request_config(&config.borrow(), chat_session.acp_config.as_deref(), &chat_session.role);
						let config_for_role = refreshed.get_merged_config_for_role(&chat_session.role);
						let notice = chat_session.adopt_reload(&config_for_role).notice_text();
						notify_reload(conn.borrow().as_ref(), &session_id, notice);
						chat_session.acp_config = Some(Box::new(refreshed));
						let keepalive = keepalives.borrow_mut().remove(&session_id);
						if let Some(handle) = keepalive {
							handle.finish(&mut chat_session, true).await;
						}

						let op_rx = cancellations
							.borrow_mut()
							.entry(session_id.clone())
							.or_default()
							.new_operation();

						// Tell the client what's about to drive the AI, before we kick off
						// the API call. Rendered as a user-side chunk so the client UI shows
						// the injected message in the conversation, prefixed with its source.
						let conn_client = conn.borrow().as_ref().cloned();
						if let Some(c) = conn_client {
							for inbox_msg in &batch {
								let sid_arc: std::sync::Arc<str> = session_id.as_str().into();
								let text = format!("[{}] {}", inbox_msg.source.display_label(), inbox_msg.content);
								let update = SessionUpdate::UserMessageChunk(ContentChunk::new(text.into()));
								let notif = SessionNotification::new(sid_arc, update);
								if let Err(e) = c.send_notification(notif) {
									log_error!("ACP monitor: failed to send injected-message notification: {}", e);
								}
							}
						}

						if let Err(e) = async {
							crate::session::chat::conversation_compression::compact_before_inbox_batch(
								&mut chat_session,
								&config_for_role,
								&batch,
								op_rx.clone(),
							)
							.await?;
							chat_session
								.add_inbox_batch(batch, &config_for_role, op_rx.clone())
								.await
						}
						.await
						{
							log_error!("ACP monitor: failed to add inbox message: {}", e);
							sessions
								.borrow_mut()
								.insert(session_id.clone(), (chat_session, session_cwd));
							idle_notify.notify_waiters();
							continue;
						}

						// Per-request spending boundary (see websocket/server.rs monitor loop).
						chat_session.start_request_spending_tracking();
						if let Err(e) = crate::session::accounting::background(prepare_for_api_call(
							&mut chat_session,
							&config_for_role,
							op_rx.clone(),
						))
						.await
						{
							log_error!("ACP monitor: failed to prepare API call: {}", e);
							sessions
								.borrow_mut()
								.insert(session_id.clone(), (chat_session, session_cwd));
							idle_notify.notify_waiters();
							continue;
						}

						// Stream results to the ACP client via a forwarding task.
						let (ws_tx, mut ws_rx) = tokio::sync::mpsc::unbounded_channel::<ServerMessage>();
						let ws_sink = WebSocketSink::new(ws_tx.clone());

						crate::mcp::process::set_notification_sender(Some(session_id.clone()), ws_tx);

						let sid_arc: std::sync::Arc<str> = session_id.as_str().into();
						let conn_for_fwd = conn.borrow().as_ref().cloned();
						let forward_task = tokio::task::spawn_local(async move {
							while let Some(msg) = ws_rx.recv().await {
								let Some(msg) = intercept_elicitation(msg, conn_for_fwd.as_ref(), support) else {
									continue;
								};
								if let (Some(update), Some(c)) =
									(translate_server_message_to_acp(msg), conn_for_fwd.as_ref())
								{
									let notif = SessionNotification::new(sid_arc.clone(), update);
									if let Err(e) = c.send_notification(notif) {
										log_error!("ACP monitor: failed to send notification: {}", e);
									}
								}
							}
						});

						let role = chat_session.role.clone();
						let result = crate::session::accounting::background(execute_api_call_and_process_response(
							&mut chat_session,
							&config_for_role,
							&role,
							op_rx.clone(),
							OutputMode::WebSocket,
							ws_sink,
						))
						.await;

						crate::mcp::process::clear_notification_sender(Some(session_id.clone()));
						let _ = forward_task.await;
						notify_usage(conn.borrow().as_ref(), &session_id, &mut chat_session);
						if let Some(stop) = chat_session.spending_stop {
							if let Some(c) = conn.borrow().as_ref().cloned() {
								let text = format!("Stopped: {stop} spending threshold reached");
								let update = SessionUpdate::AgentMessageChunk(ContentChunk::new(text.into()));
								let notif =
									SessionNotification::new(std::sync::Arc::<str>::from(session_id.as_str()), update);
								if let Err(e) = c.send_notification(notif) {
									log_error!("ACP monitor: failed to send spending stop: {}", e);
								}
							}
						}
						if let Err(error) = chat_session.save() {
							log_error!("ACP monitor: failed to save session: {}", error);
						}

						// A cancelled or spending-stopped turn leaves nothing to keep warm.
						let turn_completed = result.is_ok() && !*op_rx.borrow() && chat_session.spending_stop.is_none();
						if let Err(e) = result {
							log_debug!("ACP monitor: error processing inbox message: {}", e);
						}

						// Idle again until the next schedule or inbox wake.
						if turn_completed {
							if let Some(handle) =
								KeepaliveHandle::spawn(&chat_session, &config_for_role, WaitKind::Reply)
							{
								keepalives.borrow_mut().insert(session_id.clone(), handle);
							}
						}

						// Put session back.
						sessions
							.borrow_mut()
							.insert(session_id.clone(), (chat_session, session_cwd));
						idle_notify.notify_waiters();
					}

					// A tap parent keeps input open for follow-ups until this session's
					// background work is drained, including failed inbox turns.
					if let Some(conn) = conn.borrow().as_ref() {
						let mut meta = Meta::new();
						meta.insert(
							"octomind.pending_work".into(),
							serde_json::Value::Bool(crate::session::has_pending_async_work()),
						);
						let notification = SessionNotification::new(
							std::sync::Arc::<str>::from(session_id.as_str()),
							SessionUpdate::SessionInfoUpdate(SessionInfoUpdate::new()),
						)
						.meta(meta);
						if let Err(error) = conn.send_notification(notification) {
							log_error!("ACP: failed to send pending-work notification: {}", error);
						}
					}

					false // don't exit
				})
				.await;

				if should_exit {
					break;
				}

				// Exit if session inbox was destroyed (session truly gone via cleanup_session).
				let inbox_gone = crate::session::context::with_session_id(session_id.clone(), async {
					crate::session::inbox::get_inbox_notify().is_none()
				})
				.await;
				if inbox_gone {
					log_debug!("ACP monitor: inbox cleared for {}, exiting", session_id);
					break;
				}

				// Wait for the next event: schedule timer, inbox message, or schedule change.
				// next_schedule_sleep() handles the empty case (waits for schedule-change notify),
				// so no special polling branch is needed.
				crate::session::context::with_session_id(session_id.clone(), async {
					let inbox_notify = crate::session::inbox::get_inbox_notify();
					tokio::select! {
						_ = crate::mcp::orchestration::next_schedule_sleep() => {}
						_ = async {
							if let Some(notify) = inbox_notify {
								notify.notified().await;
							} else {
								std::future::pending::<()>().await;
							}
						} => {}
					}
				})
				.await;
			}
			log_debug!("ACP: inbox monitor exited for session: {}", session_id);
		});
	}
}

impl OctomindAgent {
	async fn initialize(&self, args: InitializeRequest) -> agent_client_protocol::Result<InitializeResponse> {
		log_debug!("ACP: initialize from {:?}", args.client_info);
		// A hosted agent runs in its host's process, which this flag would mark as
		// delegated too; its own sessions are delegated by being hosted.
		if !super::hosted::on_agent_thread()
			&& args
				.client_info
				.as_ref()
				.is_some_and(|client| client.name == crate::acp::driver::AGENT_CLIENT_NAME)
		{
			crate::agent::inputs::set_process_delegated();
		}
		self.elicitation_support.set(ElicitationSupport::from_capabilities(
			args.client_capabilities.elicitation.as_ref(),
		));

		// Advertise extension capabilities in _meta per ACP spec
		let mut meta = Meta::new();
		meta.insert(
			"octomind.dev".to_string(),
			serde_json::json!({
				"commands": true
			}),
		);

		let response = InitializeResponse::new(ProtocolVersion::LATEST)
			.agent_capabilities(
				AgentCapabilities::default()
					.load_session(true)
					// Advertise HTTP MCP transport support so clients offer us HTTP servers.
					// SSE is not supported — we skip those servers silently in inject_acp_mcp_servers.
					.mcp_capabilities(McpCapabilities::new().http(true))
					.prompt_capabilities(PromptCapabilities::default().image(true).embedded_context(true))
					.meta(meta),
			)
			.agent_info(Implementation::new("octomind", env!("CARGO_PKG_VERSION")))
			.auth_methods(vec![AuthMethod::Agent(
				AuthMethodAgent::new(LOGIN_AUTH_METHOD, "Sign in to Octomind").description(
					"Confirm a one-time code in your browser. Not needed with your own provider keys.".to_string(),
				),
			)]);
		Ok(response)
	}

	async fn authenticate(&self, args: AuthenticateRequest) -> agent_client_protocol::Result<AuthenticateResponse> {
		if &*args.method_id.0 != LOGIN_AUTH_METHOD {
			return Err(
				agent_client_protocol::Error::invalid_params().data(format!("unknown auth method: {}", args.method_id))
			);
		}
		let start = crate::account::start_login()
			.await
			.map_err(|e| agent_client_protocol::Error::internal_error().data(e.to_string()))?;
		// The confirm URL carries the code, so the browser is the whole UI here.
		let confirm_url = crate::account::panel_url(&start.verification_url_complete);
		open::that(&confirm_url).map_err(|e| {
			agent_client_protocol::Error::internal_error().data(format!(
				"could not open a browser ({e}); run `octomind login` in a terminal instead"
			))
		})?;
		let claim = crate::account::poll_login(&start.device_code, std::time::Duration::from_secs(start.interval))
			.await
			.map_err(|e| agent_client_protocol::Error::internal_error().data(e.to_string()))?;
		crate::account::finish_login(&claim)
			.map_err(|e| agent_client_protocol::Error::internal_error().data(e.to_string()))?;
		log_info!("ACP: signed in to Octomind, key {}", claim.key_name);
		Ok(AuthenticateResponse::default())
	}

	async fn new_session(&self, args: NewSessionRequest) -> agent_client_protocol::Result<NewSessionResponse> {
		self.startup_failure()?;
		self.install_deps().await?;
		// Set per-session working directory via thread-local (safe: single-threaded LocalSet)
		crate::mcp::set_session_working_directory(args.cwd.clone());
		let session_cwd = args.cwd.clone();
		// A parent process with plugins names itself and hands down what its plugins chose.
		let plugin_parentage = args
			.meta
			.as_ref()
			.and_then(crate::plugins::lifecycle::parentage_from_meta);
		let oauth = args
			.meta
			.as_ref()
			.and_then(|meta| meta.get(super::oauth::REDIRECT_META))
			.map(|value| {
				let uri = value.as_str().and_then(crate::mcp::oauth::browser::redirect_uri);
				uri.zip(self.conn.borrow().as_ref().cloned())
					.ok_or_else(agent_client_protocol::Error::invalid_params)
			})
			.transpose()?;
		let delegation_grant = args
			.meta
			.as_ref()
			.and_then(|meta| meta.get(crate::session::delegation_context::ACP_META))
			.map(|value| serde_json::from_value::<String>(value.clone()))
			.transpose()
			.map_err(|error| agent_client_protocol::Error::invalid_params().data(error.to_string()))?;

		// Build a per-session config snapshot with injected servers merged in.
		// self.config is never mutated — injected servers are scoped to this session only.
		let base = request_config(&self.config.borrow(), None, &self.role);
		if base.authored_grants.is_some() && !args.mcp_servers.is_empty() {
			return Err(agent_client_protocol::Error::invalid_params()
				.data("Authored roles cannot accept injected MCP servers"));
		}
		let mut config_snapshot = build_config_with_injected_servers(&base, &self.role, &args.mcp_servers);

		// Start any newly injected servers and register their tools in the tool map.
		// initialize_mcp_for_role is idempotent: already-running servers and already-registered
		// tools are skipped via config-hash and is_server_already_running_with_config checks.
		let scope = super::hosted::scope();
		if oauth.is_none() {
			in_scope(
				scope.as_ref(),
				crate::mcp::initialize_mcp_for_role(&self.role, &config_snapshot),
			)
			.await
			.map_err(|e| agent_client_protocol::Error::internal_error().data(e.to_string()))?;
		}

		let session_args = self.build_new_session_args();
		let (mut chat_session, config_for_role, session_role, _, _) = in_scope(
			scope.as_ref(),
			setup_and_initialize_session(&session_args, &config_snapshot, false),
		)
		.await
		.map_err(|e| agent_client_protocol::Error::internal_error().data(e.to_string()))?;

		let session_id = chat_session.session.info.name.clone();
		super::hosted::adopt_session(&session_id);
		if let Some(grant) = delegation_grant {
			let grant = uuid::Uuid::parse_str(&grant)
				.map_err(|error| agent_client_protocol::Error::invalid_params().data(error.to_string()))?;
			crate::session::delegation_context::bind(&session_id, &session_cwd, grant)
				.map_err(|error| agent_client_protocol::Error::invalid_params().data(error.to_string()))?;
		}
		if let Some((parent_session_id, inherited)) = plugin_parentage {
			crate::plugins::lifecycle::set_parentage(&session_id, &parent_session_id, inherited);
		}
		// Session-scoped services (inbox, job manager, skill pool, mode) come up before anything
		// reads the session's tools, so they never see a session whose mode is not recorded yet.
		let role_for_pool = session_role.clone();
		// The session's own flag covers both `acp --readonly` and a stored read-only session.
		let mode = crate::session::context::SessionMode {
			readonly: chat_session.session.info.readonly,
			copy: self.mode.copy,
		};
		crate::session::context::with_session_id(session_id.clone(), async {
			crate::session::context::init_session_services(&role_for_pool, mode);
			let oauth_enabled = oauth.is_some();
			if let Some((uri, conn)) = oauth {
				self.oauth.install(&session_id, uri, conn);
			}
			crate::config::set_thread_config(&config_for_role);
			// The tools were mapped for the agent's role, under the scope when hosted. A
			// session that came out with another role or another id maps them again.
			if oauth_enabled || role_for_pool != self.role || scope.as_ref().is_some_and(|scope| *scope != session_id) {
				crate::mcp::initialize_mcp_for_role(&role_for_pool, &config_for_role).await?;
			}
			Ok::<_, anyhow::Error>(())
		})
		.await
		.map_err(|e| {
			crate::mcp::oauth::browser::clear_session(&session_id);
			agent_client_protocol::Error::internal_error().data(e.to_string())
		})?;
		// Plugins connect before the system prompt is built: its status-line
		// instruction lists the fields they registered, read in the session's scope.
		crate::plugins::lifecycle::connect(
			&session_id,
			&session_role,
			&crate::mcp::get_thread_working_directory(),
			&config_for_role,
		)
		.await;
		crate::session::context::with_session_id(
			session_id.clone(),
			setup_system_prompt_and_cache(&mut chat_session, &config_for_role, &session_role, false),
		)
		.await
		.map_err(|e| {
			crate::mcp::oauth::browser::clear_session(&session_id);
			crate::session::delegation_context::clear_for_session(&session_id);
			agent_client_protocol::Error::internal_error().data(e.to_string())
		})?;
		log_debug!("ACP: new_session created: {}", session_id);

		if let Err(error) =
			crate::plugins::lifecycle::session_started(&mut chat_session, &config_for_role, "startup").await
		{
			log_error!("ACP: plugin session start failed: {:#}", error);
		}
		crate::mcp::elicitation::set_answerer(&session_id, self.elicitation_support.get().answerer());

		config_snapshot
			.runtime_output_mode
			.clone_from(&config_for_role.runtime_output_mode);
		chat_session.acp_config = Some(Box::new(config_snapshot));
		self.sessions
			.borrow_mut()
			.insert(session_id.clone(), (chat_session, session_cwd));
		self.cancellations
			.borrow_mut()
			.insert(session_id.clone(), SessionCancellation::new());

		// Load env skills after session is stored (needs &mut ChatSession).
		// Extract from map, load, put back — can't hold RefCell borrow across await.
		{
			let entry = self.sessions.borrow_mut().remove(&session_id);
			if let Some((mut session, cwd)) = entry {
				let sid = session_id.clone();
				crate::session::context::with_session_id(sid, async {
					crate::mcp::runtime::skill_auto::load_env_skills(&mut session, &config_for_role).await;
					crate::mcp::runtime::capability::load_env_capabilities(&config_for_role, None).await;
				})
				.await;
				self.sessions.borrow_mut().insert(session_id.clone(), (session, cwd));
			}
		}

		let conn = self.conn.borrow().clone();
		send_available_commands(conn, &session_id).await;

		// Spawn independent background task that monitors schedules/inbox
		// and processes messages automatically without waiting for user prompts.
		self.spawn_inbox_monitor(session_id.clone());

		Ok(NewSessionResponse::new(session_id).meta(Meta::new()))
	}

	async fn prompt(&self, args: PromptRequest) -> agent_client_protocol::Result<PromptResponse> {
		let session_id = args.session_id.to_string();

		if !args.prompt.iter().any(|block| match block {
			ContentBlock::Text(text) => !text.text.trim().is_empty(),
			ContentBlock::Image(_) | ContentBlock::ResourceLink(_) => true,
			ContentBlock::Resource(resource) => match &resource.resource {
				EmbeddedResourceResource::TextResourceContents(_) => true,
				EmbeddedResourceResource::BlobResourceContents(blob) => {
					blob.mime_type.as_ref().is_some_and(|mime| mime.starts_with("video/"))
				}
				_ => false,
			},
			_ => false,
		}) {
			return Ok(PromptResponse::new(StopReason::EndTurn));
		}

		// Wrap in session context so all session-scoped registries (schedule store,
		// inbox, plan storage, etc.) route to this session's state.
		crate::session::context::with_session_id(session_id.clone(), async {
			// Acquire per-session exclusion lock for the duration of this prompt.
			// The inbox monitor takes the same lock before processing scheduled
			// or inbox messages, so the two never race on `sessions.remove()`.
			// Without this, a monitor-driven API call in flight would leave the
			// map empty and any concurrent user prompt would get
			// `Invalid params: "session not found: ..."` (which the client then
			// surfaces as a disconnect).
			let lock = self.session_lock(&session_id);
			let _guard = lock.lock().await;
			// Read the cwd only after taking the lock: an inbox turn temporarily
			// removes this session from the map while it runs.
			let (cwd, request_config) = {
				let sessions = self.sessions.borrow();
				let (chat_session, cwd) = sessions.get(&session_id).ok_or_else(|| {
					agent_client_protocol::Error::invalid_params().data(format!("session not found: {session_id}"))
				})?;
				(
					cwd.clone(),
					request_config(
						&self.config.borrow(),
						chat_session.acp_config.as_deref(),
						&chat_session.role,
					),
				)
			};
			let max_tokens = request_config.mcp_response_tokens_threshold;
			let PromptInput {
				text: mut input,
				images,
				videos,
			} = map_prompt_content(&args.prompt, &cwd, max_tokens).await;

			// /done <instructions>: compress then process instructions as a user message.
			// Must be intercepted before the slash-command block because we need to
			// fall through to the user-message pipeline after compression.
			let done_instructions: Option<String> = if input.trim().starts_with(crate::session::chat::DONE_COMMAND) {
				input
					.trim()
					.strip_prefix(crate::session::chat::DONE_COMMAND)
					.map(|s| s.trim())
					.filter(|s| !s.is_empty())
					.map(|s| s.to_owned())
			} else {
				None
			};
			if input.trim() == crate::session::chat::DONE_COMMAND || done_instructions.is_some() {
				let (mut chat_session, session_cwd) = match self.sessions.borrow_mut().remove(&session_id) {
					Some(s) => s,
					None => {
						return Err(agent_client_protocol::Error::invalid_params()
							.data(format!("session not found: {session_id}")));
					}
				};
				crate::mcp::set_session_working_directory(session_cwd.clone());
				let operation_rx = self
					.cancellations
					.borrow_mut()
					.entry(session_id.clone())
					.or_default()
					.new_operation();
				let config_for_role = request_config.get_merged_config_for_role(&chat_session.role);
				let notice = chat_session.adopt_reload(&config_for_role).notice_text();
				notify_reload(self.conn.borrow().as_ref(), &session_id, notice);
				chat_session.acp_config = Some(Box::new(request_config.clone()));
				let status_text = match crate::session::chat::session::commands::handle_done(
					&mut chat_session,
					&config_for_role,
					operation_rx,
				)
				.await
				{
					Ok(crate::session::chat::session::commands::DoneOutcome::Compressed) => {
						"✅ Conversation compressed.".to_string()
					}
					Ok(crate::session::chat::session::commands::DoneOutcome::NothingToCompress) => {
						"ℹ️ Nothing to compress.".to_string()
					}
					Ok(crate::session::chat::session::commands::DoneOutcome::Failed(e)) => {
						format!("❌ Compression failed: {e}")
					}
					Err(e) => format!("❌ Compression failed: {e}"),
				};
				notify_usage(self.conn.borrow().as_ref(), &session_id, &mut chat_session);
				if let Some(instructions) = done_instructions {
					// Send compression status then fall through to user-message processing.
					let conn = self.conn.borrow().clone();
					if let Some(conn) = conn {
						let update = SessionUpdate::AgentMessageChunk(ContentChunk::new(status_text.into()));
						let notif = SessionNotification::new(std::sync::Arc::<str>::from(session_id.as_str()), update);
						if let Err(e) = conn.send_notification(notif) {
							crate::log_error!("ACP: failed to send /done status: {}", e);
						}
					}
					// Put session back so the user-message code path can remove it again.
					if let Err(e) = chat_session.save() {
						crate::log_debug!("session save failed: {}", e);
					}
					self.sessions
						.borrow_mut()
						.insert(session_id.clone(), (chat_session, session_cwd));
					// Rewrite input to the trailing instructions so the user-message
					// block below processes them as the new prompt.
					input = instructions;
				} else {
					// Plain /done: compress, send status, return.
					if let Err(e) = chat_session.save() {
						crate::log_debug!("session save failed: {}", e);
					}
					self.sessions
						.borrow_mut()
						.insert(session_id.clone(), (chat_session, session_cwd));
					let conn = self.conn.borrow().clone();
					if let Some(conn) = conn {
						let update = SessionUpdate::AgentMessageChunk(ContentChunk::new(status_text.into()));
						let notif = SessionNotification::new(std::sync::Arc::<str>::from(session_id.as_str()), update);
						if let Err(e) = conn.send_notification(notif) {
							crate::log_error!("ACP: failed to send /done status: {}", e);
						}
					}
					return Ok(PromptResponse::new(StopReason::EndTurn));
				}
			}

			// Slash commands are sent as regular prompts per the ACP spec.
			// Intercept them here before the AI pipeline, execute via process_command,
			// and stream the result back as an AgentMessageChunk.
			if input.trim_start().starts_with('/') {
				let (mut chat_session, session_cwd) = match self.sessions.borrow_mut().remove(&session_id) {
					Some(s) => s,
					None => {
						return Err(agent_client_protocol::Error::invalid_params()
							.data(format!("session not found: {session_id}")));
					}
				};

				crate::mcp::set_session_working_directory(session_cwd.clone());

				let operation_rx = self
					.cancellations
					.borrow_mut()
					.entry(session_id.clone())
					.or_default()
					.new_operation();

				let mut config = request_config;
				let previous_log_level = config.runtime_log_level.clone();
				let notice = chat_session
					.adopt_reload(&config.get_merged_config_for_role(&chat_session.role))
					.notice_text();
				notify_reload(self.conn.borrow().as_ref(), &session_id, notice);

				// /done is now intercepted above; this branch handles all other slash commands.
				let result = crate::session::chat::session::commands::process_command(
					&mut chat_session,
					input.trim(),
					&mut config,
					&self.role,
					operation_rx,
				)
				.await;
				if config.runtime_log_level != previous_log_level {
					self.config
						.borrow_mut()
						.set_log_level_override(config.log_level.clone());
				}
				chat_session.acp_config = Some(Box::new(config));

				self.sessions
					.borrow_mut()
					.insert(session_id.clone(), (chat_session, session_cwd));

				let text = match result {
					Ok(crate::session::chat::session::commands::CommandResult::HandledWithOutput(output)) => {
						serde_json::to_string_pretty(&output.to_json())
							.unwrap_or_else(|_| "Command executed.".to_string())
					}
					Ok(crate::session::chat::session::commands::CommandResult::Handled) => {
						"Command executed.".to_string()
					}
					Ok(
						crate::session::chat::session::commands::CommandResult::Exit
						| crate::session::chat::session::commands::CommandResult::SwitchSession(_),
					) => "Session exit requested.".to_string(),
					Ok(crate::session::chat::session::commands::CommandResult::TreatAsUserInput) => {
						let mut available: Vec<String> = crate::session::chat::COMMANDS
							.iter()
							.map(|name| name.to_string())
							.collect();
						available.extend(
							crate::plugins::commands(&session_id)
								.into_iter()
								.map(|command| format!("/{}", command.spec.name)),
						);

						format!(
							"The {} command is not supported by Octomind.\n\nAvailable commands: {}",
							input.trim(),
							available.join(", ")
						)
					}
					Err(e) => format!("Command failed: {e}"),
				};

				let conn = self.conn.borrow().clone();
				if let Some(conn) = conn {
					let update = SessionUpdate::AgentMessageChunk(ContentChunk::new(text.into()));
					let notif = SessionNotification::new(std::sync::Arc::<str>::from(session_id.as_str()), update);
					if let Err(e) = conn.send_notification(notif) {
						log_error!("ACP: failed to send command result: {}", e);
					}
				}

				return Ok(PromptResponse::new(StopReason::EndTurn));
			}

			// Take session out of map for exclusive access
			let (mut chat_session, session_cwd) = match self.sessions.borrow_mut().remove(&session_id) {
				Some(s) => s,
				None => {
					return Err(
						agent_client_protocol::Error::invalid_params().data(format!("session not found: {session_id}"))
					);
				}
			};

			// Restore this session's working directory for tool calls
			crate::mcp::set_session_working_directory(session_cwd.clone());

			let role = chat_session.role.clone();
			let config_for_role = request_config.get_merged_config_for_role(&role);
			let notice = chat_session.adopt_reload(&config_for_role).notice_text();
			notify_reload(self.conn.borrow().as_ref(), &session_id, notice);
			chat_session.acp_config = Some(Box::new(request_config));

			// A hosted-gateway call without a key would fail on a bare 401; `auth_required`
			// lets the client offer LOGIN_AUTH_METHOD and keep the prompt. Gated here rather
			// than at session creation so slash commands still run signed out and clients that
			// drive `/login` from inside a session (octoweb) can open one.
			if crate::account::login_required(&chat_session.model) {
				let model = chat_session.model.clone();
				self.sessions
					.borrow_mut()
					.insert(session_id.clone(), (chat_session, session_cwd));
				return Err(agent_client_protocol::Error::auth_required().data(format!(
					"{model} needs an Octomind sign-in, or configure your own provider keys"
				)));
			}

			// The wait for this prompt is over; fold the keepalive's ping costs in before
			// the next AI turn starts.
			let keepalive = self.keepalives.borrow_mut().remove(&session_id);
			if let Some(handle) = keepalive {
				handle.finish(&mut chat_session, true).await;
			}

			// Get or create cancellation for this session
			let mut cancellation = self.cancellations.borrow_mut().remove(&session_id).unwrap_or_default();
			cancellation.reset();
			// NOTE: the main-call `operation_rx` is created AFTER the pre-user
			// inbox drain below. The drain calls new_operation() per message,
			// each of which drops the previous watch sender — creating the
			// receiver here would leave the main call holding a closed channel,
			// which tool execution treats as instant cancellation.
			// Re-insert cancellation so cancel() can find it during prompt execution
			self.cancellations.borrow_mut().insert(session_id.clone(), cancellation);

			// Flush any due schedule entries and process inbox messages that arrived
			// before this user prompt (background agents, scheduled entries, skills).
			{
				crate::mcp::orchestration::flush_due_to_inbox(&config_for_role);
				loop {
					let batch = crate::session::inbox::drain_inbox_batch_before_user();
					if batch.is_empty() {
						break;
					}
					for inbox_msg in &batch {
						log_debug!("ACP pre-user: processing inbox message from {:?}", inbox_msg.source);
						// Surface the injected message to the client as a user-side chunk so
						// the user sees what triggered the AI's upcoming response.
						let conn_client = self.conn.borrow().as_ref().cloned();
						if let Some(c) = conn_client {
							let sid_arc: std::sync::Arc<str> = session_id.as_str().into();
							let text = format!("[{}] {}", inbox_msg.source.display_label(), inbox_msg.content);
							let update = SessionUpdate::UserMessageChunk(ContentChunk::new(text.into()));
							let notif = SessionNotification::new(sid_arc, update);
							if let Err(e) = c.send_notification(notif) {
								log_error!("ACP: failed to send injected-message notification: {}", e);
							}
						}
					}
					let op_rx = self
						.cancellations
						.borrow_mut()
						.entry(session_id.to_string())
						.or_default()
						.new_operation();
					if let Err(e) = async {
						crate::session::chat::conversation_compression::compact_before_inbox_batch(
							&mut chat_session,
							&config_for_role,
							&batch,
							op_rx.clone(),
						)
						.await?;
						chat_session
							.add_inbox_batch(batch, &config_for_role, op_rx.clone())
							.await
					}
					.await
					{
						log_error!("ACP: failed to add inbox message: {}", e);
						continue;
					}
					// Per-request spending boundary (see websocket/server.rs handle_user_message).
					chat_session.start_request_spending_tracking();
					if let Err(e) = prepare_for_api_call(&mut chat_session, &config_for_role, op_rx.clone()).await {
						log_error!("ACP: failed to prepare inbox API call: {}", e);
						continue;
					}

					// Stream the AI's response to this inbox message back to the client,
					// just like a normal user prompt. Without this forwarding the
					// receiver would drop and all chunks would silently disappear.
					let (ws_tx, mut ws_rx) = tokio::sync::mpsc::unbounded_channel::<ServerMessage>();
					let sink = WebSocketSink::new(ws_tx.clone());
					crate::mcp::process::set_notification_sender(Some(session_id.to_string()), ws_tx);

					let sid_arc: std::sync::Arc<str> = session_id.as_str().into();
					let conn_for_fwd = self.conn.borrow().as_ref().cloned();
					let support = self.elicitation_support.get();
					let forward_task = tokio::task::spawn_local(async move {
						while let Some(msg) = ws_rx.recv().await {
							let Some(msg) = intercept_elicitation(msg, conn_for_fwd.as_ref(), support) else {
								continue;
							};
							if let (Some(update), Some(c)) =
								(translate_server_message_to_acp(msg), conn_for_fwd.as_ref())
							{
								let notif = SessionNotification::new(sid_arc.clone(), update);
								if let Err(e) = c.send_notification(notif) {
									log_error!("ACP pre-user: failed to send notification: {}", e);
								}
							}
						}
					});

					let result = execute_api_call_and_process_response(
						&mut chat_session,
						&config_for_role,
						&role,
						op_rx,
						OutputMode::WebSocket,
						sink,
					)
					.await;

					crate::mcp::process::clear_notification_sender(Some(session_id.to_string()));
					let _ = forward_task.await;
					notify_usage(self.conn.borrow().as_ref(), &session_id, &mut chat_session);

					if let Err(e) = result {
						log_debug!("ACP: error processing pre-user inbox message: {}", e);
					}

					// Persist updated session.info (tokens/cost accumulated via
					// add_assistant_message) so `/info` and resume show real stats.
					if let Err(e) = chat_session.save() {
						log_debug!("ACP: failed to save session after inbox message: {}", e);
					}
				}
			}

			// Create the main call's cancellation receiver NOW — after the inbox
			// drain, so it points at the live watch channel (see note above).
			let operation_rx = self
				.cancellations
				.borrow_mut()
				.entry(session_id.to_string())
				.or_default()
				.new_operation();

			// Pipe pre-processing (runs matching [[pipe]] from guardrails before the main model).
			// On error we MUST re-insert chat_session before returning — otherwise the
			// session is permanently lost from self.sessions and every subsequent
			// prompt to this session_id fails with "session not found".
			let first_message_processed = !chat_session.session.messages.is_empty();
			// Skill rules match every prompt, as in the CLI loops. The brief of a `tap` child
			// arrives here: without this a delegated agent works without its own skills.
			let advice = crate::mcp::runtime::skill_auto::run_activation(
				&input,
				&session_cwd,
				&mut chat_session,
				&config_for_role,
			)
			.await;
			let pipe_result = run_pipe_if_enabled(&input, &role, first_message_processed).await;
			let processed_input = match pipe_result {
				Ok(v) => v,
				Err(e) => {
					self.sessions
						.borrow_mut()
						.insert(session_id.clone(), (chat_session, session_cwd));
					return Err(agent_client_protocol::Error::internal_error().data(e.to_string()));
				}
			};

			// A plugin may rewrite the prompt or refuse it. A refusal is an answer to
			// the client, not a failure: its message is shown and the turn ends as refused.
			let processed_input = match chat_session.submit_prompt(processed_input, &input).await {
				Ok(v) => v,
				Err(e) => {
					self.sessions
						.borrow_mut()
						.insert(session_id.clone(), (chat_session, session_cwd));
					if !e.is::<crate::plugins::PromptBlocked>() {
						return Err(agent_client_protocol::Error::internal_error().data(e.to_string()));
					}
					let conn = self.conn.borrow().clone();
					if let Some(conn) = conn {
						let update = SessionUpdate::AgentMessageChunk(ContentChunk::new(e.to_string().into()));
						let notif = SessionNotification::new(std::sync::Arc::<str>::from(session_id.as_str()), update);
						if let Err(send_error) = conn.send_notification(notif) {
							log_error!("ACP: failed to send the refused prompt's message: {}", send_error);
						}
					}
					return Ok(PromptResponse::new(StopReason::Refusal));
				}
			};

			// Include interactive /image and /video attachments alongside every ACP attachment.
			let mut images = images;
			let mut videos = videos;
			images.extend(chat_session.take_pending_image());
			videos.extend(chat_session.take_pending_video());
			if let Err(e) = crate::session::chat::conversation_compression::compact_if_cache_expired(
				&mut chat_session,
				&config_for_role,
				crate::utils::time::now_secs(),
				operation_rx.clone(),
			)
			.await
			{
				self.sessions
					.borrow_mut()
					.insert(session_id.clone(), (chat_session, session_cwd));
				// The only error is cancellation; report it like a cancelled main call.
				if crate::session::cancellation::is_cancelled(&e) {
					return Ok(PromptResponse::new(StopReason::Cancelled));
				}
				return Err(agent_client_protocol::Error::internal_error().data(e.to_string()));
			}
			if let Err(e) = chat_session.add_user_message_with_attachments(&processed_input, images, videos) {
				self.sessions
					.borrow_mut()
					.insert(session_id.clone(), (chat_session, session_cwd));
				return Err(agent_client_protocol::Error::internal_error().data(e.to_string()));
			}

			chat_session.skill_advice = advice;

			// Prepare for API call
			// Per-request spending boundary (see websocket/server.rs handle_user_message).
			chat_session.start_request_spending_tracking();
			if let Err(e) = prepare_for_api_call(&mut chat_session, &config_for_role, operation_rx.clone()).await {
				self.sessions
					.borrow_mut()
					.insert(session_id.clone(), (chat_session, session_cwd));
				return Err(agent_client_protocol::Error::internal_error().data(e.to_string()));
			}

			// Channel-based sink: session pipeline emits ServerMessages, we forward them as ACP notifications
			let (ws_tx, mut ws_rx) = tokio::sync::mpsc::unbounded_channel::<ServerMessage>();
			let ws_sink = WebSocketSink::new(ws_tx.clone());

			// Forward MCP server notifications through the same channel.
			// Safe: prompt() holds exclusive access to the session (removed from map above),
			// so no two prompts for the same session can race on this global sender.
			crate::mcp::process::set_notification_sender(Some(session_id.clone()), ws_tx);

			// Spawn a local task to stream notifications to the client in real-time
			// while the API call runs concurrently. The channel closes when ws_sink drops.
			// Use Arc<str> so each SessionNotification::new() call clones the Arc pointer
			// rather than allocating a new String per notification.
			let session_id_for_task: std::sync::Arc<str> = session_id.as_str().into();
			let conn_for_task = self.conn.borrow().as_ref().cloned();
			let support = self.elicitation_support.get();
			let forward_task = tokio::task::spawn_local(async move {
				while let Some(msg) = ws_rx.recv().await {
					let Some(msg) = intercept_elicitation(msg, conn_for_task.as_ref(), support) else {
						continue;
					};
					let update = match msg {
						ServerMessage::Assistant(p) => {
							Some(SessionUpdate::AgentMessageChunk(ContentChunk::new(p.content.into())))
						}
						ServerMessage::Thinking(p) => {
							Some(SessionUpdate::AgentThoughtChunk(ContentChunk::new(p.content.into())))
						}
						ServerMessage::ToolUse(p) => Some(SessionUpdate::ToolCall(tool_call_for(&p))),
						ServerMessage::ToolResult(p) => {
							let status = if p.success {
								ToolCallStatus::Completed
							} else {
								ToolCallStatus::Failed
							};
							let update = ToolCallUpdate::new(
								p.tool_id.clone(),
								ToolCallUpdateFields::new().status(status).raw_output(
									serde_json::from_str::<serde_json::Value>(&p.content)
										.unwrap_or(serde_json::Value::String(p.content)),
								),
							);
							Some(SessionUpdate::ToolCallUpdate(update))
						}
						ServerMessage::Retry(p) => Some(SessionUpdate::AgentThoughtChunk(ContentChunk::new(
							format!("{}\n", p.message).into(),
						))),
						ServerMessage::Cost(_) => None,
						ServerMessage::Evolution(p) => {
							if let Some(conn) = conn_for_task.as_ref() {
								let mut meta = serde_json::Map::new();
								meta.insert(
									"octomind.evolution".to_string(),
									serde_json::json!({
										"action": p.action,
										"id": p.id,
										"name": p.name,
										"kind": p.kind,
										"state": p.state,
										"scope": p.scope,
									}),
								);
								let notification = SessionNotification::new(
									session_id_for_task.clone(),
									SessionUpdate::SessionInfoUpdate(SessionInfoUpdate::new()),
								)
								.meta(meta);
								if let Err(error) = conn.send_notification(notification) {
									log_error!("ACP: failed to send evolution notification: {}", error);
								}
							}
							None
						}
						_ => None,
					};
					if let (Some(update), Some(conn)) = (update, conn_for_task.as_ref()) {
						let notif = SessionNotification::new(session_id_for_task.clone(), update);
						if let Err(e) = conn.send_notification(notif) {
							log_error!("ACP: failed to send session notification: {}", e);
						}
					}
				}
			});

			// Execute the AI call
			let api_result = execute_api_call_and_process_response(
				&mut chat_session,
				&config_for_role,
				&role,
				operation_rx.clone(),
				// Reuse WebSocket output mode — ACP and WebSocket both use the same
				// channel-based ServerMessage sink; the transport layer differs, not the pipeline.
				OutputMode::WebSocket,
				ws_sink,
			)
			.await;

			// Clear the global notification sender so the channel can close.
			// Without this, forward_task.await hangs forever because NOTIFICATION_SENDER
			// holds a clone of ws_tx, preventing the channel from closing.
			crate::mcp::process::clear_notification_sender(Some(session_id.clone()));

			// Wait for the forwarding task to drain any remaining messages
			let _ = forward_task.await;
			notify_usage(self.conn.borrow().as_ref(), &session_id, &mut chat_session);
			let spending_stop = chat_session.spending_stop;

			if let Some(stop) = spending_stop {
				let conn = self.conn.borrow().clone();
				if let Some(conn) = conn {
					let text = format!("Stopped: {stop} spending threshold reached");
					let update = SessionUpdate::AgentMessageChunk(ContentChunk::new(text.into()));
					let notif = SessionNotification::new(std::sync::Arc::<str>::from(session_id.as_str()), update);
					if let Err(e) = conn.send_notification(notif) {
						log_error!("ACP: failed to send spending stop: {}", e);
					}
				}
			}

			// Report this turn's verification verdict to the parent on the same
			// `_meta` side-channel usage rides. A parent that delegates sees only
			// one tool round for our entire trajectory, so it cannot tell a change
			// that was checked from one that was not — we can, because the
			// detectors measured it here. Reported only when this session actually
			// tracks verification: an untracked child has no verdict to give, and
			// silence keeps the parent on its own (conservative) signal.
			if let Some(conn) = self.conn.borrow().as_ref().cloned() {
				let mut meta = serde_json::Map::new();
				// With plugins the verdict is the one a plugin gave at its last `turn.end`; a
				// session no plugin judged reports none, so the parent keeps its own signal.
				let reported = if config_for_role.has_plugins() {
					chat_session.plugin_verified
				} else {
					Some(false)
				};
				if let Some(verified) = reported {
					meta.insert("octomind.verified".to_string(), serde_json::Value::Bool(verified));
				}
				if let Some(stop) = spending_stop {
					meta.insert(
						"octomind.spending_stop".to_string(),
						serde_json::Value::String(stop.to_string()),
					);
				}
				meta.insert(
					"octomind.pending_work".to_string(),
					serde_json::Value::Bool(crate::session::has_pending_async_work()),
				);
				let notif = SessionNotification::new(
					std::sync::Arc::<str>::from(session_id.as_str()),
					SessionUpdate::SessionInfoUpdate(SessionInfoUpdate::new()),
				)
				.meta(meta);
				if let Err(e) = conn.send_notification(notif) {
					log_error!("ACP: failed to send verification notification: {}", e);
				}
			}

			// Persist updated session.info (tokens/cost accumulated via
			// add_assistant_message during the API call) so `/info` and
			// resume show real stats. Mirrors the WebSocket server pattern.
			if let Err(e) = chat_session.save() {
				log_debug!("ACP: failed to save session after prompt: {}", e);
			}

			// An idle wait follows a finished turn: keep the prompt cache warm until the
			// next prompt or inbox turn. A cancelled turn means the user moved on.
			if api_result.is_ok() && !*operation_rx.borrow() {
				if let Some(handle) = KeepaliveHandle::spawn(&chat_session, &config_for_role, WaitKind::Reply) {
					self.keepalives.borrow_mut().insert(session_id.clone(), handle);
				}
			}

			// Put session back and wake inbox monitor if it has pending messages.
			self.sessions
				.borrow_mut()
				.insert(session_id.to_string(), (chat_session, session_cwd));
			if let Some(notify) = crate::session::inbox::get_inbox_notify() {
				notify.notify_one();
			}

			match api_result {
				Ok(_) => {
					let stop_reason = if *operation_rx.borrow() {
						StopReason::Cancelled
					} else {
						StopReason::EndTurn
					};
					let mut meta = Meta::new();
					meta.insert(
						"octomind.pending_work".to_string(),
						serde_json::Value::Bool(crate::session::has_pending_async_work()),
					);
					if let Some(stop) = spending_stop {
						meta.insert(
							"octomind.spending_stop".to_string(),
							serde_json::Value::String(stop.to_string()),
						);
					}
					Ok(PromptResponse::new(stop_reason).meta(meta))
				}
				Err(e) => {
					log_error!("ACP: prompt API call failed: {:#}", e);
					Err(agent_client_protocol::Error::internal_error().data(format!("{e:#}")))
				}
			}
		})
		.await
	}

	async fn cancel(&self, args: CancelNotification) -> agent_client_protocol::Result<()> {
		let session_id = args.session_id.to_string();
		log_debug!("ACP: cancel requested for session: {}", session_id);
		// Safe to borrow while prompt() may be awaiting: we run inside a LocalSet
		// (single-threaded), so cancel() only executes when prompt() yields at an await
		// point — the RefCell is never doubly borrowed on the same call stack.
		if let Some(cancellation) = self.cancellations.borrow().get(&session_id) {
			cancellation.shutdown();
		}
		Ok(())
	}

	async fn load_session(&self, args: LoadSessionRequest) -> agent_client_protocol::Result<LoadSessionResponse> {
		self.startup_failure()?;
		self.install_deps().await?;
		let session_id = args.session_id.to_string();
		log_debug!("ACP: load_session requested: {}", session_id);

		// Set per-session working directory via thread-local
		crate::mcp::set_session_working_directory(args.cwd.clone());
		let session_cwd = args.cwd.clone();

		// Build a per-session config snapshot with injected servers merged in.
		// self.config is never mutated — injected servers are scoped to this session only.
		let base = request_config(&self.config.borrow(), None, &self.role);
		if base.authored_grants.is_some() && !args.mcp_servers.is_empty() {
			return Err(agent_client_protocol::Error::invalid_params()
				.data("Authored roles cannot accept injected MCP servers"));
		}
		let mut config_snapshot = build_config_with_injected_servers(&base, &self.role, &args.mcp_servers);
		// The client names the session it wants, so a hosted agent sets it up under that id.
		let scope = super::hosted::scope().map(|_| session_id.clone());
		in_scope(
			scope.as_ref(),
			crate::mcp::initialize_mcp_for_role(&self.role, &config_snapshot),
		)
		.await
		.map_err(|e| agent_client_protocol::Error::internal_error().data(e.to_string()))?;

		// Resume the existing session from disk by its ID
		let session_args = self.build_load_session_args(session_id.clone());
		let (mut chat_session, config_for_role, session_role, _, _) = in_scope(
			scope.as_ref(),
			setup_and_initialize_session(&session_args, &config_snapshot, false),
		)
		.await
		.map_err(|e| agent_client_protocol::Error::internal_error().data(e.to_string()))?;

		let actual_session_id = chat_session.session.info.name.clone();
		super::hosted::adopt_session(&actual_session_id);
		// Session-scoped services (inbox, job manager, skill pool, mode) come up before anything
		// reads the session's tools, so they never see a session whose mode is not recorded yet.
		let role_for_pool = session_role.clone();
		// The session's own flag covers both `acp --readonly` and a stored read-only session.
		let mode = crate::session::context::SessionMode {
			readonly: chat_session.session.info.readonly,
			copy: self.mode.copy,
		};
		crate::session::context::with_session_id(actual_session_id.clone(), async {
			crate::session::context::init_session_services(&role_for_pool, mode);
			crate::config::set_thread_config(&config_for_role);
			// As in `new_session`: another role or another id than set up for maps the tools again.
			if role_for_pool != self.role || scope.as_ref().is_some_and(|scope| *scope != actual_session_id) {
				crate::mcp::initialize_mcp_for_role(&role_for_pool, &config_for_role).await?;
			}
			Ok::<_, anyhow::Error>(())
		})
		.await
		.map_err(|e| agent_client_protocol::Error::internal_error().data(e.to_string()))?;
		// Plugins connect before the system prompt is rebuilt: its status-line
		// instruction lists the fields they registered, read in the session's scope.
		crate::plugins::lifecycle::connect(
			&actual_session_id,
			&session_role,
			&crate::mcp::get_thread_working_directory(),
			&config_for_role,
		)
		.await;
		crate::session::context::with_session_id(
			actual_session_id.clone(),
			setup_system_prompt_and_cache(&mut chat_session, &config_for_role, &session_role, false),
		)
		.await
		.map_err(|e| agent_client_protocol::Error::internal_error().data(e.to_string()))?;

		if let Err(error) =
			crate::plugins::lifecycle::session_started(&mut chat_session, &config_for_role, "resume").await
		{
			log_error!("ACP: plugin session start failed: {:#}", error);
		}
		crate::mcp::elicitation::set_answerer(&actual_session_id, self.elicitation_support.get().answerer());

		config_snapshot
			.runtime_output_mode
			.clone_from(&config_for_role.runtime_output_mode);
		chat_session.acp_config = Some(Box::new(config_snapshot));
		self.sessions
			.borrow_mut()
			.insert(session_id.clone(), (chat_session, session_cwd));
		self.cancellations
			.borrow_mut()
			.insert(session_id.clone(), SessionCancellation::new());

		// Load env skills after session is stored
		{
			let entry = self.sessions.borrow_mut().remove(&session_id);
			if let Some((mut session, cwd)) = entry {
				let sid = actual_session_id.clone();
				crate::session::context::with_session_id(sid, async {
					crate::mcp::runtime::skill_auto::load_env_skills(&mut session, &config_for_role).await;
					crate::mcp::runtime::capability::load_env_capabilities(&config_for_role, None).await;
				})
				.await;
				self.sessions.borrow_mut().insert(session_id.clone(), (session, cwd));
			}
		}

		let conn = self.conn.borrow().clone();
		send_available_commands(conn, &session_id).await;

		// Spawn independent background task that monitors schedules/inbox
		// and processes messages automatically without waiting for user prompts.
		self.spawn_inbox_monitor(session_id.clone());

		Ok(LoadSessionResponse::new())
	}

	async fn ext_method(&self, args: ExtRequest) -> agent_client_protocol::Result<ExtResponse> {
		let conn = self.conn.borrow().clone();
		super::commands::handle_ext_method(
			args,
			&self.sessions,
			&self.session_locks,
			&self.config,
			&self.role,
			&self.cancellations,
			conn.as_ref(),
		)
		.await
	}
}

// ============================================================================
// ACP Send bridge
//
// The SDK requires every handler closure and its future to be `Send`, but
// Octomind's session machinery (`ChatSession`, thread-local session context,
// `spawn_local`, `Rc<RefCell<_>>`) is `!Send`. We therefore run a `!Send` actor
// that owns `OctomindAgent` and reach it from thin `Send` handler shims over a
// channel. Both the actor and the ACP event loop run on the same `LocalSet`, so
// nothing crosses a thread boundary; `ConnectionTo<Client>` is channel-backed and
// `Clone`, so the actor streams `session/update` notifications directly.
// ============================================================================

/// One request bridged from a `Send` handler shim to the `!Send` actor. Each
/// request carries a `oneshot` for its typed reply.
pub(super) enum Command {
	SetConnection(ConnectionTo<Client>),
	// Boxed: InitializeRequest is ~600 bytes, dwarfing every other variant.
	Initialize(
		Box<InitializeRequest>,
		oneshot::Sender<Result<InitializeResponse, agent_client_protocol::Error>>,
	),
	Authenticate(
		AuthenticateRequest,
		oneshot::Sender<Result<AuthenticateResponse, agent_client_protocol::Error>>,
	),
	NewSession(
		NewSessionRequest,
		oneshot::Sender<Result<NewSessionResponse, agent_client_protocol::Error>>,
	),
	LoadSession(
		LoadSessionRequest,
		oneshot::Sender<Result<LoadSessionResponse, agent_client_protocol::Error>>,
	),
	Prompt(
		PromptRequest,
		oneshot::Sender<Result<PromptResponse, agent_client_protocol::Error>>,
	),
	Ext(
		ExtRequest,
		oneshot::Sender<Result<ExtResponse, agent_client_protocol::Error>>,
	),
	Cancel(CancelNotification),
	WaitUntilIdle(oneshot::Sender<()>),
}

/// Actor loop: owns the `!Send` `OctomindAgent` and dispatches each command on its
/// own `spawn_local` task, so a long `prompt` never blocks a concurrent `cancel`
/// (mirrors the earlier concurrent trait-dispatch behaviour).
async fn run_actor(agent: Rc<OctomindAgent>, mut rx: mpsc::UnboundedReceiver<Command>) {
	while let Some(cmd) = rx.recv().await {
		match cmd {
			Command::SetConnection(cx) => agent.set_connection(cx),
			Command::WaitUntilIdle(reply) => {
				let agent = Rc::clone(&agent);
				tokio::task::spawn_local(async move {
					agent.wait_until_idle().await;
					let _ = reply.send(());
				});
			}
			// Cancel only flips the session's cancellation flag — instantaneous, so
			// run it inline to take effect immediately even while a prompt is in flight.
			Command::Cancel(n) => {
				let _ = agent.cancel(n).await;
			}
			Command::Initialize(req, reply) => {
				let agent = Rc::clone(&agent);
				tokio::task::spawn_local(async move {
					let _ = reply.send(agent.initialize(*req).await);
				});
			}
			Command::Authenticate(req, reply) => {
				let agent = Rc::clone(&agent);
				tokio::task::spawn_local(async move {
					let _ = reply.send(agent.authenticate(req).await);
				});
			}
			Command::NewSession(req, reply) => {
				let agent = Rc::clone(&agent);
				tokio::task::spawn_local(async move {
					let _ = reply.send(agent.new_session(req).await);
				});
			}
			Command::LoadSession(req, reply) => {
				let agent = Rc::clone(&agent);
				tokio::task::spawn_local(async move {
					let _ = reply.send(agent.load_session(req).await);
				});
			}
			Command::Prompt(req, reply) => {
				let agent = Rc::clone(&agent);
				tokio::task::spawn_local(async move {
					let _ = reply.send(agent.prompt(req).await);
				});
			}
			Command::Ext(req, reply) => {
				let agent = Rc::clone(&agent);
				tokio::task::spawn_local(async move {
					let _ = reply.send(agent.ext_method(req).await);
				});
			}
		}
	}
}

/// Bridge one typed ACP request to the actor: offload onto a background task (so the
/// dispatch loop stays free for `cancel`), forward the request, await the actor's
/// reply, and deliver it through the `Responder`. The task is registered with
/// `in_flight` before it is spawned, so EOF shutdown waits for its reply.
fn forward<Resp>(
	cmd_tx: &mpsc::UnboundedSender<Command>,
	in_flight: &TaskTracker,
	cx: &ConnectionTo<Client>,
	responder: Responder<Resp>,
	make: impl FnOnce(oneshot::Sender<Result<Resp, agent_client_protocol::Error>>) -> Command + Send + 'static,
) -> Result<(), agent_client_protocol::Error>
where
	Resp: agent_client_protocol::JsonRpcResponse + Send + 'static,
{
	let cmd_tx = cmd_tx.clone();
	cx.spawn(in_flight.track_future(async move {
		let (tx, rx) = oneshot::channel();
		cmd_tx
			.send(make(tx))
			.map_err(|_| agent_client_protocol::Error::internal_error().data("acp actor unavailable"))?;
		let result = rx
			.await
			.map_err(|_| agent_client_protocol::Error::internal_error().data("acp actor dropped reply"))?;
		responder.respond_with_result(result)
	}))
}

/// Serve `agent` to the one client at the other end of `outgoing` and `incoming`, until
/// that client closes its end: stdio for an `octomind acp` process, an in-memory pipe
/// for an agent hosted by the process that drives it.
pub(super) async fn serve<W, R>(agent: Rc<OctomindAgent>, outgoing: W, incoming: R) -> anyhow::Result<()>
where
	W: tokio::io::AsyncWrite + Send + 'static,
	R: tokio::io::AsyncRead + Send + 'static,
{
	let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<Command>();
	tokio::task::spawn_local(run_actor(Rc::clone(&agent), cmd_rx));

	// Every accepted client request, from its handler until its response is
	// queued. A client may pipeline requests and close stdin at once; EOF must
	// not drop those replies.
	let in_flight = TaskTracker::new();

	let transport = ByteStreams::new(outgoing.compat_write(), incoming.compat());

	let result = agent_client_protocol::Agent
		.v1()
		.name("octomind")
		.on_receive_request(
			{
				let cmd_tx = cmd_tx.clone();
				let in_flight = in_flight.clone();
				async move |req: InitializeRequest, responder, cx: ConnectionTo<Client>| {
					forward(&cmd_tx, &in_flight, &cx, responder, move |tx| {
						Command::Initialize(Box::new(req), tx)
					})
				}
			},
			agent_client_protocol::on_receive_request!(),
		)
		.on_receive_request(
			{
				let cmd_tx = cmd_tx.clone();
				let in_flight = in_flight.clone();
				async move |req: AuthenticateRequest, responder, cx: ConnectionTo<Client>| {
					forward(&cmd_tx, &in_flight, &cx, responder, move |tx| {
						Command::Authenticate(req, tx)
					})
				}
			},
			agent_client_protocol::on_receive_request!(),
		)
		.on_receive_request(
			{
				let cmd_tx = cmd_tx.clone();
				let in_flight = in_flight.clone();
				async move |req: NewSessionRequest, responder, cx: ConnectionTo<Client>| {
					forward(&cmd_tx, &in_flight, &cx, responder, move |tx| {
						Command::NewSession(req, tx)
					})
				}
			},
			agent_client_protocol::on_receive_request!(),
		)
		.on_receive_request(
			{
				let cmd_tx = cmd_tx.clone();
				let in_flight = in_flight.clone();
				async move |req: LoadSessionRequest, responder, cx: ConnectionTo<Client>| {
					forward(&cmd_tx, &in_flight, &cx, responder, move |tx| {
						Command::LoadSession(req, tx)
					})
				}
			},
			agent_client_protocol::on_receive_request!(),
		)
		.on_receive_request(
			{
				let cmd_tx = cmd_tx.clone();
				let in_flight = in_flight.clone();
				async move |req: PromptRequest, responder, cx: ConnectionTo<Client>| {
					forward(&cmd_tx, &in_flight, &cx, responder, move |tx| Command::Prompt(req, tx))
				}
			},
			agent_client_protocol::on_receive_request!(),
		)
		// Custom `_octomind/command` extension methods. Registered after the typed
		// handlers so they match their own methods first; only ext methods reach here.
		.on_receive_request(
			{
				let cmd_tx = cmd_tx.clone();
				let oauth = agent.oauth.clone();
				let in_flight = in_flight.clone();
				async move |req: ClientRequest, responder: Responder<serde_json::Value>, cx: ConnectionTo<Client>| {
					match req {
						ClientRequest::ExtMethodRequest(ext)
							if ext.method.as_ref() == super::oauth::RESPONSE_METHOD =>
						{
							responder.respond_with_result(oauth.resolve(&ext))
						}
						ClientRequest::ExtMethodRequest(ext) => {
							let cmd_tx = cmd_tx.clone();
							cx.spawn(in_flight.track_future(async move {
								let (tx, rx) = oneshot::channel();
								cmd_tx.send(Command::Ext(ext, tx)).map_err(|_| {
									agent_client_protocol::Error::internal_error().data("acp actor unavailable")
								})?;
								let value = rx
									.await
									.map_err(|_| {
										agent_client_protocol::Error::internal_error().data("acp actor dropped reply")
									})?
									.and_then(|resp| {
										serde_json::to_value(resp)
											.map_err(agent_client_protocol::Error::into_internal_error)
									});
								responder.respond_with_result(value)
							}))
						}
						_ => responder.respond_with_error(agent_client_protocol::Error::method_not_found()),
					}
				}
			},
			agent_client_protocol::on_receive_request!(),
		)
		.on_receive_notification(
			{
				let cmd_tx = cmd_tx.clone();
				async move |notif: CancelNotification, _cx: ConnectionTo<Client>| {
					let _ = cmd_tx.send(Command::Cancel(notif));
					Ok(())
				}
			},
			agent_client_protocol::on_receive_notification!(),
		)
		.connect_with(transport, {
			let oauth = agent.oauth.clone();
			async move |cx: ConnectionTo<Client>| {
				// Hand the long-lived client connection to the actor once serving starts.
				let _ = cmd_tx.send(Command::SetConnection(cx.clone()));
				// `incoming_closed` resolves only after the SDK has dispatched every
				// frame read before EOF, so each request the client sent is already
				// registered in `in_flight`. Wait for their replies, then keep stdout
				// and the session monitors alive until finite background work has
				// reported and every resulting inbox turn has finished. Returning
				// drains queued output before the connection closes.
				cx.incoming_closed().await;
				oauth.disconnect();
				in_flight.close();
				in_flight.wait().await;
				let (idle_tx, idle_rx) = oneshot::channel();
				if cmd_tx.send(Command::WaitUntilIdle(idle_tx)).is_ok() {
					let _ = idle_rx.await;
				}
				Ok(())
			}
		})
		.await;

	if let Err(e) = result {
		log_debug!("ACP: connection ended: {}", e);
	}
	agent.finish_keepalives().await;
	agent.end_plugin_sessions().await;
	agent.record_telemetry();
	Ok(())
}
