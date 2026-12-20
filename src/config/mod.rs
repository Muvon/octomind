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

use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

// Global environment tracker for source detection
static ENV_TRACKER: OnceLock<Mutex<env_source::EnvTracker>> = OnceLock::new();

/// Get global environment tracker instance
pub fn get_env_tracker() -> &'static Mutex<env_source::EnvTracker> {
	ENV_TRACKER.get_or_init(|| Mutex::new(env_source::EnvTracker::new()))
}
// Re-export all modules
pub mod env_source;

pub mod guardrails;

pub mod hooks;

pub mod loading;

pub mod mcp;

pub mod model;

pub mod migrations;

pub mod plugins;

pub mod providers;

pub mod roles;

pub mod validation;

pub mod registry;

pub mod reload;

pub mod runtime_overlay;

// Role-merge chain (get_role_config / get_merged_config_for_role /
// get_merged_config_for_interactive_role) — split out of this file.
mod merge;

#[cfg(test)]
#[path = "../../tests/fixtures/template_with_assistant_role.rs"]
pub(crate) mod template_with_assistant_role;

// Tests removed - strict configuration mode doesn't support Default implementations
// Tests should be rewritten to use complete config structures

// Re-export commonly used types
pub use hooks::*;
pub use mcp::*;
pub use model::*;
pub use plugins::*;
pub use providers::*;
pub use registry::*;
pub use roles::*;

// Agent configuration - removed, now uses LayerConfig directly

// Current config version - increment when making breaking changes
pub const CURRENT_CONFIG_VERSION: u32 = 40;

/// Accepted only for old configs and tap manifests; remove in a later release.
pub(crate) const DEPRECATED_SAMPLING_KEYS: [&str; 3] = ["temperature", "top_p", "top_k"];

// Type alias to simplify the complex return type for get_role_config
type RoleConfigResult<'a> = (
	&'a RoleConfig,
	&'a RoleMcpConfig,
	Option<&'a Vec<crate::session::layers::LayerConfig>>,
	&'a String,
);

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub enum LogLevel {
	#[serde(rename = "none")]
	None,
	#[serde(rename = "info")]
	Info,
	#[serde(rename = "debug")]
	Debug,
}

// REMOVED: Default implementation - LogLevel must be explicitly set in config

impl LogLevel {
	/// Check if info logging is enabled
	pub fn is_info_enabled(&self) -> bool {
		matches!(self, LogLevel::Info | LogLevel::Debug)
	}

	/// Check if debug logging is enabled
	pub fn is_debug_enabled(&self) -> bool {
		matches!(self, LogLevel::Debug)
	}

	/// Get string representation for tracing
	pub fn as_str(&self) -> &'static str {
		match self {
			LogLevel::None => "off",
			LogLevel::Info => "info",
			LogLevel::Debug => "debug",
		}
	}

	/// Get the name users type and see in `/loglevel`.
	///
	/// Distinct from [`Self::as_str`], which yields the tracing-filter spelling
	/// (`"off"`). The command vocabulary is `none`, not `off`, so the two must
	/// not be conflated.
	pub fn display_name(&self) -> &'static str {
		match self {
			LogLevel::None => "none",
			LogLevel::Info => "info",
			LogLevel::Debug => "debug",
		}
	}

	/// Parse the `/loglevel` argument vocabulary (`none`, `info`, `debug`).
	pub fn from_display_name(name: &str) -> Option<Self> {
		match name.to_lowercase().as_str() {
			"none" => Some(LogLevel::None),
			"info" => Some(LogLevel::Info),
			"debug" => Some(LogLevel::Debug),
			_ => None,
		}
	}
}

// REMOVED: All default functions - config must be complete and explicit

/// Compression uses the same model-profile override contract as every other
/// model-bearing boundary. Missing fields inherit from the main profile.
pub type CompressionDecisionConfig = ModelProfileOverride;

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct CompressionAttentionGovernanceConfig {
	/// Preserve runtime-owned task/constraint state outside model-authored prose.
	pub enabled: bool,
	/// Verify the governance hash before committing a compaction.
	pub verify_hash: bool,
}

impl Default for CompressionAttentionGovernanceConfig {
	fn default() -> Self {
		Self {
			enabled: true,
			verify_hash: true,
		}
	}
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct CompressionAttentionConfig {
	/// Enable provenance-labelled PACT evidence selection and rendering.
	pub enabled: bool,
	/// Reject optional compactions whose folded units have invalid attribution.
	pub validator: bool,
	/// Persist a content-free decision record beside the lossless archive.
	pub telemetry: bool,
	pub governance: CompressionAttentionGovernanceConfig,
}

impl Default for CompressionAttentionConfig {
	fn default() -> Self {
		Self {
			enabled: false,
			validator: true,
			telemetry: true,
			governance: CompressionAttentionGovernanceConfig::default(),
		}
	}
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CompressionConfig {
	/// Absolute token threshold at which compression becomes eligible (0 = disabled).
	/// How deep each compression goes is
	/// computed at runtime from the measured session growth rate and the context
	/// ceiling (min of max_session_tokens_threshold and the model's usable window).
	pub threshold: usize,
	/// Decision model configuration for compression decisions and summary generation
	/// Use a fast, cheap model like Haiku for cost savings (10x cheaper than Sonnet)
	#[serde(default)]
	pub model: CompressionDecisionConfig,
	/// Maximum number of critical knowledge entries to retain across compressions.
	/// Each compression may extract a short knowledge snippet; only the last N are kept.
	#[serde(default = "default_knowledge_retention")]
	pub knowledge_retention: usize,
	/// Hard token budget for analysis findings retained across compressions.
	/// Zero disables analysis-finding retention.
	pub analysis_findings_max_tokens: usize,
	/// Compact the conversation when a user message arrives after the provider's
	/// prompt cache has expired and the cost math says the fold saves money.
	pub idle: bool,
	/// Allow a confirmed intermediate plan advance to prompt an early cost check.
	pub plan: bool,
	/// Evidence-grounded causal attention around conversation compression.
	/// Defaulted defensively for development configs already stamped with the
	/// current unreleased schema version; released older configs are migrated.
	#[serde(default)]
	pub attention: CompressionAttentionConfig,
}

fn default_knowledge_retention() -> usize {
	25
}

fn default_telemetry() -> bool {
	true
}

// Config loads that bypass file migration still use the shipped default.
pub(crate) fn default_activation_advice() -> bool {
	static DEFAULT: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
		let template: toml::Value =
			toml::from_str(migrations::DEFAULT_CONFIG_TEMPLATE).expect("embedded configuration template should parse");
		template["skills"]["activation_advice"]
			.as_bool()
			.expect("embedded skills.activation_advice should be a boolean")
	});
	*DEFAULT
}

/// Skill auto-activation and validation configuration.
/// Required `[skills]` section in config TOML.
///
/// ```toml
/// [skills]
/// auto_activation = true
/// activation_advice = true
/// activation_timeout = 3
/// validation_timeout = 60
/// max_retries = 3
/// ```
///
/// Timeout of 0 means unlimited (no timeout).
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SkillsConfig {
	/// Enable automatic skill activation via declarative rules in SKILL.md frontmatter.
	pub auto_activation: bool,

	/// Suggest relevant skills after auto-activation abstains or fails.
	#[serde(default = "default_activation_advice")]
	pub activation_advice: bool,

	/// Enable automatic validation via `validate` scripts at end of each assistant turn.
	pub auto_validation: bool,

	/// Reserved. Rules are evaluated in-process (no script timeout needed).
	pub activation_timeout: u64,

	/// Timeout in seconds for `validate` scripts. 0 = unlimited.
	pub validation_timeout: u64,

	/// Maximum validation retries before giving up per skill per turn.
	pub max_retries: u32,
}

/// Per-person calibration of the `/report` human-time and energy estimate.
/// Research-fixed speeds and thresholds live in `src/session/timing.rs`.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TimingConfig {
	/// Fixed thinking overhead per turn, minutes.
	pub think_overhead_min: f64,
	/// Slack for deliberation over the reading + typing estimate.
	pub deliberation_factor: f64,
	/// How long a run earns wait time after the last input, minutes.
	pub attention_window_min: f64,
	/// Energy weight of a minute spent reading code; dialog, spec writing and
	/// behavior checks weigh 1.
	pub review_weight: f64,
	/// Energy weight of attended waiting.
	pub wait_weight: f64,
	/// Energy cost of one switch between sessions, DHE.
	pub switch_cost_dhe: f64,
}

/// Reasoning effort hint for thinking-capable models.
/// Maps 1:1 to `octolib::llm::ReasoningEffort`. Models without thinking support ignore it.
/// `none` asks for no reasoning and switches thinking off where the provider has
/// a switch — the right setting for calls whose output is the whole point
/// (compression summaries, judges): a hybrid-thinking model left on its default
/// spends the output budget reasoning and returns nothing.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ReasoningEffortConfig {
	None,
	Low,
	Medium,
	High,
	XHigh,
	Max,
}

impl ReasoningEffortConfig {
	/// Every level, in ascending order — the set `/effort` accepts.
	pub const ALL: [ReasoningEffortConfig; 6] = [
		ReasoningEffortConfig::None,
		ReasoningEffortConfig::Low,
		ReasoningEffortConfig::Medium,
		ReasoningEffortConfig::High,
		ReasoningEffortConfig::XHigh,
		ReasoningEffortConfig::Max,
	];
	pub fn to_octolib(self) -> octolib::llm::ReasoningEffort {
		match self {
			ReasoningEffortConfig::None => octolib::llm::ReasoningEffort::None,
			ReasoningEffortConfig::Low => octolib::llm::ReasoningEffort::Low,
			ReasoningEffortConfig::Medium => octolib::llm::ReasoningEffort::Medium,
			ReasoningEffortConfig::High => octolib::llm::ReasoningEffort::High,
			ReasoningEffortConfig::XHigh => octolib::llm::ReasoningEffort::XHigh,
			ReasoningEffortConfig::Max => octolib::llm::ReasoningEffort::Max,
		}
	}

	pub fn as_str(self) -> &'static str {
		match self {
			ReasoningEffortConfig::None => "none",
			ReasoningEffortConfig::Low => "low",
			ReasoningEffortConfig::Medium => "medium",
			ReasoningEffortConfig::High => "high",
			ReasoningEffortConfig::XHigh => "xhigh",
			ReasoningEffortConfig::Max => "max",
		}
	}

	pub fn parse(s: &str) -> Option<Self> {
		match s.trim().to_ascii_lowercase().as_str() {
			"none" | "off" => Some(ReasoningEffortConfig::None),
			"low" => Some(ReasoningEffortConfig::Low),
			"medium" | "med" => Some(ReasoningEffortConfig::Medium),
			"high" => Some(ReasoningEffortConfig::High),
			"xhigh" | "x-high" | "extra-high" => Some(ReasoningEffortConfig::XHigh),
			"max" | "maximum" => Some(ReasoningEffortConfig::Max),
			_ => None,
		}
	}
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PromptConfig {
	/// Name of the prompt (used with /prompt command)
	pub name: String,
	/// The prompt template text
	pub prompt: String,
	/// Optional description for help display
	pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Copy)]
pub struct JobsConfig {
	pub timeout_seconds: u64,
	pub hold_seconds: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Config {
	// Config version for future migrations (always first field)
	pub version: u32,

	// Root-level log level setting (takes precedence over role-specific)
	pub log_level: LogLevel,

	// Complete main model profile. Other model-bearing boundaries inherit it.
	#[serde(rename = "model")]
	pub model_profile: ModelProfile,

	// Default tag used when no TAG is passed to `octomind run/acp/server`.
	// A role defined in the config or an agent of a tap: `<ns>` or `<ns>:<variant>` (e.g. "developer").
	pub default: String,

	// System-wide configuration settings (not role-specific)
	pub mcp_response_tokens_threshold: usize,
	pub max_session_tokens_threshold: usize,

	// Keep the provider's prompt cache warm while the session idles between
	// turns. Off by default — opt in only when the cost of periodic refresh
	// pings is worth avoiding cache misses on the next turn.
	//
	// Provider-aware: only providers whose `keepalive_policy()` returns
	// `Some` are pinged (currently Anthropic). The interval comes from the
	// provider, not from this config — it knows its own TTL.
	pub cache_keepalive_enabled: bool,
	pub enable_markdown_rendering: bool,
	// Markdown theme for styling
	pub markdown_theme: String,
	// Session spending threshold in USD - if > 0, prompt user when exceeded
	pub max_session_spending_threshold: f64,
	// Request spending threshold in USD - if > 0, stop execution when exceeded during single request
	pub max_request_spending_threshold: f64,

	/// Tool rounds in a row that repeat calls and results already seen since the last new result
	/// (the previous round, or a cycle through a few) before the turn is hard-stopped. `0` = off;
	/// detector hints stay advisory either way.
	pub max_identical_rounds: usize,

	// REMOVED: Providers configuration - API keys now only from ENV variables for security

	// Role configurations - array format like layers. Optional: roles come from taps too, so a
	// config without any `[[roles]]` is valid (the template ships none).
	#[serde(default)]
	pub roles: Vec<crate::config::roles::Role>,

	/// The exact tap manifest behind this role. Never read from global config.
	#[serde(skip)]
	pub tap_manifest: Option<std::sync::Arc<crate::agent::manifest::Manifest>>,
	#[serde(skip)]
	pub(crate) authored_grants: Option<crate::agent::manifest::Grants>,
	/// The run is bound to its pinned tap role, so `/role` is refused.
	#[serde(skip)]
	pub bound_tap_run: bool,
	/// Model selected by the user's tap mapping, not the manifest or main profile.
	#[serde(skip)]
	pub(crate) tap_model_override: Option<String>,

	// Internal role lookup map (populated during loading)
	#[serde(skip)]
	pub role_map: HashMap<String, crate::config::roles::Role>,

	// Global MCP configuration (fallback for roles)
	#[serde(skip_serializing_if = "McpConfig::is_default_for_serialization")]
	pub mcp: McpConfig,
	pub jobs: JobsConfig,
	/// Preserve the session's outer limit when `mcp` becomes the effective role config.
	#[serde(skip)]
	pub(crate) global_allowed_tools: Option<Vec<String>>,

	// Global command configurations (fallback for roles)
	pub commands: Option<Vec<crate::session::layers::LayerConfig>>,

	// Prompt template configurations
	pub prompts: Vec<PromptConfig>,

	// Plan-driven compression configuration
	pub compression: CompressionConfig,

	// Legacy system prompt field for backward compatibility
	pub system: Option<String>,
	// Runtime output mode set by CLI (plain or jsonl)
	#[serde(skip)]
	pub runtime_output_mode: Option<String>,

	// Runtime working directory for parallel execution (not serialized)
	// When set, all file/shell operations use this directory instead of current_dir
	#[serde(skip)]
	pub working_directory: Option<PathBuf>,

	// Sandbox mode: restrict all filesystem writes to the current working directory
	// Can also be enabled at runtime with --sandbox CLI flag
	pub sandbox: bool,

	// Anonymous usage telemetry (see src/telemetry.rs for exactly what is sent).
	// Defaults on so upgrades don't silently turn it back off for people who
	// never had the key; DO_NOT_TRACK=1 and OCTOMIND_TELEMETRY=0 override it.
	#[serde(default = "default_telemetry")]
	pub telemetry: bool,

	// Git trailer the agent appends to commits it writes on its own initiative.
	// Empty disables it and drops the instruction from the system prompt.
	pub commit_attribution: String,

	// Capability provider overrides (capability_name → provider_name)
	// Empty by default — uses "default" provider for each capability.
	// User can override e.g. capabilities = { codesearch = "octocode" }
	#[serde(default)]
	pub capabilities: HashMap<String, String>,

	// Tap model overrides (agent tag or namespace → model)
	// Allows setting preferred model for specific tap agents, or for a whole namespace.
	// Example: taps = { "developer:rust" = "ollama:glm-5", "developer" = "openai:gpt-4o" }
	// When running `octomind run developer:rust`, uses ollama:glm-5 instead of default.
	// A namespace key applies to its base agent and every variant; an exact tag wins over it.
	#[serde(default)]
	pub taps: HashMap<String, String>,

	// Enable automatic capability activation on each user message (semantic match against triggers).
	// When disabled, capabilities must be activated manually via the `capability` tool.
	pub auto_capabilities: bool,

	// Skill auto-activation and validation configuration (required [skills] section)
	pub skills: SkillsConfig,

	// Human time and energy estimate for /report (required [timing] section)
	pub timing: TimingConfig,

	// Webhook hook configurations
	#[serde(default)]
	pub hooks: Vec<HookConfig>,

	// Plugins: separate programs that take part in the agent loop. A new
	// configuration file lists the default one (`plugins::new_config_text`).
	#[serde(default)]
	pub plugins: Vec<PluginConfig>,

	// Agent registry configuration
	pub registry: crate::config::registry::RegistryConfig,

	#[serde(skip)]
	pub ignored_keys: Vec<String>,

	#[serde(skip)]
	config_path: Option<PathBuf>,
	#[serde(skip)]
	pub(crate) reload: Option<reload::Reload>,
	#[serde(skip)]
	pub(crate) runtime_log_level: Option<LogLevel>,
	#[serde(skip)]
	pub(crate) reload_manifests: Vec<std::sync::Arc<reload::ManifestOverlay>>,
}

impl Config {
	/// The config has an enabled `[[plugins]]` entry.
	pub fn has_plugins(&self) -> bool {
		self.plugins.iter().any(|plugin| plugin.enabled)
	}
}

impl std::ops::Deref for Config {
	type Target = ModelProfile;

	fn deref(&self) -> &Self::Target {
		&self.model_profile
	}
}

impl std::ops::DerefMut for Config {
	fn deref_mut(&mut self) -> &mut Self::Target {
		&mut self.model_profile
	}
}

impl McpConfig {
	/// Check if this config should be skipped during serialization
	/// This helps avoid writing empty [mcp] sections when only internal servers exist
	pub fn is_default_for_serialization(&self) -> bool {
		self.servers.is_empty() && self.allowed_tools.is_empty()
	}

	/// The longest one hold of the wait tool lasts, in seconds: at least one,
	/// and a day at most, as Anthropic's `max_wait_seconds` allows.
	pub fn wait_limit(&self) -> u32 {
		self.async_max_wait_seconds.clamp(1, 86_400) as u32
	}

	/// Get all servers from the registry (for populating role configs)
	/// Now relies entirely on config - no more runtime injection
	pub fn get_all_servers(&self) -> Vec<McpServerConfig> {
		let mut result = Vec::new();

		// Add servers from loaded registry
		for server_config in &self.servers {
			let server = server_config.clone();
			// Name is already set in the server config
			result.push(server);
		}

		result
	}

	/// Create a config using server configurations
	pub fn with_servers(
		servers: std::collections::HashMap<String, McpServerConfig>,
		allowed_tools: Option<Vec<String>>,
		code_mode: bool,
		async_yield_seconds: u64,
		async_max_wait_seconds: u64,
	) -> Self {
		// Convert HashMap to Vec, ensuring names match keys
		let servers_vec: Vec<McpServerConfig> = servers
			.into_iter()
			.map(|(name, server)| {
				// Recreate server with correct name if it doesn't match
				match server {
					McpServerConfig::Builtin {
						timeout_seconds,
						tools,
						auto_bind,
						..
					} => McpServerConfig::Builtin {
						name,
						timeout_seconds,
						tools,
						auto_bind,
					},
					McpServerConfig::Http {
						name: _,
						url,
						timeout_seconds,
						tools,
						headers,
						auto_bind,
					} => McpServerConfig::Http {
						name,
						url,
						timeout_seconds,
						tools,
						headers,
						auto_bind,
					},
					McpServerConfig::Stdin {
						command,
						args,
						timeout_seconds,
						tools,
						env,
						cwd,
						auto_bind,
						..
					} => McpServerConfig::Stdin {
						name,
						command,
						args,
						timeout_seconds,
						tools,
						env,
						cwd,
						auto_bind,
					},
				}
			})
			.collect();

		Self {
			servers: servers_vec,
			allowed_tools: allowed_tools.unwrap_or_default(),
			code_mode,
			async_yield_seconds,
			async_max_wait_seconds,
		}
	}
}

impl Config {
	/// Look up a webhook hook by name.
	pub fn get_hook_by_name(&self, name: &str) -> Option<&HookConfig> {
		self.hooks.iter().find(|h| h.name == name)
	}

	/// Get the effective model to use - uses root config model (now always required)
	pub fn get_effective_model(&self) -> String {
		// Model is now always required in config, no fallback needed
		self.model.clone()
	}

	/// Resolve the selected role's complete model profile against main.
	pub fn get_model_profile_for_role(&self, role: &str) -> ModelProfile {
		let (role_config, _, _, _) = self.get_role_config(role);
		role_config.model_override().resolve(&self.model_profile)
	}

	pub fn get_compression_model_profile(&self) -> ModelProfile {
		self.compression.model.resolve(&self.model_profile)
	}

	/// Get the effective max_tokens to use - uses root config max_tokens (now always required)
	pub fn get_effective_max_tokens(&self) -> u32 {
		// Max tokens is now always required in config, no fallback needed
		self.max_tokens
	}

	/// Get server configuration by name from the config registry
	/// Now relies entirely on config - no more runtime injection
	pub fn get_server_config(&self, server_name: &str) -> Option<McpServerConfig> {
		// Get from loaded registry
		self.mcp.servers.iter().find(|s| s.name() == server_name).cloned()
	}

	/// Get enabled servers for a role with runtime core server injection
	/// This ensures core servers are ALWAYS available regardless of config file state
	/// Also includes servers that auto-bind to the given role.
	pub fn get_enabled_servers_for_role(
		&self,
		role_mcp_config: &RoleMcpConfig,
		role_name: Option<&str>,
	) -> Vec<McpServerConfig> {
		let mut servers = role_mcp_config.get_enabled_servers(&self.mcp.servers, role_name);
		servers.retain_mut(|server| {
			match self.global_tool_filter(
				server.name(),
				(!server.tools().is_empty()).then(|| server.tools().to_vec()),
			) {
				Some(tools) if tools.is_empty() => false,
				Some(tools) => {
					*server.tools_mut() = tools;
					true
				}
				None => true,
			}
		});
		servers
	}

	pub(crate) fn global_allowed_tools(&self) -> &[String] {
		self.global_allowed_tools.as_deref().unwrap_or(&self.mcp.allowed_tools)
	}

	pub(crate) fn global_tool_filter(&self, server: &str, tools: Option<Vec<String>>) -> Option<Vec<String>> {
		mcp::restrict_tool_patterns_for_server(self.global_allowed_tools(), server, tools)
	}

	pub(crate) fn is_tool_globally_allowed(&self, server: &str, tool: &str) -> bool {
		match self.global_tool_filter(server, None) {
			None => true,
			Some(patterns) => !patterns.is_empty() && crate::mcp::is_tool_allowed_by_patterns(tool, &patterns),
		}
	}

	/// Get the global log level (system-wide setting)
	pub fn get_log_level(&self) -> LogLevel {
		self.log_level.clone()
	}

	/// Get the current output mode as a typed enum
	pub fn output_mode(&self) -> crate::session::output::OutputMode {
		crate::session::output::OutputMode::from_runtime_mode(self.runtime_output_mode.as_deref().unwrap_or("plain"))
	}

	/// Get the model for the specified role
	pub fn get_model(&self, role: &str) -> String {
		if self.has_role(role) {
			self.get_model_profile_for_role(role).model
		} else {
			self.get_effective_model()
		}
	}

	/// Get the max_tokens for the specified role
	pub fn get_max_tokens(&self, role: &str) -> u32 {
		if self.has_role(role) {
			self.get_model_profile_for_role(role).max_tokens
		} else {
			self.get_effective_max_tokens()
		}
	}

	/// Check whether a role is defined in the config.
	pub fn has_role(&self, role: &str) -> bool {
		self.role_map.contains_key(role)
	}

	/// Get the current working directory for file/shell operations
	/// Returns the runtime working_directory if set, otherwise falls back to current_dir
	pub fn get_working_directory(&self) -> PathBuf {
		self.working_directory
			.clone()
			.unwrap_or_else(|| std::env::current_dir().unwrap_or_default())
	}

	/// Set the runtime working directory for parallel execution
	pub fn set_working_directory(&mut self, path: PathBuf) {
		self.working_directory = Some(path);
	}

	/// Get the role config struct for a specific role
	pub fn get_role_config_struct(&self, role: &str) -> &RoleConfig {
		let (role_config, _, _, _) = self.get_role_config(role);
		role_config
	}

	/// Build the internal role map from the roles array for fast lookup
	pub fn build_role_map(&mut self) {
		self.role_map.clear();
		for role in &self.roles {
			self.role_map.insert(role.name.clone(), role.clone());
		}
	}
}

// Logging macros for different log levels
thread_local! {
	static CURRENT_CONFIG: RefCell<Option<Config>> = const { RefCell::new(None) };
}

/// Global current role — uses RwLock instead of thread_local! because tokio's
/// multi-threaded runtime can migrate async tasks between OS threads across .await
/// points, which would cause thread_local! values to silently disappear.
///
/// For multi-session WebSocket mode, role is stored per-session in session::context.
/// This global is used as fallback for CLI mode.
static CURRENT_ROLE: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

/// Set the current config for the thread (to be used by logging macros)
///
/// For WebSocket sessions, stores in session-scoped context.
/// For CLI mode, stores in thread-local storage.
pub fn set_thread_config(config: &Config) {
	// Try session-scoped first (WebSocket mode)
	if let Some(session_id) = crate::session::context::current_session_id() {
		crate::session::context::set_session_config(&session_id, config);
		return;
	}
	// Fall back to thread-local (CLI mode)
	CURRENT_CONFIG.with(|c| {
		*c.borrow_mut() = Some(config.clone());
	});
}

/// Set the current role (to be used by MCP tools like persist)
///
/// For WebSocket sessions, stores in session-scoped context.
/// For CLI mode, stores in process-global storage.
pub fn set_thread_role(role: &str) {
	// Try session-scoped first (WebSocket mode)
	if let Some(session_id) = crate::session::context::current_session_id() {
		crate::session::context::set_session_role(&session_id, role);
		return;
	}
	// Fall back to process-global (CLI mode)
	*CURRENT_ROLE.write().unwrap() = Some(role.to_string());
}

/// Get the current role
///
/// For WebSocket sessions, returns from session-scoped context.
/// For CLI mode, returns from process-global storage.
pub fn get_thread_role() -> Option<String> {
	// Try session-scoped first (WebSocket mode)
	if let Some(session_id) = crate::session::context::current_session_id() {
		return crate::session::context::get_session_role(&session_id);
	}
	// Fall back to process-global (CLI mode)
	CURRENT_ROLE.read().unwrap().clone()
}

/// Get the current config for the thread
///
/// For WebSocket sessions, returns from session-scoped context.
/// For CLI mode, returns from thread-local storage.
pub fn with_thread_config<F, R>(f: F) -> Option<R>
where
	F: FnOnce(&Config) -> R,
{
	// Try session-scoped first (WebSocket mode)
	if let Some(session_id) = crate::session::context::current_session_id() {
		return crate::session::context::get_session_config(&session_id).as_ref().map(f);
	}
	// Fall back to thread-local (CLI mode)
	CURRENT_CONFIG.with(|c| (*c.borrow()).as_ref().map(f))
}
// LOGGING MACROS
// ============================================================================
// These macros route log output based on whether tracing is initialized:
// - Tracing initialized (CLI/ACP/WebSocket): use tracing (stderr or file)
// - No tracing: use colored println/eprintln for CLI
//
// IMPORTANT: In ACP/WebSocket mode, tracing writes to file only.
// stdout/stderr are reserved for JSON-RPC protocol communication.

/// Info logging macro with automatic cyan coloring (CLI) or tracing (ACP/WebSocket).
/// Shows info messages when log level is Info OR Debug.
#[macro_export]
macro_rules! log_info {
	($fmt:expr) => {
		if let Some(should_log) = $crate::config::with_thread_config(|config| {
			config.get_log_level().is_info_enabled()
		}) {
			if should_log {
				if $crate::logging::tracing_setup::is_tracing_initialized() {
					tracing::info!("{}", $fmt);
				} else if $crate::config::with_thread_config(|config| {
					!config.output_mode().should_suppress_cli_output()
				}).unwrap_or(true) {
					use colored::Colorize;
					$crate::println!("{}", $fmt.cyan());
				}
			}
		}
	};
	($fmt:expr, $($arg:expr),*) => {
		if let Some(should_log) = $crate::config::with_thread_config(|config| {
			config.get_log_level().is_info_enabled()
		}) {
			if should_log {
				if $crate::logging::tracing_setup::is_tracing_initialized() {
					tracing::info!($fmt, $($arg),*);
				} else if $crate::config::with_thread_config(|config| {
					!config.output_mode().should_suppress_cli_output()
				}).unwrap_or(true) {
					use colored::Colorize;
					$crate::println!("{}", format!($fmt, $($arg),*).cyan());
				}
			}
		}
	};
}

/// Debug logging macro with automatic bright blue coloring (CLI) or tracing (ACP/WebSocket).
#[macro_export]
macro_rules! log_debug {
	($fmt:expr) => {
		if let Some(should_log) = $crate::config::with_thread_config(|config| {
			config.get_log_level().is_debug_enabled()
		}) {
			if should_log {
				if $crate::logging::tracing_setup::is_tracing_initialized() {
					tracing::debug!("{}", $fmt);
				} else if $crate::config::with_thread_config(|config| {
					!config.output_mode().should_suppress_cli_output()
				}).unwrap_or(true) {
					use colored::Colorize;
					$crate::println!("{}", $fmt.bright_blue());
				}
			}
		}
	};
	($fmt:expr, $($arg:expr),*) => {
		if let Some(should_log) = $crate::config::with_thread_config(|config| {
			config.get_log_level().is_debug_enabled()
		}) {
			if should_log {
				if $crate::logging::tracing_setup::is_tracing_initialized() {
					tracing::debug!($fmt, $($arg),*);
				} else if $crate::config::with_thread_config(|config| {
					!config.output_mode().should_suppress_cli_output()
				}).unwrap_or(true) {
					use colored::Colorize;
					$crate::println!("{}", format!($fmt, $($arg),*).bright_blue());
				}
			}
		}
	};
}

/// Error logging macro with automatic bright red coloring (CLI) or tracing + file (ACP/WebSocket).
/// Always visible regardless of log level.
/// In ACP mode, also writes to the dedicated error sink for structured JSONL error tracking.
#[macro_export]
macro_rules! log_error {
	($fmt:expr) => {{
		if $crate::logging::tracing_setup::is_tracing_initialized() {
			tracing::error!("{}", $fmt);
			// In ACP mode, also write to the structured error sink
			if $crate::logging::tracing_setup::is_structured_output_mode() {
				if let Some(sink) = $crate::logging::AcpErrorSink::get_global() {
					let _ = sink.log_error_simple($fmt);
				}
			}
		} else {
			use colored::Colorize;
			$crate::eprintln!("{}", $fmt.bright_red());
		}
	}};
	($fmt:expr, $($arg:expr),*) => {{
		if $crate::logging::tracing_setup::is_tracing_initialized() {
			tracing::error!($fmt, $($arg),*);
			if $crate::logging::tracing_setup::is_structured_output_mode() {
				if let Some(sink) = $crate::logging::AcpErrorSink::get_global() {
					let _ = sink.log_error_simple(&format!($fmt, $($arg),*));
				}
			}
		} else {
			use colored::Colorize;
			$crate::eprintln!("{}", format!($fmt, $($arg),*).bright_red());
		}
	}};
}

/// Conditional logging - prints different messages based on log level.
#[macro_export]
macro_rules! log_conditional {
	(debug: $debug_msg:expr, info: $info_msg:expr, none: $none_msg:expr) => {
		if let Some(level) = $crate::config::with_thread_config(|config| config.get_log_level()) {
			match level {
				$crate::config::LogLevel::Debug => {
					if $crate::logging::tracing_setup::is_tracing_initialized() {
						tracing::debug!("{}", $debug_msg);
					} else {
						$crate::println!("{}", $debug_msg);
					}
				}
				$crate::config::LogLevel::Info => {
					if $crate::logging::tracing_setup::is_tracing_initialized() {
						tracing::info!("{}", $info_msg);
					} else {
						$crate::println!("{}", $info_msg);
					}
				}
				$crate::config::LogLevel::None => {
					if $crate::logging::tracing_setup::is_tracing_initialized() {
						tracing::info!("{}", $none_msg);
					} else {
						$crate::println!("{}", $none_msg);
					}
				}
			}
		} else {
			// Fallback if no config is set
			$crate::println!("{}", $none_msg);
		}
	};
	(debug: $debug_msg:expr, default: $default_msg:expr) => {
		if let Some(should_debug) =
			$crate::config::with_thread_config(|config| config.get_log_level().is_debug_enabled())
		{
			if should_debug {
				if $crate::logging::tracing_setup::is_tracing_initialized() {
					tracing::debug!("{}", $debug_msg);
				} else {
					$crate::println!("{}", $debug_msg);
				}
			} else {
				if $crate::logging::tracing_setup::is_tracing_initialized() {
					tracing::info!("{}", $default_msg);
				} else {
					$crate::println!("{}", $default_msg);
				}
			}
		} else {
			// Fallback if no config is set
			$crate::println!("{}", $default_msg);
		}
	};
	(info: $info_msg:expr, default: $default_msg:expr) => {
		if let Some(should_info) = $crate::config::with_thread_config(|config| config.get_log_level().is_info_enabled())
		{
			if should_info {
				if $crate::logging::tracing_setup::is_tracing_initialized() {
					tracing::info!("{}", $info_msg);
				} else {
					$crate::println!("{}", $info_msg);
				}
			} else {
				if $crate::logging::tracing_setup::is_tracing_initialized() {
					tracing::info!("{}", $default_msg);
				} else {
					$crate::println!("{}", $default_msg);
				}
			}
		} else {
			// Fallback if no config is set
			$crate::println!("{}", $default_msg);
		}
	};
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod mod_tests;
