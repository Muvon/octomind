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

// WebSocket server implementation

use super::engine_session::{self, EngineSessions};
use super::stream::{SessionStream, StreamSink, Streams};
use crate::config::Config;
use crate::mcp::oauth::browser;
use crate::protocol::{
	AckPayload, Attachment, AttachmentKind, CancelMessage, ClientMessage, CloseMessage, CommandInfo, CommandMessage,
	ElicitationResponseMessage, ServerMessage, SessionMessage, StatusPayload, UserMessage, COMMANDS_CAPABILITY,
	ELICITATION_CAPABILITY,
};
use crate::session::cache_keepalive::{KeepaliveHandle, WaitKind};
use crate::session::cancellation::{CancelHandle, SessionCancellation};
use crate::session::chat::session::{
	execute_api_call_and_process_response, prepare_for_api_call, run_pipe_if_enabled, setup_and_initialize_session,
	setup_system_prompt_and_cache, ChatSession, GenericSessionArgs,
};
use crate::session::chat::{Reach, BUILTIN_COMMANDS, RUN_COMMAND};
use crate::session::context::SessionId;
use crate::session::output::OutputMode;
use crate::{log_debug, log_error, log_info};
use anyhow::Result;
use futures_util::stream::SplitStream;
use futures_util::{SinkExt, StreamExt};
use std::collections::{HashMap, HashSet, VecDeque};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, OwnedSemaphorePermit, Semaphore};
use tokio_tungstenite::tungstenite::handshake::server::{Callback, ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::{
	header::{AUTHORIZATION, ORIGIN},
	StatusCode,
};
use tokio_tungstenite::tungstenite::{error::ProtocolError, Error as WebSocketError, Message};
use tokio_tungstenite::WebSocketStream;
use tokio_util::sync::CancellationToken;

/// Per-session processing locks to prevent concurrent access to the same session.
type SessionLocks = Arc<Mutex<HashMap<String, Weak<tokio::sync::Mutex<()>>>>>;

/// Sessions that have a background monitor (see `ensure_session_monitor`).
type Monitors = Arc<std::sync::Mutex<HashSet<String>>>;

/// Reply keepalives of the sessions idle after a turn with a client that can
/// answer, by session id (see `ServerState::start_keepalive`).
type Keepalives = Arc<std::sync::Mutex<HashMap<String, KeepaliveHandle>>>;

pub(super) const MAX_QUEUED_FRAMES: usize = 8192;
pub(super) const MAX_QUEUED_BYTES: usize = 16 * 1024 * 1024;
const MAX_DEFERRED_FRAMES: usize = 256;
const MAX_DEFERRED_BYTES: usize = 10 * 1024 * 1024;
const MAX_LOADED_SESSIONS: usize = 128;
const MAX_CONNECTIONS: usize = 64;
const MAX_CLIENT_REQUESTS: usize = 64;
const HANDSHAKE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
const WRITER_SHUTDOWN_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
/// A client silent for a whole interval after a ping is dropped, so half-open
/// connections cannot hold `MAX_CONNECTIONS` slots forever.
const HEARTBEAT_INTERVAL: std::time::Duration = std::time::Duration::from_secs(30);
/// Pause after a failed accept: errors like EMFILE persist until a connection
/// closes, and retrying at once would spin a core and flood the log.
const ACCEPT_RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(100);

/// The answer to any frame on an observer connection.
const OBSERVER_READ_ONLY_ERROR: &str = "observer connections are read-only";
/// The answer to `observe` on a connection that already bound a session: it may
/// own that session's output and answer its questions, which an observer never
/// does, so it would leave them stranded.
const OBSERVE_AFTER_BIND_ERROR: &str = "observe must come before any session bind on a connection";

/// Configs committed by a `/role` switch or restored from the session log on
/// load, keyed by session id. A tap role's servers exist only in the config its
/// switch resolved.
type RoleConfigs = Arc<Mutex<HashMap<String, Arc<Config>>>>;

/// Cancel triggers of the turns running right now, keyed by session id.
type ActiveTurns = Arc<std::sync::Mutex<HashMap<String, CancelHandle>>>;

/// Registers a running turn's cancel trigger for the turn's lifetime, so a
/// `cancel` frame from any connection reaches it, and deregisters it however
/// the turn ends. Turns of one session never overlap (the session lock), but
/// the removal still checks identity so a late drop never unhooks a newer turn.
pub(super) struct TurnGuard {
	turns: ActiveTurns,
	session_id: String,
	handle: CancelHandle,
}

impl TurnGuard {
	pub(super) fn register(server: &ServerState, session_id: &str, cancellation: &SessionCancellation) -> Self {
		let handle = cancellation.handle();
		server
			.turns
			.lock()
			.unwrap()
			.insert(session_id.to_string(), handle.clone());
		server.turn_started.notify_waiters();
		Self {
			turns: Arc::clone(&server.turns),
			session_id: session_id.to_string(),
			handle,
		}
	}
}

impl Drop for TurnGuard {
	fn drop(&mut self) {
		let mut turns = self.turns.lock().unwrap();
		if turns
			.get(&self.session_id)
			.is_some_and(|current| current.same_as(&self.handle))
		{
			turns.remove(&self.session_id);
		}
	}
}

/// Keeps background ownership and the session lock atomic to client admission.
pub(super) struct BackgroundTurnGuard<'a> {
	turns: Arc<std::sync::Mutex<HashSet<String>>>,
	session_id: String,
	guard: Option<tokio::sync::MutexGuard<'a, ()>>,
}

impl<'a> BackgroundTurnGuard<'a> {
	pub(super) fn try_lock(server: &ServerState, session_id: &str, lock: &'a Mutex<()>) -> Option<Self> {
		let mut turns = server.background_turns.lock().unwrap();
		let guard = lock.try_lock().ok()?;
		turns.insert(session_id.to_string());
		Some(Self {
			turns: Arc::clone(&server.background_turns),
			session_id: session_id.to_string(),
			guard: Some(guard),
		})
	}
}

impl Drop for BackgroundTurnGuard<'_> {
	fn drop(&mut self) {
		let mut turns = self.turns.lock().unwrap();
		drop(self.guard.take());
		turns.remove(&self.session_id);
	}
}

/// Server-wide state every connection shares, cloned into each connection as one
/// value instead of a parameter per field.
#[derive(Clone)]
pub(super) struct ServerState {
	pub(super) config: Arc<Config>,
	pub(super) role: String,
	/// Active sessions (session_id -> ChatSession).
	sessions: Arc<Mutex<HashMap<String, ChatSession>>>,
	/// Active sessions an outside engine answers.
	pub(super) engine_sessions: EngineSessions,
	/// Held for a message's entire processing, so different connections never
	/// drive the same session concurrently.
	pub(super) session_locks: SessionLocks,
	pub(super) role_configs: RoleConfigs,
	turns: ActiveTurns,
	background_turns: Arc<std::sync::Mutex<HashSet<String>>>,
	client_requests: Arc<Semaphore>,
	/// Fired as a turn registers: a bind waiting on the session's lock learns the
	/// wait is a turn's ([`lock_for_bind`]).
	turn_started: Arc<tokio::sync::Notify>,
	/// Output streams of the loaded sessions: what each session sends, and to
	/// which connection.
	pub(super) streams: Streams,
	/// Includes loads and turns while their ChatSession is outside `sessions`.
	residents: Arc<std::sync::Mutex<HashSet<String>>>,
	/// Sessions whose background monitor runs: one each, from the session's
	/// first load until it is unloaded.
	monitors: Monitors,
	/// Prompt-cache keepalives of the sessions waiting for a client's reply.
	/// Each ends before the session's next turn, when its client leaves, or
	/// when the session unloads.
	keepalives: Keepalives,
	/// Browser origins permitted to open a connection. Empty = refuse every
	/// handshake that carries an `Origin` header.
	allow_origins: Arc<Vec<String>>,
	/// Shared secret every handshake must present as `Authorization: Bearer`.
	/// None = no authentication (the loopback-only default).
	token: Option<Arc<str>>,
}

impl ServerState {
	fn new(config: Arc<Config>, role: String, allow_origins: Vec<String>) -> Self {
		Self {
			config,
			role,
			sessions: Arc::default(),
			engine_sessions: EngineSessions::default(),
			session_locks: Arc::default(),
			role_configs: Arc::default(),
			turns: Arc::default(),
			background_turns: Arc::default(),
			client_requests: Arc::new(Semaphore::new(MAX_CLIENT_REQUESTS)),
			turn_started: Arc::default(),
			streams: Streams::default(),
			residents: Arc::default(),
			monitors: Arc::default(),
			keepalives: Arc::default(),
			allow_origins: Arc::new(allow_origins),
			token: None,
		}
	}

	/// A session of either kind is loaded, and nobody drives it right now.
	async fn is_loaded(&self, session_id: &str) -> bool {
		self.sessions.lock().await.contains_key(session_id) || self.engine_sessions.is_loaded(session_id).await
	}

	pub(super) fn reserve_session(&self, session_id: &str) -> Result<SessionReservation> {
		let mut residents = self.residents.lock().unwrap();
		let existing = residents.contains(session_id);
		anyhow::ensure!(
			existing || residents.len() < MAX_LOADED_SESSIONS,
			"WebSocket loaded session limit reached; close an idle session before loading another"
		);
		residents.insert(session_id.to_string());
		Ok(SessionReservation {
			residents: Arc::clone(&self.residents),
			session_id: session_id.to_string(),
			committed: existing,
		})
	}

	/// Keeps the session's prompt cache warm while its client may still reply.
	/// Does nothing without a connected client owning the output: nobody could
	/// answer, so a ping would only cost. Call it with the session lock held,
	/// so a disconnect's release ([`release_ownerless_keepalive`]) cannot run
	/// between the owner check and the handle's registration.
	fn start_keepalive(&self, chat_session: &ChatSession, config: &Config, stream: &SessionStream) {
		if !stream.has_live_owner() {
			return;
		}
		let Some(handle) = KeepaliveHandle::spawn(chat_session, config, WaitKind::Reply) else {
			return;
		};
		let session_id = chat_session.session.info.name.clone();
		let previous = self.keepalives.lock().unwrap().insert(session_id.clone(), handle);
		debug_assert!(
			previous.is_none(),
			"a turn started without finishing the session's keepalive"
		);
		// A disconnect's `hang_up` scans the handles without the session lock:
		// if it ran between the owner check above and the insert, it missed
		// this one. Its first ping is an interval away, so dropping it here
		// stops it with nothing billed.
		if !stream.has_live_owner() {
			self.keepalives.lock().unwrap().remove(&session_id);
		}
	}

	/// Ends the session's keepalive, if it has one, bills its pings and records
	/// the wait. `answered`: the client acted (a turn or a command), not a
	/// disconnect or an unload. Returns the ping count.
	async fn finish_keepalive(&self, chat_session: &mut ChatSession, answered: bool) -> usize {
		let handle = self.keepalives.lock().unwrap().remove(&chat_session.session.info.name);
		let Some(handle) = handle else {
			return 0;
		};
		handle.finish(chat_session, answered).await
	}
	/// Restarts the session's keepalive after a command frame that ends without
	/// running a turn. `finish_keepalive` already removed the old handle, so this
	/// cannot double-start; without it an early return (a completed `/done`, a
	/// failed or unknown command) leaves an idle connected session with its
	/// cache unpinged. Terminal commands (Exit/SwitchSession) must not call this.
	async fn restart_keepalive(&self, chat_session: &ChatSession, stream: &SessionStream) {
		let next_turn_config = session_config(&self.config, &self.role_configs, chat_session).await;
		self.start_keepalive(chat_session, &next_turn_config, stream);
	}
}

/// A failed load releases its admission slot; a loaded session keeps it until
/// an explicit close, so reconnects never discard pending handbacks or state.
pub(super) struct SessionReservation {
	residents: Arc<std::sync::Mutex<HashSet<String>>>,
	session_id: String,
	pub(super) committed: bool,
}

impl Drop for SessionReservation {
	fn drop(&mut self) {
		if !self.committed {
			self.residents.lock().unwrap().remove(&self.session_id);
		}
	}
}

#[derive(Default)]
struct ConnectionAdmission {
	transport: Option<Arc<OwnedSemaphorePermit>>,
	work: Option<OwnedSemaphorePermit>,
}

/// Per-connection context passed to the message handlers.
pub(super) struct ConnCtx {
	pub(super) server: ServerState,
	closed: CancellationToken,
	admission: std::sync::Mutex<ConnectionAdmission>,
}

impl ConnCtx {
	fn admit_work(&self) -> Result<(), tokio::sync::TryAcquireError> {
		let mut admission = self.admission.lock().unwrap();
		if admission.work.is_none() {
			admission.work = Some(Arc::clone(&self.server.client_requests).try_acquire_owned()?);
			if self.closed.is_cancelled() {
				admission.transport.take();
			}
		}
		Ok(())
	}

	/// The client is gone: no session sends to it any more — its frames are held
	/// for the next bind — and the sessions it left without an owner stop
	/// pinging their prompt cache, since nobody can reply.
	fn hang_up(&self, ws_sender: &WsSender) {
		self.closed.cancel();
		self.server.streams.detach(ws_sender);
		let ownerless: Vec<String> = self
			.server
			.keepalives
			.lock()
			.unwrap()
			.keys()
			.filter(|session_id| !self.server.streams.open(session_id).has_live_owner())
			.cloned()
			.collect();
		for session_id in ownerless {
			tokio::spawn(release_ownerless_keepalive(self.server.clone(), session_id));
		}
	}
}

/// Hangs a connection up however serving it ends, an error return included.
struct HangUpOnExit<'a> {
	ctx: &'a ConnCtx,
	ws_sender: &'a WsSender,
}

impl Drop for HangUpOnExit<'_> {
	fn drop(&mut self) {
		self.ctx.hang_up(self.ws_sender);
	}
}

/// WebSocket server for handling AI sessions
pub struct WebSocketServer {
	addr: SocketAddr,
	state: ServerState,
}

impl WebSocketServer {
	/// Create a new WebSocket server
	pub fn new(host: &str, port: u16, config: Config, role: String, allow_origins: Vec<String>) -> Result<Self> {
		let addr: SocketAddr = format!("{}:{}", host, port).parse()?;
		Ok(Self {
			addr,
			state: ServerState::new(Arc::new(config), role, allow_origins),
		})
	}

	/// Require every handshake to carry `Authorization: Bearer <token>`.
	/// `None` (or an empty token) keeps the server unauthenticated.
	pub fn with_token(mut self, token: Option<String>) -> Self {
		self.state.token = token.filter(|t| !t.is_empty()).map(Arc::from);
		self
	}

	/// One telemetry row for every session still loaded, for the moment the server
	/// is asked to stop: no client closed them, so nothing else reports them. A
	/// session a connection held at that moment (in a turn, a command or a close)
	/// is out of the map and gets no row, and neither does what was counted
	/// outside any session, such as an MCP server that failed when the server started.
	pub async fn record_open_sessions(&self) {
		for (session_id, chat_session) in self.state.sessions.lock().await.iter() {
			// One request carries only so many rows, and a server can hold more sessions.
			if crate::telemetry::buffer_is_full() {
				crate::telemetry::send_buffered().await;
			}
			record_session_end(&self.state, session_id, chat_session);
		}
	}

	/// End the programs of all outside engines, for the moment the server is asked to
	/// stop. Their conversations stay in the engines' own files.
	pub async fn shut_down_engines(&self) {
		self.state.engine_sessions.programs.shut_down().await;
	}

	/// Start the WebSocket server
	pub async fn start(&self) -> Result<()> {
		let listener = TcpListener::bind(&self.addr).await?;
		// The bound address, not the requested one: `--port 0` picks a free port,
		// and an embedder that spawned us reads it from this line.
		let addr = listener.local_addr()?;
		log_info!("WebSocket server listening on ws://{}", addr);
		println!("🚀 WebSocket server started on ws://{}", addr);
		if self.state.token.is_some() {
			println!("Connections must authenticate (OCTOMIND_SERVER_TOKEN is set)");
		}
		if self.state.allow_origins.is_empty() {
			println!("Browser connections refused (no --allow-origin configured)");
		} else {
			println!("Allowed browser origins: {}", self.state.allow_origins.join(", "));
		}
		println!("Press Ctrl+C to stop the server");

		let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
		let mut connections = tokio::task::JoinSet::new();
		loop {
			tokio::select! {
				biased;
				Some(joined) = connections.join_next() => {
					// A panicking handler ends only its own connection.
					if let Err(e) = joined {
						log_error!("Connection handler task failed: {}", e);
					}
				}
				accepted = async {
					let slot = Arc::clone(&slots).acquire_owned().await.expect("connection admission stays open");
					listener.accept().await.map(|(stream, peer)| (stream, peer, slot))
				} => {
					let (stream, peer_addr, slot) = match accepted {
						Ok(accepted) => accepted,
						Err(e) => {
							log_error!("Failed to accept connection: {}", e);
							tokio::time::sleep(ACCEPT_RETRY_DELAY).await;
							continue;
						}
					};
					log_info!("Connection accepted from {}", peer_addr);

					let state = self.state.clone();
					connections.spawn(async move {
						if let Err(e) = handle_connection(stream, peer_addr, state, slot).await {
							log_error!("Connection handler failed for {}: {}", peer_addr, e);
						}
					});
				}
			}
		}
	}
}

/// Vets a handshake before the welcome frame: the `Origin` allowlist, then the
/// shared-secret token when one is configured.
///
/// WebSocket upgrades are covered by neither CORS nor the same-origin policy, so
/// without the origin check any page the operator visits can open a socket to a
/// loopback-bound server and drive the agent with full tool access. Native
/// clients send no `Origin` header and are unaffected; browsers always send one,
/// so a present-but-unlisted origin is refused. The token closes the remaining
/// gap — any other local process — for embedders that spawn the server.
///
/// A named callback type rather than a closure: tungstenite's handshake contract
/// fixes the error type, and carrying it through a signature of our own is what
/// makes an oversized `Err` variant our problem instead of the library's.
struct HandshakeGuard {
	origins: Arc<Vec<String>>,
	token: Option<Arc<str>>,
}

impl Callback for HandshakeGuard {
	fn on_request(self, request: &Request, response: Response) -> Result<Response, ErrorResponse> {
		// Absent header — not a browser.
		if let Some(value) = request.headers().get(ORIGIN) {
			let origin = value.to_str().unwrap_or_default();
			if !self.origins.iter().any(|allowed| allowed == origin) {
				log_error!("Rejected WebSocket handshake from origin '{}'", origin);
				return Err(refusal(
					StatusCode::FORBIDDEN,
					"Origin not allowed. Start the server with --allow-origin <ORIGIN> to permit it.",
				));
			}
		}

		if let Some(token) = &self.token {
			let presented = request
				.headers()
				.get(AUTHORIZATION)
				.and_then(|value| value.to_str().ok())
				.and_then(|value| value.strip_prefix("Bearer "))
				.unwrap_or_default();
			if !constant_time_eq(presented.as_bytes(), token.as_bytes()) {
				log_error!("Rejected WebSocket handshake without a valid token");
				return Err(refusal(
					StatusCode::UNAUTHORIZED,
					"Missing or invalid token. Send `Authorization: Bearer <OCTOMIND_SERVER_TOKEN>`.",
				));
			}
		}

		Ok(response)
	}
}

fn refusal(status: StatusCode, body: &str) -> ErrorResponse {
	Response::builder()
		.status(status)
		.body(Some(body.to_string()))
		.expect("static refusal response is always valid")
}

/// Compares without an early exit, so response timing does not reveal how much
/// of a guessed token matched.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
	a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Read half of a connection. Pings the client every interval and ends the
/// stream once a whole interval passes without any frame from it (a pong
/// counts), so dead peers release their connection slot.
struct WsReader {
	frames: Option<SplitStream<WebSocketStream<TcpStream>>>,
	heartbeat: tokio::time::Interval,
	heard: bool,
	peer_addr: SocketAddr,
}

impl WsReader {
	fn new(
		frames: SplitStream<WebSocketStream<TcpStream>>,
		peer_addr: SocketAddr,
		interval: std::time::Duration,
	) -> Self {
		let mut heartbeat = tokio::time::interval_at(tokio::time::Instant::now() + interval, interval);
		heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
		Self {
			frames: Some(frames),
			heartbeat,
			heard: true,
			peer_addr,
		}
	}

	/// Cancel-safe: both awaited futures are, and state changes are synchronous.
	async fn next(&mut self, ws_sender: &WsSender) -> Option<Result<Message, tokio_tungstenite::tungstenite::Error>> {
		let frames = self.frames.as_mut()?;
		loop {
			tokio::select! {
				frame = frames.next() => {
					self.heard = true;
					return frame;
				}
				_ = self.heartbeat.tick() => {
					if !std::mem::replace(&mut self.heard, false) {
						log_info!("Client {} missed its heartbeat, closing", self.peer_addr);
						return None;
					}
					if let Err(error) = ws_sender.send(Message::Ping(Default::default())) {
						log_debug!("Failed to ping {}: {}", self.peer_addr, error);
						return None;
					}
				}
			}
		}
	}
}

/// Client-bound half of a connection. A writer task owns the socket sink, so
/// the frame being processed and the reader — which answers `cancel` frames and
/// pings while that frame runs — both send without sharing it. Frames keep their
/// order; a send fails once the socket is gone, as a direct write would.
#[derive(Clone)]
pub(crate) struct WsSender {
	tx: tokio::sync::mpsc::Sender<QueuedFrame>,
	bytes: Arc<tokio::sync::Semaphore>,
	closed: CancellationToken,
	peer_close: CancellationToken,
}

pub(crate) struct QueuedFrame {
	pub(crate) frame: Message,
	_bytes: tokio::sync::OwnedSemaphorePermit,
}

impl WsSender {
	fn spawn(
		sink: futures_util::stream::SplitSink<WebSocketStream<TcpStream>, Message>,
		connection_slot: Arc<OwnedSemaphorePermit>,
	) -> (Self, tokio::task::JoinHandle<()>) {
		let (sender, mut rx) = Self::channel();
		let closed = sender.closed.clone();
		let peer_close = sender.peer_close.clone();
		let writer = tokio::spawn(async move {
			// Drop the sink before returning its share of the connection slot.
			let _connection_slot = connection_slot;
			let mut sink = sink;
			loop {
				let queued = tokio::select! {
					biased;
					_ = closed.cancelled() => return,
					_ = peer_close.cancelled() => break,
					queued = rx.recv() => queued,
				};
				let Some(queued) = queued else { break };
				tokio::select! {
					biased;
					_ = closed.cancelled() => return,
					_ = peer_close.cancelled() => break,
					result = sink.send(queued.frame) => {
						if let Err(e) = result {
							// Reading Close can make a concurrent write fail before the
							// reader signals us. Still flush tungstenite's queued reply.
							if matches!(e, WebSocketError::Protocol(ProtocolError::SendAfterClosing)) {
								break;
							}
							log_debug!("WebSocket write failed, closing the writer: {}", e);
							closed.cancel();
							return;
						}
					}
				}
			}
			drop(rx);
			let shutdown = async {
				match sink.close().await {
					// Close tries the SplitSink slot first. If the reader has since
					// received Close, the rejected application frame is now gone;
					// flush tungstenite's queued reply within the same deadline.
					Err(WebSocketError::Protocol(ProtocolError::SendAfterClosing)) => sink.flush().await,
					result => result,
				}
			};
			match tokio::time::timeout(WRITER_SHUTDOWN_TIMEOUT, shutdown).await {
				Ok(Ok(())) => {}
				Ok(Err(error)) => log_debug!("WebSocket close failed: {}", error),
				Err(_) => log_debug!("WebSocket close timed out"),
			}
		});
		(sender, writer)
	}

	pub(crate) fn same_channel(&self, other: &Self) -> bool {
		self.tx.same_channel(&other.tx)
	}

	pub(crate) fn send(&self, frame: Message) -> Result<()> {
		anyhow::ensure!(!self.closed.is_cancelled(), "WebSocket connection closed");
		let permits = u32::try_from(frame.len().max(1))
			.ok()
			.and_then(|size| Arc::clone(&self.bytes).try_acquire_many_owned(size).ok());
		let Some(permits) = permits else {
			self.closed.cancel();
			anyhow::bail!("WebSocket outgoing byte limit exceeded");
		};
		if let Err(error) = self.tx.try_send(QueuedFrame { frame, _bytes: permits }) {
			self.closed.cancel();
			return Err(anyhow::anyhow!("WebSocket outgoing queue unavailable: {}", error));
		}
		Ok(())
	}

	pub(crate) fn channel() -> (Self, tokio::sync::mpsc::Receiver<QueuedFrame>) {
		let (tx, rx) = tokio::sync::mpsc::channel(MAX_QUEUED_FRAMES);
		(
			Self {
				tx,
				bytes: Arc::new(tokio::sync::Semaphore::new(MAX_QUEUED_BYTES)),
				closed: CancellationToken::new(),
				peer_close: CancellationToken::new(),
			},
			rx,
		)
	}
}

struct RunSubscriptions(WsSender);

impl Drop for RunSubscriptions {
	fn drop(&mut self) {
		if let Err(error) = crate::session::tap_runs::unbind_run_events(&self.0) {
			crate::log_error!("Failed to remove WebSocket run subscriptions: {}", error);
		}
	}
}

/// Handle a single WebSocket connection
async fn handle_connection(
	stream: TcpStream,
	peer_addr: SocketAddr,
	server: ServerState,
	slot: OwnedSemaphorePermit,
) -> Result<()> {
	// Accept WebSocket connection with compression enabled
	let ws_config = tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default()
		.max_message_size(Some(crate::protocol::MAX_MESSAGE_BYTES))
		.max_frame_size(Some(crate::protocol::MAX_MESSAGE_BYTES))
		.accept_unmasked_frames(false);

	let ws_stream = tokio::time::timeout(
		HANDSHAKE_TIMEOUT,
		tokio_tungstenite::accept_hdr_async_with_config(
			stream,
			HandshakeGuard {
				origins: Arc::clone(&server.allow_origins),
				token: server.token.clone(),
			},
			Some(ws_config),
		),
	)
	.await??;
	log_info!("WebSocket handshake completed for {}", peer_addr);

	let (sink, frames) = ws_stream.split();
	let slot = Arc::new(slot);
	let ctx = ConnCtx {
		server,
		closed: CancellationToken::new(),
		admission: std::sync::Mutex::new(ConnectionAdmission {
			transport: Some(slot.clone()),
			work: None,
		}),
	};
	let mut ws_receiver = WsReader::new(frames, peer_addr, HEARTBEAT_INTERVAL);
	let (ws_sender, writer) = WsSender::spawn(sink, slot);
	let mut writer = tokio_util::task::AbortOnDropHandle::new(writer);

	let result = serve_connection(&mut ws_receiver, &ws_sender, peer_addr, &ctx).await;
	drop(ws_receiver);
	drop(ctx);

	// Let the writer flush what is queued and close the socket.
	drop(ws_sender);
	match tokio::time::timeout(WRITER_SHUTDOWN_TIMEOUT, &mut writer).await {
		Ok(joined) => joined?,
		Err(_) => {
			writer.abort();
			if let Err(error) = writer.await {
				if !error.is_cancelled() {
					return Err(error.into());
				}
			}
		}
	}
	result
}

async fn serve_connection(
	ws_receiver: &mut WsReader,
	ws_sender: &WsSender,
	peer_addr: SocketAddr,
	ctx: &ConnCtx,
) -> Result<()> {
	let _run_subscriptions = RunSubscriptions(ws_sender.clone());
	// Track session IDs used on this connection for cleanup on disconnect
	let mut active_session_ids: HashSet<String> = HashSet::new();

	// Send welcome message
	let welcome = ServerMessage::status(
		format!("Connected to Octomind WebSocket server (role: {})", ctx.server.role),
		None,
	);
	send_message(ws_sender, &welcome).await?;

	let _hang_up = HangUpOnExit { ctx, ws_sender };

	// Frames read while an earlier frame was still processing, in arrival order.
	let mut deferred: VecDeque<Message> = VecDeque::new();
	// The client side ended while a frame was processing.
	let mut stream_ended = false;
	// The connection sent `observe`: from then on it only reads.
	let mut observing = false;

	loop {
		let msg = if let Some(frame) = deferred.pop_front() {
			Ok(frame)
		} else if stream_ended {
			break;
		} else {
			match tokio::select! {
				_ = ws_sender.closed.cancelled() => None,
				frame = ws_receiver.next(ws_sender) => frame,
			} {
				Some(msg) => msg,
				None => break, // stream ended
			}
		};

		match msg {
			Ok(Message::Text(text)) => {
				log_debug!("Received message from {}: {} bytes", peer_addr, text.len());
				if observing {
					send_message(ws_sender, &ServerMessage::error(OBSERVER_READ_ONLY_ERROR.to_string())).await?;
					continue;
				}
				let Some(client_msg) = accept_client_frame(&text, ws_sender, peer_addr).await? else {
					continue;
				};
				if let ClientMessage::Observe(observe) = &client_msg {
					if !active_session_ids.is_empty() {
						send_message(ws_sender, &ServerMessage::error(OBSERVE_AFTER_BIND_ERROR.to_string())).await?;
						continue;
					}
					ctx.server.streams.observe(ws_sender, &observe.sessions)?;
					observing = true;
					continue;
				}

				match &client_msg {
					ClientMessage::Cancel(cancel) => {
						cancel_turn(&ctx.server, cancel);
						continue;
					}
					ClientMessage::RunLog(request) => {
						handle_run_log(request.clone(), ws_sender).await?;
						continue;
					}
					ClientMessage::OAuthResponse(response) => {
						handle_oauth_response(&ctx.server, ws_sender, response.clone()).await?;
						continue;
					}
					ClientMessage::OAuthStart(start) => {
						handle_oauth_start(&ctx.server, ws_sender, start.clone()).await?;
						continue;
					}
					ClientMessage::ElicitationResponse(response) => {
						handle_elicitation_response(response.clone(), ws_sender).await?;
						continue;
					}
					_ => {}
				}

				let request_id = client_msg.request_id().map(ToOwned::to_owned);
				if matches!(client_msg, ClientMessage::Message(_) | ClientMessage::Command(_))
					&& ctx.admit_work().is_err()
				{
					send_message(ws_sender, &server_busy(request_id)).await?;
					continue;
				}
				// Process the message, still reading the socket meanwhile: `cancel`
				// frames act at once, pings are answered, everything else waits its turn.
				let processing = process_client_message(client_msg, ws_sender, ctx, &mut active_session_ids);
				let result = read_while_processing(
					processing,
					ws_receiver,
					ws_sender,
					ctx,
					&mut deferred,
					&mut stream_ended,
					peer_addr,
				)
				.await;
				// Detached handlers keep their permit until their deferred input drains.
				if !stream_ended {
					ctx.admission.lock().unwrap().work.take();
				}
				if let Err(e) = result {
					log_error!("Message processing failed for {}: {}", peer_addr, e);
					let error = ServerMessage::error_for_request(format!("Internal error: {}", e), request_id);
					send_message(ws_sender, &error).await?;
				}
			}
			Ok(Message::Binary(_)) => {
				let error =
					ServerMessage::error("Unsupported WebSocket message type: send JSON text frames".to_string());
				send_message(ws_sender, &error).await?;
			}
			Ok(Message::Close(_)) => {
				ws_sender.peer_close.cancel();
				log_info!("Client {} closed connection", peer_addr);
				break;
			}
			Ok(Message::Ping(data)) => {
				log_debug!("Ping received from {}", peer_addr);
				// Respond to ping with pong
				if let Err(e) = ws_sender.send(Message::Pong(data)) {
					log_error!("Failed to send pong to {}: {}", peer_addr, e);
					break;
				}
			}
			Ok(Message::Pong(_)) => {
				// Ignore pong replies; they are transport-level control frames.
			}
			Ok(_) => {}
			Err(e) => {
				log_error!("WebSocket protocol error from {}: {}", peer_addr, e);
				break;
			}
		}
	}

	// Session notification sinks outlive connections and hold only bounded replay.
	//
	// INVARIANT: Do NOT call stop_all_servers() here. MCP server processes are shared
	// across all active sessions. Killing them on disconnect would break other sessions
	// that are still using the same servers — which is also why a role switch never
	// stops any. stop_all_servers() is only called on process shutdown (main.rs).
	log_info!(
		"Connection closed: {} (cleaned up {} session(s))",
		peer_addr,
		active_session_ids.len()
	);
	Ok(())
}

/// Worded like the busy-session error: clients that retry on that sentence also
/// retry here, and `code` tells the two apart.
fn server_busy(request_id: Option<String>) -> ServerMessage {
	ServerMessage::coded_error(
		"WebSocket server is busy processing another request. Please wait.".into(),
		request_id,
		"server_busy",
	)
}

/// A sign-in the user asked for cannot begin here: the session is not loaded, or
/// this connection never negotiated `oauth_v1`.
fn oauth_unavailable(id: &str) -> ServerMessage {
	ServerMessage::Error(crate::protocol::ErrorPayload {
		message: "Cannot start an OAuth sign-in on this connection".into(),
		request_id: browser::valid_id(id).then(|| id.to_owned()),
		code: Some("oauth_unavailable".into()),
	})
}

fn oauth_response_frame(text: &str) -> Option<serde_json::Value> {
	serde_json::from_str::<serde_json::Value>(text)
		.ok()
		.filter(|value| value["type"] == "oauth_response")
}

fn oauth_gone(id: Option<&str>) -> ServerMessage {
	let request_id = id.filter(|id| browser::valid_id(id));
	ServerMessage::Error(crate::protocol::ErrorPayload {
		message: "No matching pending OAuth request".into(),
		request_id: request_id.map(ToOwned::to_owned),
		code: Some("oauth_gone".into()),
	})
}

/// Parse, validate and acknowledge one client text frame. Invalid frames are
/// answered with an error here and yield `None`. A `session` bind is
/// acknowledged by its handler instead, once it knows the session's stream, and
/// an `observe` by the `observing` frame.
async fn accept_client_frame(text: &str, ws_sender: &WsSender, peer_addr: SocketAddr) -> Result<Option<ClientMessage>> {
	// Parse client message
	let client_msg = match serde_json::from_str::<ClientMessage>(text) {
		Ok(msg) => {
			if !matches!(msg, ClientMessage::OAuthResponse(_)) {
				log_debug!("Parsed message: {:?}", msg);
			}
			msg
		}
		Err(e) => {
			let error = if let Some(frame) = oauth_response_frame(text) {
				oauth_gone(frame["id"].as_str())
			} else {
				log_error!("Invalid JSON from {}: {}", peer_addr, e);
				ServerMessage::error(format!("Invalid JSON: {}", e))
			};
			send_message(ws_sender, &error).await?;
			return Ok(None);
		}
	};

	// Validate message
	if let Err(e) = client_msg.validate() {
		let error = if let ClientMessage::OAuthResponse(response) = client_msg {
			oauth_gone(Some(&response.id))
		} else if let ClientMessage::OAuthStart(start) = client_msg {
			oauth_unavailable(&start.id)
		} else {
			log_error!("Message validation failed from {}: {}", peer_addr, e);
			match client_msg {
				ClientMessage::RunLog(request) => {
					ServerMessage::RunLog(crate::protocol::RunLogPayload::error(request, e))
				}
				other => ServerMessage::error_for_request(e, other.request_id().map(ToOwned::to_owned)),
			}
		};
		send_message(ws_sender, &error).await?;
		return Ok(None);
	}

	if !matches!(
		client_msg,
		ClientMessage::Session(_)
			| ClientMessage::Observe(_)
			| ClientMessage::OAuthResponse(_)
			| ClientMessage::OAuthStart(_)
	) {
		send_message(ws_sender, &ServerMessage::ack(&client_msg)).await?;
	}
	Ok(Some(client_msg))
}

/// Drive one client frame to completion while still reading the socket.
///
/// Cancel, run-log, elicitation, and OAuth frames must remain usable during a running turn. Pings are
/// answered so a keepalive never times out behind a long turn. Every other frame is deferred
/// and processed afterwards in arrival order, exactly as if it had been read then.
///
/// If the client closes or drops the connection while the frame runs a turn,
/// the turn keeps running: its frames are held in the session's stream and go
/// to the session's next bind, which can resume reading where this one left
/// off. Until the turn ends, the session's lock answers other frames "busy".
async fn read_while_processing(
	processing: impl std::future::Future<Output = Result<()>>,
	ws_receiver: &mut WsReader,
	ws_sender: &WsSender,
	ctx: &ConnCtx,
	deferred: &mut VecDeque<Message>,
	stream_ended: &mut bool,
	peer_addr: SocketAddr,
) -> Result<()> {
	let abandon = |ws_receiver: &mut WsReader, stream_ended: &mut bool| {
		// The turn still owns its session, not the disconnected transport.
		ws_receiver.frames.take();
		if !ws_sender.peer_close.is_cancelled() {
			ws_sender.closed.cancel();
		}
		*stream_ended = true;
		log_info!("Client {} left while a frame was processing", peer_addr);
		ctx.hang_up(ws_sender);
		// Only accounted work may outlive its transport slot. If work starts
		// later (e.g. a bind acquires the session lock), admission releases it.
		let mut admission = ctx.admission.lock().unwrap();
		if admission.work.is_some() {
			admission.transport.take();
		}
	};
	tokio::pin!(processing);
	let mut deferred_bytes: usize = deferred.iter().map(Message::len).sum();
	loop {
		tokio::select! {
			result = &mut processing => return result,
			_ = ws_sender.closed.cancelled(), if !*stream_ended => abandon(ws_receiver, stream_ended),
			frame = ws_receiver.next(ws_sender), if !*stream_ended => match frame {
				Some(Ok(Message::Text(text))) => {
					let immediate = match serde_json::from_str::<ClientMessage>(&text) {
						Ok(ClientMessage::Cancel(_) | ClientMessage::RunLog(_) | ClientMessage::ElicitationResponse(_) | ClientMessage::OAuthResponse(_) | ClientMessage::OAuthStart(_)) => true,
						Ok(_) => false,
						Err(_) => oauth_response_frame(&text).is_some(),
					};
					if !immediate {
						if deferred.len() >= MAX_DEFERRED_FRAMES || text.len() > MAX_DEFERRED_BYTES - deferred_bytes {
							let request_id = serde_json::from_str::<ClientMessage>(&text)
								.ok().and_then(|msg| msg.request_id().map(ToOwned::to_owned));
							let error = ServerMessage::error_for_request("WebSocket pending input limit exceeded".into(), request_id);
							if let Err(error) = send_message(ws_sender, &error).await {
								log_debug!("Failed to reject queued input from {}: {}", peer_addr, error);
								abandon(ws_receiver, stream_ended);
							}
						} else {
							deferred_bytes += text.len();
							deferred.push_back(Message::Text(text));
						}
					} else {
						let handled = async {
							if let Some(message) = accept_client_frame(&text, ws_sender, peer_addr).await? {
								match message {
									ClientMessage::Cancel(cancel) => cancel_turn(&ctx.server, &cancel),
									ClientMessage::RunLog(request) => handle_run_log(request, ws_sender).await?,
									ClientMessage::OAuthResponse(response) => handle_oauth_response(&ctx.server, ws_sender, response).await?,
									ClientMessage::OAuthStart(start) => handle_oauth_start(&ctx.server, ws_sender, start).await?,
									ClientMessage::ElicitationResponse(response) => handle_elicitation_response(response, ws_sender).await?,
									_ => unreachable!("immediate control frame"),
								}
							}
							Ok::<(), anyhow::Error>(())
						}.await;
						if let Err(error) = handled {
							log_debug!("WebSocket control response failed for {}: {}", peer_addr, error);
							abandon(ws_receiver, stream_ended);
						}
					}
				}
				Some(Ok(Message::Ping(data))) => {
					if let Err(error) = ws_sender.send(Message::Pong(data)) {
						log_debug!("Failed to send pong to {}: {}", peer_addr, error);
						abandon(ws_receiver, stream_ended);
					}
				}
				Some(Ok(Message::Pong(_))) => {}
				Some(Ok(Message::Close(_))) => {
					ws_sender.peer_close.cancel();
					abandon(ws_receiver, stream_ended);
				}
				Some(Ok(Message::Binary(_))) => {
					let error = ServerMessage::error("Unsupported WebSocket message type: send JSON text frames".into());
					if let Err(error) = send_message(ws_sender, &error).await {
						log_debug!("Failed to reject binary input from {}: {}", peer_addr, error);
						abandon(ws_receiver, stream_ended);
					}
				}
				Some(Ok(_)) => {}
				Some(Err(e)) => {
					log_error!("WebSocket protocol error from {}: {}", peer_addr, e);
					abandon(ws_receiver, stream_ended);
				}
				None => abandon(ws_receiver, stream_ended),
			},
		}
	}
}

async fn handle_run_log(request: crate::protocol::RunLogMessage, sender: &WsSender) -> Result<()> {
	let reply = match super::run_events::replay(request.clone()).await {
		Ok(log) => ServerMessage::RunLog(log),
		Err(error) => ServerMessage::RunLog(crate::protocol::RunLogPayload::error(request, error.to_string())),
	};
	send_message(sender, &reply).await
}

/// Hand the user's answer to the MCP call waiting on it. An id nobody waits on
/// (answered already, or its tool call ended) is the client's error to hear about.
async fn handle_oauth_response(server: &ServerState, ws_sender: &WsSender, response: browser::Response) -> Result<()> {
	let request_id = response.id.clone();
	if !server.streams.resolve_oauth(ws_sender, response) {
		send_message(ws_sender, &oauth_gone(Some(&request_id))).await?;
	}
	Ok(())
}

/// Begin a sign-in beside whatever the session does. It runs on its own task, so
/// it neither waits for a turn nor ends with one.
async fn handle_oauth_start(server: &ServerState, ws_sender: &WsSender, start: browser::Start) -> Result<()> {
	match server.streams.start_oauth(ws_sender, &start) {
		browser::Started::New(starting) => {
			tokio::spawn(crate::session::context::with_session_id(
				start.session_id,
				crate::mcp::oauth::sign_in(starting, start.resource),
			));
			Ok(())
		}
		browser::Started::Waiting => Ok(()),
		browser::Started::Refused => send_message(ws_sender, &oauth_unavailable(&start.id)).await,
	}
}

async fn handle_elicitation_response(response: ElicitationResponseMessage, sender: &WsSender) -> Result<()> {
	if !crate::mcp::elicitation::resolve(&response.session_id, &response.id, response.result) {
		send_message(
			sender,
			&ServerMessage::elicitation_gone(&response.id, response.request_id),
		)
		.await?;
	}
	Ok(())
}

/// Stop the session's running turn, wherever it runs: on this connection, on
/// another one, or in the session's background inbox monitor.
fn cancel_turn(server: &ServerState, cancel: &CancelMessage) {
	let session_id = cancel.session_id.as_str();
	let running = server.turns.lock().unwrap().get(session_id).cloned();
	match running {
		Some(handle) => {
			log_info!("Cancelling the running turn of session {}", session_id);
			handle.cancel();
		}
		None => log_debug!("Cancel for session {} with no running turn", session_id),
	}
}

/// Process a client message and send responses
async fn process_client_message(
	client_msg: ClientMessage,
	ws_sender: &WsSender,
	ctx: &ConnCtx,
	active_session_ids: &mut HashSet<String>,
) -> Result<()> {
	match client_msg {
		// Boxed: a bind's future is deep, and inlined into the connection's it overflows
		// the compiler's layout depth.
		ClientMessage::Session(msg) => Box::pin(handle_session_message(msg, ws_sender, ctx, active_session_ids)).await,
		ClientMessage::Message(msg) => {
			let session_id = msg.session_id.clone();

			// Acquire per-session lock to prevent concurrent access
			let lock = get_or_create_session_lock(&session_id, &ctx.server.session_locks).await;
			let guard = match lock_for_client(&lock, &ctx.server, &session_id).await {
				Some(guard) => guard,
				None => {
					let error = ServerMessage::error_for_request(
						format!(
							"Session '{}' is busy processing another request. Please wait.",
							session_id
						),
						msg.request_id.clone(),
					);
					send_message(ws_sender, &error).await?;
					return Ok(());
				}
			};

			let result = crate::session::context::with_session_id(session_id.clone(), async {
				if engine_session::is_engine_session(&session_id) {
					engine_session::handle_message(msg, ws_sender, &ctx.server).await
				} else {
					handle_user_message(msg, ws_sender, &ctx.server).await
				}
			})
			.await;
			if ctx.server.is_loaded(&session_id).await {
				active_session_ids.insert(session_id.clone());
			}

			drop(guard);
			ctx.server.engine_sessions.wake(&session_id).await;
			wake_inbox_monitor(session_id).await;
			result
		}
		ClientMessage::Command(msg) => {
			let session_id = msg.session_id.clone();

			// Acquire per-session lock to prevent concurrent access
			let lock = get_or_create_session_lock(&session_id, &ctx.server.session_locks).await;
			let guard = match lock_for_client(&lock, &ctx.server, &session_id).await {
				Some(guard) => guard,
				None => {
					let error = ServerMessage::error_for_request(
						format!(
							"Session '{}' is busy processing another request. Please wait.",
							session_id
						),
						msg.request_id.clone(),
					);
					send_message(ws_sender, &error).await?;
					return Ok(());
				}
			};

			let result = crate::session::context::with_session_id(session_id.clone(), async {
				if engine_session::is_engine_session(&session_id) {
					engine_session::handle_command(msg, ws_sender, &ctx.server).await
				} else {
					handle_command_message(msg, ws_sender, &ctx.server).await
				}
			})
			.await;
			if ctx.server.is_loaded(&session_id).await {
				active_session_ids.insert(session_id.clone());
			} else {
				active_session_ids.remove(&session_id);
			}

			drop(guard);
			ctx.server.engine_sessions.wake(&session_id).await;
			wake_inbox_monitor(session_id).await;
			result
		}
		ClientMessage::RunLog(msg) => handle_run_log(msg, ws_sender).await,
		// Normally applied by the connection loop at once; this arm covers a frame deferred behind a turn.
		ClientMessage::OAuthResponse(msg) => handle_oauth_response(&ctx.server, ws_sender, msg).await,
		ClientMessage::OAuthStart(msg) => handle_oauth_start(&ctx.server, ws_sender, msg).await,
		ClientMessage::ElicitationResponse(msg) => handle_elicitation_response(msg, ws_sender).await,
		ClientMessage::Close(msg) => handle_close_message(msg, ws_sender, &ctx.server, active_session_ids).await,
		// Applied by the connection loop the moment it is read, never queued here.
		ClientMessage::Observe(_) => unreachable!("observe is applied by the connection loop"),
		// Applied by the connection loop the moment it is read, never queued here.
		ClientMessage::Cancel(cancel) => {
			cancel_turn(&ctx.server, &cancel);
			Ok(())
		}
	}
}

/// Handle a "close" type message: unload an idle session from memory.
///
/// The session's log stays on disk, so a later bind resumes it. Everything the
/// server holds for it goes — the in-memory session, its pinned role config and
/// every session-scoped registry, which also ends its background work (schedules,
/// monitors, delegated runs). Refused while a turn holds the session.
async fn handle_close_message(
	msg: CloseMessage,
	ws_sender: &WsSender,
	server: &ServerState,
	active_session_ids: &mut HashSet<String>,
) -> Result<()> {
	let session_id = msg.session_id;
	let lock = get_or_create_session_lock(&session_id, &server.session_locks).await;
	let Ok(guard) = lock.try_lock() else {
		let error = ServerMessage::error_for_request(
			format!(
				"Session '{}' is busy processing another request. Please wait.",
				session_id
			),
			msg.request_id,
		);
		send_message(ws_sender, &error).await?;
		return Ok(());
	};

	let unloaded = server.sessions.lock().await.remove(&session_id);
	let was_loaded = unloaded.is_some() || server.engine_sessions.close(&session_id).await;
	if let Some(mut chat_session) = unloaded {
		// The session is dropped below: save the pings' cost, which no later turn will carry.
		if server.finish_keepalive(&mut chat_session, false).await > 0 {
			if let Err(e) = chat_session.save() {
				log_error!("Failed to save session {} after its keepalive: {}", session_id, e);
			}
		}
		crate::plugins::lifecycle::session_ended(&mut chat_session, crate::plugins::lifecycle::REASON_EXIT).await;
		record_session_end(server, &session_id, &chat_session);
		// The server may run for weeks and be killed: this row does not wait for exit.
		tokio::spawn(crate::telemetry::send_buffered());
	}
	server.role_configs.lock().await.remove(&session_id);
	server.residents.lock().unwrap().remove(&session_id);
	// A later bind loads the session anew, under a new stream.
	server.streams.close(&session_id);
	cleanup_and_wake_monitor(&session_id).await;
	active_session_ids.remove(&session_id);
	drop(guard);
	log_info!("Session closed: {} (was loaded: {})", session_id, was_loaded);

	send_message(
		ws_sender,
		&ServerMessage::command_status(
			format!("Session closed: {}", session_id),
			Some(session_id),
			serde_json::json!({ "command_type": "close", "was_loaded": was_loaded }),
		),
	)
	.await
}

/// One telemetry row for a session this server stops serving.
fn record_session_end(server: &ServerState, session_id: &str, chat_session: &ChatSession) {
	crate::telemetry::record_session(crate::telemetry::SessionEnd {
		kind: "server",
		failure: None,
		spending_stop: chat_session.spending_stop.is_some(),
		resumed: chat_session.was_resumed,
		sandbox: server.config.sandbox,
		mcp_servers: server.config.mcp.servers.len() as u32,
		info: &chat_session.session.info,
		scope: crate::telemetry::SessionScope::Served {
			session_id,
			since: chat_session.loaded_at,
		},
	});
}

/// Drops the session's scope-keyed state and wakes its monitor, which sees the
/// inbox gone and retires now rather than at its next event.
async fn cleanup_and_wake_monitor(session_id: &str) {
	let inbox_notify = crate::session::context::with_session_id(session_id.to_string(), async {
		crate::session::inbox::get_inbox_notify()
	})
	.await;
	crate::session::context::cleanup_session(&session_id.to_string());
	if let Some(notify) = inbox_notify {
		notify.notify_one();
	}
}

/// Stops the keepalive of a session whose client is gone. Takes the session
/// lock like any other holder. A turn that runs meanwhile has finished the
/// keepalive already, and a client may have bound while this waited, so both
/// are checked again under the lock.
async fn release_ownerless_keepalive(server: ServerState, session_id: String) {
	{
		let lock = get_or_create_session_lock(&session_id, &server.session_locks).await;
		let _guard = lock.lock().await;
		if !server.keepalives.lock().unwrap().contains_key(&session_id)
			|| server.streams.open(&session_id).has_live_owner()
		{
			return;
		}
		let Some(mut chat_session) = server.sessions.lock().await.remove(&session_id) else {
			return;
		};
		log_debug!("Client left session {}: stopping its cache keepalive", session_id);
		server.finish_keepalive(&mut chat_session, false).await;
		server.sessions.lock().await.insert(session_id.clone(), chat_session);
	}
	wake_inbox_monitor(session_id).await;
}

/// Get or create a per-session processing lock.
pub(super) async fn get_or_create_session_lock(
	session_id: &str,
	session_locks: &SessionLocks,
) -> Arc<tokio::sync::Mutex<()>> {
	let mut locks = session_locks.lock().await;
	locks.retain(|_, lock| lock.strong_count() > 0);
	if let Some(lock) = locks.get(session_id).and_then(Weak::upgrade) {
		return lock;
	}
	let lock = Arc::new(tokio::sync::Mutex::new(()));
	locks.insert(session_id.to_string(), Arc::downgrade(&lock));
	lock
}

/// Wait behind inbox work, but refuse a competing foreground request.
async fn lock_for_client<'a>(
	lock: &'a Mutex<()>,
	server: &ServerState,
	session_id: &str,
) -> Option<tokio::sync::MutexGuard<'a, ()>> {
	{
		let background = server.background_turns.lock().unwrap();
		match lock.try_lock() {
			Ok(guard) => return Some(guard),
			Err(_) if !background.contains(session_id) => return None,
			Err(_) => {}
		}
	}
	// FIFO prevents the next background batch from overtaking this request.
	Some(lock.lock().await)
}

/// Re-fire the session's inbox wake-up once a client frame has released the
/// session lock. A handback that lands while the frame runs wakes the monitor,
/// which fails `try_lock` and parks again; the turn's own wake-up
/// (`handle_user_message`) fires while that lock is still held. Without this the
/// result sits queued until something unrelated wakes the monitor — and a client
/// told `pending_work` waits out its cap for a turn that never starts.
async fn wake_inbox_monitor(session_id: String) {
	crate::session::context::with_session_id(session_id, async {
		if crate::session::inbox::has_inbox_messages() || crate::mcp::orchestration::has_pending_idle_schedules() {
			if let Some(notify) = crate::session::inbox::get_inbox_notify() {
				notify.notify_one();
			}
		}
	})
	.await;
}

/// Session monitors currently alive: one per loaded session, owned by the
/// server and never by a connection. The count must fall back to zero as
/// sessions unload — a count that only grows is the leak this exists to
/// catch, and nothing else observes it from outside.
static LIVE_INBOX_MONITORS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Decrements the live count however the monitor task ends, including a panic.
/// A monitor that retired itself already freed its registry slot, which a newer
/// monitor may hold by now; any other exit frees it here, so the session is
/// never left without one.
struct MonitorGuard {
	monitors: Monitors,
	session_id: String,
	retired: bool,
}

impl MonitorGuard {
	/// The session was unloaded (`cleanup_session` clears its role and inbox
	/// together): free the slot. Decided under the registry lock, so a load
	/// that follows either finds this monitor still registered and keeps it, or
	/// finds the slot free and starts its own.
	fn retire_if_unloaded(&mut self) -> bool {
		let mut monitors = self.monitors.lock().unwrap();
		let inbox_gone = crate::session::context::CURRENT_SESSION_ID
			.sync_scope(Arc::new(self.session_id.clone()), || {
				crate::session::inbox::get_inbox_notify().is_none()
			});
		let unloaded = inbox_gone || crate::session::context::get_session_role(&self.session_id).is_none();
		if unloaded {
			monitors.remove(&self.session_id);
			self.retired = true;
		}
		unloaded
	}
}

impl Drop for MonitorGuard {
	fn drop(&mut self) {
		LIVE_INBOX_MONITORS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
		if !self.retired {
			self.monitors.lock().unwrap().remove(&self.session_id);
		}
	}
}

/// Start the session's background monitor unless it has one. Called the first
/// time a session enters `server.sessions` by any path — bind, attach, a lazy
/// load on a message or command — so a session works with no client connected:
/// the monitor lives until the session is unloaded, whatever connections come
/// and go.
///
/// Runs independently of user prompts — when a scheduled entry fires or an inbox
/// message arrives, the task takes the session from the map, processes the
/// message through the full AI pipeline, emits the results on the session's
/// stream (which sends them to the output owner and every observer, or only
/// holds them when nobody is connected), and puts the session back.
fn ensure_session_monitor(server: &ServerState, session_id: &str) {
	if !server.monitors.lock().unwrap().insert(session_id.to_string()) {
		return;
	}
	let server = server.clone();
	let session_id = session_id.to_string();
	// Counted and guarded before the task runs, so a task that never starts
	// (runtime shutdown) still gives its count and its registry slot back.
	LIVE_INBOX_MONITORS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
	let mut reaped = MonitorGuard {
		monitors: Arc::clone(&server.monitors),
		session_id: session_id.clone(),
		retired: false,
	};
	tokio::spawn(async move {
		log_debug!("WebSocket: inbox monitor started for session: {}", session_id);
		loop {
			// Process phase: flush due schedules into inbox, then drain.
			crate::session::context::with_session_id(session_id.clone(), async {
				let Some(schedule_role) = crate::session::context::get_session_role(&session_id) else {
					return;
				};
				let schedule_config =
					role_config(&server.config, &server.role_configs, &session_id, &schedule_role).await;
				crate::mcp::orchestration::flush_due_to_inbox(&schedule_config);
				// Unlike messages, idle tool calls start immediately, so do not launch during a parent turn.
				let lock = get_or_create_session_lock(&session_id, &server.session_locks).await;
				if let Some(_guard) = BackgroundTurnGuard::try_lock(&server, &session_id, &lock) {
					crate::mcp::orchestration::flush_idle_to_inbox(&schedule_config);
				}

				// Drain inbox while messages remain. Take the SAME per-session lock
				// process_client_message uses, held across take→process→reinsert:
				// otherwise a concurrent client message try_locks it (free, because
				// removing the session from the map is not the lock), misses memory,
				// and reloads a stale copy from disk — two live sessions racing the
				// same file. If the client holds the lock, stop this pass; it fires
				// inbox_notify on return and wakes us from the wait section.
				while crate::session::inbox::has_inbox_messages() {
					let lock = get_or_create_session_lock(&session_id, &server.session_locks).await;
					let guard = match BackgroundTurnGuard::try_lock(&server, &session_id, &lock) {
						Some(guard) => guard,
						None => return,
					};

					let batch = crate::session::inbox::drain_inbox_batch();
					if batch.is_empty() {
						break;
					}

					for inbox_msg in &batch {
						log_debug!(
							"WS monitor: processing inbox message from {:?} for {}",
							inbox_msg.source,
							session_id
						);
					}

					// Take session for exclusive access (lock guarantees no client race).
					let mut chat_session = match server.sessions.lock().await.remove(&session_id) {
						Some(s) => s,
						None => {
							// Session genuinely gone (cleanup). Put the batch back and stop.
							for inbox_msg in batch {
								crate::session::inbox::push_inbox_message(inbox_msg);
							}
							drop(guard);
							return;
						}
					};

					let stream = server.streams.open(&session_id);
					let emit = |frame: &ServerMessage| {
						if let Err(e) = stream.emit(frame) {
							log_error!("WS monitor: failed to emit a frame of session {}: {}", session_id, e);
						}
					};
					let config_for_role = session_config(&server.config, &server.role_configs, &chat_session).await;
					let notice = chat_session.adopt_reload(&config_for_role).notice_text();
					emit_reload_notice(&stream, &session_id, notice);
					server.finish_keepalive(&mut chat_session, true).await;
					let mut cancellation = crate::session::cancellation::SessionCancellation::new();
					let op_rx = cancellation.new_operation();
					let cancel_probe = op_rx.clone();
					let _turn = TurnGuard::register(&server, &session_id, &cancellation);

					// Notify the client what's about to drive the AI, before we kick off
					// the API call. Mirrors `display_injected_input` in CLI mode.
					for inbox_msg in &batch {
						emit(&ServerMessage::Injected(crate::protocol::InjectedPayload {
							source_kind: inbox_msg.source.display_kind().to_string(),
							source_label: inbox_msg.source.display_label(),
							content: inbox_msg.content.clone(),
							session_id: session_id.clone(),
						}));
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
						log_error!("WS monitor: failed to add inbox message: {}", e);
						let cancelled = cancellation.is_cancelled();
						let error = format!("Error processing injected message: {}", e);
						if let Err(e) = close_unanswered_turn(
							&mut chat_session,
							&session_id,
							&stream,
							cancelled,
							error,
							None,
							false,
						) {
							log_error!("WS monitor: failed to emit a frame of session {}: {}", session_id, e);
						}
						server.sessions.lock().await.insert(session_id.clone(), chat_session);
						if cancelled {
							return;
						}
						continue;
					}

					// Per-request spending boundary (see handle_user_message).
					chat_session.start_request_spending_tracking();
					if let Err(e) = crate::session::accounting::background(prepare_for_api_call(
						&mut chat_session,
						&config_for_role,
						op_rx.clone(),
					))
					.await
					{
						log_error!("WS monitor: failed to prepare API call: {}", e);
						let cancelled = cancellation.is_cancelled();
						let error = format!("Error processing injected message: {}", e);
						if let Err(e) = close_unanswered_turn(
							&mut chat_session,
							&session_id,
							&stream,
							cancelled,
							error,
							None,
							false,
						) {
							log_error!("WS monitor: failed to emit a frame of session {}: {}", session_id, e);
						}
						server.sessions.lock().await.insert(session_id.clone(), chat_session);
						if cancelled {
							return;
						}
						continue;
					}

					let ws_sink = StreamSink {
						stream: Arc::clone(&stream),
						pending_work: false,
					};
					crate::mcp::process::set_notification_sender(Some(session_id.clone()), ws_sink.clone());

					let role = chat_session.role.clone();
					let result = crate::session::accounting::background(execute_api_call_and_process_response(
						&mut chat_session,
						&config_for_role,
						&role,
						op_rx,
						OutputMode::WebSocket,
						ws_sink,
					))
					.await;
					let cancelled = *cancel_probe.borrow();
					let turn_succeeded = result.is_ok() && !cancelled;

					if let Err(e) = result {
						log_debug!("WS monitor: error processing inbox message: {}", e);
						// Say it out loud, exactly as the pre-user drain does. A debug
						// log is invisible at the level machines actually run at, and
						// the Cost frame below reads to every client as an ordinary
						// finished turn — so a handback that failed resolved the chat
						// with "the agent sent no reply" and left no trace anywhere.
						// A requested stop is no failure: the cost's `cancelled` flag says it.
						if !cancelled {
							emit(&ServerMessage::error(format!(
								"Error processing injected message: {}",
								e
							)));
						}
					}

					// Send cost update after processing.
					if let Some(stop) = chat_session.spending_stop {
						emit(&ServerMessage::status(
							format!("Stopped: {stop} spending threshold reached"),
							Some(session_id.clone()),
						));
					}
					let mut cost =
						crate::session::chat::response::session_cost_payload(&mut chat_session, session_id.clone());
					cost.cancelled = cancelled;
					emit(&ServerMessage::Cost(cost));
					if turn_succeeded {
						server.start_keepalive(&chat_session, &config_for_role, &stream);
					}

					// Save and put session back.
					if let Err(e) = chat_session.save() {
						log_error!("WS monitor: failed to save session: {}", e);
					}
					server.sessions.lock().await.insert(session_id.clone(), chat_session);
					if cancellation.is_cancelled() {
						return;
					}
				}
			})
			.await;

			// Exit if the session was unloaded (close, /exit, cleanup_session).
			if reaped.retire_if_unloaded() {
				log_debug!("WS monitor: session {} unloaded, exiting", session_id);
				break;
			}

			// Wait for the next event: schedule timer, inbox message, or schedule change.
			// next_schedule_sleep() handles the empty case (waits for schedule-change notify),
			// so no special polling branch is needed.
			crate::session::context::with_session_id(session_id.clone(), async {
				// No inbox means the session was unloaded after the check above: go
				// back and retire. Waiting here instead would park this monitor for
				// good while it still holds the session's slot, and a reload would
				// then find the slot taken and start none.
				let Some(inbox_notify) = crate::session::inbox::get_inbox_notify() else {
					return;
				};
				tokio::select! {
					_ = crate::mcp::orchestration::next_schedule_sleep() => {}
					_ = inbox_notify.notified() => {}
				}
			})
			.await;
		}
		log_debug!("WebSocket: inbox monitor exited for session: {}", session_id);
	});
}

/// Handle a "session" type message: create new or resume existing session.
/// No AI call is made — just session setup. Responds with session_id.
///
/// A bind with `resume` takes the session's output over; one without takes it
/// only when no live connection owns it. Its ack is sent once the session is
/// bound, carrying the stream position — and, for a `resume`, whether the
/// frames the client missed follow it.
async fn handle_session_message(
	msg: SessionMessage,
	ws_sender: &WsSender,
	ctx: &ConnCtx,
	active_session_ids: &mut HashSet<String>,
) -> Result<()> {
	log_debug!("Handling session message: session_id={:?}", msg.session_id);
	let ack = AckPayload::bind(&msg);

	// Refused before the session is taken out of memory or created on disk, so a
	// bad directory costs nothing and leaves an existing session untouched.
	let cwd = match msg.cwd.as_deref().map(PathBuf::from) {
		Some(path) if !path.is_dir() => {
			let error = ServerMessage::error(format!("cwd is not a directory: {}", path.display()));
			return refuse_bind(ws_sender, ack, &error).await;
		}
		other => other,
	};

	// A requested role is resolved and pinned under the session's id before the
	// session exists, so an auto-named bind that asks for one is named now.
	let session_id = match msg.session_id.clone() {
		Some(id) => id,
		None => match crate::session::chat::session::generate_session_name() {
			Ok(id) => id,
			Err(e) => {
				let error = ServerMessage::error(format!("Internal error: cannot allocate session name: {e:#}"));
				return refuse_bind(ws_sender, ack, &error).await;
			}
		},
	};
	let guard = lock_for_bind(&session_id, &ctx.server).await;
	if let (Some(requested), Some(transport)) = (
		msg.oauth_redirect_uri.as_deref().and_then(browser::redirect_uri),
		browser::for_session(&session_id),
	) {
		if requested != transport.redirect_uri {
			let error = ServerMessage::error_for_request(
				"oauth_redirect_uri cannot change for a loaded session".into(),
				ack.request_id.clone(),
			);
			return refuse_bind(ws_sender, ack, &error).await;
		}
	}
	let engine = match engine_session::engine_for_bind(&msg, &session_id) {
		Ok(engine) => engine,
		Err(failure) => {
			let error = ServerMessage::coded_error(failure.words, ack.request_id.clone(), failure.kind.code());
			return refuse_bind(ws_sender, ack, &error).await;
		}
	};
	// An engine spends on its maker's account and loads no octomind skill: a limit
	// or a skill it would silently ignore is refused.
	if engine.is_some() && (msg.max_cost.is_some() || !msg.skills.is_empty()) {
		let error = ServerMessage::error_for_request(
			"max_cost and skills are not available for a session an outside engine answers".into(),
			ack.request_id.clone(),
		);
		return refuse_bind(ws_sender, ack, &error).await;
	}
	let Some(guard) = guard else {
		return attach_to_running_turn(&msg, session_id, ack, ws_sender, ctx, active_session_ids).await;
	};
	// Reattachment above only wires the stream. Setup below can wait for
	// MCP, OAuth, or plugins, so it must count even if the socket goes away.
	// At the limit a loaded session still binds, or a client whose turn just ended
	// could not collect its reply: uncounted, that bind keeps its transport slot
	// until it ends. A first OAuth opt-in may wait for a browser, so it is refused.
	let starts_oauth =
		engine.is_none() && msg.oauth_redirect_uri.is_some() && browser::for_session(&session_id).is_none();
	if ctx.admit_work().is_err() && (starts_oauth || !ctx.server.is_loaded(&session_id).await) {
		let error = server_busy(ack.request_id.clone());
		return refuse_bind(ws_sender, ack, &error).await;
	}
	let mut reservation = match ctx.server.reserve_session(&session_id) {
		Ok(reservation) => reservation,
		Err(error) => return refuse_bind(ws_sender, ack, &ServerMessage::error(error.to_string())).await,
	};
	crate::mcp::process::set_notification_sender(
		Some(session_id.clone()),
		StreamSink {
			stream: ctx.server.streams.open(&session_id),
			pending_work: false,
		},
	);
	let bound = match engine {
		Some(engine) => engine_session::bind(engine, &msg, cwd, &session_id, ack, ws_sender, ctx)
			.await
			.inspect(|()| {
				active_session_ids.insert(session_id.clone());
			}),
		None => bind_session(&msg, cwd, session_id.clone(), ack, ws_sender, ctx, active_session_ids).await,
	};
	if ctx.server.is_loaded(&session_id).await {
		reservation.committed = true;
	} else if !reservation.committed {
		ctx.server.role_configs.lock().await.remove(&session_id);
		ctx.server.streams.close(&session_id);
		crate::session::context::cleanup_session(&session_id);
	}
	// Bound or refused, nothing sets the session up any more: a frame that drove it
	// meanwhile was answered busy, and an inbox monitor that tried waits to be woken.
	drop(guard);
	ctx.server.engine_sessions.wake(&session_id).await;
	wake_inbox_monitor(session_id).await;
	bound
}

/// The session's lock for a bind, or `None` when a turn holds it.
///
/// A bind is serialized with every frame that drives the session (a turn, a
/// command, the inbox drain, a close, another bind): they take the session out of
/// memory while they hold it, and a bind that missed it there loaded a stale copy
/// from disk, set it up again and put it back — over the live session when the turn
/// ended meanwhile, so the next turn ran without the last exchange. Every holder
/// but a turn holds it for a setup at most (a disk load, a role's MCP servers),
/// so the bind waits for it. A turn holds the lock for its whole run, and the
/// session it drives is loaded and set up: the bind attaches.
async fn lock_for_bind(session_id: &str, server: &ServerState) -> Option<tokio::sync::OwnedMutexGuard<()>> {
	let lock = get_or_create_session_lock(session_id, &server.session_locks).await;
	loop {
		// Armed before the check, so a turn registering in between still wakes it.
		let turn_started = server.turn_started.notified();
		tokio::pin!(turn_started);
		turn_started.as_mut().enable();
		if server.turns.lock().unwrap().contains_key(session_id) {
			return None;
		}
		tokio::select! {
			guard = Arc::clone(&lock).lock_owned() => return Some(guard),
			_ = &mut turn_started => {}
		}
	}
}

/// Load or create the session a bind names (a new auto-named one without a name)
/// and bind to it.
async fn bind_session(
	msg: &SessionMessage,
	cwd: Option<PathBuf>,
	requested_id: String,
	ack: AckPayload,
	ws_sender: &WsSender,
	ctx: &ConnCtx,
	active_session_ids: &mut HashSet<String>,
) -> Result<()> {
	let (mut chat_session, config_for_role, session_role, is_new, from_memory) = {
		let session_id = &requested_id;
		// session_id present: create-or-resume
		// Check memory first
		let existing = ctx.server.sessions.lock().await.remove(session_id);
		if let Some(session) = existing {
			log_debug!("Resumed session from memory: {}", session_id);
			let cfg = session_config(&ctx.server.config, &ctx.server.role_configs, &session).await;
			let role = session.role.clone();
			(session, cfg, role, false, true)
		} else {
			// Try disk: resume if exists, create with this name if not
			let (args, config) = if crate::session::get_sessions_dir()
				.map(|d| d.join(format!("{}.jsonl.zst", session_id)).exists())
				.unwrap_or(false)
			{
				log_debug!("Resuming session from disk: {}", session_id);
				let (config, role) =
					match resume_role_config(session_id, &ctx.server, msg.oauth_redirect_uri.is_none()).await {
						Ok(restored) => restored,
						Err(e) => {
							return refuse_bind(ws_sender, ack, &ServerMessage::error(e.to_string())).await;
						}
					};
				let args = GenericSessionArgs {
					resume: Some(session_id.clone()),
					role,
					mode: "websocket".into(),
					..Default::default()
				};
				(args, config)
			} else {
				log_debug!("Creating named session: {}", session_id);
				let (config, role) = match msg.role.as_deref() {
					Some(role) if role != ctx.server.role => {
						match pin_role_config(session_id, role, &ctx.server, msg.oauth_redirect_uri.is_none()).await {
							Ok(resolved) => resolved,
							Err(e) => {
								let error = ServerMessage::error_for_request(
									format!("Failed to resolve role '{}': {}", role, e),
									msg.request_id.clone(),
								);
								return refuse_bind(ws_sender, ack, &error).await;
							}
						}
					}
					_ => (server_config(&ctx.server), ctx.server.role.clone()),
				};
				let args = GenericSessionArgs {
					name: Some(session_id.clone()),
					role,
					mode: "websocket".into(),
					..Default::default()
				};
				(args, config)
			};

			match setup_and_initialize_session(&args, &config, false).await {
				Ok((session, cfg, role_name, _, _)) => {
					let is_new = !session.was_resumed;
					(session, cfg, role_name, is_new, false)
				}
				Err(e) => {
					let error = ServerMessage::error(format!("Failed to initialize session: {}", e));
					return refuse_bind(ws_sender, ack, &error).await;
				}
			}
		}
	};

	let session_id = chat_session.session.info.name.clone();
	// Wrap in session context so all session-scoped registries route correctly
	let role_for_pool = session_role.clone();
	let existing_oauth = browser::for_session(&session_id).is_some();
	let oauth_setup = msg.oauth_redirect_uri.is_some() || existing_oauth;
	let oauth_startup = msg.oauth_redirect_uri.is_some() && !existing_oauth;
	let status_msg = if is_new {
		format!("Session created: {}", session_id)
	} else {
		format!("Session resumed: {}", session_id)
	};
	let greeting = ServerMessage::status(status_msg.clone(), Some(session_id.clone()));
	let mut ack = Some(ack);
	let setup = crate::session::context::with_session_id(session_id.clone(), async {
		// Anchor the directory FIRST: guardrails (init_session_services), skills,
		// AGENTS.md (setup_system_prompt_and_cache) and the MCP session context
		// all read it from the session registry, never from the process cwd.
		if let Some(path) = cwd {
			crate::mcp::set_session_working_directory(path);
		}
		// Initialize session-scoped inbox, job manager, and skill pool so
		// schedule/inbox/skill storage is keyed to this session ID.
		crate::session::context::init_session_services(
			&role_for_pool,
			crate::session::context::SessionMode {
				readonly: chat_session.session.info.readonly,
				copy: false,
			},
		);
		crate::config::set_thread_config(&config_for_role);
		crate::session::tap_runs::enable_run_events(Some(ws_sender.clone()))?;
		if oauth_setup {
			bind_stream(
				msg,
				&session_id,
				ack.take().expect("startup bind has not been sent"),
				&greeting,
				&config_for_role,
				ws_sender,
				ctx,
			)?;
			active_session_ids.insert(session_id.clone());
		}
		let initialize = async {
			if oauth_startup {
				crate::mcp::initialize_mcp_for_role(&session_role, &config_for_role).await?;
			}
			crate::mcp::runtime::skill_auto::load_env_skills(&mut chat_session, &config_for_role).await;
			crate::mcp::runtime::capability::load_env_capabilities(&config_for_role, None).await;

			// Plugins connect once per load, before the system prompt: its status-line
			// instruction lists the fields they registered. A session still in memory
			// is connected already.
			if !from_memory {
				crate::plugins::lifecycle::connect(
					&session_id,
					&session_role,
					&crate::mcp::get_thread_working_directory(),
					&config_for_role,
				)
				.await;
			}
			setup_system_prompt_and_cache(&mut chat_session, &config_for_role, &session_role, false).await?;
			crate::mcp::runtime::skill_auto::require_skills(&mut chat_session, &config_for_role, &msg.skills).await?;
			// Every bind says it anew; a bind without it lifts the limit.
			chat_session.max_turn_cost = msg.max_cost;
			if !from_memory {
				let source = if is_new { "startup" } else { "resume" };
				if let Err(error) =
					crate::plugins::lifecycle::session_started(&mut chat_session, &config_for_role, source).await
				{
					log_error!("Plugin session start failed for {}: {:#}", session_id, error);
				}
			}

			Ok::<(), anyhow::Error>(())
		};
		if oauth_setup {
			let cancellation = SessionCancellation::new();
			let mut cancel_rx = cancellation.operation_receiver();
			let _setup = TurnGuard::register(&ctx.server, &session_id, &cancellation);
			tokio::select! {
				biased;
				_ = crate::session::cancellation::cancelled(&mut cancel_rx) => {
					return Err(crate::session::cancellation::Cancelled.into());
				}
				result = initialize => result?,
			}
		} else {
			initialize.await?;
		}

		log_info!("{}", status_msg);
		chat_session.save()?;
		Ok::<(), anyhow::Error>(())
	})
	.await;
	match setup {
		Ok(()) => {}
		Err(e) => {
			if !is_new {
				ctx.server.sessions.lock().await.insert(session_id, chat_session);
			}
			if let Some(ack) = ack {
				// A missing skill is the client's to fix: say so as a refused bind.
				if e.is::<crate::mcp::runtime::skill_auto::MissingSkill>() {
					let error = ServerMessage::error_for_request(e.to_string(), ack.request_id.clone());
					return refuse_bind(ws_sender, ack, &error).await;
				}
				send_message(ws_sender, &ServerMessage::Ack(ack)).await?;
			}
			return Err(e);
		}
	};
	ctx.server
		.sessions
		.lock()
		.await
		.insert(session_id.clone(), chat_session);
	if let Some(ack) = ack {
		bind_stream(msg, &session_id, ack, &greeting, &config_for_role, ws_sender, ctx)?;
	}

	// Every bind of a loaded session passes here; the registry keeps it to one
	// monitor, however many connections bind it.
	active_session_ids.insert(session_id.clone());
	ensure_session_monitor(&ctx.server, &session_id);

	Ok(())
}

/// Bind to a session a turn is driving: the session is in the turn's hands, set up
/// for its role and directory, so nothing is loaded or set up again — nor is the
/// bind's `cwd` applied, which would move the running turn's directory under it.
/// Only this connection's own wiring is done (its run events; the session's
/// monitor runs already), and it reads the session's stream like any bind.
async fn attach_to_running_turn(
	msg: &SessionMessage,
	session_id: String,
	ack: AckPayload,
	ws_sender: &WsSender,
	ctx: &ConnCtx,
	active_session_ids: &mut HashSet<String>,
) -> Result<()> {
	log_debug!("Binding to session {} while a turn runs", session_id);
	// The turn ended and a close unloaded the session in between: refused like any
	// failed bind, so the client binds again rather than waiting on an ack.
	let (Some(stream), Some(role)) = (
		ctx.server.streams.get(&session_id),
		crate::session::context::get_session_role(&session_id),
	) else {
		let error =
			ServerMessage::error_for_request(format!("Session {} unloaded", session_id), ack.request_id.clone());
		return refuse_bind(ws_sender, ack, &error).await;
	};
	let config_for_role = role_config(&ctx.server.config, &ctx.server.role_configs, &session_id, &role).await;
	// Refuse a stale generation or a conflicting first opt-in before subscribing.
	let configured = ctx
		.server
		.streams
		.with_live_generation(&session_id, &stream, |stream| {
			stream.configure_oauth(
				ws_sender,
				msg.oauth_redirect_uri.as_deref().and_then(browser::redirect_uri),
			)
		})
		.unwrap_or_else(|| Err(anyhow::anyhow!("Session {} unloaded", session_id)));
	if let Err(error) = configured {
		let error = ServerMessage::error_for_request(error.to_string(), ack.request_id.clone());
		return refuse_bind(ws_sender, ack, &error).await;
	}
	if finish_running_bind(
		msg,
		&session_id,
		ack,
		ws_sender,
		&ctx.server.streams,
		&stream,
		&config_for_role,
	)
	.await?
	{
		active_session_ids.insert(session_id);
	}
	Ok(())
}

async fn finish_running_bind(
	msg: &SessionMessage,
	session_id: &str,
	ack: AckPayload,
	ws_sender: &WsSender,
	streams: &Streams,
	stream: &Arc<SessionStream>,
	config_for_role: &Config,
) -> Result<bool> {
	// Close can win after configuration. Check again, then wire tap events
	// and enqueue the bind reply before letting close remove this generation.
	let attached = streams.with_live_generation(session_id, stream, |stream| -> Result<_> {
		crate::session::context::with_session_id_sync(session_id.to_string(), || {
			crate::session::tap_runs::enable_run_events(Some(ws_sender.clone()))
		})?;
		let greeting = ServerMessage::status(format!("Session resumed: {}", session_id), Some(session_id.to_string()));
		Ok(attach_stream(
			msg,
			session_id,
			ack.clone(),
			&greeting,
			config_for_role,
			ws_sender,
			stream,
		))
	});
	let error = match attached {
		None => ServerMessage::error_for_request(format!("Session {} unloaded", session_id), ack.request_id.clone()),
		Some(Err(e)) => ServerMessage::error(format!("Session {} unloaded: {}", session_id, e)),
		Some(Ok(sent)) => return sent.map(|()| true),
	};
	refuse_bind(ws_sender, ack, &error).await?;
	Ok(false)
}

pub(super) fn bind_stream(
	msg: &SessionMessage,
	session_id: &str,
	ack: AckPayload,
	greeting: &ServerMessage,
	config_for_role: &Config,
	ws_sender: &WsSender,
	ctx: &ConnCtx,
) -> Result<()> {
	let stream = ctx.server.streams.open(session_id);
	stream.configure_oauth(
		ws_sender,
		msg.oauth_redirect_uri.as_deref().and_then(browser::redirect_uri),
	)?;
	attach_stream(msg, session_id, ack, greeting, config_for_role, ws_sender, &stream)
}

/// Ack, resumed frames and greeting reach this connection before any live frame
/// of the session does — including those of a turn already running. Whether it
/// answers MCP elicitations follows output ownership (see `SessionStream::attach`).
fn attach_stream(
	msg: &SessionMessage,
	session_id: &str,
	mut ack: AckPayload,
	greeting: &ServerMessage,
	config_for_role: &Config,
	ws_sender: &WsSender,
	stream: &SessionStream,
) -> Result<()> {
	let answers_elicitation = msg.capabilities.iter().any(|c| c == ELICITATION_CAPABILITY);
	if msg.capabilities.iter().any(|c| c == COMMANDS_CAPABILITY) {
		ack.commands = Some(if engine_session::is_engine_session(session_id) {
			engine_session::commands()
		} else {
			session_commands(config_for_role, session_id)
		});
	}
	ack.session_id = Some(session_id.to_string());
	stream.attach(ws_sender, ack, msg.resume.as_ref(), greeting, answers_elicitation)
}

/// What a `commands_v1` client's `/` menu lists, in `/help` order: the built-ins
/// a session can run, then the custom commands, named as `/help` lists them
/// under `/run`, then the commands plugins provide for the session. Built per
/// bind: custom commands follow the config it runs under.
fn session_commands(config: &Config, session_id: &str) -> Vec<CommandInfo> {
	let bare = |name: &str| name.trim_start_matches('/').to_string();
	let builtins = BUILTIN_COMMANDS
		.iter()
		.filter(|&&(.., reach)| reach == Reach::Anywhere)
		.map(|&(name, hint, description, _)| CommandInfo {
			name: bare(name),
			description: description.to_string(),
			hint: (!hint.is_empty()).then(|| hint.to_string()),
		});
	// A custom command takes the rest of the line as its input (`run::handle_run`).
	let custom = config.commands.iter().flatten().map(|c| CommandInfo {
		name: format!("{} {}", bare(RUN_COMMAND), c.name),
		description: c.description.clone(),
		hint: Some("[input]".to_string()),
	});
	let plugin = crate::plugins::commands(session_id)
		.into_iter()
		.map(|command| CommandInfo {
			name: command.spec.name,
			description: command.spec.description,
			hint: (!command.spec.hint.is_empty()).then_some(command.spec.hint),
		});
	builtins.chain(custom).chain(plugin).collect()
}

/// A bind that fails is acknowledged like any frame — without a stream, as
/// none was bound — and then answered with why.
pub(super) async fn refuse_bind(ws_sender: &WsSender, ack: AckPayload, error: &ServerMessage) -> Result<()> {
	send_message(ws_sender, &ServerMessage::Ack(ack)).await?;
	send_message(ws_sender, error).await
}

/// Config a session's turn runs under, merged for the session's own role.
///
/// The MCP tool map and ownership check both key off this config. Merging for
/// the server role instead hands a `/role`-switched session another role's
/// servers, and every call to its own tools is rejected.
async fn session_config(base: &Config, role_configs: &RoleConfigs, session: &ChatSession) -> Config {
	role_config(base, role_configs, &session.session.info.name, &session.role).await
}

/// [`session_config`] for a session known by id and role, when it is out of reach.
pub(super) async fn role_config(
	base: &Config,
	role_configs: &RoleConfigs,
	session_id: &SessionId,
	role: &str,
) -> Config {
	let pinned = role_configs.lock().await.get(session_id).cloned();
	let config = pinned.as_deref().unwrap_or(base);
	let refreshed = config.reloaded(role);
	let mut effective = refreshed.as_ref().unwrap_or(config).get_merged_config_for_role(role);
	// Only the registered session has the resolved transport mode from setup.
	if let Some(registered) = crate::session::context::get_session_config(session_id) {
		effective.runtime_output_mode = registered.runtime_output_mode;
	}
	effective
}

fn server_config(server: &ServerState) -> Arc<Config> {
	server
		.config
		.reloaded(&server.role)
		.map_or_else(|| Arc::clone(&server.config), Arc::new)
}

/// Role and config a session loaded from disk runs under.
///
/// A `/role` switch is pinned in memory, which a restart loses; the session log
/// keeps it. Loading under the server role instead runs the first turn after a
/// machine wakes — often a connector or routine that sends no `/role` — as
/// another agent with another agent's tools. The restored role's servers and
/// tool map are built in the session's scope before the session loads.
async fn resume_role_config(
	session_id: &str,
	server: &ServerState,
	initialize_mcp: bool,
) -> Result<(Arc<Config>, String)> {
	let Some(role) = crate::session::resume_role(session_id).filter(|role| *role != server.role) else {
		return Ok((server_config(server), server.role.clone()));
	};
	pin_role_config(session_id, &role, server, initialize_mcp)
		.await
		.map_err(|e| anyhow::anyhow!("Failed to restore role '{}' of session {}: {}", role, session_id, e))
}

/// Resolve `role` against the server's unmerged config, start its servers in
/// the session's scope and pin the result to the session, so every later turn
/// runs under that role's tools. Shared by a bind that names a role and by a
/// disk resume that restores one.
///
/// The server role itself is not pinned: its config is already loaded. Neither is an old name of
/// it (an alias its tap keeps as a symlink, or a retired community tag), which a session saved
/// before a rename records.
pub(super) async fn pin_role_config(
	session_id: &str,
	role: &str,
	server: &ServerState,
	initialize_mcp: bool,
) -> Result<(Arc<Config>, String)> {
	let base = server_config(server);
	let role = if base.has_role(role) {
		role.to_string()
	} else {
		crate::agent::taps::resolve_current_tag(role)?
	};
	if role == server.role {
		return Ok((base, role));
	}
	let (config, role) = crate::agent::resolver::resolve_config_and_role(Some(&role), &base, None).await?;
	if initialize_mcp {
		crate::session::context::with_session_id(
			session_id.to_string(),
			crate::mcp::initialize_mcp_for_role(&role, &config),
		)
		.await?;
	}
	let config = Arc::new(config);
	server
		.role_configs
		.lock()
		.await
		.insert(session_id.to_string(), Arc::clone(&config));
	Ok((config, role))
}

/// Look up an existing session: memory first, then disk. Never auto-create.
/// Returns the session or an error message for the client (callers wrap it in
/// `ServerMessage::error` — keeping the Err variant small).
async fn lookup_session(session_id: &str, server: &ServerState) -> std::result::Result<ChatSession, String> {
	let existing = server.sessions.lock().await.remove(session_id);
	if let Some(session) = existing {
		log_debug!("Resumed session from memory: {}", session_id);
		return Ok(session);
	}
	let mut reservation = server.reserve_session(session_id).map_err(|error| error.to_string())?;
	crate::mcp::process::set_notification_sender(
		Some(session_id.to_string()),
		StreamSink {
			stream: server.streams.open(session_id),
			pending_work: false,
		},
	);

	log_debug!("Loading session from disk: {}", session_id);
	let loaded = async {
		let (config, role) = resume_role_config(session_id, server, true)
			.await
			.map_err(|e| e.to_string())?;
		let mut args = GenericSessionArgs::resume(session_id.to_string(), role);
		args.mode = "websocket".to_string();
		match setup_and_initialize_session(&args, &config, false).await {
			Ok((mut session, config_for_role, session_role, _, _)) => {
				crate::session::context::init_session_services(
					&session_role,
					crate::session::context::SessionMode {
						readonly: session.session.info.readonly,
						copy: false,
					},
				);
				crate::config::set_thread_config(&config_for_role);
				crate::session::tap_runs::enable_run_events(None).map_err(|error| error.to_string())?;
				crate::plugins::lifecycle::connect(
					session_id,
					&session_role,
					&crate::mcp::get_thread_working_directory(),
					&config_for_role,
				)
				.await;
				if let Err(e) =
					setup_system_prompt_and_cache(&mut session, &config_for_role, &session_role, false).await
				{
					return Err(format!("Failed to setup session {}: {}", session_id, e));
				}
				if let Err(error) =
					crate::plugins::lifecycle::session_started(&mut session, &config_for_role, "resume").await
				{
					log_error!("Plugin session start failed for {}: {:#}", session_id, error);
				}
				log_info!("Session loaded from disk: {}", session_id);
				Ok(session)
			}
			Err(_) => Err(format!(
				"Session not found: {}. Send a \"session\" message first to create or resume a session.",
				session_id
			)),
		}
	}
	.await;
	if loaded.is_ok() {
		reservation.committed = true;
		ensure_session_monitor(server, session_id);
	} else {
		server.role_configs.lock().await.remove(session_id);
		server.streams.close(session_id);
		crate::session::context::cleanup_session(&session_id.to_string());
	}
	loaded
}

/// The stream a client frame's turn emits on, as that turn begins. The client
/// that sent the frame reads its turn.
pub(super) fn turn_stream(server: &ServerState, session_id: &str, ws_sender: &WsSender) -> Arc<SessionStream> {
	let stream = server.streams.open(session_id);
	stream.own(ws_sender);
	stream
}

fn emit_reload_notice(stream: &SessionStream, session_id: &str, notice: Option<String>) {
	if let Some(text) = notice {
		if let Err(error) = stream.emit(&ServerMessage::status(text, Some(session_id.to_string()))) {
			log_error!("WS: failed to emit config reload notice for {}: {}", session_id, error);
		}
	}
}

// Keep the socket and other sessions responsive while the append waits for disk.
// The handler awaits the save under its session gate before publishing the result,
// so at most one save per connection can enter the blocking pool.
async fn save_command_session(mut session: ChatSession) -> Result<(ChatSession, Result<()>)> {
	let session_id = crate::session::context::expect_session_id();
	Ok(tokio::task::spawn_blocking(move || {
		let result = crate::session::context::with_session_id_sync(session_id, || session.save());
		(session, result)
	})
	.await?)
}

/// Handle a "command" type message: execute a session command (e.g. /info, /model, /mcp list).
/// Requires session_id and command. Args are optional.
/// The command is assembled into the CLI slash-command format and routed through process_command.
async fn handle_command_message(msg: CommandMessage, ws_sender: &WsSender, server: &ServerState) -> Result<()> {
	let session_id = msg.session_id.as_str();
	let command_name = msg.command.trim();
	let args = msg.args.as_slice();

	// Build the slash-command string exactly as the CLI would receive it
	let slash_command = if args.is_empty() {
		format!("/{}", command_name)
	} else {
		format!("/{} {}", command_name, args.join(" "))
	};

	log_debug!(
		"Handling command message: session_id={}, command={}",
		session_id,
		slash_command
	);

	let mut chat_session = match lookup_session(session_id, server).await {
		Ok(s) => s,
		Err(error) => {
			send_message(ws_sender, &ServerMessage::error(error)).await?;
			return Ok(());
		}
	};

	let session_id = session_id.to_string();
	let stream = turn_stream(server, &session_id, ws_sender);
	let config_for_role = session_config(&server.config, &server.role_configs, &chat_session).await;
	let notice = chat_session.adopt_reload(&config_for_role).notice_text();
	emit_reload_notice(&stream, &session_id, notice);
	// A command is the client acting: the wait got its answer.
	server.finish_keepalive(&mut chat_session, true).await;
	let mut cancellation = SessionCancellation::new();
	let operation_rx = cancellation.new_operation();
	let _turn = TurnGuard::register(server, &session_id, &cancellation);

	// Handle /done specially — it hits unreachable!() in process_command
	// because the CLI intercepts it before routing. We handle it here directly.
	if command_name == "done" {
		use crate::session::chat::session::commands::{handle_done, DoneOutcome};
		let status_msg = match handle_done(&mut chat_session, &config_for_role, operation_rx).await {
			Ok(DoneOutcome::Compressed) => "Conversation compressed".to_string(),
			Ok(DoneOutcome::NothingToCompress) => "Nothing to compress".to_string(),
			Ok(DoneOutcome::Failed(e)) => {
				let error = ServerMessage::error(format!("Compression failed: {}", e));
				let (chat_session, save_result) = save_command_session(chat_session).await?;
				server.restart_keepalive(&chat_session, &stream).await;
				server.sessions.lock().await.insert(session_id, chat_session);
				if let Err(save_err) = save_result {
					stream.emit(&ServerMessage::error(format!("Failed to save session: {}", save_err)))?;
					return Ok(());
				}
				stream.emit(&error)?;
				return Ok(());
			}
			Err(e) => {
				let error = ServerMessage::error(format!("Compression failed: {}", e));
				let (chat_session, save_result) = save_command_session(chat_session).await?;
				server.restart_keepalive(&chat_session, &stream).await;
				server.sessions.lock().await.insert(session_id, chat_session);
				if let Err(save_err) = save_result {
					stream.emit(&ServerMessage::error(format!("Failed to save session: {}", save_err)))?;
					return Ok(());
				}
				stream.emit(&error)?;
				return Ok(());
			}
		};
		// Send compression status as a command result (data-carrying) so clients finalize
		// the turn — a data-less status is indistinguishable from the connection handshake
		// and would leave an interactive session hung on "working".
		let status = ServerMessage::command_status(
			status_msg.clone(),
			Some(session_id.clone()),
			serde_json::json!({ "command_type": "done", "message": status_msg }),
		);
		let (chat_session, save_result) = save_command_session(chat_session).await?;
		let terminal = match save_result {
			Ok(()) if !args.is_empty() => {
				if let Err(e) = stream.emit(&status) {
					server.sessions.lock().await.insert(session_id, chat_session);
					return Err(e);
				}
				// Continue the registered turn: Cancel and resume may already have
				// changed its cancellation state and stream owner during the save.
				let user_msg = UserMessage {
					request_id: msg.request_id,
					session_id,
					content: args.join(" "),
					attachments: Vec::new(),
				};
				return run_user_turn(
					user_msg,
					chat_session,
					LoadedMessageAttachments::default(),
					server,
					stream,
					&cancellation,
				)
				.await;
			}
			Ok(()) => status,
			Err(e) => ServerMessage::error(format!("Failed to save session: {}", e)),
		};
		if args.is_empty() {
			server.restart_keepalive(&chat_session, &stream).await;
		}
		server.sessions.lock().await.insert(session_id, chat_session);
		return stream.emit(&terminal);
	}

	use crate::session::chat::session::commands::CommandResult;
	// `/role` resolves against the server's unmerged config, as `octomind server
	// <role>` does at startup: a config merged for the current role has already
	// dropped every server that role lacks.
	let previous_role = chat_session.role.clone();
	let mut command_config = if command_name == "role" {
		let mut base = (*server_config(server)).clone();
		base.runtime_output_mode
			.clone_from(&config_for_role.runtime_output_mode);
		if let Some(level) = &config_for_role.runtime_log_level {
			base.set_log_level_override(level.clone());
		}
		base
	} else {
		config_for_role.clone()
	};
	let command_result = match chat_session
		.process_command(&slash_command, &mut command_config, &server.role, operation_rx)
		.await
	{
		Ok(result) => result,
		Err(e) => {
			let error = ServerMessage::error(format!("Command failed: {}", e));
			let (chat_session, save_result) = save_command_session(chat_session).await?;
			server.restart_keepalive(&chat_session, &stream).await;
			server.sessions.lock().await.insert(session_id, chat_session);
			if let Err(save_err) = save_result {
				stream.emit(&ServerMessage::error(format!("Failed to save session: {}", save_err)))?;
				return Ok(());
			}
			stream.emit(&error)?;
			return Ok(());
		}
	};

	// A switch committed the new role's config: pin it so this session's later
	// turns keep that role's tools instead of the server role's.
	if chat_session.role != previous_role {
		server
			.role_configs
			.lock()
			.await
			.insert(session_id.clone(), Arc::new(command_config));
	} else if let Some(level) = command_config
		.runtime_log_level
		.filter(|level| Some(level) != config_for_role.runtime_log_level.as_ref())
	{
		// Pin only the override, not the role-filtered MCP view used by the command.
		let mut configs = server.role_configs.lock().await;
		let config = configs
			.entry(session_id.clone())
			.or_insert_with(|| Arc::clone(&server.config));
		Arc::make_mut(config).set_log_level_override(level);
	}

	// Every non-terminal result leaves the session waiting for the client's
	// next frame exactly like a finished turn — including an unknown command —
	// so the keepalive the command finished above restarts; otherwise an idle
	// session's cache expires unpinged. It runs under the config the next turn
	// uses: a `/role` switch pinned a new one.
	let restarts_keepalive = !matches!(command_result, CommandResult::Exit | CommandResult::SwitchSession(_));
	let switched = matches!(command_result, CommandResult::SwitchSession(_));
	let terminal = match command_result {
		CommandResult::Handled => {
			log_debug!("Command '{}' executed successfully", slash_command);
			// Data-carrying status (see command_status) so the client finalizes the turn
			// instead of misreading a data-less status as the handshake ack.
			ServerMessage::command_status(
				format!("Command '{}' executed successfully", slash_command),
				Some(session_id.clone()),
				serde_json::json!({ "command_type": command_name }),
			)
		}
		CommandResult::HandledWithOutput(command_output) => {
			log_debug!("Command '{}' executed with structured output", slash_command);
			ServerMessage::Status(StatusPayload {
				message: format!("Command '{}' executed successfully", slash_command),
				session_id: Some(session_id.clone()),
				data: Some(command_output.to_json()),
			})
		}
		CommandResult::Exit | CommandResult::SwitchSession(_) => {
			log_info!("Session ended by command '{}'", slash_command);
			let status = ServerMessage::command_status(
				"Session ended".to_string(),
				Some(session_id.clone()),
				serde_json::json!({ "command_type": command_name, "action": "exit" }),
			);
			// Don't store session back — it's ended
			let (mut chat_session, save_result) = save_command_session(chat_session).await?;
			if let Err(e) = save_result {
				server.sessions.lock().await.insert(session_id.clone(), chat_session);
				stream.emit(&ServerMessage::error(format!("Failed to save session: {}", e)))?;
				return Ok(());
			}
			stream.emit(&status)?;
			let reason = if switched {
				crate::plugins::lifecycle::REASON_SWITCH
			} else {
				crate::plugins::lifecycle::REASON_EXIT
			};
			crate::plugins::lifecycle::session_ended(&mut chat_session, reason).await;
			record_session_end(server, &session_id, &chat_session);
			tokio::spawn(crate::telemetry::send_buffered());
			server.role_configs.lock().await.remove(&session_id);
			server.residents.lock().unwrap().remove(&session_id);
			server.streams.close(&session_id);
			cleanup_and_wake_monitor(&session_id).await;
			return Ok(());
		}
		CommandResult::TreatAsUserInput => {
			// Command not recognised — return error rather than silently treating as AI input
			ServerMessage::error(format!(
				"Unknown command: '{}'. Use type \"message\" to send user input.",
				slash_command
			))
		}
	};

	if restarts_keepalive {
		server.restart_keepalive(&chat_session, &stream).await;
	}
	let (chat_session, save_result) = save_command_session(chat_session).await?;
	server.sessions.lock().await.insert(session_id, chat_session);
	if let Err(e) = save_result {
		stream.emit(&ServerMessage::error(format!("Failed to save session: {}", e)))?;
		return Ok(());
	}
	stream.emit(&terminal)?;
	Ok(())
}

#[derive(Debug, Default)]
pub(super) struct LoadedMessageAttachments {
	pub(super) images: Vec<crate::session::image::ImageAttachment>,
	pub(super) videos: Vec<crate::session::video::VideoAttachment>,
}

pub(super) fn media_root() -> PathBuf {
	std::env::var_os("OCTOMIND_MEDIA_ROOT")
		.map(PathBuf::from)
		.unwrap_or_else(|| PathBuf::from("/home/octo/.octomind/media"))
}

/// Validate modality support for the whole turn before resolving or opening a
/// file, then load the attachments.
fn load_message_attachments(
	chat_session: &ChatSession,
	attachments: &[Attachment],
	root: &Path,
) -> Result<LoadedMessageAttachments> {
	if attachments
		.iter()
		.any(|attachment| attachment.kind == AttachmentKind::Image)
	{
		chat_session.ensure_model_supports_vision()?;
	}
	if attachments
		.iter()
		.any(|attachment| attachment.kind == AttachmentKind::Video)
	{
		chat_session.ensure_model_supports_video()?;
	}
	load_attachments(attachments, root)
}

/// Load each attachment from its opaque-ID location.
pub(super) fn load_attachments(attachments: &[Attachment], root: &Path) -> Result<LoadedMessageAttachments> {
	let mut loaded = LoadedMessageAttachments::default();
	for attachment in attachments {
		let path = attachment.resolve_path(root).map_err(anyhow::Error::msg)?;
		let metadata = std::fs::symlink_metadata(&path).map_err(|error| {
			anyhow::anyhow!(
				"Attachment '{}' ({}) is missing or unreadable: {}",
				attachment.name,
				attachment.id,
				error
			)
		})?;
		if metadata.file_type().is_symlink() {
			return Err(anyhow::anyhow!(
				"Attachment '{}' ({}) must not be a symbolic link",
				attachment.name,
				attachment.id
			));
		}
		if !metadata.is_file() {
			return Err(anyhow::anyhow!(
				"Attachment '{}' ({}) must be a regular file",
				attachment.name,
				attachment.id
			));
		}

		match attachment.kind {
			AttachmentKind::Image => {
				let image = crate::session::image::ImageProcessor::load_from_path(&path).map_err(|error| {
					anyhow::anyhow!(
						"Failed to load image attachment '{}' ({}): {}",
						attachment.name,
						attachment.id,
						error
					)
				})?;
				loaded.images.push(image);
			}
			AttachmentKind::Video => {
				let video = crate::session::video::VideoProcessor::load_from_path_with_media_type(
					&path,
					&attachment.media_type,
				)
				.map_err(|error| {
					anyhow::anyhow!(
						"Failed to load video attachment '{}' ({}): {}",
						attachment.name,
						attachment.id,
						error
					)
				})?;
				loaded.videos.push(video);
			}
			AttachmentKind::Audio => {
				std::fs::File::open(&path).map_err(|error| {
					anyhow::anyhow!(
						"Audio attachment '{}' ({}) is unreadable: {}",
						attachment.name,
						attachment.id,
						error
					)
				})?;
			}
		}
	}

	Ok(loaded)
}

/// Handle a "message" type message: send content to an existing session and get AI response.
/// session_id must refer to an already-established session (from a prior "session" message).
async fn handle_user_message(msg: UserMessage, ws_sender: &WsSender, server: &ServerState) -> Result<()> {
	let session_id = msg.session_id.as_str();

	log_debug!(
		"Handling user message: session_id={}, content_len={}, attachments={}",
		session_id,
		msg.content.len(),
		msg.attachments.len()
	);

	let chat_session = match lookup_session(session_id, server).await {
		Ok(s) => s,
		Err(error) => {
			send_message(
				ws_sender,
				&ServerMessage::error_for_request(error, msg.request_id.clone()),
			)
			.await?;
			return Ok(());
		}
	};

	let session_id = session_id.to_string();
	let loaded_attachments = match load_message_attachments(&chat_session, &msg.attachments, &media_root()) {
		Ok(attachments) => attachments,
		Err(error) => {
			server.sessions.lock().await.insert(session_id.clone(), chat_session);
			send_message(
				ws_sender,
				&ServerMessage::error_for_request(format!("Error: {}", error), msg.request_id.clone()),
			)
			.await?;
			return Ok(());
		}
	};

	// From here on every frame is the turn's: it goes to the session's stream.
	let stream = turn_stream(server, &session_id, ws_sender);
	// Registered once the session is loaded and owns this connection's output: a
	// bind that finds a registered turn attaches to it (`lock_for_bind`), so both
	// must hold by then. From here on a `cancel` reaches this frame, including the
	// keepalive drain and the request preparation. One channel serves the whole
	// frame, so a stop stays requested for the injected turns and the user's turn.
	let cancellation = SessionCancellation::new();
	let _turn = TurnGuard::register(server, &session_id, &cancellation);
	run_user_turn(msg, chat_session, loaded_attachments, server, stream, &cancellation).await
}

/// Run a user prompt on an already registered turn without changing its output owner.
async fn run_user_turn(
	msg: UserMessage,
	mut chat_session: ChatSession,
	loaded_attachments: LoadedMessageAttachments,
	server: &ServerState,
	stream: Arc<SessionStream>,
	cancellation: &SessionCancellation,
) -> Result<()> {
	let session_id = msg.session_id;
	let input = msg.content;
	let operation_rx = cancellation.operation_receiver();
	if cancellation.is_cancelled() {
		return end_turn_early(
			server,
			&stream,
			chat_session,
			&session_id,
			msg.request_id,
			&operation_rx,
			crate::session::cancellation::Cancelled.to_string(),
		)
		.await;
	}
	let role = chat_session.role.clone();
	let config_for_role = session_config(&server.config, &server.role_configs, &chat_session).await;
	let notice = chat_session.adopt_reload(&config_for_role).notice_text();
	emit_reload_notice(&stream, &session_id, notice);
	server.finish_keepalive(&mut chat_session, true).await;

	// Process any inbox messages that arrived before this user message
	// (background agents, scheduled entries, skills) — each gets its own
	// full AI turn so the model actually responds to them, not just sees them
	// silently prepended to the conversation.
	let mut drain_stopped = false;
	{
		// Flush due schedule entries first.
		crate::mcp::orchestration::flush_due_to_inbox(&config_for_role);
		crate::mcp::orchestration::flush_idle_to_inbox(&config_for_role);
		loop {
			let batch = crate::session::inbox::drain_inbox_batch_before_user();
			if batch.is_empty() {
				break;
			}
			for inbox_msg in &batch {
				log_debug!(
					"WebSocket pre-user: processing inbox message from {:?}",
					inbox_msg.source
				);
				// Tell the client what's being injected before the AI responds to it.
				stream.emit(&ServerMessage::Injected(crate::protocol::InjectedPayload {
					source_kind: inbox_msg.source.display_kind().to_string(),
					source_label: inbox_msg.source.display_label(),
					content: inbox_msg.content.clone(),
					session_id: session_id.clone(),
				}))?;
			}
			let op_rx = operation_rx.clone();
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
				log_error!("WebSocket pre-user: failed to add inbox message: {}", e);
				// A requested stop ends the frame; any other failure closes this
				// injected turn and the drain goes on.
				if cancellation.is_cancelled() {
					drain_stopped = true;
					break;
				}
				let error = format!("Error processing injected message: {}", e);
				close_unanswered_turn(&mut chat_session, &session_id, &stream, false, error, None, true)?;
				continue;
			}
			// Per-request spending boundary (see handle_user_message).
			chat_session.start_request_spending_tracking();
			if let Err(e) = prepare_for_api_call(&mut chat_session, &config_for_role, op_rx.clone()).await {
				log_error!("WebSocket pre-user: failed to prepare API call: {}", e);
				if cancellation.is_cancelled() {
					drain_stopped = true;
					break;
				}
				let error = format!("Error processing injected message: {}", e);
				close_unanswered_turn(&mut chat_session, &session_id, &stream, false, error, None, true)?;
				continue;
			}
			let sink = StreamSink {
				stream: Arc::clone(&stream),
				pending_work: true,
			};
			let result = execute_api_call_and_process_response(
				&mut chat_session,
				&config_for_role,
				&role,
				op_rx,
				OutputMode::WebSocket,
				sink,
			)
			.await;
			// A `cancel` read while the drain runs stops this frame, not just the
			// injected turn in flight: no further batch, and no user turn below.
			if cancellation.is_cancelled() {
				drain_stopped = true;
				break;
			}
			if let Err(e) = result {
				log_debug!("Error processing pre-user inbox message (websocket): {}", e);
				let error = format!("Error processing injected message: {}", e);
				close_unanswered_turn(&mut chat_session, &session_id, &stream, false, error, None, true)?;
			}
		}
	}

	if drain_stopped {
		log_debug!("Message cancelled during the pre-user drain: {}", session_id);
		let save_result = chat_session.save();
		let mut cost = crate::session::chat::response::session_cost_payload(&mut chat_session, session_id.clone());
		cost.cancelled = true;
		cost.request_id = msg.request_id.clone();
		server.sessions.lock().await.insert(session_id.clone(), chat_session);
		if let Err(e) = save_result {
			stream.emit(&ServerMessage::error_for_request(
				format!("Failed to save session: {}", e),
				msg.request_id.clone(),
			))?;
		}
		return stream.emit(&ServerMessage::Cost(cost));
	}

	// Run pipe pre-processing if a matching [[pipe]] is configured.
	let first_message_processed = !chat_session.session.messages.is_empty();
	// Skill rules match every user message, as in the CLI loops and the ACP prompt path.
	let advice = crate::mcp::runtime::skill_auto::run_activation(
		&input,
		&crate::mcp::get_thread_working_directory(),
		&mut chat_session,
		&config_for_role,
	)
	.await;

	let processed_input = match run_pipe_if_enabled(&input, &role, first_message_processed).await {
		Ok(input) => input,
		Err(e) => {
			let error = format!("Error: {}", e);
			return end_turn_early(
				server,
				&stream,
				chat_session,
				&session_id,
				msg.request_id.clone(),
				&operation_rx,
				error,
			)
			.await;
		}
	};

	// A plugin may rewrite the prompt or refuse it; a refusal carries the plugin's message.
	let processed_input = match chat_session.submit_prompt(processed_input, &input).await {
		Ok(input) => input,
		Err(e) => {
			let error = if e.is::<crate::plugins::PromptBlocked>() {
				e.to_string()
			} else {
				format!("Error: {}", e)
			};
			return end_turn_early(
				server,
				&stream,
				chat_session,
				&session_id,
				msg.request_id.clone(),
				&operation_rx,
				error,
			)
			.await;
		}
	};

	// Idle compaction runs before the new message is appended.
	if let Err(e) = crate::session::chat::conversation_compression::compact_if_cache_expired(
		&mut chat_session,
		&config_for_role,
		crate::utils::time::now_secs(),
		operation_rx.clone(),
	)
	.await
	{
		let error = format!("Error: {}", e);
		return end_turn_early(
			server,
			&stream,
			chat_session,
			&session_id,
			msg.request_id.clone(),
			&operation_rx,
			error,
		)
		.await;
	}

	// Add user message
	if let Err(e) = chat_session.add_user_message_with_attachments(
		&processed_input,
		loaded_attachments.images,
		loaded_attachments.videos,
	) {
		let error = format!("Error: {}", e);
		return end_turn_early(
			server,
			&stream,
			chat_session,
			&session_id,
			msg.request_id.clone(),
			&operation_rx,
			error,
		)
		.await;
	}

	chat_session.skill_advice = advice;

	// Reset the per-request spending checkpoint at the request boundary, like the
	// interactive loop (main_loop.rs) — otherwise max_request_spending_threshold
	// measures cost since session start and silently degrades into a session cap.
	chat_session.start_request_spending_tracking();

	// Prepare for API call
	if let Err(e) = prepare_for_api_call(&mut chat_session, &config_for_role, operation_rx.clone()).await {
		let error = format!("Error: {}", e);
		return end_turn_early(
			server,
			&stream,
			chat_session,
			&session_id,
			msg.request_id.clone(),
			&operation_rx,
			error,
		)
		.await;
	}

	let ws_sink = StreamSink {
		stream: Arc::clone(&stream),
		pending_work: false,
	};
	crate::mcp::process::set_notification_sender(Some(session_id.clone()), ws_sink.clone());
	let api_result = execute_api_call_and_process_response(
		&mut chat_session,
		&config_for_role,
		&role,
		operation_rx.clone(),
		OutputMode::WebSocket,
		ws_sink,
	)
	.await;

	// Save session
	log_debug!("Saving session: {}", session_id);
	let save_result = chat_session.save();
	let spending_stop = chat_session.spending_stop;
	let cancelled = *operation_rx.borrow();
	let mut cost = crate::session::chat::response::session_cost_payload(&mut chat_session, session_id.clone());
	cost.cancelled = cancelled;
	cost.request_id = msg.request_id.clone();
	let cost_msg = ServerMessage::Cost(cost);
	if api_result.is_ok() && !cancelled {
		server.start_keepalive(&chat_session, &config_for_role, &stream);
	}

	// Store session back and wake inbox monitor if it has pending messages.
	server.sessions.lock().await.insert(session_id.clone(), chat_session);
	if let Some(notify) = crate::session::inbox::get_inbox_notify() {
		notify.notify_one();
	}
	log_debug!("Session stored back in memory: {}", session_id);

	if let Err(e) = save_result {
		stream.emit(&ServerMessage::error_for_request(
			format!("Failed to save session: {}", e),
			msg.request_id.clone(),
		))?;
		stream.emit(&cost_msg)?;
		return Ok(());
	}

	match api_result {
		Ok(_) => {
			if let Some(stop) = spending_stop {
				stream.emit(&ServerMessage::status(
					format!("Stopped: {stop} spending threshold reached"),
					Some(session_id.clone()),
				))?;
			}
		}
		// A turn the client asked to stop is no failure, whatever error the stop
		// caused: the cost frame's `cancelled` flag reports it.
		Err(_) if cancelled => {
			log_debug!("Turn cancelled for session {}", session_id);
		}
		Err(e) => {
			log_error!("API call failed: {}", e);
			let error = ServerMessage::error_for_request(format!("Error: {}", e), msg.request_id.clone());
			stream.emit(&error)?;
		}
	}
	stream.emit(&cost_msg)?;

	Ok(())
}

/// End a message turn that stopped before its model call and store its session
/// back.
async fn end_turn_early(
	server: &ServerState,
	stream: &SessionStream,
	mut chat_session: ChatSession,
	session_id: &str,
	request_id: Option<String>,
	operation_rx: &tokio::sync::watch::Receiver<bool>,
	error: String,
) -> Result<()> {
	let cancelled = *operation_rx.borrow();
	if cancelled {
		log_debug!("Turn cancelled before its model call for session {}", session_id);
	}
	let closed = close_unanswered_turn(
		&mut chat_session,
		session_id,
		stream,
		cancelled,
		error,
		request_id,
		false,
	);
	server
		.sessions
		.lock()
		.await
		.insert(session_id.to_string(), chat_session);
	closed
}

/// Close a turn that ended without its answer. Every turn that started ends with
/// its cost frame. A failure is reported in an error frame first; a requested
/// stop is no failure and only flags the cost `cancelled`.
fn close_unanswered_turn(
	chat_session: &mut ChatSession,
	session_id: &str,
	stream: &SessionStream,
	cancelled: bool,
	error: String,
	request_id: Option<String>,
	pending_work: bool,
) -> Result<()> {
	if !cancelled {
		stream.emit(&ServerMessage::error_for_request(error, request_id.clone()))?;
	}
	let mut cost = crate::session::chat::response::session_cost_payload(chat_session, session_id.to_string());
	cost.cancelled = cancelled;
	cost.request_id = request_id;
	// The computed flag already covers live tap runs, jobs and inbox
	// messages; the argument only adds work the caller knows about (the
	// pre-user drain), never erases what is still in flight.
	cost.pending_work |= pending_work;
	stream.emit(&ServerMessage::Cost(cost))
}

/// Send a server message through WebSocket
pub(super) async fn send_message(ws_sender: &WsSender, msg: &ServerMessage) -> Result<()> {
	let json = serde_json::to_string(msg)?;
	log_debug!(
		"Sending message: type={:?}, size={} bytes",
		std::mem::discriminant(msg),
		json.len()
	);
	ws_sender.send(Message::text(json))?;
	Ok(())
}

#[cfg(test)]
#[path = "server_tests.rs"]
pub(super) mod tests;
