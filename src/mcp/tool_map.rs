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

//! Tool Map Management - Application-level singleton for tool-to-server mapping
//!
//! This module provides a thread-safe, static tool map that is initialized once
//! at application startup and reused throughout the application lifetime.
//!
//! The tool map is built after MCP servers have been initialized and their
//! functions have been discovered. This eliminates the need to rebuild the
//! tool map on every tool execution or display operation.

use crate::config::{Config, McpServerConfig};
use crate::mcp::McpConnectionType;
use anyhow::Result;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock, RwLock};

/// Global tool map singleton - initialized once at startup
static TOOL_MAP: OnceLock<Arc<RwLock<ToolMapState>>> = OnceLock::new();

type SharedToolMap = Arc<RwLock<ToolMapState>>;

/// Tool maps owned by single sessions, keyed by session id. A session that
/// rebuilds for a different role after the process map exists (`/role` in a
/// multi-session server) gets its own map: replacing the process map would strip
/// the tools every other session on the process routes through.
static SESSION_TOOL_MAPS: OnceLock<RwLock<HashMap<String, SharedToolMap>>> = OnceLock::new();

fn session_tool_maps() -> &'static RwLock<HashMap<String, SharedToolMap>> {
	SESSION_TOOL_MAPS.get_or_init(Default::default)
}

/// The map the current task routes through: its session's own map when it has
/// one, otherwise the process map.
fn active_tool_map() -> Option<SharedToolMap> {
	if let Some(session_id) = crate::session::context::current_session_id() {
		if let Some(state) = session_tool_maps().read().unwrap().get(&session_id) {
			return Some(Arc::clone(state));
		}
	}
	TOOL_MAP.get().cloned()
}

/// The map an initialization writes: the process map on first build and outside
/// sessions, the session's own map once it diverges from the process config, and
/// always for a session of an agent hosted in this process.
fn target_tool_map(process_map: &SharedToolMap, config_hash: u64) -> SharedToolMap {
	let Some(session_id) = crate::session::context::current_session_id() else {
		return Arc::clone(process_map);
	};
	if let Some(own) = session_tool_maps().read().unwrap().get(&session_id) {
		return Arc::clone(own);
	}
	// A hosted agent's session never shares the process map, whatever its config:
	// tools it registers later would stay in its host's map after it ends.
	if !crate::acp::hosted::is_hosted() && crate::mcp::oauth::browser::current().is_none() {
		let process = process_map.read().unwrap();
		if !process.initialized || process.config_hash == config_hash {
			return Arc::clone(process_map);
		}
	}
	Arc::clone(session_tool_maps().write().unwrap().entry(session_id).or_default())
}

/// Drop the tool map a session owns, if any, when the session ends.
pub fn clear_session_tool_map(session_id: &str) {
	session_tool_maps().write().unwrap().remove(session_id);
}

/// Whether `session_id` routes through a map of its own.
#[cfg(test)]
pub(crate) fn session_owns_tool_map(session_id: &str) -> bool {
	session_tool_maps().read().unwrap().contains_key(session_id)
}

/// Give `session_id` an empty map of its own before it initializes, so a
/// test's registrations and lookups under that session never touch the
/// process map every other test in the binary shares and rewrites.
#[cfg(test)]
pub(crate) fn isolate_session_tool_map(session_id: &str) {
	session_tool_maps()
		.write()
		.unwrap()
		.insert(session_id.to_string(), Arc::default());
}

type ToolRoutes = HashMap<String, McpServerConfig>;

#[derive(Debug, Clone, Default)]
struct ToolMapState {
	tool_to_server: ToolRoutes,
	/// Routes to restore when a dynamic grant that shadowed them is withdrawn.
	static_routes: ToolRoutes,
	/// Global grant owners in ascending precedence, so withdrawal restores the last remaining owner.
	global_dynamic_routes: HashMap<String, Vec<McpServerConfig>>,
	role_servers: Vec<McpServerConfig>,
	/// Whether the tool map has been successfully initialized
	initialized: bool,
	/// Configuration hash used to detect if reinitialization is needed
	config_hash: u64,
}

/// Initialize the global tool map after MCP servers have been started
///
/// This function should be called AFTER `initialize_servers_for_role()` has completed
/// successfully. It builds the tool-to-server mapping by discovering functions from
/// all enabled servers.
///
/// # Arguments
/// * `config` - The merged configuration for the current role
///
/// # Returns
/// * `Ok(())` if initialization succeeded
/// * `Err(...)` if initialization failed (tool map remains uninitialized)
///
/// # Thread Safety
/// This function can be called multiple times safely. Subsequent calls will
/// only reinitialize if the configuration has changed.
pub async fn initialize_tool_map(config: &Config) -> Result<()> {
	let config_hash = calculate_config_hash(config);

	// Get or create the tool map state
	let process_map = TOOL_MAP.get_or_init(|| Arc::new(RwLock::new(ToolMapState::default())));
	let tool_map_state = target_tool_map(process_map, config_hash);

	// Check if we need to (re)initialize
	{
		let state = tool_map_state.read().unwrap();
		if state.initialized && state.config_hash == config_hash {
			crate::log_debug!("Tool map already initialized with current config");
			return Ok(());
		}
	}

	crate::log_debug!("Building tool-to-server map...");

	// Build the tool map
	let mut state = build_tool_server_map_impl(config).await?;
	state.role_servers.clone_from(&config.mcp.servers);
	state.initialized = true;
	state.config_hash = config_hash;

	crate::log_debug!("Tool map initialized with {} tools", state.tool_to_server.len());
	*tool_map_state.write().unwrap() = state;

	Ok(())
}

/// Get the server configuration for a specific tool
///
/// # Arguments
/// * `tool_name` - The name of the tool to look up
///
/// # Returns
/// * `Some(server_config)` if the tool is found
/// * `None` if the tool is not found or tool map is not initialized
///
/// # Fallback Behavior
/// If the tool map is not initialized, this function returns `None` and the
/// caller should fall back to the original `build_tool_server_map()` logic.
pub fn get_server_for_tool(tool_name: &str) -> Option<McpServerConfig> {
	if tool_name == crate::mcp::core::context::TOOL_NAME
		&& crate::session::delegation_context::current_grant().is_some()
	{
		return Some(McpServerConfig::builtin(
			"core",
			crate::config::DEFAULT_MCP_TIMEOUT_SECONDS,
			vec![tool_name.to_owned()],
		));
	}
	let mapped = active_tool_map().and_then(|tool_map_state| {
		let state = tool_map_state.read().unwrap();
		if !state.initialized {
			return None;
		}
		state.tool_to_server.get(tool_name).cloned()
	});

	if let Some(server) = mapped {
		if server.name() != crate::mcp::core::local_tool::SERVER_NAME {
			return Some(server);
		}

		// Local tools are workdir-scoped, while TOOL_MAP is process-global.
		// Reject a stale mapping installed by another session or test.
		return crate::mcp::core::local_tool::is_local_tool(tool_name).then_some(server);
	}

	// Another session can rebuild the global map after this session discovered
	// its project-local tools. Recover the current workdir's live tool without
	// allowing it to shadow any configured/dynamic mapping above.
	crate::mcp::core::local_tool::is_local_tool(tool_name).then(|| McpServerConfig::Builtin {
		name: crate::mcp::core::local_tool::SERVER_NAME.to_string(),
		timeout_seconds: 300,
		tools: vec![tool_name.to_string()],
		auto_bind: None,
	})
}

/// Route tools a server of the role offers only now: it could not be reached, or
/// waited for a sign-in, when the map was built. Without this the model is shown
/// tools it cannot call. A name that already has an owner keeps it.
pub(crate) fn route_late_tools(server: &McpServerConfig, functions: &[crate::mcp::McpFunction]) {
	let Some(tool_map_state) = active_tool_map() else {
		return;
	};
	let is_late = |state: &ToolMapState| {
		state.initialized
			&& state.role_servers.contains(server)
			&& functions
				.iter()
				.any(|function| !state.static_routes.contains_key(&function.name))
	};
	if !is_late(&tool_map_state.read().unwrap()) {
		return;
	}
	let mut guard = tool_map_state.write().unwrap();
	let state = &mut *guard;
	for function in functions {
		for routes in [&mut state.static_routes, &mut state.tool_to_server] {
			routes.entry(function.name.clone()).or_insert_with(|| server.clone());
		}
	}
}

/// Get the server name for a specific tool (for display purposes)
///
/// # Arguments
/// * `tool_name` - The name of the tool to look up
///
/// # Returns
/// * Server name if found, "unknown" if not found or not initialized
///
/// # Fallback Behavior
/// If the tool map is not initialized, returns "unknown" and the caller
/// should use the async `get_tool_server_name_async()` fallback.
pub fn get_tool_server_name(tool_name: &str) -> Option<String> {
	get_server_for_tool(tool_name).map(|server| server.name().to_string())
}

/// Check if the tool map has been successfully initialized
///
/// # Returns
/// * `true` if the tool map is ready for use
/// * `false` if the tool map is not initialized (use fallback logic)
pub fn is_initialized() -> bool {
	active_tool_map().is_some_and(|state| {
		let state = state.read().unwrap();
		state.initialized
	})
}

/// Get all available tools from the initialized tool map
///
/// # Returns
/// * Vector of tool names if initialized
/// * Empty vector if not initialized
pub fn get_all_tool_names() -> Vec<String> {
	let tool_map_state = match active_tool_map() {
		Some(state) => state,
		None => return Vec::new(),
	};

	let state = tool_map_state.read().unwrap();
	if !state.initialized {
		return Vec::new();
	}

	state.tool_to_server.keys().cloned().collect()
}

/// Get all tool names that belong to a given server in the initialized tool map.
///
/// Used by the `mcp` tool's `disable` action to temporarily strip a
/// config-loaded server's tools from the session's tool map.
///
/// # Returns
/// * Vector of tool names belonging to `server_name`.
/// * Empty vector if not initialized or the server has no tools registered.
pub fn get_tools_for_server(server_name: &str) -> Vec<String> {
	let tool_map_state = match active_tool_map() {
		Some(state) => state,
		None => return Vec::new(),
	};

	let state = tool_map_state.read().unwrap();
	if !state.initialized {
		return Vec::new();
	}

	state
		.tool_to_server
		.iter()
		.filter_map(|(tool, server)| {
			if server.name() == server_name {
				Some(tool.clone())
			} else {
				None
			}
		})
		.collect()
}

/// Get all unique server names from the initialized tool map
///
/// # Returns
/// * Set of server names if initialized
/// * Empty set if not initialized
pub fn get_all_server_names() -> std::collections::HashSet<String> {
	let tool_map_state = match active_tool_map() {
		Some(state) => state,
		None => return std::collections::HashSet::new(),
	};

	let state = tool_map_state.read().unwrap();
	if !state.initialized {
		return std::collections::HashSet::new();
	}

	state
		.tool_to_server
		.values()
		.map(|server| server.name().to_string())
		.collect()
}

pub(crate) fn role_servers() -> Vec<McpServerConfig> {
	match active_tool_map() {
		Some(map) => map.read().unwrap().role_servers.clone(),
		None => Vec::new(),
	}
}

/// Register all tools from a dynamic MCP server in the tool map
///
/// Call this when a server is enabled to make its tools available.
pub fn register_dynamic_server_tools(server_name: &str, server_config: &McpServerConfig, tool_names: &[String]) {
	replace_dynamic_server_tools(server_name, server_config, &[], tool_names);
}

/// Publish replacement routes together so dispatch never sees a partially updated grant.
pub(super) fn replace_dynamic_server_tools(
	server_name: &str,
	server_config: &McpServerConfig,
	previous: &[String],
	tool_names: &[String],
) {
	let tool_map_state = match active_tool_map() {
		Some(state) => state,
		None => {
			crate::log_debug!("Tool map not initialized, cannot register dynamic server");
			return;
		}
	};

	let global = crate::session::context::current_session_id().is_none();
	let mut state = tool_map_state.write().unwrap();
	for tool_name in previous.iter().filter(|tool| !tool_names.contains(tool)) {
		remove_dynamic_route(&mut state, server_name, tool_name);
	}
	for tool_name in tool_names {
		if global {
			let owners = state.global_dynamic_routes.entry(tool_name.clone()).or_default();
			owners.retain(|owner| owner.name() != server_name);
			owners.push(server_config.clone());
		}
		state.tool_to_server.insert(tool_name.clone(), server_config.clone());
		crate::log_debug!("Registered dynamic server tool: {}", tool_name);
	}
	crate::log_debug!(
		"Registered {} tools from dynamic server '{}'",
		tool_names.len(),
		server_name
	);
}

/// Unregister the listed tools from a dynamic MCP server in the active tool map.
pub fn unregister_dynamic_server_tools(server_name: &str, tool_names: &[String]) {
	let tool_map_state = match active_tool_map() {
		Some(state) => state,
		None => {
			crate::log_debug!("Tool map not initialized, cannot unregister dynamic server");
			return;
		}
	};

	let mut state = tool_map_state.write().unwrap();
	for tool_name in tool_names {
		remove_dynamic_route(&mut state, server_name, tool_name);
	}
	crate::log_debug!(
		"Unregistered {} tools from dynamic server '{}'",
		tool_names.len(),
		server_name
	);
}

/// Withdraw every recorded grant for a global server, including shadowed ones.
pub(super) fn unregister_global_server_tools(server_name: &str, tool_names: &[String]) {
	let Some(tool_map_state) = TOOL_MAP.get() else {
		return;
	};
	let mut state = tool_map_state.write().unwrap();
	let mut names: HashSet<_> = tool_names.iter().cloned().collect();
	names.extend(
		state
			.global_dynamic_routes
			.iter()
			.filter(|(_, owners)| owners.iter().any(|owner| owner.name() == server_name))
			.map(|(tool, _)| tool.clone()),
	);
	for name in names {
		remove_dynamic_route(&mut state, server_name, &name);
	}
}

fn remove_dynamic_route(state: &mut ToolMapState, server_name: &str, tool_name: &str) {
	let global = crate::session::context::current_session_id().is_none();
	if global {
		if let Some(owners) = state.global_dynamic_routes.get_mut(tool_name) {
			// Forget shadowed owners too, so a later withdrawal can't bring them back.
			owners.retain(|owner| owner.name() != server_name);
			if owners.is_empty() {
				state.global_dynamic_routes.remove(tool_name);
			}
		}
	}
	let Some(route) = state.tool_to_server.get_mut(tool_name) else {
		return;
	};
	if route.name() != server_name {
		return;
	}
	let dynamic_fallback = if global {
		state
			.global_dynamic_routes
			.get(tool_name)
			.and_then(|owners| owners.last())
	} else {
		None
	};
	if let Some(fallback) = dynamic_fallback.or_else(|| state.static_routes.get(tool_name)) {
		*route = fallback.clone();
	} else {
		state.tool_to_server.remove(tool_name);
	}
}

/// Build the dispatch table and retain the routes that do not depend on dynamic grants.
async fn build_tool_server_map_impl(config: &Config) -> Result<ToolMapState> {
	let mut tool_map = HashMap::new();
	let enabled_servers: Vec<McpServerConfig> = config.mcp.servers.to_vec();
	let session_id = crate::session::context::current_session_id();
	// Code mode's `code` and `search_tools` tools run on the core server
	// whatever the role grants, and an external tool of the same name does not
	// shadow them.
	if config.mcp.code_mode {
		for tool in [crate::mcp::code::TOOL_NAME, crate::mcp::code::SEARCH_TOOL_NAME] {
			tool_map.insert(
				tool.to_string(),
				McpServerConfig::builtin(
					"core",
					crate::config::DEFAULT_MCP_TIMEOUT_SECONDS,
					vec![tool.to_string()],
				),
			);
		}
	}

	for server in enabled_servers {
		// Skip config servers that are disabled in the dynamic registry
		if let Some(ref sid) = session_id {
			if let Some((_, enabled)) = crate::session::context::get_dynamic_server_for_session(sid, server.name()) {
				if !enabled {
					continue;
				}
			}
		}

		// Get all functions this server provides
		let server_functions = match server.connection_type() {
			McpConnectionType::Builtin => {
				match server.name() {
					"core" => {
						// Uncached: the core list depends on config.
						let server_functions = crate::mcp::core::get_all_functions(config);
						crate::mcp::filter_tools_by_patterns(server_functions, server.tools())
					}
					"runtime" => crate::mcp::get_filtered_server_functions(
						"runtime",
						server.tools(),
						crate::mcp::runtime::get_all_functions,
					),
					"orchestration" => crate::mcp::get_filtered_server_functions(
						"orchestration",
						server.tools(),
						crate::mcp::orchestration::get_all_functions,
					),
					_ => {
						crate::log_debug!("Unknown builtin server: {}", server.name());
						Vec::new()
					}
				}
			}
			McpConnectionType::Http | McpConnectionType::Stdin => {
				// For external servers, get their actual functions
				match crate::mcp::server::get_server_functions_cached(&server).await {
					Ok(functions) => crate::mcp::filter_tools_by_patterns(functions, server.tools()),
					Err(e) => {
						crate::log_error!(
							"Server '{}' is not available: {}. Verify the server is running at the configured URL.",
							server.name(),
							e
						);
						Vec::new()
					}
				}
			}
		};

		// Map each function name to this server
		for function in server_functions {
			// CONFIGURATION ORDER PRIORITY: First server wins for each tool
			tool_map.entry(function.name).or_insert_with(|| server.clone());
		}
	}

	let mut static_routes = tool_map.clone();

	// Also include dynamically added servers
	let mut global_dynamic_routes: HashMap<String, Vec<McpServerConfig>> = HashMap::new();
	let mut dynamic_servers = crate::mcp::runtime::dynamic::get_all_configs();
	dynamic_servers.sort_unstable_by(|a, b| a.name().cmp(b.name()));
	for server in dynamic_servers {
		if let Some(functions) = crate::mcp::runtime::dynamic::get_functions(server.name()) {
			for function in functions {
				if session_id.is_none() {
					global_dynamic_routes
						.entry(function.name.clone())
						.or_default()
						.push(server.clone());
				}
				// Dynamic servers have lower priority than config servers during a rebuild.
				tool_map.entry(function.name).or_insert_with(|| server.clone());
			}
		}
	}
	for owners in global_dynamic_routes.values_mut() {
		owners.reverse(); // The first discovered owner wins until a runtime registration.
	}

	// Project-local tools — `<workdir>/.agents/tools/<name>` shebang scripts.
	// Lowest priority: `or_insert` keeps config/dynamic winners on collision,
	// so a script can never shadow a real tool by accident.
	for func in crate::mcp::core::local_tool::get_all_functions() {
		let local_server = McpServerConfig::Builtin {
			name: crate::mcp::core::local_tool::SERVER_NAME.to_string(),
			timeout_seconds: 300,
			tools: vec![func.name.clone()],
			auto_bind: None,
		};
		static_routes
			.entry(func.name.clone())
			.or_insert_with(|| local_server.clone());
		tool_map.entry(func.name).or_insert(local_server);
	}

	Ok(ToolMapState {
		tool_to_server: tool_map,
		static_routes,
		global_dynamic_routes,
		..Default::default()
	})
}

/// Calculate a hash of the configuration to detect changes
///
/// This is used to determine if the tool map needs to be rebuilt when
/// the configuration changes.
fn calculate_config_hash(config: &Config) -> u64 {
	use std::collections::hash_map::DefaultHasher;
	use std::hash::{Hash, Hasher};

	let mut hasher = DefaultHasher::new();

	// Hash the MCP server configuration
	for server in &config.mcp.servers {
		server.name().hash(&mut hasher);
		server.connection_type().hash(&mut hasher);
		server.tools().hash(&mut hasher);
	}
	config.mcp.code_mode.hash(&mut hasher);
	config.global_allowed_tools().hash(&mut hasher);

	hasher.finish()
}

#[cfg(test)]
#[path = "tool_map_inline_tests.rs"]
mod inline_tests;

#[cfg(test)]
#[path = "tool_map_tests.rs"]
mod tool_map_tests;
