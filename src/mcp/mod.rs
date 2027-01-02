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

// MCP Protocol Implementation

use crate::config::McpConnectionType;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{Arc, RwLock};

/// Progress events for MCP server initialization
#[derive(Debug, Clone)]
pub enum McpInitProgress {
	/// Starting initialization for these servers
	Starting { servers: Vec<String> },
	/// A server finished initializing
	Completed {
		server: String,
		success: bool,
		function_count: usize,
	},
}
// Modules
pub mod hint_accumulator;
pub mod tool_map;
pub mod tool_shape;
pub mod utils;
pub mod workdir;

pub use utils::{guess_tool_category, tool_results_to_messages, ToolResponseMessage};
pub use workdir::{
	get_thread_original_working_directory, get_thread_working_directory, set_session_working_directory,
	set_thread_working_directory,
};

// Cache for internal server function definitions (static during session)
lazy_static::lazy_static! {
	static ref INTERNAL_FUNCTION_CACHE: Arc<RwLock<std::collections::HashMap<String, Vec<McpFunction>>>> =
		Arc::new(RwLock::new(std::collections::HashMap::new()));
}

// OAuth 2.1 + PKCE authentication
pub mod oauth;

pub mod client;
pub mod code;
pub mod core;
pub mod elicitation;
pub mod health_monitor;
pub mod orchestration;
pub mod process;
pub mod runtime;
pub mod server;
pub mod shared_utils;
tokio::task_local! {
	/// The call reported to plugins, retained across nested tool execution.
	static PLUGIN_CALL_ID: Option<String>;
}

pub(crate) fn with_plugin_call_id<F: std::future::Future>(
	call_id: Option<String>,
	future: F,
) -> impl std::future::Future<Output = F::Output> {
	PLUGIN_CALL_ID.scope(call_id, future)
}

pub(crate) fn plugin_call_id() -> Option<String> {
	PLUGIN_CALL_ID.try_with(Clone::clone).ok().flatten()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolCall {
	pub tool_name: String,
	pub parameters: Value,
	#[serde(default)]
	pub tool_id: String,
}

impl McpToolCall {
	/// A successful text result answering this call.
	pub fn success(&self, content: impl Into<String>) -> McpToolResult {
		McpToolResult::success(self.tool_name.clone(), self.tool_id.clone(), content.into())
	}

	/// An error result answering this call.
	pub fn error(&self, message: impl Into<String>) -> McpToolResult {
		McpToolResult::error(self.tool_name.clone(), self.tool_id.clone(), message.into())
	}

	/// The string parameter `key`, trimmed; `None` when it is absent, blank or not a string.
	pub fn str_param(&self, key: &str) -> Option<&str> {
		self.parameters
			.get(key)
			.and_then(Value::as_str)
			.map(str::trim)
			.filter(|value| !value.is_empty())
	}
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolResult {
	pub tool_name: String,
	pub result: rmcp::model::CallToolResult,
	#[serde(default)]
	pub tool_id: String,
	/// For a `code` call: every tool call its script made, in call order.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub script_calls: Vec<ScriptCall>,
	/// Set for a call that outlives the round which started it: its first result
	/// while it runs, or the one that ends it. Unset for a call that finished
	/// inside its round.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub async_call: Option<AsyncCall>,
}

/// A tool call that keeps running after its round answered with a running
/// result. `key` is the job's own handle in the session's registry — what
/// `wait`, `monitor` and the late result refer to — while the results travel
/// to the model under the call's id.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AsyncCall {
	pub key: String,
	pub status: octolib::llm::ToolResultStatus,
}

/// One tool call a `code` script made. The model sees only what the script
/// printed; this is what the call itself was, for the parts of the session
/// that follow tool calls (compression, plugins, the terminal).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScriptCall {
	/// `<code call id>:<n>`, numbered in the order the script started its calls.
	pub id: String,
	pub server: String,
	/// The name the server knows the tool by.
	pub tool: String,
	pub arguments: Value,
	/// The tool's text output, or why the call did not run or failed.
	pub output: String,
	pub error: bool,
	/// A guardrail or plugin denied the call, so it never ran.
	#[serde(default, skip_serializing_if = "std::ops::Not::not")]
	pub denied: bool,
}

/// The name Anthropic's wait tool is offered and called under. No other tool
/// of the request may carry it: the API refuses both in one request.
pub const WAIT_TOOL_NAME: &str = "wait";

// MCP Protocol-compliant result creation helpers
impl McpToolResult {
	// Create a successful MCP result with text content
	pub fn success(tool_name: String, tool_id: String, content: String) -> Self {
		Self {
			tool_name,
			tool_id,
			result: rmcp::model::CallToolResult::success(vec![rmcp::model::ContentBlock::text(content)]),
			script_calls: Vec::new(),
			async_call: None,
		}
	}

	// Create a successful MCP result with rich content (includes metadata)
	pub fn success_with_metadata(
		tool_name: String,
		tool_id: String,
		content: String,
		metadata: serde_json::Value,
	) -> Self {
		Self {
			tool_name,
			tool_id,
			result: {
				let mut r = rmcp::model::CallToolResult::success(vec![rmcp::model::ContentBlock::text(content)]);
				r.structured_content = Some(metadata);
				r
			},
			script_calls: Vec::new(),
			async_call: None,
		}
	}

	// Create an error MCP result
	pub fn error(tool_name: String, tool_id: String, error_message: String) -> Self {
		Self {
			tool_name,
			tool_id,
			result: rmcp::model::CallToolResult::error(vec![rmcp::model::ContentBlock::text(error_message)]),
			script_calls: Vec::new(),
			async_call: None,
		}
	}

	// Check if this result represents an error based on MCP protocol
	pub fn is_error(&self) -> bool {
		self.result.is_error.unwrap_or(false)
	}

	// Extract plain text content from all text items in the result
	pub fn extract_content(&self) -> String {
		use rmcp::model::ContentBlock;
		let main_content = self
			.result
			.content
			.iter()
			.filter_map(|item| match item {
				ContentBlock::Text(t) => Some(t.text.as_str()),
				_ => None,
			})
			.collect::<Vec<_>>()
			.join("\n");

		// MCP: `content` is the result as the model reads it, and `structuredContent` the
		// same result for programs (a script reads it in code mode). Only a result that
		// carries no text leaves its structured form as the text.
		match &self.result.structured_content {
			Some(structured) if main_content.is_empty() && !structured.is_null() => {
				serde_json::to_string(&self.without_image_payloads(structured)).unwrap_or_default()
			}
			_ => main_content,
		}
	}

	/// Servers often mirror their content in structured_content, base64 images included.
	/// Images reach the model through `extract_images`, so their copies become a marker
	/// instead of tens of thousands of tokens of base64 text.
	fn without_image_payloads(&self, metadata: &serde_json::Value) -> serde_json::Value {
		let payloads: Vec<&str> = self
			.result
			.content
			.iter()
			.filter_map(|block| match block {
				rmcp::model::ContentBlock::Image(image) => Some(image.data.as_str()),
				_ => None,
			})
			.collect();
		if payloads.is_empty() {
			return metadata.clone();
		}
		replace_image_payloads(metadata, &payloads)
	}

	/// Extract MCP image blocks separately so text truncation cannot discard their payloads.
	pub fn extract_images(&self) -> Vec<crate::session::image::ImageAttachment> {
		use crate::session::image::{dimensions_from_bytes, ImageAttachment, ImageData, ImageProcessor, SourceType};
		use base64::{engine::general_purpose::STANDARD, Engine as _};
		self.result
			.content
			.iter()
			.filter_map(|block| match block {
				rmcp::model::ContentBlock::Image(image) => {
					// The sent size is what the token estimate prices. A header we
					// cannot read keeps the cap estimate.
					let original = STANDARD.decode(&image.data).ok();
					let shrunk = original.as_deref().and_then(ImageProcessor::shrink_tool_image);
					let data = shrunk
						.as_ref()
						.map_or_else(|| image.data.clone(), |bytes| STANDARD.encode(bytes));
					let sent = shrunk.or(original);
					Some(ImageAttachment {
						data: ImageData::Base64(data),
						media_type: image.mime_type.clone(),
						source_type: SourceType::Url,
						dimensions: sent.as_deref().and_then(dimensions_from_bytes),
						size_bytes: sent.as_deref().map(|bytes| bytes.len() as u64),
					})
				}
				_ => None,
			})
			.collect()
	}
}

const IMAGE_PAYLOAD_MARKER: &str = "[image data omitted: attached as an image]";

fn replace_image_payloads(value: &serde_json::Value, payloads: &[&str]) -> serde_json::Value {
	use serde_json::Value;
	match value {
		Value::String(s) if payloads.contains(&s.as_str()) => Value::String(IMAGE_PAYLOAD_MARKER.to_string()),
		Value::Array(items) => Value::Array(items.iter().map(|v| replace_image_payloads(v, payloads)).collect()),
		Value::Object(map) => Value::Object(
			map.iter()
				.map(|(k, v)| (k.clone(), replace_image_payloads(v, payloads)))
				.collect(),
		),
		other => other.clone(),
	}
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpFunction {
	pub name: String,
	pub description: String,
	pub parameters: Value,
	/// String parameter that carries the entire input on freeform-capable providers.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub freeform: Option<String>,
	/// MCP tool annotations. External servers send theirs; builtin, dynamic and
	/// local tools declare them in code. Only `readOnlyHint` drives behaviour
	/// (mutation classification, see `tool_shape::is_mutation_call`).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub annotations: Option<rmcp::model::ToolAnnotations>,
}

impl McpFunction {
	/// The tool's `readOnlyHint`; `None` when it declares none.
	pub fn read_only_hint(&self) -> Option<bool> {
		self.annotations
			.as_ref()
			.and_then(|annotations| annotations.read_only_hint)
	}
}

// Initialize all servers for a specific mode/role ONCE at startup
pub async fn initialize_servers_for_role(config: &crate::config::Config) -> Result<()> {
	initialize_servers_for_role_with_callback(config, None).await
}

// Initialize servers with optional progress callback for UI updates
pub async fn initialize_servers_for_role_with_callback(
	config: &crate::config::Config,
	progress_callback: Option<&(dyn Fn(McpInitProgress) + Send + Sync)>,
) -> Result<()> {
	// Kick off embedding model warmup in the background so the first
	// `capability discover` / auto-activation call doesn't block on a
	// model download. Idempotent — only the first call actually triggers init.
	crate::embeddings::warmup();

	// Pre-embed every installed capability's trigger phrases in the
	// background. Combined with warmup's disk-cache load, this means the
	// first auto-activation after the model is ready hits an all-cached
	// path (~30 ms for the user-input embed only) instead of paying the
	// ~300-500 ms trigger-batch cost on the user's hot path. Tap updates
	// invalidate per-text (content hash) so only changed triggers are
	// recomputed. Listing the capabilities reads every capability file of
	// every tap — seconds on a network-mounted data dir — so it runs off the
	// startup path: a delegated agent answers its client's handshake without
	// waiting for it.
	let overrides = config.capabilities.clone();
	tokio::task::spawn_blocking(move || {
		if let Ok(caps) = crate::agent::registry::list_all_capabilities(&overrides) {
			let trigger_texts: Vec<String> = caps.into_iter().flat_map(|c| c.triggers).collect();
			crate::embeddings::prewarm(trigger_texts);
		}
	});

	// The config passed here should be the merged config for the role
	// config.mcp.servers already contains only the role's enabled servers
	if config.mcp.servers.is_empty() {
		crate::log_debug!("No MCP servers enabled for this role");
		return Ok(());
	}

	crate::log_debug!("Initializing {} MCP servers for role", config.mcp.servers.len());

	// Collect external servers that need initialization (parallel-safe)
	let external_servers: Vec<_> = config
		.mcp
		.servers
		.iter()
		.filter(|server| {
			matches!(
				server.connection_type(),
				McpConnectionType::Http | McpConnectionType::Stdin
			)
		})
		.filter(|server| {
			// Skip servers whose {{ENV:KEY}} placeholders reference unset env
			// vars — connecting with a literal placeholder would fail in a
			// confusing way.
			let missing = client::missing_env_keys(server);
			if !missing.is_empty() {
				crate::log_error!(
					"Skipping server '{}' — missing env vars: {}",
					server.name(),
					missing.join(", ")
				);
				return false;
			}
			true
		})
		.filter(|server| !server::is_server_already_running_with_config(server))
		.collect();

	// Log internal servers (no initialization needed)
	for server in config
		.mcp
		.servers
		.iter()
		.filter(|s| !matches!(s.connection_type(), McpConnectionType::Http | McpConnectionType::Stdin))
	{
		crate::log_debug!(
			"Skipping initialization for internal server: {} ({:?})",
			server.name(),
			server.connection_type()
		);
	}

	// Notify progress callback that we're starting
	if let Some(callback) = &progress_callback {
		callback(McpInitProgress::Starting {
			servers: external_servers.iter().map(|s| s.name().to_string()).collect(),
		});
	}

	// Initialize all external servers in parallel
	let init_futures: Vec<_> = external_servers
		.into_iter()
		.map(|server| {
			let name = server.name().to_string();
			let callback = progress_callback;
			async move {
				crate::log_debug!("Initializing external server: {}", name);
				let result = server::get_server_functions(server).await;
				let (success, function_count) = match &result {
					Ok(functions) => (true, functions.len()),
					Err(_) => {
						crate::telemetry::record_count(crate::telemetry::Count::McpStartFailed);
						(false, 0)
					}
				};
				if let Some(cb) = callback {
					cb(McpInitProgress::Completed {
						server: name.clone(),
						success,
						function_count,
					});
				}
				(name, result)
			}
		})
		.collect();

	let results = futures::future::join_all(init_futures).await;

	// Log results
	for (server_name, result) in results {
		match result {
			Ok(functions) => {
				crate::log_debug!(
					"Successfully initialized server '{}' with {} functions",
					server_name,
					functions.len()
				);
				for func in &functions {
					crate::log_debug!("  - Available: {}", func.name);
				}
			}
			Err(e) => {
				crate::log_debug!(
					"Failed to initialize server '{}': {} (will retry on first use)",
					server_name,
					e
				);
			}
		}
	}

	// Start the health monitor for external servers
	let config_arc = std::sync::Arc::new(config.clone());
	if let Err(e) = health_monitor::start_health_monitor(config_arc).await {
		crate::log_debug!("Failed to start health monitor: {}", e);
		// Don't fail startup - health monitoring is optional
	}

	crate::log_debug!("MCP server initialization completed");
	Ok(())
}

/// Initialize MCP servers and tool map for a role (used at startup and role switching).
pub async fn initialize_mcp_for_role(role: &str, config: &crate::config::Config) -> Result<()> {
	initialize_mcp_for_role_with_callback(role, config, None).await
}

/// Initialize MCP servers with optional progress callback for UI updates
pub async fn initialize_mcp_for_role_with_callback(
	role: &str,
	config: &crate::config::Config,
	progress_callback: Option<&(dyn Fn(McpInitProgress) + Send + Sync)>,
) -> Result<()> {
	let config_for_role = config.get_merged_config_for_role(role);
	// Set session context (role + project) so MCP servers receive it during initialization.
	// An agent hosted by this process has its own recorded for its scope; the
	// process-wide one stays its host's.
	if !crate::acp::hosted::is_hosted() {
		process::init_session_context(role);
	}

	// Step 1: Initialize MCP servers first
	if let Err(e) = initialize_servers_for_role_with_callback(&config_for_role, progress_callback).await {
		crate::log_debug!("Warning: Failed to initialize MCP servers: {}", e);
		// Continue anyway - servers can be started on-demand if needed
	}

	// Step 2: Initialize tool map after servers are ready
	if let Err(e) = tool_map::initialize_tool_map(&config_for_role).await {
		crate::log_debug!("Warning: Failed to initialize tool map: {}", e);
		// Continue anyway - will fall back to building tool map on each use
	}

	if let Some(grants) = &config_for_role.authored_grants {
		let available = get_available_functions(&config_for_role).await;
		for (tool, owner) in grants {
			anyhow::ensure!(
				available.iter().any(|f| &f.name == tool)
					&& tool_map::get_tool_server_name(tool).as_ref() == Some(owner),
				"Authored role '{role}' requires unavailable tool '{owner}:{tool}'"
			);
		}
	}
	// Step 3: Refuse a tool surface the provider would reject
	ensure_unique_tool_names(&config_for_role).await
}

/// Role servers and project-local `.agents/tools/` scripts share one tool
/// namespace. A name advertised twice makes providers reject every request
/// (Anthropic: "tools: Tool names must be unique"), and routing could only
/// ever reach one of the two, so the clash fails at bootstrap with both
/// sources named instead of on the first turn.
async fn ensure_unique_tool_names(config: &crate::config::Config) -> Result<()> {
	let mut sources: Vec<(String, String)> = Vec::new();
	for server in &config.mcp.servers {
		for function in server_functions_for(server, config).await {
			sources.push((function.name, format!("server '{}'", server.name())));
		}
	}
	let workdir = get_thread_working_directory();
	for tool in core::local_tool::discover(&workdir) {
		sources.push((tool.name, format!("local tool {}", tool.path.display())));
	}

	let mut owners: std::collections::HashMap<String, String> = std::collections::HashMap::new();
	let mut clashes = Vec::new();
	for (name, source) in sources {
		match owners.get(&name) {
			Some(first) => clashes.push(format!("'{}' is provided by both {} and {}", name, first, source)),
			None => {
				owners.insert(name, source);
			}
		}
	}
	if clashes.is_empty() {
		return Ok(());
	}
	anyhow::bail!(
		"Duplicate tool names — rename or remove one source of each:\n  {}",
		clashes.join("\n  ")
	)
}

/// Tool a server must expose for the session to run commands through it. Sent
/// to servers as `experimental.session.shell` so they can refuse features
/// (e.g. an edit tool's `check` command) that would otherwise run a shell
/// command the role was never granted.
const SHELL_TOOL: &str = "shell";

/// Tool patterns the session may call on `server`; empty = every tool. Single
/// source for the exposed tool list and the `shell` grant, so they cannot
/// disagree.
fn allowed_tools_for(server: &crate::config::McpServerConfig) -> Vec<String> {
	// When the static filter is restrictive, also include tools unlocked at
	// runtime by capability activation (e.g. `capability enable shell`) —
	// builtin servers included, or a grant on `orchestration` never surfaces.
	let mut allowed = server.tools().to_vec();
	if !allowed.is_empty() {
		for extra in crate::config::runtime_overlay::extras_for_server(server.name()) {
			if !allowed.contains(&extra) {
				allowed.push(extra);
			}
		}
	}
	allowed
}

/// Whether the model can see and call the built-in runtime skill tool in this session.
pub(crate) fn skill_granted(config: &crate::config::Config) -> bool {
	use crate::session::context;
	const SKILL: &str = "skill";
	const RUNTIME: &str = "runtime";
	if context::current_session_mode().readonly
		|| context::current_session_id().is_some_and(|sid| {
			context::get_dynamic_server_for_session(&sid, RUNTIME).is_some_and(|(_, enabled)| !enabled)
		}) || config
		.authored_grants
		.as_ref()
		.is_some_and(|grants| grants.get(SKILL).is_none_or(|owner| owner != RUNTIME))
	{
		return false;
	}
	config.mcp.servers.iter().any(|server| {
		server.connection_type() == McpConnectionType::Builtin
			&& server.name() == RUNTIME
			&& is_tool_allowed_by_patterns(SKILL, &allowed_tools_for(server))
			&& tool_map::get_server_for_tool(SKILL).as_ref() == Some(server)
	})
}

/// Whether the session may call the built-in `monitor` tool under its resolved configuration.
pub(crate) fn monitor_granted(config: &crate::config::Config) -> bool {
	use crate::session::context;
	if context::current_session_mode().readonly
		|| context::current_session_id().is_some_and(|sid| {
			context::get_dynamic_server_for_session(&sid, "orchestration").is_some_and(|(_, enabled)| !enabled)
		}) {
		return false;
	}
	let Some(server) = config
		.mcp
		.servers
		.iter()
		.find(|server| server.connection_type() == McpConnectionType::Builtin && server.name() == "orchestration")
	else {
		return false;
	};
	const MONITOR: &str = "monitor";
	is_tool_allowed_by_patterns(MONITOR, &allowed_tools_for(server))
		&& config
			.authored_grants
			.as_ref()
			.is_none_or(|grants| grants.get(MONITOR).is_some_and(|owner| owner == server.name()))
}

/// Whether the calling session may call `shell` on `server` right now.
pub fn shell_granted(server: &crate::config::McpServerConfig) -> bool {
	// An enabled dynamic server exposes exactly its stored (already filtered)
	// tools; its capability filter is not kept on the server config.
	if let Some(exposed) = runtime::dynamic::get_functions(server.name()) {
		return exposed.iter().any(|function| function.name == SHELL_TOOL);
	}
	is_tool_allowed_by_patterns(SHELL_TOOL, &allowed_tools_for(server))
}

// Collect filtered functions for a single server. Returns an empty Vec for unknown/unavailable servers.
async fn server_functions_for(
	server: &crate::config::McpServerConfig,
	config: &crate::config::Config,
) -> Vec<McpFunction> {
	let allowed = allowed_tools_for(server);
	match server.connection_type() {
		McpConnectionType::Builtin => match server.name() {
			// Uncached: the core list depends on config — the
			// process-wide INTERNAL_FUNCTION_CACHE keys only on server+filter
			// and would serve a stale list across differing configs.
			"core" => {
				let fns = core::get_all_functions(config);
				filter_tools_by_patterns(fns, &allowed)
			}
			"runtime" => get_filtered_server_functions("runtime", &allowed, runtime::get_all_functions),
			"orchestration" => {
				get_filtered_server_functions("orchestration", &allowed, orchestration::get_all_functions)
			}
			other => {
				crate::log_debug!("Unknown builtin server: {}", other);
				Vec::new()
			}
		},
		McpConnectionType::Http | McpConnectionType::Stdin => match server::get_server_functions_cached(server).await {
			Ok(fns) => filter_tools_by_patterns(fns, &allowed),
			Err(e) => {
				crate::log_error!(
						"Failed to get cached functions from external server '{}': {} (will be available when server starts)",
						server.name(),
						e
					);
				Vec::new()
			}
		},
	}
}

// Gather available functions from enabled servers WITHOUT spawning servers
// This is used for system prompt generation and should be fast
pub async fn get_available_functions(config: &crate::config::Config) -> Vec<McpFunction> {
	sourced_functions(config)
		.await
		.into_iter()
		.map(|(_, function)| function)
		.collect()
}

/// The tool definitions sent to the model. Tools of external servers that go
/// through the `code` tool are left out; `code` lists them by signature
/// instead (see `code::split`).
pub async fn get_model_functions(config: &crate::config::Config) -> Vec<McpFunction> {
	let (definitions, scripted) = code::split(config, sourced_functions(config).await);
	if !scripted.is_empty() {
		// The model is about to be offered scripts: load the type checker
		// while it thinks, so its first script does not wait for it.
		code::check::warm();
	}
	if definitions
		.iter()
		.any(|function| function.name == code::SEARCH_TOOL_NAME)
	{
		// Nor its first search for every tool to be embedded.
		code::prewarm_search(&scripted);
	}
	definitions
}

pub(crate) fn has_session_tools(config: &crate::config::Config) -> bool {
	!config.mcp.servers.is_empty() || crate::session::delegation_context::current_grant().is_some()
}

/// Every tool the session can call, each with the external (stdio/http)
/// server it comes from; `None` for builtin and project-local tools.
pub(crate) async fn sourced_functions(config: &crate::config::Config) -> Vec<(Option<String>, McpFunction)> {
	let context = crate::session::delegation_context::current_grant().is_some();
	if config.mcp.servers.is_empty() && !context {
		crate::log_debug!("MCP has no servers configured, no functions available");
		return Vec::new();
	}

	let mut functions = Vec::new();
	if context && config.authored_grants.is_none() {
		let definition = core::context::definition();
		register_tool_hints("core", std::slice::from_ref(&definition));
		functions.push((None, definition));
	}
	let session_id = crate::session::context::current_session_id();
	for server in &config.mcp.servers {
		// Skip config servers that are disabled in the dynamic registry
		if let Some(ref sid) = session_id {
			if let Some((_, enabled)) = crate::session::context::get_dynamic_server_for_session(sid, server.name()) {
				if !enabled {
					continue;
				}
			}
		}
		let source = match server.connection_type() {
			McpConnectionType::Builtin => None,
			McpConnectionType::Http | McpConnectionType::Stdin => Some(server.name().to_string()),
		};
		let mut found = server_functions_for(server, config).await;
		if let Some(grants) = &config.authored_grants {
			found.retain(|f| grants.get(&f.name).is_some_and(|owner| owner == server.name()));
		}
		register_tool_hints(server.name(), &found);
		if source.is_some() {
			tool_map::route_late_tools(server, &found);
		}
		functions.extend(found.into_iter().map(|function| (source.clone(), function)));
	}

	// Include functions from dynamically added servers.
	// Dynamic-side capability activation is responsible for not re-registering
	// servers that are already in the role's static config (see
	// `handle_enable` / `activate_capability_inline` in `runtime::capability`),
	// so this extend doesn't double-count tools.
	if config.authored_grants.is_none() {
		for function in crate::mcp::runtime::dynamic::get_all_functions() {
			let server = crate::mcp::runtime::dynamic::get_dynamic_server_name_by_tool(&function.name);
			if let Some(server) = &server {
				register_tool_hints(server, std::slice::from_ref(&function));
			}
			functions.push((server, function));
		}

		// Project-local tools (`<workdir>/.agents/tools/<name>`) — always-on,
		// role-agnostic. Same shape as OCTOMIND_SKILLS but driven by disk presence.
		let local = crate::mcp::core::local_tool::get_all_functions();
		register_tool_hints(core::local_tool::SERVER_NAME, &local);
		functions.extend(local.into_iter().map(|function| (None, function)));
	}

	if crate::session::context::current_session_mode().readonly {
		retain_read_only(&mut functions);
	}

	// Code mode is how this session reaches external tools, so `code` comes
	// with them whatever the role grants. Added after the read-only filter: in
	// a read-only session its catalog then lists read-only tools only, and
	// every call a script makes passes `read_only_refusal` like a direct call.
	if config.mcp.code_mode && functions.iter().any(|(server, _)| server.is_some()) {
		functions.insert(0, (None, code::get_code_function()));
	}
	functions
}

/// Plugins and call classification look up hints by tool name.
/// Read-only sessions need the read-only hint from the server that runs the tool.
pub(crate) fn register_tool_hints(server: &str, functions: &[McpFunction]) {
	for function in functions {
		let hint = function.read_only_hint();
		tool_shape::register_tool_read_only_hint(&function.name, hint);
		tool_shape::register_server_tool_read_only_hint(server, &function.name, hint);
		let open_world = function
			.annotations
			.as_ref()
			.and_then(|annotations| annotations.open_world_hint);
		tool_shape::register_tool_open_world_hint(&function.name, open_world);
	}
}

/// Keep the tools a read-only session may use: those whose `readOnlyHint` is
/// true. No annotation means the tool may change state.
fn retain_read_only(functions: &mut Vec<(Option<String>, McpFunction)>) {
	functions.retain(|(_, function)| function.read_only_hint() == Some(true));
}

/// The tool error for a call a read-only session must not run, or `None` when
/// the call may go on. The decision uses the hint of the server that will run
/// the call. The builtin `code` tool passes: it is offered only with read-only
/// tools in its catalog, and each call a script makes comes through here again.
fn read_only_refusal(call: &McpToolCall) -> Option<McpToolResult> {
	if !crate::session::context::current_session_mode().readonly {
		return None;
	}
	// An unknown tool fails as unknown further on.
	let server = tool_map::get_server_for_tool(&call.tool_name)?;
	let builtin_code = call.tool_name == code::TOOL_NAME && server.connection_type() == McpConnectionType::Builtin;
	if builtin_code || tool_shape::server_tool_is_read_only(server.name(), &call.tool_name) {
		return None;
	}
	crate::log_debug!("read-only session refused tool '{}'", call.tool_name);
	Some(call.error(format!(
		"This session is read-only: tool '{}' is not available because it is not marked read-only.",
		call.tool_name
	)))
}

// Helper function to filter tools based on patterns
fn filter_tools_by_patterns(tools: Vec<McpFunction>, allowed_tools: &[String]) -> Vec<McpFunction> {
	if allowed_tools.is_empty() {
		tools
	} else {
		tools
			.into_iter()
			.filter(|func| is_tool_allowed_by_patterns(&func.name, allowed_tools))
			.collect()
	}
}

// Helper function to check if a tool matches allowed patterns
pub fn is_tool_allowed_by_patterns(tool_name: &str, allowed_tools: &[String]) -> bool {
	if allowed_tools.is_empty() {
		return true;
	}

	for pattern in allowed_tools {
		// Handle wildcard patterns
		if pattern.ends_with('*') {
			let prefix = &pattern[..pattern.len() - 1];
			if tool_name.starts_with(prefix) {
				return true;
			}
		} else {
			// Exact match
			if tool_name == pattern {
				return true;
			}
		}
	}

	false
}

// Get functions from server with optional filtering and caching
pub fn get_filtered_server_functions<F>(
	server_type: &str,
	allowed_tools: &[String],
	get_functions: F,
) -> Vec<McpFunction>
where
	F: FnOnce() -> Vec<McpFunction>,
{
	let cache_key = if allowed_tools.is_empty() {
		format!("{}_all", server_type)
	} else {
		format!("{}_{}", server_type, allowed_tools.join(","))
	};

	// Try to get from cache first
	{
		let cache = INTERNAL_FUNCTION_CACHE.read().unwrap();
		if let Some(cached_functions) = cache.get(&cache_key) {
			return cached_functions.clone();
		}
	}

	// Not in cache - compute and cache
	crate::log_debug!("Computing and caching {} functions", server_type);
	let all_functions = get_functions();
	let filtered_functions = if allowed_tools.is_empty() {
		all_functions
	} else {
		all_functions
			.into_iter()
			.filter(|func| is_tool_allowed_by_patterns(&func.name, allowed_tools))
			.collect()
	};

	// Cache the result
	{
		let mut cache = INTERNAL_FUNCTION_CACHE.write().unwrap();
		cache.insert(cache_key, filtered_functions.clone());
	}

	filtered_functions
}

// Clear function cache (useful for testing or when tools configuration changes)
pub fn clear_function_cache() {
	let mut cache = INTERNAL_FUNCTION_CACHE.write().unwrap();
	let count = cache.len();
	cache.clear();
	if count > 0 {
		crate::log_debug!("Cleared internal function cache for {} entries", count);
	}
}

// Execute a tool call
pub async fn execute_tool_call(
	call: &McpToolCall,
	config: &crate::config::Config,
	cancellation_token: Option<tokio::sync::watch::Receiver<bool>>,
) -> Result<(McpToolResult, u64)> {
	// Only execute if MCP has any servers configured
	if config.authored_grants.is_none() && config.mcp.servers.is_empty() && call.tool_name != core::context::TOOL_NAME {
		return Err(anyhow::anyhow!("MCP has no servers configured"));
	}

	// Check for cancellation before starting
	if let Some(ref token) = cancellation_token {
		if *token.borrow() {
			return Err(anyhow::anyhow!("Tool execution cancelled"));
		}
	}

	// Track tool execution time
	let tool_start = std::time::Instant::now();

	let result = try_execute_tool_call(call, config, cancellation_token).await;

	// Calculate tool execution time
	let tool_duration = tool_start.elapsed();
	let tool_time_ms = tool_duration.as_millis() as u64;

	// Only direct mode evicts capabilities based on tool use.
	if !config.mcp.code_mode && result.is_ok() {
		if let Some(server_name) = crate::mcp::runtime::dynamic::get_dynamic_server_name_by_tool(&call.tool_name) {
			crate::mcp::runtime::capability::touch_capability_for_server(&server_name);
		}
	}

	match result {
		Ok(tool_result) => {
			// Skip individual large response handling when called from parallel execution
			// Large response handling is now done in batch after all tools complete
			Ok((tool_result, tool_time_ms))
		}
		Err(e) => Err(e),
	}
}

// Build a simple tool-to-server lookup map for instant routing
pub async fn build_tool_server_map(
	config: &crate::config::Config,
) -> std::collections::HashMap<String, crate::config::McpServerConfig> {
	let mut tool_map = std::collections::HashMap::new();

	for server in &config.mcp.servers {
		let server_functions = server_functions_for(server, config).await;
		for function in server_functions {
			// CONFIGURATION ORDER PRIORITY: First server wins for each tool
			tool_map.entry(function.name).or_insert_with(|| server.clone());
		}
	}

	crate::log_debug!("Built tool-to-server map with {} tools", tool_map.len());
	tool_map
}

// Internal function to actually execute the tool call with cancellation support
async fn try_execute_tool_call(
	call: &McpToolCall,
	config: &crate::config::Config,
	cancellation_token: Option<tokio::sync::watch::Receiver<bool>>,
) -> Result<McpToolResult> {
	// Only execute if MCP has any servers configured
	if config.authored_grants.is_none() && config.mcp.servers.is_empty() && call.tool_name != core::context::TOOL_NAME {
		return Err(anyhow::anyhow!("MCP has no servers configured"));
	}

	if let Some(refusal) = read_only_refusal(call) {
		return Ok(refusal);
	}

	// Create the actual tool execution future (without cancellation handling)
	let tool_execution_future = execute_tool_without_cancellation(call, config, cancellation_token.clone());

	// Apply centralized cancellation wrapper
	if let Some(mut token) = cancellation_token {
		// Check for cancellation before proceeding
		if *token.borrow() {
			return Err(anyhow::anyhow!("Tool execution cancelled"));
		}

		// Race between tool execution and cancellation
		tokio::select! {
			biased;

			_ = crate::session::cancellation::cancelled(&mut token) => {
				Err(anyhow::anyhow!("Tool execution cancelled during execution"))
			}
			result = tool_execution_future => {
				result
			}
		}
	} else {
		// No cancellation token - execute directly
		tool_execution_future.await
	}
}

// Dispatch a tool call to the correct builtin server handler.
// Returns Ok(McpToolResult) on success or a soft error, Err on hard routing failure.
async fn route_builtin_tool(
	call: &McpToolCall,
	server_name: &str,
	config: &crate::config::Config,
	cancellation_token: Option<tokio::sync::watch::Receiver<bool>>,
) -> Result<McpToolResult> {
	match server_name {
		"core" => {
			let result = match call.tool_name.as_str() {
				// Runs other tools, so it carries the turn's cancellation into them.
				code::TOOL_NAME => return Ok(code::execute(call, config, cancellation_token).await),
				code::SEARCH_TOOL_NAME => return Ok(code::execute_search(call, config).await),
				core::context::TOOL_NAME => return Ok(core::context::execute(call).await),
				"recall" => core::recall::execute_recall(call)
					.await
					.map_err(|e| format!("Recall failed: {}", e)),
				other => return Err(anyhow::anyhow!("Tool '{}' not implemented in core server", other)),
			};
			match result {
				Ok(mut r) => {
					r.tool_id = call.tool_id.clone();
					Ok(r)
				}
				Err(msg) => Ok(call.error(msg)),
			}
		}
		"orchestration" => {
			let result = match call.tool_name.as_str() {
				"tap" => orchestration::execute_tap_command(call, config)
					.await
					.map_err(|e| format!("Tap tool failed: {}", e)),
				"schedule" => orchestration::execute_schedule_tool(call)
					.await
					.map_err(|e| format!("Schedule tool failed: {}", e)),
				"monitor" => orchestration::execute_monitor_tool(call)
					.await
					.map_err(|e| format!("Monitor tool failed: {}", e)),
				other => {
					return Err(anyhow::anyhow!(
						"Tool '{}' not implemented in orchestration server",
						other
					))
				}
			};
			match result {
				Ok(mut r) => {
					r.tool_id = call.tool_id.clone();
					Ok(r)
				}
				Err(msg) => Ok(call.error(msg)),
			}
		}
		"runtime" => {
			let result = runtime::execute_runtime_tool(call, config)
				.await
				.map_err(|e| format!("Runtime tool failed: {}", e));
			match result {
				Ok(mut r) => {
					r.tool_id = call.tool_id.clone();
					Ok(r)
				}
				Err(msg) => Ok(call.error(msg)),
			}
		}
		"local" => {
			let result = match core::local_tool::execute(call).await {
				Ok(mut r) => {
					r.tool_id = call.tool_id.clone();
					r
				}
				Err(e) => call.error(format!("local tool '{}' failed: {}", call.tool_name, e)),
			};
			Ok(result)
		}
		other => Err(anyhow::anyhow!("Unknown builtin server: {}", other)),
	}
}

// Execute tool without any cancellation handling - pure tool logic
async fn execute_tool_without_cancellation(
	call: &McpToolCall,
	config: &crate::config::Config,
	cancellation_token: Option<tokio::sync::watch::Receiver<bool>>,
) -> Result<McpToolResult> {
	let destination = tool_map::get_server_for_tool(&call.tool_name);
	if let Some(grants) = &config.authored_grants {
		let allowed = destination.as_ref().is_some_and(|s| {
			(grants.get(&call.tool_name).is_some_and(|owner| owner == s.name())
				&& config.mcp.servers.iter().any(|configured| configured == s))
				|| (config.mcp.code_mode
					&& s.name() == "core"
					&& [code::TOOL_NAME, code::SEARCH_TOOL_NAME].contains(&call.tool_name.as_str())
					&& config.mcp.servers.iter().any(|configured| {
						configured.connection_type() != McpConnectionType::Builtin
							&& grants.values().any(|owner| owner == configured.name())
					}))
		});
		if !allowed {
			return Ok(call.error("Tool not granted to this authored role"));
		}
	}
	if let Some(target_server) = destination {
		// Session-ownership check: the global tool map may contain tools registered
		// by other sessions. In a session context, verify dynamic tools belong to us.
		if crate::session::context::current_session_id().is_some() {
			// Dynamic server tools: allow if from a config-defined server or owned by this session.
			// Project-local tools live under the synthetic "local" server and are workdir-scoped,
			// so they bypass this check (no session-ownership concept applies). So does the
			// `code` and `search_tools` tools in code mode: code mode attaches them, not the
			// session's servers.
			let attached_by_code_mode =
				config.mcp.code_mode && [code::TOOL_NAME, code::SEARCH_TOOL_NAME].contains(&call.tool_name.as_str());
			let attached_context = call.tool_name == core::context::TOOL_NAME
				&& target_server.name() == "core"
				&& crate::session::delegation_context::current_grant().is_some();
			if !runtime::dynamic::is_dynamic_by_tool(&call.tool_name)
				&& target_server.name() != core::local_tool::SERVER_NAME
				&& !attached_by_code_mode
				&& !attached_context
			{
				let is_config_server = config.mcp.servers.iter().any(|s| s.name() == target_server.name());
				if !is_config_server {
					return Ok(call.error(format!(
						"Tool '{}' not found (belongs to another session)",
						call.tool_name
					)));
				}
			}
		}

		crate::log_debug!(
			"Tool dispatch: name={}, server={}, transport={:?}, params={}",
			call.tool_name,
			target_server.name(),
			target_server.connection_type(),
			serde_json::to_string(&call.parameters)
				.map(|value| {
					if crate::session::estimate_tokens(&value) > 200 {
						format!("{}… [truncated]", crate::session::truncate_to_tokens(&value, 200))
					} else {
						value
					}
				})
				.unwrap_or_else(|error| format!("<unavailable: {error}>"))
		);

		return match target_server.connection_type() {
			McpConnectionType::Builtin => {
				route_builtin_tool(call, target_server.name(), config, cancellation_token).await
			}
			McpConnectionType::Http | McpConnectionType::Stdin => {
				let mut result = server::execute_tool_call(call, &target_server, cancellation_token).await?;
				result.tool_id = call.tool_id.clone();
				Ok(result)
			}
		};
	}

	// Tool was not found in any server
	let available_tools = tool_map::get_all_tool_names();
	Err(anyhow::anyhow!(
		"Tool '{}' not found in any configured MCP server. Available tools: {}",
		call.tool_name,
		if available_tools.is_empty() {
			"none (tool map not initialized)".to_string()
		} else {
			available_tools.join(", ")
		}
	))
}

// Execute multiple tool calls
pub async fn execute_tool_calls(
	calls: &[McpToolCall],
	config: &crate::config::Config,
) -> Vec<Result<(McpToolResult, u64)>> {
	let mut results = Vec::new();

	for call in calls {
		// Execute the tool call
		let result = execute_tool_call(call, config, None).await;
		results.push(result);
	}

	results
}

#[cfg(test)]
#[path = "mod_inline_tests.rs"]
mod inline_tests;

#[cfg(test)]
#[path = "mod_tests.rs"]
mod mod_tests;
