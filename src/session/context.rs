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

//! Session-scoped context for multi-session concurrency support.
//!
//! This module provides session isolation for global state that was previously
//! process-global. Each WebSocket session gets its own isolated context that
//! propagates through async task boundaries via `tokio::task_local!`.
//!
//! # Architecture
//!
//! Before: Process-global singletons (NOTIFICATION_SENDER, PLAN_STORAGE, etc.)
//! After: Session-keyed registries + task-local propagation.
//!
//! Pattern: a `RwLock<HashMap<SessionId, State>>` static stores per-session
//! state; a `tokio::task_local!` cell carries the active `SessionId` through
//! async boundaries. Accessor functions read `current_session_id()` and
//! look up the registry by that id. Sessions are torn down via
//! `cleanup_session(&id)` which removes the entry from every registry.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

/// Unique identifier for a session.
pub type SessionId = String;

/// Session-scoped state that travels through async boundaries.
///
/// This struct contains all the state that was previously process-global.
/// Each session gets its own instance, and it's propagated via task_local!
#[derive(Debug, Clone)]
pub struct SessionContext {
	/// Unique session identifier
	pub session_id: SessionId,
	/// Role name for this session
	pub role: String,
	/// Project identifier (derived from git remote or cwd)
	pub project_id: String,
	/// Session working directory anchor
	pub workdir: PathBuf,
}

impl SessionContext {
	/// Create a new session context.
	pub fn new(session_id: SessionId, role: String, project_id: String, workdir: PathBuf) -> Self {
		Self {
			session_id,
			role,
			project_id,
			workdir,
		}
	}

	/// Create a context for the current session with defaults.
	pub fn for_session(session_id: &str, role: &str) -> Self {
		let project_id = crate::mcp::process::derive_project_id();
		let workdir = std::env::current_dir().unwrap_or_default();
		Self::new(session_id.to_string(), role.to_string(), project_id, workdir)
	}
}

// ---------------------------------------------------------------------------
// Task-local session ID propagation
// ---------------------------------------------------------------------------

tokio::task_local! {
	/// The current session ID, propagated through async task boundaries.
	/// Use `with_session_id()` to run code within a session context.
	pub static CURRENT_SESSION_ID: Arc<SessionId>;
}

/// Run a future within a session context.
///
/// This sets up the task-local session ID so that session-scoped state
/// can be accessed from anywhere in the async call stack.
///
/// Not an `async fn`: its state would hold `f` twice, as the argument and
/// again inside the scope, so every future wrapped here would double in size.
pub fn with_session_id<F, T>(session_id: SessionId, f: F) -> impl std::future::Future<Output = T>
where
	F: std::future::Future<Output = T>,
{
	CURRENT_SESSION_ID.scope(Arc::new(session_id), f)
}

/// Run a blocking closure within a session context, for code that runs on a
/// `spawn_blocking` thread, where the task-local of the caller is not set.
pub fn with_session_id_sync<F, T>(session_id: SessionId, f: F) -> T
where
	F: FnOnce() -> T,
{
	CURRENT_SESSION_ID.sync_scope(Arc::new(session_id), f)
}

/// Get the current session ID from task-local storage.
///
/// Returns None if called outside of a session context.
pub fn current_session_id() -> Option<SessionId> {
	CURRENT_SESSION_ID.try_with(|id| (**id).clone()).ok()
}

/// Get the current session ID, panicking if not in a session context.
///
/// Use this only when you're certain you're in a session context.
pub fn expect_session_id() -> SessionId {
	current_session_id().expect("not in a session context - call with_session_id first")
}

// ---------------------------------------------------------------------------
// Session-keyed registries for global state
// ---------------------------------------------------------------------------

/// Notification sender for WebSocket/JSONL output.
#[derive(Clone)]
pub enum NotificationSender {
	Channel(tokio::sync::mpsc::UnboundedSender<crate::protocol::ServerMessage>),
	#[cfg(feature = "server")]
	Stream(crate::websocket::stream::StreamSink),
}

impl From<tokio::sync::mpsc::UnboundedSender<crate::protocol::ServerMessage>> for NotificationSender {
	fn from(sender: tokio::sync::mpsc::UnboundedSender<crate::protocol::ServerMessage>) -> Self {
		Self::Channel(sender)
	}
}

#[cfg(feature = "server")]
impl From<crate::websocket::stream::StreamSink> for NotificationSender {
	fn from(sink: crate::websocket::stream::StreamSink) -> Self {
		Self::Stream(sink)
	}
}

impl NotificationSender {
	pub fn send(&self, msg: crate::protocol::ServerMessage) -> anyhow::Result<()> {
		match self {
			Self::Channel(sender) => sender
				.send(msg)
				.map_err(|error| anyhow::anyhow!("Notification channel closed: {}", error)),
			#[cfg(feature = "server")]
			Self::Stream(sink) => sink.send(msg),
		}
	}
}

/// Registry for notification senders, keyed by session ID.
/// Each session gets its own channel for MCP notifications.
static NOTIFICATION_SENDERS: RwLock<Option<HashMap<SessionId, NotificationSender>>> = RwLock::new(None);

/// Initialize the notification registry (call once at startup).
pub fn init_notification_registry() {
	let mut guard = NOTIFICATION_SENDERS.write().unwrap();
	if guard.is_none() {
		*guard = Some(HashMap::new());
	}
}

/// Register a notification sender for a session.
pub fn set_notification_sender_for_session(session_id: &SessionId, tx: impl Into<NotificationSender>) {
	let mut guard = NOTIFICATION_SENDERS.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	registry.insert(session_id.clone(), tx.into());
}

/// Remove a notification sender when a session ends.
pub fn clear_notification_sender_for_session(session_id: &SessionId) {
	if let Ok(mut guard) = NOTIFICATION_SENDERS.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

/// Get the notification sender for the current session (from task-local).
pub fn get_notification_sender() -> Option<NotificationSender> {
	let session_id = current_session_id()?;
	let guard = NOTIFICATION_SENDERS.read().ok()?;
	let registry = guard.as_ref()?;
	registry.get(&session_id).cloned()
}

/// Send a notification through the current session's channel.
pub fn send_notification(msg: crate::protocol::ServerMessage) {
	if let Some(tx) = get_notification_sender() {
		let _ = tx.send(msg);
	}
}
/// Register a notification sender for a session (alias for set_notification_sender_for_session).
pub fn register_notification_sender(session_id: SessionId, tx: impl Into<NotificationSender>) {
	set_notification_sender_for_session(&session_id, tx);
}

/// Remove a notification sender when a session ends (alias for clear_notification_sender_for_session).
pub fn unregister_notification_sender(session_id: SessionId) {
	clear_notification_sender_for_session(&session_id);
}

/// Get notification sender by session ID (for use from process.rs).
pub fn get_notification_sender_by_id(session_id: &SessionId) -> Option<NotificationSender> {
	let guard = NOTIFICATION_SENDERS.read().ok()?;
	let registry = guard.as_ref()?;
	registry.get(session_id).cloned()
}

// ---------------------------------------------------------------------------
// Session-keyed working directory
// ---------------------------------------------------------------------------

/// Registry for session working directories.
/// Replaces the thread_local WORKDIR in mcp/workdir.rs for async contexts.
static SESSION_WORKDIRS: RwLock<Option<HashMap<SessionId, (PathBuf, PathBuf)>>> = RwLock::new(None); // (session_anchor, current)

/// Set the session working directory anchor.
pub fn set_session_workdir(session_id: &SessionId, path: PathBuf) {
	let mut guard = SESSION_WORKDIRS.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	registry.insert(session_id.clone(), (path.clone(), path));
}

/// Override the active directory mid-session (workdir tool).
pub fn set_current_workdir(session_id: &SessionId, path: PathBuf) {
	if let Ok(mut guard) = SESSION_WORKDIRS.write() {
		if let Some(registry) = guard.as_mut() {
			if let Some((session, _)) = registry.get(session_id) {
				registry.insert(session_id.clone(), (session.clone(), path));
			}
		}
	}
}

/// Get the current working directory for a session.
pub fn get_current_workdir(session_id: &SessionId) -> Option<PathBuf> {
	let guard = SESSION_WORKDIRS.read().ok()?;
	let registry = guard.as_ref()?;
	registry.get(session_id).map(|(_, current)| current.clone())
}

/// Get the session anchor directory (for workdir reset).
pub fn get_session_workdir_anchor(session_id: &SessionId) -> Option<PathBuf> {
	let guard = SESSION_WORKDIRS.read().ok()?;
	let registry = guard.as_ref()?;
	registry.get(session_id).map(|(session, _)| session.clone())
}

/// Remove working directory state when a session ends.
pub fn clear_session_workdir(session_id: &SessionId) {
	if let Ok(mut guard) = SESSION_WORKDIRS.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

// ---------------------------------------------------------------------------
// Session-keyed role storage
// ---------------------------------------------------------------------------

/// Registry for session roles.
/// Each session has its own role that can be queried by MCP tools.
static SESSION_ROLES: RwLock<Option<HashMap<SessionId, String>>> = RwLock::new(None);

/// Registry for session configs.
/// Each session has its own config for logging macros.
use crate::config::Config;
static SESSION_CONFIGS: RwLock<Option<HashMap<SessionId, Config>>> = RwLock::new(None);

/// Set the role for a session.
pub fn set_session_role(session_id: &SessionId, role: &str) {
	let mut guard = SESSION_ROLES.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	registry.insert(session_id.clone(), role.to_string());
}

/// Get the role for a session.
pub fn get_session_role(session_id: &SessionId) -> Option<String> {
	let guard = SESSION_ROLES.read().ok()?;
	let registry = guard.as_ref()?;
	registry.get(session_id).cloned()
}

/// Get the domain for the current session, or `None` when there's no session
/// context or no role recorded. The domain is the namespace of the role: `developer`
/// for both `developer` and `developer:rust`.
///
/// Single source of truth for the capability domain filter. Used by
/// `auto_activate_capabilities_for_intent`, `handle_list`, `handle_discover`,
/// `handle_enable`, and `load_env_capabilities` to gate cross-domain access.
pub fn current_session_domain() -> Option<String> {
	let sid = current_session_id()?;
	get_session_role(&sid).map(|role| crate::agent::registry::namespace_of(&role).to_string())
}

/// Remove role when a session ends.
pub fn clear_session_role(session_id: &SessionId) {
	if let Ok(mut guard) = SESSION_ROLES.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

/// How a session was started, set once by `init_session_services`.
///
/// `readonly`: only tools whose `readOnlyHint` is true are offered or run.
/// `copy`: the session is a copy its parent started of itself, so it may not
/// start further copies (see `tap_route`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SessionMode {
	#[serde(default)]
	pub readonly: bool,
	#[serde(default)]
	pub copy: bool,
}

static SESSION_MODES: RwLock<Option<HashMap<SessionId, SessionMode>>> = RwLock::new(None);

pub fn set_session_mode(session_id: &SessionId, mode: SessionMode) {
	let mut guard = SESSION_MODES.write().unwrap();
	guard.get_or_insert_with(HashMap::new).insert(session_id.clone(), mode);
}

/// What a session with no recorded mode may do: read only. Such a session is one that
/// `init_session_services` has not reached yet, or one `cleanup_session` has already ended
/// while a background job of it still runs; neither may change state on a guess.
const UNRECORDED_SESSION_MODE: SessionMode = SessionMode {
	readonly: true,
	copy: false,
};

/// The mode of the current session. Without a session context there is nothing to
/// restrict, so the default (writable, not a copy) applies; a session id with no recorded
/// mode is read-only.
pub fn current_session_mode() -> SessionMode {
	let Some(session_id) = current_session_id() else {
		return SessionMode::default();
	};
	let guard = SESSION_MODES.read().unwrap();
	guard
		.as_ref()
		.and_then(|registry| registry.get(&session_id))
		.copied()
		.unwrap_or(UNRECORDED_SESSION_MODE)
}

pub fn clear_session_mode(session_id: &SessionId) {
	if let Ok(mut guard) = SESSION_MODES.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

/// Set the config for a session.
pub fn set_session_config(session_id: &SessionId, config: &Config) {
	let mut guard = SESSION_CONFIGS.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	registry.insert(session_id.clone(), config.clone());
}

/// Get the config for a session.
pub fn get_session_config(session_id: &SessionId) -> Option<Config> {
	let guard = SESSION_CONFIGS.read().ok()?;
	let registry = guard.as_ref()?;
	registry.get(session_id).cloned()
}

/// Remove config when a session ends.
pub fn clear_session_config(session_id: &SessionId) {
	if let Ok(mut guard) = SESSION_CONFIGS.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

// ---------------------------------------------------------------------------
// Session-keyed plan storage
// ---------------------------------------------------------------------------

use crate::mcp::core::plan::memory_storage::MemoryPlanStorage;

/// Registry for plan storage, keyed by session ID.
/// Each session has its own plan state.
static PLAN_REGISTRIES: RwLock<Option<HashMap<SessionId, Arc<Mutex<MemoryPlanStorage>>>>> = RwLock::new(None);

/// Get or create plan storage for a session.
pub fn get_plan_storage(session_id: &SessionId) -> Arc<Mutex<MemoryPlanStorage>> {
	{
		let guard = PLAN_REGISTRIES.read().unwrap();
		if let Some(registry) = guard.as_ref() {
			if let Some(storage) = registry.get(session_id) {
				return storage.clone();
			}
		}
	}

	// Create new storage
	let mut guard = PLAN_REGISTRIES.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	let storage = Arc::new(Mutex::new(MemoryPlanStorage::new()));
	registry.insert(session_id.clone(), storage.clone());
	storage
}

/// Remove plan storage when a session ends.
pub fn clear_plan_storage(session_id: &SessionId) {
	if let Ok(mut guard) = PLAN_REGISTRIES.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

// ---------------------------------------------------------------------------
// Session-keyed task start index (for plan compression)
// ---------------------------------------------------------------------------

/// Registry for task start indices, keyed by session ID.
static TASK_START_INDICES: RwLock<Option<HashMap<SessionId, usize>>> = RwLock::new(None);

/// Set the task start index for a session.
pub fn set_task_start_index(session_id: &SessionId, index: usize) {
	let mut guard = TASK_START_INDICES.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	registry.insert(session_id.clone(), index);
	crate::log_debug!("Plan task start index set to: {} for session: {}", index, session_id);
}

/// Get the task start index for a session.
pub fn get_task_start_index(session_id: &SessionId) -> Option<usize> {
	let guard = TASK_START_INDICES.read().ok()?;
	let registry = guard.as_ref()?;
	registry.get(session_id).copied()
}

/// Clear the task start index for a session.
pub fn clear_task_start_index(session_id: &SessionId) {
	if let Ok(mut guard) = TASK_START_INDICES.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

// ---------------------------------------------------------------------------
// Session-keyed context epoch
// ---------------------------------------------------------------------------

/// Generation of each session's model context, sent to MCP servers as
/// `experimental.session.context_epoch` (see `mcp/client.rs`). A server that
/// answers relative to what it already returned (octofs delta views) must start
/// over when the epoch changes, so it moves wherever the model loses content it
/// was served.
static CONTEXT_EPOCHS: RwLock<Option<HashMap<SessionId, u64>>> = RwLock::new(None);

/// Epoch source shared by every session. Seeded from the clock so a value never
/// repeats for a session id — not across sessions, re-initialization, or a
/// restarted process talking to the same long-lived server.
static NEXT_CONTEXT_EPOCH: std::sync::LazyLock<std::sync::atomic::AtomicU64> = std::sync::LazyLock::new(|| {
	let now = std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.expect("system clock before UNIX epoch");
	std::sync::atomic::AtomicU64::new(now.as_nanos() as u64)
});

fn fresh_context_epoch() -> u64 {
	NEXT_CONTEXT_EPOCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Current context epoch of the calling session (empty id outside a session,
/// matching the session context sent to MCP servers).
pub fn context_epoch() -> u64 {
	let session_id = current_session_id().unwrap_or_default();
	let mut guard = CONTEXT_EPOCHS.write().unwrap();
	*guard
		.get_or_insert_with(HashMap::new)
		.entry(session_id)
		.or_insert_with(fresh_context_epoch)
}

/// Mark that the calling session's model context no longer holds everything MCP
/// servers returned to it (compaction, in-place trims, history rewrites, results
/// executed but never delivered).
pub fn bump_context_epoch() {
	let session_id = current_session_id().unwrap_or_default();
	let epoch = fresh_context_epoch();
	CONTEXT_EPOCHS
		.write()
		.unwrap()
		.get_or_insert_with(HashMap::new)
		.insert(session_id.clone(), epoch);
	crate::log_debug!("Context epoch for session {} moved to {}", session_id, epoch);
}

/// Forget the context epoch for a session.
pub fn clear_context_epoch(session_id: &SessionId) {
	if let Ok(mut guard) = CONTEXT_EPOCHS.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

// ---------------------------------------------------------------------------
// Session-keyed schedule storage
// ---------------------------------------------------------------------------
use crate::mcp::orchestration::schedule::storage::ScheduleStore;

/// Registry for schedule storage, keyed by session ID.
static SCHEDULE_REGISTRIES: RwLock<Option<HashMap<SessionId, Arc<Mutex<ScheduleStore>>>>> = RwLock::new(None);

/// Get or create schedule storage for a session.
pub fn get_schedule_storage(session_id: &SessionId) -> Arc<Mutex<ScheduleStore>> {
	{
		let guard = SCHEDULE_REGISTRIES.read().unwrap();
		if let Some(registry) = guard.as_ref() {
			if let Some(storage) = registry.get(session_id) {
				return storage.clone();
			}
		}
	}

	// Create new storage
	let mut guard = SCHEDULE_REGISTRIES.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	registry
		.entry(session_id.clone())
		.or_insert_with(|| Arc::new(Mutex::new(ScheduleStore::new())))
		.clone()
}

// ---------------------------------------------------------------------------
// Session-keyed schedule notify
// ---------------------------------------------------------------------------

use tokio::sync::Notify;

/// Registry for schedule notify, keyed by session ID.
/// Each session has its own Notify that wakes up when schedules change.
static SCHEDULE_NOTIFIES: RwLock<Option<HashMap<SessionId, Arc<Notify>>>> = RwLock::new(None);

/// Get or create schedule notify for a session.
pub fn get_schedule_notify(session_id: &SessionId) -> Arc<Notify> {
	{
		let guard = SCHEDULE_NOTIFIES.read().unwrap();
		if let Some(registry) = guard.as_ref() {
			if let Some(notify) = registry.get(session_id) {
				return notify.clone();
			}
		}
	}

	// Create new notify
	let mut guard = SCHEDULE_NOTIFIES.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	let notify = Arc::new(Notify::new());
	registry.insert(session_id.clone(), notify.clone());
	notify
}

/// Notify that schedules have changed for a session.
pub fn notify_schedule_change(session_id: &SessionId) {
	let guard = SCHEDULE_NOTIFIES.read().unwrap();
	if let Some(registry) = guard.as_ref() {
		if let Some(notify) = registry.get(session_id) {
			notify.notify_one();
		}
	}
}

/// Remove schedule notify when a session ends.
pub fn clear_schedule_notify(session_id: &SessionId) {
	if let Ok(mut guard) = SCHEDULE_NOTIFIES.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

/// Remove schedule storage when a session ends.
pub fn clear_schedule_storage(session_id: &SessionId) {
	if let Ok(mut guard) = SCHEDULE_REGISTRIES.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

// ---------------------------------------------------------------------------
// Session-keyed hints accumulator
// ---------------------------------------------------------------------------

/// Registry for hints accumulator, keyed by session ID.
static HINTS_REGISTRIES: RwLock<Option<HashMap<SessionId, Vec<String>>>> = RwLock::new(None);

/// Push a hint for the current session.
pub fn push_hint_for_session(session_id: &SessionId, hint: String) {
	let mut guard = HINTS_REGISTRIES.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	registry.entry(session_id.clone()).or_default().push(hint);
}

/// Drain hints for a session, returning deduplicated list.
pub fn drain_hints_for_session(session_id: &SessionId) -> Vec<String> {
	let mut guard = HINTS_REGISTRIES.write().unwrap();
	if let Some(registry) = guard.as_mut() {
		if let Some(hints) = registry.get_mut(session_id) {
			let mut seen = std::collections::HashSet::new();
			return hints.drain(..).filter(|h| seen.insert(h.clone())).collect();
		}
	}
	Vec::new()
}

/// Check if there are pending hints for a session.
pub fn has_hints_for_session(session_id: &SessionId) -> bool {
	let guard = HINTS_REGISTRIES.read().unwrap();
	if let Some(registry) = guard.as_ref() {
		if let Some(hints) = registry.get(session_id) {
			return !hints.is_empty();
		}
	}
	false
}

/// Clear hints when a session ends.
pub fn clear_hints_for_session(session_id: &SessionId) {
	if let Ok(mut guard) = HINTS_REGISTRIES.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

// ---------------------------------------------------------------------------
// Session-keyed record of script tools whose description the model was shown
// ---------------------------------------------------------------------------

/// The script tools whose full description a session's model was shown (see
/// `mcp::code::script_direct_calls`) in one context epoch. A new epoch means
/// the model may have lost what it was shown, so the record starts over.
#[derive(Default)]
struct ShownToolHelp {
	epoch: u64,
	tools: std::collections::HashSet<String>,
}

static SHOWN_TOOL_HELP: RwLock<Option<HashMap<SessionId, ShownToolHelp>>> = RwLock::new(None);

/// Record that the calling session's model is shown the description of
/// `tool`. Returns whether its context did not hold it yet.
pub fn note_tool_help_shown(tool: &str) -> bool {
	let epoch = context_epoch();
	let session_id = current_session_id().unwrap_or_default();
	let mut guard = SHOWN_TOOL_HELP.write().unwrap();
	let shown = guard.get_or_insert_with(HashMap::new).entry(session_id).or_default();
	if shown.epoch != epoch {
		shown.epoch = epoch;
		shown.tools.clear();
	}
	shown.tools.insert(tool.to_string())
}

/// Forget which descriptions a session was shown, when it ends.
pub fn clear_shown_tool_help(session_id: &SessionId) {
	if let Ok(mut guard) = SHOWN_TOOL_HELP.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

// ---------------------------------------------------------------------------
// Session-keyed dynamic MCP server manager
// ---------------------------------------------------------------------------

use crate::config::McpServerConfig;
use crate::mcp::McpFunction;

#[derive(Default)]
struct DynamicFunctions {
	functions: Vec<McpFunction>,
	independent: Option<std::collections::HashSet<String>>,
	skills: HashMap<String, std::collections::HashSet<String>>,
}

/// Type alias for a session's dynamic server state (servers map, functions map, enabled map).
type DynamicServerState = (
	HashMap<String, McpServerConfig>,
	HashMap<String, DynamicFunctions>,
	HashMap<String, bool>,
);

static DYNAMIC_SERVER_REGISTRIES: RwLock<Option<HashMap<SessionId, DynamicServerState>>> = RwLock::new(None);

pub fn register_dynamic_server_for_session(session_id: &SessionId, server: McpServerConfig) {
	let server_name = server.name().to_string();
	let mut guard = DYNAMIC_SERVER_REGISTRIES.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	let (servers, _functions, enabled) = registry
		.entry(session_id.clone())
		.or_insert_with(|| (HashMap::new(), HashMap::new(), HashMap::new()));
	servers.insert(server_name.clone(), server);
	enabled.insert(server_name, false);
}

/// Enable a dynamic MCP server for a session (stores functions).
///
/// Merges `funcs` into any existing function list for `server_name` instead
/// of overwriting. Required because multiple capabilities can share one MCP
/// server with disjoint tool filters — overwriting would erase the first
/// cap's tool record when the second one activates. Dedup is by `name`:
/// a function already present is skipped, not duplicated.
#[cfg(test)]
pub fn enable_dynamic_server_for_session(session_id: &SessionId, server_name: &str, funcs: Vec<McpFunction>) -> bool {
	enable_dynamic_functions(session_id, server_name, funcs, None)
}

#[cfg(test)]
pub(crate) fn enable_dynamic_functions(
	session_id: &SessionId,
	server_name: &str,
	funcs: Vec<McpFunction>,
	skill: Option<&str>,
) -> bool {
	let mut guard = DYNAMIC_SERVER_REGISTRIES.write().unwrap();
	if let Some((servers, functions, enabled)) = guard.as_mut().and_then(|registry| registry.get_mut(session_id)) {
		if servers.contains_key(server_name) {
			let entry = functions.entry(server_name.to_string()).or_default();
			let granted = match skill {
				Some(skill) => entry.skills.entry(skill.to_string()).or_default(),
				None => entry.independent.get_or_insert_with(Default::default),
			};
			granted.extend(funcs.iter().map(|f| f.name.clone()));
			let known: std::collections::HashSet<String> = entry.functions.iter().map(|f| f.name.clone()).collect();
			entry
				.functions
				.extend(funcs.into_iter().filter(|f| !known.contains(&f.name)));
			enabled.insert(server_name.to_string(), true);
			return true;
		}
	}
	false
}

/// Publish a staged grant while holding the registry lock. Advertised functions
/// become visible only once their routes and ownership are in place.
pub(crate) fn publish_dynamic_functions(
	session_id: &SessionId,
	server: &McpServerConfig,
	previous: Option<&[String]>,
	schemas: Vec<McpFunction>,
	granted: &[String],
	skill: Option<&str>,
) -> bool {
	let name = server.name();
	let mut guard = DYNAMIC_SERVER_REGISTRIES.write().unwrap();
	let Some((servers, functions, enabled)) = guard.as_mut().and_then(|registry| registry.get_mut(session_id)) else {
		return false;
	};
	let current = functions
		.get(name)
		.map(|entry| entry.functions.iter().map(|f| f.name.clone()).collect::<Vec<_>>());
	if servers.get(name) != Some(server) || current.as_deref() != previous {
		return false;
	}

	let entry = functions.entry(name.to_string()).or_default();
	let owner = match skill {
		Some(skill) => entry.skills.entry(skill.to_string()).or_default(),
		None => entry.independent.get_or_insert_with(Default::default),
	};
	owner.extend(granted.iter().cloned());
	for schema in schemas {
		if let Some(existing) = entry.functions.iter_mut().find(|f| f.name == schema.name) {
			*existing = schema;
		} else {
			entry.functions.push(schema);
		}
	}
	if let Some(skill) = skill {
		record_skill_capability_server(session_id, skill, name);
	}
	crate::mcp::tool_map::register_dynamic_server_tools(name, server, granted);
	enabled.insert(name.to_string(), true);
	true
}

/// Return this skill's now-unowned tool names and whether another dynamic owner remains.
pub(crate) fn revoke_dynamic_skill_grant(
	session_id: &SessionId,
	server: &str,
	skill: &str,
) -> Option<(Vec<String>, bool)> {
	let mut guard = DYNAMIC_SERVER_REGISTRIES.write().unwrap();
	let (_, functions, _) = guard.as_mut()?.get_mut(session_id)?;
	let entry = functions.get_mut(server)?;
	let tools = entry.skills.remove(skill)?;
	let unowned: Vec<_> = tools
		.into_iter()
		.filter(|tool| {
			!entry.independent.as_ref().is_some_and(|other| other.contains(tool))
				&& !entry.skills.values().any(|other| other.contains(tool))
		})
		.collect();
	entry.functions.retain(|f| !unowned.contains(&f.name));
	Some((unowned, entry.independent.is_some() || !entry.skills.is_empty()))
}

/// Disable a dynamic MCP server for a session.
pub fn disable_dynamic_server_for_session(session_id: &SessionId, server_name: &str) -> bool {
	let mut guard = DYNAMIC_SERVER_REGISTRIES.write().unwrap();
	if let Some(registry) = guard.as_mut() {
		if let Some((_, functions, enabled)) = registry.get_mut(session_id) {
			if enabled.contains_key(server_name) {
				enabled.insert(server_name.to_string(), false);
				functions.remove(server_name);
				return true;
			}
		}
	}
	false
}

/// Remove a dynamic MCP server for a session.
pub fn remove_dynamic_server_for_session(session_id: &SessionId, server_name: &str) -> Option<McpServerConfig> {
	let mut guard = DYNAMIC_SERVER_REGISTRIES.write().unwrap();
	if let Some(registry) = guard.as_mut() {
		if let Some((servers, functions, enabled)) = registry.get_mut(session_id) {
			functions.remove(server_name);
			enabled.remove(server_name);
			return servers.remove(server_name);
		}
	}
	None
}

/// Get all dynamic MCP servers for a session.
pub fn get_dynamic_servers_for_session(session_id: &SessionId) -> Vec<(String, Vec<String>, bool)> {
	let guard = DYNAMIC_SERVER_REGISTRIES.read().unwrap();
	if let Some(registry) = guard.as_ref() {
		if let Some((servers, _functions, enabled)) = registry.get(session_id) {
			return servers
				.iter()
				.map(|(name, config)| {
					let tools = config.tools().to_vec();
					let is_enabled = *enabled.get(name).unwrap_or(&false);
					(name.clone(), tools, is_enabled)
				})
				.collect();
		}
	}
	Vec::new()
}

/// Get functions for a dynamic MCP server for a session.
pub fn get_dynamic_server_functions_for_session(session_id: &SessionId, server_name: &str) -> Option<Vec<McpFunction>> {
	let guard = DYNAMIC_SERVER_REGISTRIES.read().unwrap();
	if let Some(registry) = guard.as_ref() {
		if let Some((_, functions, _)) = registry.get(session_id) {
			return functions.get(server_name).map(|entry| entry.functions.clone());
		}
	}
	None
}

/// Get all enabled dynamic server configs for a session.
pub fn get_all_dynamic_server_configs_for_session(session_id: &SessionId) -> Vec<McpServerConfig> {
	let guard = DYNAMIC_SERVER_REGISTRIES.read().unwrap();
	if let Some(registry) = guard.as_ref() {
		if let Some((servers, _, enabled)) = registry.get(session_id) {
			return servers
				.iter()
				.filter(|(name, _)| *enabled.get(*name).unwrap_or(&false))
				.map(|(_, config)| config.clone())
				.collect();
		}
	}
	Vec::new()
}

/// Get all dynamic server functions for a session.
pub fn get_all_dynamic_server_functions_for_session(session_id: &SessionId) -> Vec<McpFunction> {
	let guard = DYNAMIC_SERVER_REGISTRIES.read().unwrap();
	if let Some(registry) = guard.as_ref() {
		if let Some((_, functions, enabled)) = registry.get(session_id) {
			return functions
				.iter()
				.filter(|(name, _)| *enabled.get(*name).unwrap_or(&false))
				.flat_map(|(_, entry)| entry.functions.iter().cloned())
				.collect();
		}
	}
	Vec::new()
}

/// Check if a server name is dynamically managed for a session.
pub fn has_dynamic_server(session_id: &SessionId, server_name: &str) -> bool {
	let guard = DYNAMIC_SERVER_REGISTRIES.read().unwrap();
	if let Some(registry) = guard.as_ref() {
		if let Some((servers, _, _)) = registry.get(session_id) {
			return servers.contains_key(server_name);
		}
	}
	false
}

/// Check if a tool belongs to any dynamic server for a session.
pub fn is_dynamic_server_tool(session_id: &SessionId, tool_name: &str) -> bool {
	let guard = DYNAMIC_SERVER_REGISTRIES.read().unwrap();
	if let Some(registry) = guard.as_ref() {
		if let Some((_, functions, _)) = registry.get(session_id) {
			return functions
				.values()
				.any(|entry| entry.functions.iter().any(|f| f.name == tool_name));
		}
	}
	false
}

/// Get the dynamic server name for a specific tool for a session.
pub fn get_dynamic_server_name_by_tool(session_id: &SessionId, tool_name: &str) -> Option<String> {
	let guard = DYNAMIC_SERVER_REGISTRIES.read().unwrap();
	if let Some(registry) = guard.as_ref() {
		if let Some((_, functions, _)) = registry.get(session_id) {
			for (server_name, funcs) in functions {
				if funcs.functions.iter().any(|f| f.name == tool_name) {
					return Some(server_name.clone());
				}
			}
		}
	}
	None
}

/// Get a specific dynamic server config and its enabled status for a session.
pub fn get_dynamic_server_for_session(session_id: &SessionId, server_name: &str) -> Option<(McpServerConfig, bool)> {
	let guard = DYNAMIC_SERVER_REGISTRIES.read().unwrap();
	if let Some(registry) = guard.as_ref() {
		if let Some((servers, _, enabled)) = registry.get(session_id) {
			if let Some(config) = servers.get(server_name) {
				let is_enabled = *enabled.get(server_name).unwrap_or(&false);
				return Some((config.clone(), is_enabled));
			}
		}
	}
	None
}

/// Clear all dynamic MCP servers for a session.
pub fn clear_dynamic_servers_for_session(session_id: &SessionId) {
	if let Ok(mut guard) = DYNAMIC_SERVER_REGISTRIES.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

// ---------------------------------------------------------------------------
// Session-keyed active skills
// ---------------------------------------------------------------------------

/// Registry for active skills per session.
/// Each entry is the skill name that has been injected into context via `skill(use)`.
struct ActiveSkill {
	name: String,
	tap_namespace: Option<String>,
	/// The body is in the session, but loading its servers has not finished.
	setup_pending: bool,
}

static ACTIVE_SKILLS: RwLock<Option<HashMap<SessionId, Vec<ActiveSkill>>>> = RwLock::new(None);

// Server-qualified skill reference -> verified manifest in the calling session.
struct ApprovedManifest {
	digest: String,
	handle: String,
}
type SkillApprovals = HashMap<SessionId, HashMap<String, ApprovedManifest>>;
static REMOTE_SKILL_MANIFESTS: RwLock<Option<SkillApprovals>> = RwLock::new(None);

pub(crate) fn record_remote_skill_manifest(
	session_id: &SessionId,
	skill: String,
	digest: String,
) -> anyhow::Result<String> {
	let mut store = REMOTE_SKILL_MANIFESTS.write().unwrap();
	let approvals = store
		.get_or_insert_with(HashMap::new)
		.entry(session_id.clone())
		.or_default();
	if let Some(approved) = approvals.get(&skill).filter(|a| a.digest == digest) {
		return Ok(approved.handle.clone());
	}
	let handle = crate::directories::next_handle("manifest", Some(session_id))?;
	approvals.insert(
		skill,
		ApprovedManifest {
			digest,
			handle: handle.clone(),
		},
	);
	Ok(handle)
}

pub(crate) fn has_remote_skill_manifest(
	session_id: &SessionId,
	skill: &str,
	manifest: &str,
	supplied: Option<&str>,
) -> bool {
	REMOTE_SKILL_MANIFESTS
		.read()
		.unwrap()
		.as_ref()
		.and_then(|sessions| sessions.get(session_id))
		.and_then(|skills| skills.get(skill))
		.is_some_and(|approved| {
			approved.digest == manifest && supplied.is_some_and(|id| id == approved.handle || id == manifest)
		})
}

fn clear_remote_skill_manifests(session_id: &SessionId) {
	if let Some(sessions) = REMOTE_SKILL_MANIFESTS.write().unwrap().as_mut() {
		sessions.remove(session_id);
	}
}

/// Register a skill as active for a session.
pub fn add_active_skill(session_id: &SessionId, skill_name: &str) {
	register_active_skill(session_id, skill_name, None);
}

pub(crate) fn register_active_skill(session_id: &SessionId, skill_name: &str, tap_namespace: Option<&str>) {
	let mut guard = ACTIVE_SKILLS.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	let skills = registry.entry(session_id.clone()).or_default();
	if !skills.iter().any(|skill| skill.name == skill_name) {
		crate::telemetry::record_count(crate::telemetry::Count::Skill);
		skills.push(ActiveSkill {
			name: skill_name.to_string(),
			tap_namespace: tap_namespace.map(str::to_string),
			setup_pending: false,
		});
	}
}

/// Record whether an active skill still has to load its servers. Setup can be
/// cancelled midway, and a skill left pending is finished on a later turn.
pub(crate) fn set_skill_setup_pending(session_id: &SessionId, skill_name: &str, pending: bool) {
	let mut guard = ACTIVE_SKILLS.write().unwrap();
	if let Some(skill) = guard
		.as_mut()
		.and_then(|sessions| sessions.get_mut(session_id))
		.and_then(|skills| skills.iter_mut().find(|skill| skill.name == skill_name))
	{
		skill.setup_pending = pending;
	}
}

/// Active skills whose server setup has not finished.
pub(crate) fn skills_pending_setup(session_id: &SessionId) -> Vec<String> {
	let guard = ACTIVE_SKILLS.read().unwrap();
	guard
		.as_ref()
		.and_then(|sessions| sessions.get(session_id))
		.into_iter()
		.flatten()
		.filter(|skill| skill.setup_pending)
		.map(|skill| skill.name.clone())
		.collect()
}

pub(crate) fn active_tap_skills(session_id: &SessionId) -> Vec<(String, String)> {
	let guard = ACTIVE_SKILLS.read().unwrap();
	guard
		.as_ref()
		.and_then(|sessions| sessions.get(session_id))
		.into_iter()
		.flatten()
		.filter_map(|skill| Some((skill.name.clone(), skill.tap_namespace.clone()?)))
		.collect()
}

/// Remove a skill from active state for a session.
pub fn remove_active_skill(session_id: &SessionId, skill_name: &str) {
	let mut guard = ACTIVE_SKILLS.write().unwrap();
	if let Some(registry) = guard.as_mut() {
		if let Some(skills) = registry.get_mut(session_id) {
			skills.retain(|s| s.name != skill_name);
		}
	}
}

/// Get all active skill names for a session.
pub fn get_active_skills(session_id: &SessionId) -> Vec<String> {
	let guard = ACTIVE_SKILLS.read().unwrap();
	if let Some(registry) = guard.as_ref() {
		if let Some(skills) = registry.get(session_id) {
			return skills.iter().map(|skill| skill.name.clone()).collect();
		}
	}
	Vec::new()
}

/// Check if a skill is currently active for a session.
pub fn has_active_skill(session_id: &SessionId, skill_name: &str) -> bool {
	let guard = ACTIVE_SKILLS.read().unwrap();
	if let Some(registry) = guard.as_ref() {
		if let Some(skills) = registry.get(session_id) {
			return skills.iter().any(|s| s.name == skill_name);
		}
	}
	false
}

/// Clear all active skills when a session ends.
pub fn clear_active_skills(session_id: &SessionId) {
	if let Ok(mut guard) = ACTIVE_SKILLS.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

// ---------------------------------------------------------------------------
// Session-keyed env skills (OCTOMIND_SKILLS — preserved across /done compression)
// ---------------------------------------------------------------------------

/// Registry for env-injected skills per session.
/// Tracks only skills loaded via OCTOMIND_SKILLS env var, not auto-activated ones.
static ENV_SKILLS: RwLock<Option<HashMap<SessionId, Vec<String>>>> = RwLock::new(None);

/// Register a skill as env-loaded for a session.
pub fn add_env_skill(session_id: &SessionId, skill_name: &str) {
	let mut guard = ENV_SKILLS.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	let skills = registry.entry(session_id.clone()).or_default();
	if !skills.contains(&skill_name.to_string()) {
		skills.push(skill_name.to_string());
	}
}

/// Get all env-loaded skill names for a session.
pub fn get_env_skills(session_id: &SessionId) -> Vec<String> {
	let guard = ENV_SKILLS.read().unwrap();
	if let Some(registry) = guard.as_ref() {
		if let Some(skills) = registry.get(session_id) {
			return skills.clone();
		}
	}
	Vec::new()
}

pub(crate) fn remove_env_skill(session_id: &SessionId, skill_name: &str) {
	if let Some(skills) = ENV_SKILLS
		.write()
		.unwrap()
		.as_mut()
		.and_then(|sessions| sessions.get_mut(session_id))
	{
		skills.retain(|name| name != skill_name);
	}
}

/// Clear all env skills when a session ends.
pub fn clear_env_skills(session_id: &SessionId) {
	if let Ok(mut guard) = ENV_SKILLS.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

// ---------------------------------------------------------------------------
// Session-keyed capability refcounts (skill → MCP server lifecycle)
// ---------------------------------------------------------------------------

/// skill_name → Vec<server_name> mapping per session.
type SkillServerMap = HashMap<SessionId, HashMap<String, Vec<String>>>;

/// Refcount per MCP server name: how many active skills loaded this server via capabilities.
/// When the count reaches 0 on skill forget, the server is disabled + removed.
static CAPABILITY_REFCOUNTS: RwLock<Option<HashMap<SessionId, HashMap<String, usize>>>> = RwLock::new(None);

/// Which MCP servers each skill loaded via capabilities.
/// Used by `execute_forget` to know which servers to decrement.
static SKILL_CAPABILITY_SERVERS: RwLock<Option<SkillServerMap>> = RwLock::new(None);

/// Increment the refcount for a capability-loaded server. Returns the new count.
pub fn increment_capability_refcount(session_id: &SessionId, server_name: &str) -> usize {
	let mut guard = CAPABILITY_REFCOUNTS.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	let counts = registry.entry(session_id.clone()).or_default();
	let count = counts.entry(server_name.to_string()).or_insert(0);
	*count += 1;
	*count
}

/// Decrement the refcount for a capability-loaded server. Returns the new count.
/// Returns 0 if the server was not tracked (safe to call unconditionally).
pub fn decrement_capability_refcount(session_id: &SessionId, server_name: &str) -> usize {
	let mut guard = CAPABILITY_REFCOUNTS.write().unwrap();
	if let Some(registry) = guard.as_mut() {
		if let Some(counts) = registry.get_mut(session_id) {
			if let Some(count) = counts.get_mut(server_name) {
				*count = count.saturating_sub(1);
				let result = *count;
				if result == 0 {
					counts.remove(server_name);
				}
				return result;
			}
		}
	}
	0
}

/// Record the skill's share of a published server for later offloading.
fn record_skill_capability_server(session_id: &SessionId, skill_name: &str, server: &str) {
	increment_capability_refcount(session_id, server);
	let mut guard = SKILL_CAPABILITY_SERVERS.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	registry
		.entry(session_id.clone())
		.or_default()
		.entry(skill_name.to_string())
		.or_default()
		.push(server.to_string());
}

#[cfg(test)]
pub fn set_skill_capability_servers(session_id: &SessionId, skill_name: &str, servers: Vec<String>) {
	if servers.is_empty() {
		return;
	}
	let mut guard = SKILL_CAPABILITY_SERVERS.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	let map = registry.entry(session_id.clone()).or_default();
	map.insert(skill_name.to_string(), servers);
}

/// Remove and return the servers a skill loaded via capabilities.
pub fn take_skill_capability_servers(session_id: &SessionId, skill_name: &str) -> Vec<String> {
	let mut guard = SKILL_CAPABILITY_SERVERS.write().unwrap();
	if let Some(registry) = guard.as_mut() {
		if let Some(map) = registry.get_mut(session_id) {
			return map.remove(skill_name).unwrap_or_default();
		}
	}
	Vec::new()
}

/// Clear capability refcounts when a session ends.
pub fn clear_capability_refcounts(session_id: &SessionId) {
	if let Ok(mut guard) = CAPABILITY_REFCOUNTS.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

/// Clear skill capability server mappings when a session ends.
pub fn clear_skill_capability_servers(session_id: &SessionId) {
	if let Ok(mut guard) = SKILL_CAPABILITY_SERVERS.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

// ---------------------------------------------------------------------------
// Session cleanup
// ---------------------------------------------------------------------------

/// Clean up all session-scoped state when a session ends.
/// Call this when a WebSocket connection closes or a session is destroyed.
pub fn cleanup_session(session_id: &SessionId) {
	crate::session::job_timeout::clear_for_session(session_id);
	crate::mcp::orchestration::schedule::execution::clear_for_session(session_id);
	crate::mcp::orchestration::monitor::clear_for_session(session_id);
	crate::mcp::elicitation::clear_session(session_id);
	crate::mcp::oauth::browser::clear_session(session_id);
	clear_notification_sender_for_session(session_id);
	clear_session_workdir(session_id);
	clear_session_role(session_id);
	clear_session_mode(session_id);
	clear_session_config(session_id);
	crate::mcp::tool_map::clear_session_tool_map(session_id);
	crate::mcp::server::clear_function_cache_for_session(session_id);
	clear_plan_storage(session_id);
	clear_task_start_index(session_id);
	clear_context_epoch(session_id);
	clear_schedule_storage(session_id);
	clear_hints_for_session(session_id);
	clear_shown_tool_help(session_id);
	clear_dynamic_servers_for_session(session_id);
	crate::mcp::runtime::capability::clear_session_capabilities(session_id);
	clear_active_skills(session_id);
	clear_remote_skill_manifests(session_id);
	crate::mcp::runtime::skill_auto::clear_pool_for_session(session_id);
	clear_env_skills(session_id);
	clear_capability_refcounts(session_id);
	clear_skill_capability_servers(session_id);
	crate::config::runtime_overlay::clear_session_skill_extras(session_id);
	crate::session::inbox::clear_inbox_for_session(session_id);
	crate::session::background_jobs::clear_for_session(session_id);
	crate::session::tap_runs::clear_for_session(session_id);
	crate::agent::manifest::clear(session_id);
	crate::session::delegation_context::clear_for_session(session_id);
	crate::session::guardrails::clear_for_session(session_id);
	crate::acp::handback::clear_handback_for_session(session_id);
	// A session that ended without `session.end` (a failed bind, a close with no
	// chat session at hand) still frees its plugin state.
	crate::plugins::end_session(session_id);
	clear_schedule_notify(session_id);
}

/// Initialize all session-scoped services. Call once per session inside `with_session_id`.
/// Centralizes the init sequence so entry points don't duplicate it.
pub fn init_session_services(role: &str, mode: SessionMode) {
	let session_id = expect_session_id();
	if get_session_workdir_anchor(&session_id).is_none() {
		set_session_workdir(&session_id, crate::mcp::get_thread_original_working_directory());
	}
	set_session_role(&session_id, role);
	set_session_mode(&session_id, mode);
	// A (re)initialized session starts a context the servers have not served.
	bump_context_epoch();
	crate::session::inbox::init_inbox_for_session();
	crate::session::job_timeout::init_for_session(&session_id);
	crate::mcp::orchestration::schedule::execution::init_for_session();
	crate::mcp::orchestration::monitor::init_for_session();
	crate::session::tap_runs::init_for_session();
	crate::agent::manifest::init(&session_id);
	crate::session::guardrails::init_for_session();
	// The session's domain is the namespace of its role; `init_pool` takes it from the tag.
	crate::mcp::runtime::skill_auto::init_pool(role);
}

#[cfg(test)]
#[path = "context_inline_tests.rs"]
mod inline_tests;

#[cfg(test)]
#[path = "context_tests.rs"]
mod registry_tests;
