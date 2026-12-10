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

//! Tests for the `capability` tool command surface: parameter validation,
//! unknown-name handling, and the idempotent disable path. Only the
//! deterministic arms — nothing here depends on which taps happen to be
//! installed on the machine (list is asserted as "answers", not contents).

use super::*;
use crate::directories::test_support::SharedDataDir;
use crate::mcp::runtime::fake_mcp_server::{ConnectedServerGuard, SessionScopeGuard};
use crate::session::chat::test_support::EnvGuard;
use serial_test::serial;

fn cap_call(params: serde_json::Value) -> McpToolCall {
	McpToolCall {
		tool_name: "capability".to_string(),
		parameters: params,
		tool_id: "t-cap".to_string(),
	}
}

fn test_config() -> Config {
	let mut config: Config =
		toml::from_str(include_str!("../../../config-templates/default.toml")).expect("parse default config template");
	config.build_role_map();
	config
}

fn text_of(result: &McpToolResult) -> String {
	result
		.result
		.content
		.iter()
		.filter_map(|block| match block {
			rmcp::model::ContentBlock::Text(t) => Some(t.text.clone()),
			_ => None,
		})
		.collect()
}

fn is_err(result: &McpToolResult) -> bool {
	result.result.is_error.unwrap_or(false)
}

#[tokio::test]
#[serial]
async fn test_capability_action_validation() {
	let config = test_config();

	let result = execute_capability_command(&cap_call(serde_json::json!({})), &config)
		.await
		.expect("dispatch");
	assert!(is_err(&result));
	assert!(text_of(&result).contains("action"));

	let result = execute_capability_command(&cap_call(serde_json::json!({"action": "explode"})), &config)
		.await
		.expect("dispatch");
	assert!(is_err(&result));
	assert!(text_of(&result).contains("Unknown action"));
}

#[tokio::test]
#[serial]
async fn test_capability_enable_unknown_and_disable_idempotent() {
	let config = test_config();

	// enable without a name
	let result = execute_capability_command(&cap_call(serde_json::json!({"action": "enable"})), &config)
		.await
		.expect("dispatch");
	assert!(is_err(&result));
	assert!(text_of(&result).contains("name"));

	// enable a capability no tap provides
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "__captest_nonexistent"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(is_err(&result));
	assert!(text_of(&result).contains("not found"));

	// disable of an inactive capability is an idempotent success
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "disable", "name": "__captest_nonexistent"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "got: {}", text_of(&result));
	assert!(text_of(&result).contains("not active"));
}

#[tokio::test]
#[serial]
async fn test_capability_list_answers() {
	let config = test_config();
	// Contents depend on installed taps — only the contract matters: the
	// command answers rather than erroring or hanging.
	let result = execute_capability_command(&cap_call(serde_json::json!({"action": "list"})), &config)
		.await
		.expect("dispatch");
	assert!(!is_err(&result), "got: {}", text_of(&result));
	assert!(!text_of(&result).is_empty());
}

#[tokio::test]
#[serial]
async fn test_capability_discover_arms() {
	let config = test_config();

	// discover without intent → validation error
	let result = execute_capability_command(&cap_call(serde_json::json!({"action": "discover"})), &config)
		.await
		.expect("dispatch");
	assert!(is_err(&result));
	assert!(text_of(&result).contains("intent"));

	// With an intent it must answer (match set depends on installed taps)
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "discover", "intent": "review some rust code"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "got: {}", text_of(&result));
}

#[tokio::test]
#[serial]
async fn test_load_env_capabilities_reports_failures_per_name() {
	let config = test_config();

	// Unset: early return, no events
	std::env::remove_var("OCTOMIND_CAPABILITIES");
	let events = std::sync::Mutex::new(Vec::new());
	let cb = |e: EnvCapabilityProgress| {
		events.lock().unwrap().push(e);
	};
	load_env_capabilities(&config, Some(&cb)).await;
	assert!(events.lock().unwrap().is_empty());

	// Two bogus names (plus junk whitespace): a Starting event with both,
	// then a failed Completed per name — never an abort.
	std::env::set_var("OCTOMIND_CAPABILITIES", "__envcap_nonexistent, ,__envcap_other");
	load_env_capabilities(&config, Some(&cb)).await;
	std::env::remove_var("OCTOMIND_CAPABILITIES");

	let events = events.into_inner().unwrap();
	let mut starting_names = Vec::new();
	let mut completions = Vec::new();
	for e in events {
		match e {
			EnvCapabilityProgress::Starting { capabilities } => starting_names = capabilities,
			EnvCapabilityProgress::Completed { capability, success } => completions.push((capability, success)),
		}
	}
	assert_eq!(
		starting_names,
		vec!["__envcap_nonexistent".to_string(), "__envcap_other".to_string()]
	);
	assert_eq!(completions.len(), 2, "{completions:?}");
	assert!(
		completions.iter().all(|(_, success)| !success),
		"bogus capabilities must fail: {completions:?}"
	);
}

// ---------------------------------------------------------------------------
// Sandboxed tap fixtures — the data dir is a temp dir carrying
// a local tap, so enable/disable/list run against fixture capabilities only,
// never against whatever taps happen to be installed on this machine.
// ---------------------------------------------------------------------------

struct CapSandbox {
	_data: SharedDataDir,
	dir: std::path::PathBuf,
}

impl CapSandbox {
	fn new(_tag: &str) -> Self {
		let data = SharedDataDir::new();
		let dir = data.path().to_path_buf();
		let tap_root = dir.join("taps").join("captest").join("octomind-tap");
		std::fs::create_dir_all(tap_root.join("capabilities")).expect("tap capabilities dir");
		std::fs::write(
			dir.join("taps.toml"),
			format!(
				"[[taps]]\nname = \"captest/tap\"\nlocal_path = {}\n",
				toml::Value::String(tap_root.to_string_lossy().into_owned())
			),
		)
		.expect("write taps.toml");
		Self { _data: data, dir }
	}

	/// Install a fixture capability: `config.toml` (triggers/domains) plus a
	/// `default.toml` provider body (servers/deps/allowed_tools).
	fn cap(&self, name: &str, config_toml: &str, provider_toml: &str) {
		let cap_dir = self
			.dir
			.join("taps")
			.join("captest")
			.join("octomind-tap")
			.join("capabilities")
			.join(name);
		std::fs::create_dir_all(&cap_dir).expect("cap dir");
		std::fs::write(cap_dir.join("config.toml"), config_toml).expect("config.toml");
		std::fs::write(cap_dir.join("default.toml"), provider_toml).expect("provider.toml");
	}

	fn tap_root(&self) -> std::path::PathBuf {
		self.dir.join("taps").join("captest").join("octomind-tap")
	}
}

/// Fixture set. `captest-static`'s server must be pushed into the role config
/// by the test (static-server branch). `captest-dynamic` uses a builtin server
/// NOT in the config, so its enable fails deterministically — builtin servers
/// are rejected by `get_server_functions` without any connection attempt.
/// `captest-envgate`'s stdio command points at a nonexistent binary, so once
/// the env gate passes, enable still fails fast (spawn error, no network).
fn install_fixture_caps(sb: &CapSandbox) {
	sb.cap(
		"captest-static",
		"triggers = [\"use the static cap\", \"second trigger\", \"third trigger\", \"fourth trigger\"]\n",
		"[[mcp.servers]]\nname = \"captest-static-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n\n[roles.mcp]\nallowed_tools = [\"captest-static-srv:tool_alpha\"]\n",
	);
	sb.cap(
		"captest-dynamic",
		"triggers = [\"use the dynamic cap\"]\n",
		"[[mcp.servers]]\nname = \"captest-dyn-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n",
	);
	sb.cap(
		"captest-envgate",
		"triggers = [\"use the env cap\"]\n",
		"[[mcp.servers]]\nname = \"captest-env-srv\"\ntype = \"stdio\"\ncommand = \"captest-no-such-binary\"\nargs = []\ntimeout_seconds = 5\ntools = []\nenv = { API_KEY = \"{{ENV:CAPTEST_MISSING_KEY}}\" }\n",
	);
	sb.cap(
		"captest-domain",
		"triggers = [\"use the domain cap\"]\ndomains = [\"medical\"]\n",
		"[[mcp.servers]]\nname = \"captest-domain-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n",
	);
	sb.cap("captest-empty", "triggers = [\"use the empty cap\"]\n", "");
	sb.cap(
		"captest-deps-ok",
		"triggers = [\"install the deps cap\"]\n",
		"[deps]\nrequire = [\"captest/tool\"]\n",
	);
	sb.cap(
		"captest-deps-missing",
		"triggers = [\"install the missing deps cap\"]\n",
		"[deps]\nrequire = [\"ghost/tool\"]\n",
	);
	let deps_dir = sb.tap_root().join("deps").join("captest");
	std::fs::create_dir_all(&deps_dir).expect("deps dir");
	std::fs::write(deps_dir.join("tool.sh"), "#!/bin/sh\nexit 0\n").expect("dep script");
}

fn seed_cap(name: &str, server: &str, tools: &[&str], age_secs: u64) {
	registry().write().unwrap().insert(
		name.to_string(),
		CapState {
			server_tools: vec![(server.to_string(), tools.iter().map(|t| t.to_string()).collect())],
			last_used: Some(std::time::Instant::now() - std::time::Duration::from_secs(age_secs)),
		},
	);
}

fn clear_seeded_caps(names: &[&str]) {
	let caps = registry();
	let mut reg = caps.write().unwrap();
	for n in names {
		reg.remove(*n);
	}
}

/// The active-capability registry is process-global; a test that seeds or
/// activates caps must start from a clean slate or it inherits entries
/// leaked by whichever test ran before it (a failed assert skips cleanup).
/// Only OUR `captest-*` entries are dropped: other test modules share this
/// registry WITHOUT #[serial], so a full clear would race their entries.
/// Activation also installs the capability's tool grants in the process-global
/// runtime overlay, which only `clear_capability_extras` removes, so every
/// dropped name loses its overlay entry here too.
fn reset_registry() {
	let dropped: Vec<String> = {
		let caps = registry();
		let mut reg = caps.write().unwrap();
		let dropped = reg
			.keys()
			.filter(|name| name.starts_with("captest-"))
			.cloned()
			.collect();
		reg.retain(|name, _| !name.starts_with("captest-"));
		dropped
	};
	for name in &dropped {
		crate::config::runtime_overlay::clear_capability_extras(name);
	}
}

/// Drops this test's registry entries and dynamic servers when the test ends,
/// panic or not: a failed assertion must not leak state into the next test.
struct RegistryGuard;

impl Drop for RegistryGuard {
	fn drop(&mut self) {
		reset_registry();
		crate::mcp::runtime::dynamic::clear_all();
	}
}

/// `active_count()` counts foreign entries too: other test modules share this
/// registry WITHOUT #[serial] (see `reset_registry`), so a concurrent test can
/// add an entry mid-flight. Count only our `captest-*` namespace.
fn captest_active_count() -> usize {
	registry()
		.read()
		.unwrap()
		.keys()
		.filter(|name| name.starts_with("captest-"))
		.count()
}

#[tokio::test]
#[serial]
async fn test_capability_enable_static_server_extends_overlay() {
	let sb = CapSandbox::new("static");
	install_fixture_caps(&sb);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let mut config = test_config();
	config.mcp.servers.push(crate::config::McpServerConfig::builtin(
		"captest-static-srv",
		30,
		vec![],
	));

	// The enable path overlays capability tools onto the INITIALIZED tool
	// map; in a filtered run nothing initializes it first, so do it here.
	crate::mcp::tool_map::initialize_tool_map(&config)
		.await
		.expect("init tool map");

	// Enable: static branch registers the cap's bare tool names in the global
	// tool map and records an overlay entry.
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-static"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "enable failed: {}", text_of(&result));
	let msg = text_of(&result);
	assert!(msg.contains("Activated 1 server(s): captest-static-srv"), "got: {msg}");
	assert!(msg.contains("Tools available: tool_alpha"), "got: {msg}");
	assert!(is_active("captest-static"));
	assert!(crate::mcp::tool_map::get_server_for_tool("tool_alpha").is_some());

	// Second enable is an idempotent no-op.
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-static"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(text_of(&result).contains("already active"));

	// Disable: the server is static-owned, so it is stripped (tool map +
	// overlay) but NOT shut down — refcount-style protection for role servers.
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "disable", "name": "captest-static"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "disable failed: {}", text_of(&result));
	assert!(text_of(&result).contains("Fully shut down 0 server(s)"));
	assert!(!is_active("captest-static"));
	assert!(crate::mcp::tool_map::get_server_for_tool("tool_alpha").is_none());

	crate::mcp::runtime::dynamic::clear_all();
}

/// A glob grant (`orchestration:*`) on a static server the role restricts —
/// interactive sessions keep only schedule/monitor — must expand to the
/// server's real tool names: `tap` becomes routable and reaches the model's
/// function list, and no tool literally named `*` is registered.
#[tokio::test]
#[serial]
async fn test_capability_enable_static_glob_grant_exposes_real_tools() {
	let sb = CapSandbox::new("static-glob");
	sb.cap(
		"captest-static-glob",
		"triggers = [\"use the static glob cap\"]\n",
		"[[mcp.servers]]\nname = \"orchestration\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n\n[roles.mcp]\nallowed_tools = [\"orchestration:*\"]\n",
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let mut config = test_config();
	config.mcp.servers.retain(|s| s.name() != "orchestration");
	config.mcp.servers.push(crate::config::McpServerConfig::builtin(
		"orchestration",
		30,
		vec!["schedule".to_string(), "monitor".to_string()],
	));
	crate::mcp::tool_map::initialize_tool_map(&config)
		.await
		.expect("init tool map");
	assert!(crate::mcp::tool_map::get_server_for_tool("tap").is_none());

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-static-glob"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "enable failed: {}", text_of(&result));
	assert!(crate::mcp::tool_map::get_server_for_tool("tap").is_some());
	assert!(crate::mcp::tool_map::get_server_for_tool("*").is_none());
	let names: Vec<String> = crate::mcp::get_available_functions(&config)
		.await
		.into_iter()
		.map(|f| f.name)
		.collect();
	assert!(
		names.contains(&"tap".to_string()),
		"tap must reach the model: {names:?}"
	);

	// Disable strips only the cap's grant; role-owned tools stay routable.
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "disable", "name": "captest-static-glob"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "disable failed: {}", text_of(&result));
	assert!(crate::mcp::tool_map::get_server_for_tool("tap").is_none());
	assert!(crate::mcp::tool_map::get_server_for_tool("schedule").is_some());

	crate::mcp::runtime::dynamic::clear_all();
}

#[tokio::test]
#[serial]
async fn test_capability_enable_dynamic_builtin_fails_cleanly() {
	let sb = CapSandbox::new("dynamic");
	install_fixture_caps(&sb);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-dynamic"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(
		is_err(&result),
		"builtin dynamic enable must fail: {}",
		text_of(&result)
	);
	assert!(
		text_of(&result).contains("Failed to enable server 'captest-dyn-srv'"),
		"got: {}",
		text_of(&result)
	);
	assert!(!is_active("captest-dynamic"));

	crate::mcp::runtime::dynamic::clear_all();
}

#[tokio::test]
#[serial]
async fn test_capability_enable_deps_paths() {
	let sb = CapSandbox::new("deps");
	install_fixture_caps(&sb);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();

	// Deps-only cap with a working installer script: activation IS the install.
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-deps-ok"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "deps enable failed: {}", text_of(&result));
	assert!(text_of(&result).contains("Installed deps: captest/tool"));
	assert!(is_active("captest-deps-ok"));

	// Deps-only cap pointing at a missing script: structured error, not active.
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-deps-missing"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(is_err(&result));
	assert!(text_of(&result).contains("Failed to install deps"));
	assert!(!is_active("captest-deps-missing"));

	clear_seeded_caps(&["captest-deps-ok"]);
	crate::mcp::runtime::dynamic::clear_all();
}

#[tokio::test]
#[serial]
async fn test_capability_env_gate_blocks_then_passes() {
	let sb = CapSandbox::new("envgate");
	install_fixture_caps(&sb);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();
	let env = EnvGuard::new(&["CAPTEST_MISSING_KEY"]);
	std::env::remove_var("CAPTEST_MISSING_KEY");

	// Gate closed: activation refused before any server work.
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-envgate"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(is_err(&result));
	assert!(
		text_of(&result).contains("requires env vars: CAPTEST_MISSING_KEY"),
		"got: {}",
		text_of(&result)
	);
	assert!(!is_active("captest-envgate"));

	// Gate open: activation proceeds past the gate (and then fails on the
	// unconnectable server — a DIFFERENT error, proving the gate passed).
	std::env::set_var("CAPTEST_MISSING_KEY", "set-for-test");
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-envgate"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(is_err(&result));
	assert!(
		text_of(&result).contains("Failed to enable server 'captest-env-srv'"),
		"got: {}",
		text_of(&result)
	);
	drop(env);

	crate::mcp::runtime::dynamic::clear_all();
}

#[tokio::test]
#[serial]
async fn test_capability_domain_gate_blocks_foreign_domain() {
	let sb = CapSandbox::new("domain");
	install_fixture_caps(&sb);
	reset_registry();
	let config = test_config();

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-domain"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(is_err(&result));
	assert!(
		text_of(&result).contains("bound to domains"),
		"got: {}",
		text_of(&result)
	);
	assert!(!is_active("captest-domain"));
}

#[tokio::test]
#[serial]
async fn test_capability_empty_cap_is_an_error() {
	let sb = CapSandbox::new("empty");
	install_fixture_caps(&sb);
	reset_registry();
	let config = test_config();

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-empty"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(is_err(&result));
	assert!(text_of(&result).contains("nothing to activate"));
}

#[tokio::test]
#[serial]
async fn test_capability_disable_shared_server_refcounting() {
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();
	// Register the shared server in the dynamic registry so the kill path
	// finds it (a builtin config passes register validation without spawning).
	crate::mcp::runtime::dynamic::register_server(crate::config::McpServerConfig::builtin(
		"captest-shared-srv",
		30,
		vec![],
	))
	.expect("register shared server");

	// Two caps own disjoint tool sets on the same server.
	seed_cap("captest-share-a", "captest-shared-srv", &["tool_a"], 100);
	seed_cap("captest-share-b", "captest-shared-srv", &["tool_b"], 50);

	// Disable A: B still references the server → strip-only, no shutdown.
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "disable", "name": "captest-share-a"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "disable a failed: {}", text_of(&result));
	assert!(text_of(&result).contains("Fully shut down 0 server(s)"));
	assert!(!is_active("captest-share-a"));
	assert!(is_active("captest-share-b"));

	// Disable B: last reference, not static-owned → full shutdown.
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "disable", "name": "captest-share-b"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "disable b failed: {}", text_of(&result));
	assert!(text_of(&result).contains("Fully shut down 1 server(s): captest-shared-srv"));
	assert!(!is_active("captest-share-b"));
	// The server stays registered (disabled) — removal is `remove`, not disable.
	assert!(crate::mcp::runtime::dynamic::is_dynamic("captest-shared-srv"));
	assert!(crate::mcp::runtime::dynamic::list_servers()
		.iter()
		.any(|(n, _, e)| n == "captest-shared-srv" && !e));

	crate::mcp::runtime::dynamic::clear_all();
}

#[tokio::test]
#[serial]
async fn test_capability_disable_failure_reinserts_cap_for_retry() {
	// A mid-plan disable failure must re-insert the original cap state so
	// the user can retry; partially stripped servers are restored by
	// retrying enable (enable re-applies overlay + tools).
	let config = test_config();
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	seed_cap("captest-ghost", "captest-ghost-srv", &["tool_g"], 1);

	// The cap's server is not registered → the plan fails mid-loop.
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "disable", "name": "captest-ghost"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(is_err(&result));
	assert!(text_of(&result).contains("Failed to disable server 'captest-ghost-srv'"));
	assert!(
		is_active("captest-ghost"),
		"failed disable must keep the cap active for retry"
	);

	// Register the server so the retry takes the success path end-to-end.
	crate::mcp::runtime::dynamic::register_server(crate::config::McpServerConfig::builtin(
		"captest-ghost-srv",
		30,
		vec![],
	))
	.expect("register ghost server");

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "disable", "name": "captest-ghost"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "retry disable failed: {}", text_of(&result));
	assert!(!is_active("captest-ghost"));

	clear_seeded_caps(&["captest-ghost"]);
	crate::mcp::runtime::dynamic::clear_all();
}

#[tokio::test]
#[serial]
async fn fifth_capability_preserves_script_tools_only_in_code_mode() {
	let sb = CapSandbox::new("mode");
	install_fixture_caps(&sb);
	let (url, mut child) = crate::mcp::mod_tests::spawn_fake_http_server("cap-mode").await;
	sb.cap(
		"captest-echo",
		"triggers = [\"echo text\"]",
		&format!(
			"[[mcp.servers]]\nname = \"probe\"\ntype = \"http\"\nurl = \"{url}\"\ntimeout_seconds = 10\ntools = []"
		),
	);
	for name in ["captest-b", "captest-c", "captest-d"] {
		sb.cap(
			name,
			"triggers = [\"install tools\"]",
			"[deps]\nrequire = [\"captest/tool\"]",
		);
	}

	for code_mode in [true, false] {
		let mut config = test_config();
		config.mcp.code_mode = code_mode;
		config.mcp_response_tokens_threshold = 1;
		config.mcp.servers = vec![crate::config::McpServerConfig::builtin("core", 30, vec![])];
		let sid = format!("cap-mode-{}", uuid::Uuid::new_v4());
		crate::session::context::with_session_id(sid.clone(), async {
			crate::session::context::init_session_services("assistant", Default::default());
			crate::mcp::tool_map::initialize_tool_map(&config).await.unwrap();
			for name in ["captest-echo", "captest-b", "captest-c", "captest-d"] {
				let enabled = handle_enable(&cap_call(serde_json::json!({"name": name})), &config)
					.await
					.unwrap();
				assert!(!is_err(&enabled), "{}", text_of(&enabled));
			}
			let (tool, params) = if code_mode {
				(
					"code",
					serde_json::json!({"script": "return await probe.echo({text: 'retained'})"}),
				)
			} else {
				("echo", serde_json::json!({"text": "retained"}))
			};
			let mut call = cap_call(params);
			call.tool_name = tool.into();
			if !code_mode {
				// A real dispatch protects the oldest capability, making B the LRU.
				let (result, _) = crate::mcp::execute_tool_call(&call, &config, None).await.unwrap();
				assert!(!is_err(&result), "{}", text_of(&result));
			}
			activate_capability_inline("captest-deps-ok", &config).await.unwrap();
			assert_eq!(is_active("captest-b"), code_mode);
			assert_eq!(active_count(), if code_mode { 5 } else { 4 });
			if code_mode {
				let model = crate::mcp::get_model_functions(&config).await;
				assert!(model.iter().any(|f| f.name == "search_tools"));
				assert!(!model.iter().any(|f| f.name == "echo"));
			}
			let (result, _) = crate::mcp::execute_tool_call(&call, &config, None).await.unwrap();
			assert!(
				!is_err(&result) && text_of(&result).contains("retained"),
				"{}",
				text_of(&result)
			);
			assert_eq!(
				registry().read().unwrap()["captest-echo"].last_used.is_none(),
				code_mode
			);
			let disabled = handle_disable(&cap_call(serde_json::json!({"name": "captest-echo"})), &config)
				.await
				.unwrap();
			assert!(!is_err(&disabled), "{}", text_of(&disabled));
			assert!(crate::mcp::tool_map::get_server_for_tool("echo").is_none());
		})
		.await;
		crate::session::context::cleanup_session(&sid);
		crate::mcp::client::disconnect("probe");
		crate::mcp::server::clear_function_cache_for_server("probe");
	}
	child.kill().await.unwrap();
}

#[tokio::test]
#[serial]
async fn test_capability_lru_eviction_on_enable() {
	let sb = CapSandbox::new("lru");
	install_fixture_caps(&sb);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let mut config = test_config();
	config.mcp.code_mode = false;
	config.mcp.servers.push(crate::config::McpServerConfig::builtin(
		"captest-static-srv",
		30,
		vec![],
	));

	// Fill the registry to the soft cap with staggered ages.
	seed_cap("captest-lru-a", "captest-lru-a-srv", &["t_a"], 400);
	seed_cap("captest-lru-b", "captest-lru-b-srv", &["t_b"], 300);
	seed_cap("captest-lru-c", "captest-lru-c-srv", &["t_c"], 200);
	seed_cap("captest-lru-d", "captest-lru-d-srv", &["t_d"], 100);

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-static"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "enable failed: {}", text_of(&result));

	// The oldest cap was evicted; the rest plus the newcomer remain.
	assert!(!is_active("captest-lru-a"), "LRU entry must be evicted");
	assert!(is_active("captest-lru-b"));
	assert!(is_active("captest-lru-c"));
	assert!(is_active("captest-lru-d"));
	assert!(is_active("captest-static"));
	assert_eq!(captest_active_count(), 4);

	clear_seeded_caps(&["captest-lru-b", "captest-lru-c", "captest-lru-d", "captest-static"]);
	crate::mcp::runtime::dynamic::clear_all();
}

#[tokio::test]
#[serial]
async fn test_touch_capability_for_server_protects_from_eviction() {
	let sb = CapSandbox::new("touch");
	install_fixture_caps(&sb);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let mut config = test_config();
	config.mcp.code_mode = false;
	config.mcp.servers.push(crate::config::McpServerConfig::builtin(
		"captest-static-srv",
		30,
		vec![],
	));

	seed_cap("captest-lru-a", "captest-lru-a-srv", &["t_a"], 400);
	seed_cap("captest-lru-b", "captest-lru-b-srv", &["t_b"], 300);
	seed_cap("captest-lru-c", "captest-lru-c-srv", &["t_c"], 200);
	seed_cap("captest-lru-d", "captest-lru-d-srv", &["t_d"], 100);

	// Touch the oldest cap's server: its last_used bumps to now, so the
	// second-oldest becomes the eviction victim.
	touch_capability_for_server("captest-lru-a-srv");

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-static"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "enable failed: {}", text_of(&result));

	assert!(is_active("captest-lru-a"), "touched cap must survive eviction");
	assert!(!is_active("captest-lru-b"), "next-oldest must be evicted instead");
	assert_eq!(captest_active_count(), 4);

	clear_seeded_caps(&["captest-lru-a", "captest-lru-c", "captest-lru-d", "captest-static"]);
	crate::mcp::runtime::dynamic::clear_all();
}

#[tokio::test]
#[serial]
async fn test_capability_list_markers_and_triggers_preview() {
	let sb = CapSandbox::new("list");
	install_fixture_caps(&sb);
	let config = test_config();
	reset_registry();
	mark_active("captest-static", vec![], config.mcp.code_mode);

	let result = execute_capability_command(&cap_call(serde_json::json!({"action": "list"})), &config)
		.await
		.expect("dispatch");
	assert!(!is_err(&result));
	let msg = text_of(&result);
	// The domain-bound fixture cap is filtered out (no session domain here),
	// so 6 of the 7 installed caps are listed.
	assert!(msg.contains("Installed capabilities (6)"), "got: {msg}");
	assert!(msg.contains("- [active] captest-static"), "got: {msg}");
	assert!(msg.contains("- [missing env] captest-envgate"), "got: {msg}");
	assert!(msg.contains("(missing env: CAPTEST_MISSING_KEY)"), "got: {msg}");
	// 4 triggers → preview shows the first 3 quoted plus the ellipsis suffix.
	assert!(
		msg.contains("\"use the static cap\", \"second trigger\", \"third trigger\", …"),
		"got: {msg}"
	);

	clear_seeded_caps(&["captest-static"]);
}

#[tokio::test]
#[serial]
async fn test_capability_list_and_discover_empty_tap_set() {
	let _sb = CapSandbox::new("nocaps");
	// No fixture caps installed — only the sandbox's (nonexistent) default tap.
	let config = test_config();

	let result = execute_capability_command(&cap_call(serde_json::json!({"action": "list"})), &config)
		.await
		.expect("dispatch");
	assert!(!is_err(&result));
	assert_eq!(text_of(&result), "No capabilities installed in any tap.");

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "discover", "intent": "anything"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result));
	assert!(text_of(&result).contains("No capabilities installed in any tap."));
}

#[test]
#[serial]
fn test_check_env_readiness_matrix() {
	let env = EnvGuard::new(&["CAPTEST_ENV_KEY"]);

	std::env::remove_var("CAPTEST_ENV_KEY");
	assert_eq!(
		check_env_readiness(&["CAPTEST_ENV_KEY".to_string()]),
		Err(vec!["CAPTEST_ENV_KEY".to_string()])
	);

	std::env::set_var("CAPTEST_ENV_KEY", "");
	assert_eq!(
		check_env_readiness(&["CAPTEST_ENV_KEY".to_string()]),
		Err(vec!["CAPTEST_ENV_KEY".to_string()])
	);

	std::env::set_var("CAPTEST_ENV_KEY", "value");
	assert_eq!(check_env_readiness(&["CAPTEST_ENV_KEY".to_string()]), Ok(()));
	assert_eq!(check_env_readiness(&[]), Ok(()));
	drop(env);
}

#[test]
#[serial]
fn test_domain_availability_rules() {
	// Universal caps (empty domains) are available everywhere, including
	// when no session domain is set.
	assert!(crate::agent::registry::cap_available_in_domain(&[], "medical"));
	assert!(crate::agent::registry::cap_available_in_domain(&[], ""));
	// Domain-bound caps require an exact domain match.
	assert!(crate::agent::registry::cap_available_in_domain(
		&["medical".to_string()],
		"medical"
	));
	assert!(!crate::agent::registry::cap_available_in_domain(
		&["medical".to_string()],
		"developer"
	));
	// Out-of-session (no domain context): only universal caps survive.
	assert!(!crate::agent::registry::cap_available_in_domain(
		&["medical".to_string()],
		""
	));
	// The private wrapper mirrors the rule against the session domain.
	assert!(cap_in_current_domain(&[]));
	assert!(!cap_in_current_domain(&["medical".to_string()]));
}

#[tokio::test]
#[serial]
async fn test_activate_capability_inline_mirrors_handle_enable() {
	let sb = CapSandbox::new("inline");
	install_fixture_caps(&sb);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();

	// Already active → idempotent empty result.
	mark_active("captest-dynamic", vec![], config.mcp.code_mode);
	let activated = activate_capability_inline("captest-dynamic", &config).await;
	assert_eq!(activated.unwrap(), Vec::<String>::new());

	// Env gate → anyhow error naming the missing var.
	let err = activate_capability_inline("captest-envgate", &config)
		.await
		.unwrap_err();
	assert!(err.to_string().contains("requires env vars"));

	// Empty cap → anyhow error.
	let err = activate_capability_inline("captest-empty", &config).await.unwrap_err();
	assert!(err.to_string().contains("no [[mcp.servers]] and no [deps]"));

	// Deps-only success → marked active, empty server list.
	let activated = activate_capability_inline("captest-deps-ok", &config).await;
	assert_eq!(activated.unwrap(), Vec::<String>::new());
	assert!(is_active("captest-deps-ok"));

	clear_seeded_caps(&["captest-dynamic", "captest-deps-ok"]);
	crate::mcp::runtime::dynamic::clear_all();
}

#[test]
#[serial]
fn test_list_active_names_is_sorted() {
	reset_registry();
	seed_cap("captest-names-c", "captest-names-srv", &["t"], 1);
	seed_cap("captest-names-a", "captest-names-srv", &["t"], 1);
	seed_cap("captest-names-b", "captest-names-srv", &["t"], 1);

	// Foreign entries can appear mid-flight (see `captest_active_count`): compare only our `captest-names-*` namespace.
	let names: Vec<String> = list_active_names()
		.into_iter()
		.filter(|n| n.starts_with("captest-names-"))
		.collect();
	assert_eq!(
		names,
		vec![
			"captest-names-a".to_string(),
			"captest-names-b".to_string(),
			"captest-names-c".to_string()
		]
	);

	clear_seeded_caps(&["captest-names-a", "captest-names-b", "captest-names-c"]);
}
#[tokio::test]
#[serial]
async fn test_capability_disable_requires_name() {
	let config = test_config();

	let result = execute_capability_command(&cap_call(serde_json::json!({"action": "disable"})), &config)
		.await
		.expect("dispatch");
	assert!(is_err(&result));
	assert!(text_of(&result).contains("name"));
}

#[tokio::test]
#[serial]
async fn test_capability_enable_static_without_filter_reports_all_tools() {
	let sb = CapSandbox::new("staticall");
	sb.cap(
		"captest-staticall",
		"triggers = [\"use the staticall cap\"]\n",
		// No [roles.mcp] allowed_tools: the static branch gets no bare tool
		// names, so the summary must say "all tools" instead of "none".
		"[[mcp.servers]]\nname = \"captest-staticall-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n",
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let mut config = test_config();
	config.mcp.servers.push(crate::config::McpServerConfig::builtin(
		"captest-staticall-srv",
		30,
		vec![],
	));
	crate::mcp::tool_map::initialize_tool_map(&config)
		.await
		.expect("init tool map");

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-staticall"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "enable failed: {}", text_of(&result));
	let msg = text_of(&result);
	assert!(
		msg.contains("Activated 1 server(s): captest-staticall-srv"),
		"got: {msg}"
	);
	assert!(msg.contains("all tools the server exposes"), "got: {msg}");
	assert!(is_active("captest-staticall"));

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "disable", "name": "captest-staticall"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "disable failed: {}", text_of(&result));
	assert!(!is_active("captest-staticall"));

	crate::mcp::runtime::dynamic::clear_all();
}

#[tokio::test]
#[serial]
async fn test_auto_activate_gates_before_matching() {
	let config = test_config();

	// System-managed content is never a user intent.
	let activated =
		auto_activate_capabilities_for_intent("<instructions>internal steering</instructions>", &config).await;
	assert!(activated.is_empty());

	// Too little signal to score.
	let activated = auto_activate_capabilities_for_intent("ok", &config).await;
	assert!(activated.is_empty());

	// No inactive candidates at all: the only installed cap is already active.
	{
		let sb = CapSandbox::new("autone");
		sb.cap(
			"captest-solo",
			"triggers = [\"use the solo cap\"]\n",
			"[[mcp.servers]]\nname = \"captest-solo-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n",
		);
		reset_registry();
		seed_cap("captest-solo", "captest-solo-srv", &[], 0);
		let activated = auto_activate_capabilities_for_intent("please use the solo cap right now", &config).await;
		assert!(activated.is_empty());
		reset_registry();
	}

	// Env-gated caps are filtered out of the inactive set before matching,
	// leaving no candidates — deterministic without any embedding model.
	{
		let sb = CapSandbox::new("autogate");
		// Only the env-gated cap: after the env filter the inactive set is
		// empty, so the function returns before any trigger/embedding work.
		sb.cap(
			"captest-envgate",
			"triggers = [\"use the env cap\"]\n",
			"[[mcp.servers]]\nname = \"captest-env-srv\"\ntype = \"stdio\"\ncommand = \"captest-no-such-binary\"\nargs = []\ntimeout_seconds = 5\ntools = []\nenv = { API_KEY = \"{{ENV:CAPTEST_MISSING_KEY}}\" }\n",
		);
		reset_registry();
		let activated = auto_activate_capabilities_for_intent("use the env cap right now please", &config).await;
		assert!(activated.is_empty());
		assert!(!is_active("captest-envgate"));
		reset_registry();
	}
}

#[tokio::test]
#[serial]
async fn test_load_env_capabilities_success_and_idempotent() {
	let sb = CapSandbox::new("envok");
	install_fixture_caps(&sb);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();
	let _env = EnvGuard::new(&["OCTOMIND_CAPABILITIES"]);

	// A deps-only cap activates for real: Starting + Completed(true).
	std::env::set_var("OCTOMIND_CAPABILITIES", "captest-deps-ok");
	let events = std::sync::Mutex::new(Vec::new());
	let cb = |e: EnvCapabilityProgress| {
		events.lock().unwrap().push(e);
	};
	load_env_capabilities(&config, Some(&cb)).await;
	assert!(is_active("captest-deps-ok"));

	// Already-active caps short-circuit to Completed(true) without re-enabling.
	load_env_capabilities(&config, Some(&cb)).await;
	assert!(is_active("captest-deps-ok"));

	let events = events.into_inner().unwrap();
	let starts = events
		.iter()
		.filter(|e| matches!(e, EnvCapabilityProgress::Starting { .. }))
		.count();
	let completions: Vec<(String, bool)> = events
		.into_iter()
		.filter_map(|e| match e {
			EnvCapabilityProgress::Completed { capability, success } => Some((capability, success)),
			_ => None,
		})
		.collect();
	assert_eq!(starts, 2, "one Starting per run");
	assert_eq!(completions.len(), 2, "{completions:?}");
	assert!(completions.iter().all(|(name, ok)| name == "captest-deps-ok" && *ok));

	reset_registry();
	crate::mcp::runtime::dynamic::clear_all();
}

/// One `octomind server` process hosts every session on a machine. A capability
/// one session activated must not read as active in the next, or that session's
/// env load skips it and it never gets the capability's tools.
#[tokio::test]
#[serial]
async fn test_env_capabilities_load_for_every_session_on_the_process() {
	let sb = CapSandbox::new("envsess");
	install_fixture_caps(&sb);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();
	let _env = EnvGuard::new(&["OCTOMIND_CAPABILITIES"]);
	std::env::set_var("OCTOMIND_CAPABILITIES", "captest-deps-ok");

	let sessions = ["captest-session-a", "captest-session-b"];
	for sid in sessions {
		crate::session::context::with_session_id(sid.to_string(), async {
			assert!(
				!is_active("captest-deps-ok"),
				"{sid} inherited another session's activation"
			);
			load_env_capabilities(&config, None).await;
			assert!(is_active("captest-deps-ok"), "{sid} did not get the env capability");
		})
		.await;
	}
	assert!(
		!is_active("captest-deps-ok"),
		"a session's activation leaked into the process scope"
	);

	for sid in sessions {
		clear_session_capabilities(sid);
	}
	crate::mcp::runtime::dynamic::clear_all();
}

#[tokio::test]
#[serial]
async fn test_activate_capability_inline_branches() {
	let sb = CapSandbox::new("inline");
	install_fixture_caps(&sb);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();

	// Already active: idempotent empty success.
	seed_cap("captest-static", "captest-static-srv", &["tool_alpha"], 0);
	let activated = activate_capability_inline("captest-static", &config)
		.await
		.expect("already-active is Ok");
	assert!(activated.is_empty());

	// Env gate: hard error naming the capability.
	let err = activate_capability_inline("captest-envgate", &config)
		.await
		.expect_err("env gate must bail");
	assert!(err.to_string().contains("requires env vars"));

	// Empty cap: neither servers nor deps.
	let err = activate_capability_inline("captest-empty", &config)
		.await
		.expect_err("empty cap must bail");
	assert!(err.to_string().contains("no [[mcp.servers]] and no [deps]"));

	// Deps-only cap: activation is the install, no servers come back.
	let activated = activate_capability_inline("captest-deps-ok", &config)
		.await
		.expect("deps-only activates");
	assert!(activated.is_empty());
	assert!(is_active("captest-deps-ok"));

	reset_registry();
	crate::mcp::runtime::dynamic::clear_all();
}

// ---------------------------------------------------------------------------
// Wave-1 coverage additions: env markers in `list`, broken-tap enumeration
// failures, non-fatal LRU eviction, env-capability output modes, and the
// auto-activation pipeline gates.
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn test_capability_list_marks_missing_env() {
	let sb = CapSandbox::new("listenv");
	install_fixture_caps(&sb);
	reset_registry();
	crate::mcp::runtime::dynamic::clear_all();
	let _env = EnvGuard::new(&["CAPTEST_MISSING_KEY"]);
	std::env::remove_var("CAPTEST_MISSING_KEY");

	let config = test_config();
	let result = execute_capability_command(&cap_call(serde_json::json!({"action": "list"})), &config)
		.await
		.expect("dispatch");
	assert!(!is_err(&result), "got: {}", text_of(&result));
	assert!(
		text_of(&result).contains("[missing env] captest-envgate"),
		"missing-env marker absent: {}",
		text_of(&result)
	);
	assert!(
		text_of(&result).contains("(missing env: CAPTEST_MISSING_KEY)"),
		"env note absent: {}",
		text_of(&result)
	);

	reset_registry();
}

#[tokio::test]
#[serial]
async fn test_capability_enumeration_fails_when_taps_broken() {
	let data = SharedDataDir::new();
	let dir = data.path().to_path_buf();
	std::fs::write(dir.join("taps.toml"), "not valid toml [[[").expect("broken taps.toml");

	let config = test_config();

	// `list` surfaces the enumeration failure as an error value.
	let result = execute_capability_command(&cap_call(serde_json::json!({"action": "list"})), &config)
		.await
		.expect("dispatch");
	assert!(is_err(&result));
	assert!(
		text_of(&result).contains("Failed to enumerate capabilities"),
		"got: {}",
		text_of(&result)
	);

	// `discover` fails the same way instead of hanging or panicking.
	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "discover", "intent": "review some rust code"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(is_err(&result));
	assert!(
		text_of(&result).contains("Failed to enumerate capabilities"),
		"got: {}",
		text_of(&result)
	);

	// Auto-activation degrades to a silent no-op, never an error.
	let activated = auto_activate_capabilities_for_intent("review some rust code", &config).await;
	assert!(activated.is_empty());

	let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
#[serial]
async fn test_lru_eviction_disable_failure_is_nonfatal() {
	let sb = CapSandbox::new("lrufail");
	install_fixture_caps(&sb);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();

	let mut config = test_config();
	config.mcp.code_mode = false;
	// Debug level + a present config so the eviction-failure log arguments
	// actually evaluate inside the session scope.
	config.log_level = crate::config::LogLevel::Debug;

	let sid = "__captest_lru_fail".to_string();
	crate::session::context::set_session_config(&sid, &config);
	crate::session::context::with_session_id(sid.clone(), async {
		// Fill the registry to the soft cap; every seeded server is a ghost
		// (not registered, not in config) so each eviction disable fails.
		seed_cap("captest-lrufail-a", "captest-lrufail-a-srv", &["t_a"], 400);
		seed_cap("captest-lrufail-b", "captest-lrufail-b-srv", &["t_b"], 300);
		seed_cap("captest-lrufail-c", "captest-lrufail-c-srv", &["t_c"], 200);
		seed_cap("captest-lrufail-d", "captest-lrufail-d-srv", &["t_d"], 100);

		let result = execute_capability_command(
			&cap_call(serde_json::json!({"action": "enable", "name": "captest-deps-ok"})),
			&config,
		)
		.await
		.expect("dispatch");
		assert!(
			!is_err(&result),
			"eviction disable failure must not fail enable: {}",
			text_of(&result)
		);

		// The LRU entry was still evicted despite the failed server disable.
		assert!(!is_active("captest-lrufail-a"), "LRU entry must be evicted");
		assert!(is_active("captest-deps-ok"));
	})
	.await;

	crate::session::context::cleanup_session(&sid);
	reset_registry();
	crate::mcp::runtime::dynamic::clear_all();
}

#[tokio::test]
#[serial]
async fn test_load_env_capabilities_blank_names_yield_no_events() {
	let config = test_config();
	let _env = EnvGuard::new(&["OCTOMIND_CAPABILITIES"]);

	std::env::set_var("OCTOMIND_CAPABILITIES", "  ,  ,\t");
	let events = std::sync::Mutex::new(Vec::new());
	let cb = |e: EnvCapabilityProgress| {
		events.lock().unwrap().push(e);
	};
	load_env_capabilities(&config, Some(&cb)).await;
	assert!(
		events.into_inner().unwrap().is_empty(),
		"blank names must not produce progress events"
	);
}

#[tokio::test]
#[serial]
async fn test_load_env_capabilities_suppressed_mode_still_reports_failure() {
	let sb = CapSandbox::new("envsuppress");
	install_fixture_caps(&sb);
	reset_registry();
	crate::mcp::runtime::dynamic::clear_all();
	let _env = EnvGuard::new(&["OCTOMIND_CAPABILITIES", "CAPTEST_MISSING_KEY"]);
	std::env::remove_var("CAPTEST_MISSING_KEY");

	// jsonl output mode suppresses CLI stderr; the failure must still be
	// reported through the progress callback as Completed(false).
	let mut config = test_config();
	config.runtime_output_mode = Some("jsonl".to_string());
	let sid = "__captest_env_suppress".to_string();
	crate::session::context::set_session_config(&sid, &config);

	let events = std::sync::Mutex::new(Vec::new());
	let cb = |e: EnvCapabilityProgress| {
		events.lock().unwrap().push(e);
	};

	std::env::set_var("OCTOMIND_CAPABILITIES", "captest-envgate");
	crate::session::context::with_session_id(sid.clone(), async {
		load_env_capabilities(&config, Some(&cb)).await;
	})
	.await;
	std::env::remove_var("OCTOMIND_CAPABILITIES");

	let events = events.into_inner().unwrap();
	assert_eq!(events.len(), 2, "{events:?}");
	assert!(matches!(
		events[0],
		EnvCapabilityProgress::Starting { ref capabilities }
			if *capabilities == vec!["captest-envgate".to_string()]
	));
	assert!(matches!(
		events[1],
		EnvCapabilityProgress::Completed { ref capability, success: false }
			if capability == "captest-envgate"
	));
	assert!(!is_active("captest-envgate"));

	crate::session::context::cleanup_session(&sid);
	reset_registry();
}

#[tokio::test]
#[serial]
async fn test_auto_activate_requires_real_user_message() {
	let sb = CapSandbox::new("autogate");
	install_fixture_caps(&sb);
	reset_registry();
	crate::mcp::runtime::dynamic::clear_all();
	let config = test_config();

	// Last message is an assistant turn — activation must not fire.
	let mut session = crate::session::chat::session::ChatSession::for_tests(vec![crate::session::Message {
		role: "assistant".to_string(),
		content: "use the static cap please".to_string(),
		..Default::default()
	}]);
	auto_activate_capabilities(&mut session, &config).await;
	assert!(!is_active("captest-static"));

	// Empty session — same early return.
	let mut session = crate::session::chat::session::ChatSession::for_tests(Vec::new());
	auto_activate_capabilities(&mut session, &config).await;
	assert!(!is_active("captest-static"));

	reset_registry();
}

#[tokio::test]
#[serial]
async fn test_auto_activate_for_intent_gates() {
	let sb = CapSandbox::new("intentgate");
	install_fixture_caps(&sb);
	reset_registry();
	crate::mcp::runtime::dynamic::clear_all();
	let _env = EnvGuard::new(&["CAPTEST_MISSING_KEY"]);
	std::env::remove_var("CAPTEST_MISSING_KEY");
	let config = test_config();

	// System-managed content is never an intent.
	let activated =
		auto_activate_capabilities_for_intent("<system-note>\nuse the static cap\n</system-note>", &config).await;
	assert!(activated.is_empty());

	// Below the minimum-intent gate.
	let activated = auto_activate_capabilities_for_intent("ok do it", &config).await;
	assert!(activated.is_empty());

	// A real intent with only an env-gated candidate: the env gate filters
	// the sole candidate out before any embedding work, so nothing activates.
	let activated = auto_activate_capabilities_for_intent("use the env cap for the thing", &config).await;
	assert!(activated.is_empty());
	assert!(!is_active("captest-envgate"));

	reset_registry();
}

#[tokio::test]
#[serial]
async fn test_enable_fails_when_server_registration_fails() {
	let sb = CapSandbox::new("badreg");
	install_fixture_caps(&sb);
	// A stdio server with an empty command cannot be registered — the
	// enable must surface that as an error value, not panic.
	sb.cap(
		"captest-badreg",
		"triggers = [\"use the badreg cap\"]\n",
		"[[mcp.servers]]\nname = \"captest-badreg-srv\"\ntype = \"stdio\"\ncommand = \"\"\nargs = []\ntimeout_seconds = 5\ntools = []\n",
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-badreg"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(is_err(&result));
	assert!(
		text_of(&result).contains("Failed to register server 'captest-badreg-srv'"),
		"got: {}",
		text_of(&result)
	);
	assert!(!is_active("captest-badreg"));

	reset_registry();
	crate::mcp::runtime::dynamic::clear_all();
}

// ---------------------------------------------------------------------------
// A plugin's judgement over the cosine decision (`evaluate_pick`). No embedding
// model: it takes the ranked candidates as input. A stub plugin answers `judge`.
// ---------------------------------------------------------------------------

use crate::agent::registry::ResolvedCapability;
use crate::plugins::test_support::{connect_stub, StubPlugin};
use crate::session::context::with_session_id;

fn judged_cap(name: &str) -> ResolvedCapability {
	ResolvedCapability {
		name: name.to_string(),
		description: format!("{name} capability"),
		triggers: vec![format!("use {name}")],
		domains: Vec::new(),
		deps: Vec::new(),
		server_refs: Vec::new(),
		allowed_tools: Vec::new(),
		mcp_servers: Vec::new(),
		required_env_keys: Vec::new(),
		tap_root: std::path::PathBuf::new(),
	}
}

#[tokio::test]
#[serial]
async fn only_a_fully_listed_external_capability_needs_no_runtime_grant() {
	let (url, mut child) = crate::mcp::mod_tests::spawn_fake_http_server("cap-scriptable").await;
	let server = crate::config::McpServerConfig::http("cap_scriptable", &url, 10, vec!["echo".into()]);
	let mut config = test_config();
	config.mcp.servers = vec![server.clone()];
	let sid = format!("cap-scriptable-{}", uuid::Uuid::new_v4());
	with_session_id(sid.clone(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		crate::mcp::tool_map::initialize_tool_map(&config).await.unwrap();
		let mut cap = judged_cap("test-cap");
		assert!(!already_scriptable(&cap, &config).await);
		cap.mcp_servers.push(server.clone());
		cap.allowed_tools.push("cap_scriptable:echo".into());
		assert!(already_scriptable(&cap, &config).await);
		let mut call = cap_call(serde_json::json!({"script": "return await cap_scriptable.echo({text: 'ready'})"}));
		call.tool_name = "code".into();
		let (result, _) = crate::mcp::execute_tool_call(&call, &config, None).await.unwrap();
		assert!(
			!is_err(&result) && text_of(&result).contains("ready"),
			"{}",
			text_of(&result)
		);
		assert!(!is_active(&cap.name));
		cap.allowed_tools = vec!["cap_scriptable:*".into()];
		assert!(
			!already_scriptable(&cap, &config).await,
			"the role does not grant extra_tool"
		);
	})
	.await;
	crate::session::context::cleanup_session(&sid);
	child.kill().await.unwrap();
	crate::mcp::client::disconnect(server.name());
	crate::mcp::server::clear_function_cache_for_server(server.name());
}

fn capability_choice(choice: &str, probabilities: &[(&str, f64)]) -> serde_json::Value {
	let probabilities: std::collections::BTreeMap<&str, f64> = probabilities.iter().copied().collect();
	serde_json::json!({"judgements": {"capability": {
		"type": "choice",
		"choice": choice,
		"probabilities": probabilities,
	}}})
}

async fn judging_plugin(sid: &str, answers: Vec<serde_json::Value>) -> StubPlugin {
	let stub = StubPlugin::new(&["judge"]).queue(answers);
	connect_stub(sid, "developer", &std::env::temp_dir(), &stub).await;
	stub
}

type Ranked<'a> = Vec<(f32, &'a ResolvedCapability)>;

fn ranked_by_score(caps: &[ResolvedCapability]) -> Ranked<'_> {
	caps.iter()
		.enumerate()
		.map(|(i, cap)| (0.9 - i as f32 * 0.1, cap))
		.collect()
}

#[tokio::test]
async fn evaluate_pick_keeps_the_cosine_decision_without_a_plugin_that_judges() {
	let caps: Vec<ResolvedCapability> = ["a", "b"].iter().map(|n| judged_cap(n)).collect();
	let ranked = ranked_by_score(&caps);

	let sid = "cap-judge-absent";
	let picked = with_session_id(
		sid.to_string(),
		evaluate_pick("use a now please", Some(ranked[0]), &ranked),
	)
	.await;
	assert_eq!(picked.map(|(_, cap)| cap.name.as_str()), Some("a"));
}

#[tokio::test]
async fn evaluate_pick_vetoes_a_cosine_winner_the_choice_rejects() {
	let sid = "cap-judge-veto";
	let stub = judging_plugin(
		sid,
		vec![
			capability_choice("none", &[("a", 0.01), ("none", 0.99)]),
			capability_choice("b", &[("a", 0.05), ("b", 0.95)]),
		],
	)
	.await;
	let caps: Vec<ResolvedCapability> = ["a", "b", "c", "d", "e", "f", "g"]
		.iter()
		.map(|n| judged_cap(n))
		.collect();
	let ranked = ranked_by_score(&caps);

	// The winner gets almost no mass: vetoed.
	let picked = with_session_id(sid.to_string(), evaluate_pick("brb", Some(ranked[0]), &ranked)).await;
	assert!(picked.is_none());

	// At the confirm floor the cosine decision stands with its own score.
	let picked = with_session_id(
		sid.to_string(),
		evaluate_pick("use a now please", Some(ranked[0]), &ranked),
	)
	.await;
	assert_eq!(picked.map(|(score, cap)| (score, cap.name.as_str())), Some((0.9, "a")));

	// The choice lists the top-K by score plus `none`, over the intent alone.
	let asked = stub.sent("judge");
	assert_eq!(asked.len(), 2);
	assert_eq!(asked[0]["purpose"], "capabilities");
	assert_eq!(asked[0]["subject"], "brb");
	let options = asked[0]["questions"]["capability"]["options"]
		.as_object()
		.expect("options");
	assert_eq!(
		options.keys().map(String::as_str).collect::<Vec<_>>(),
		vec!["a", "b", "c", "d", "e", "none"]
	);
	assert_eq!(options["a"], "a capability");

	// Only the veto changed what octomind did, and the plugin hears of it once.
	assert_eq!(asked[1]["judged"]["capabilities"], 1);
	crate::plugins::end_session(sid);
}

#[tokio::test]
async fn evaluate_pick_promotes_the_choice_only_at_the_floor() {
	let sid = "cap-judge-promote";
	let stub = judging_plugin(
		sid,
		vec![
			capability_choice("b", &[("b", 0.6)]),
			capability_choice("b", &[("b", 0.59)]),
			capability_choice("none", &[("none", 1.0)]),
		],
	)
	.await;
	let caps: Vec<ResolvedCapability> = ["a", "b"].iter().map(|n| judged_cap(n)).collect();
	let ranked = ranked_by_score(&caps);

	// Promoted at the floor, carrying the answer's probability as its score.
	let picked = with_session_id(sid.to_string(), evaluate_pick("do the b thing please", None, &ranked)).await;
	assert_eq!(picked.map(|(score, cap)| (score, cap.name.as_str())), Some((0.6, "b")));

	// Below the floor and `none` leave the cosine abstain in place.
	for _ in 0..2 {
		let picked = with_session_id(sid.to_string(), evaluate_pick("do the b thing please", None, &ranked)).await;
		assert!(picked.is_none());
	}
	assert_eq!(stub.sent("judge").len(), 3);
	crate::plugins::end_session(sid);
}

#[tokio::test]
async fn evaluate_pick_keeps_the_cosine_decision_when_the_plugin_gives_no_usable_answer() {
	let sid = "cap-judge-unusable";
	// An empty answer, then a choice that was never offered.
	let stub = judging_plugin(
		sid,
		vec![serde_json::json!({}), capability_choice("zzz", &[("zzz", 1.0)])],
	)
	.await;
	let caps: Vec<ResolvedCapability> = ["a", "b"].iter().map(|n| judged_cap(n)).collect();
	let ranked = ranked_by_score(&caps);

	for _ in 0..2 {
		let picked = with_session_id(
			sid.to_string(),
			evaluate_pick("use a now please", Some(ranked[0]), &ranked),
		)
		.await;
		assert_eq!(picked.map(|(score, cap)| (score, cap.name.as_str())), Some((0.9, "a")));
	}
	assert_eq!(stub.sent("judge").len(), 2);
	crate::plugins::end_session(sid);
}

#[tokio::test]
#[serial]
async fn excluded_capability_returns_the_global_allowlist_error_to_the_model() {
	let sb = CapSandbox::new("global-cap");
	install_fixture_caps(&sb);
	reset_registry();
	let sid = "captest-global-session".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		let mut config = test_config();
		config.mcp.allowed_tools = vec!["core:*".into()];
		config.mcp.servers.push(crate::config::McpServerConfig::builtin(
			"captest-static-srv",
			30,
			vec![],
		));
		for name in ["captest-static", "captest-dynamic"] {
			let result = execute_capability_command(
				&cap_call(serde_json::json!({"action": "enable", "name": name})),
				&config,
			)
			.await
			.unwrap();
			assert!(result.is_error());
			assert!(result.extract_content().contains("global mcp.allowed_tools allowlist"));
			assert!(!is_active(name));
		}
	})
	.await;
	crate::session::context::cleanup_session(&sid);
}

/// Disabling a capability must not strip a tool that an active skill still
/// grants on the same role server.
#[tokio::test]
#[serial]
async fn test_capability_disable_keeps_tool_a_skill_still_grants() {
	let sb = CapSandbox::new("static-skill-shared");
	sb.cap(
		"captest-static-shared",
		"triggers = [\"use the static shared cap\"]\n",
		"[[mcp.servers]]\nname = \"orchestration\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n\n[roles.mcp]\nallowed_tools = [\"orchestration:tap\"]\n",
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let mut config = test_config();
	config.mcp.servers.retain(|s| s.name() != "orchestration");
	config.mcp.servers.push(crate::config::McpServerConfig::builtin(
		"orchestration",
		30,
		vec!["schedule".to_string(), "monitor".to_string()],
	));
	crate::mcp::tool_map::initialize_tool_map(&config)
		.await
		.expect("init tool map");

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-static-shared"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "enable failed: {}", text_of(&result));
	crate::config::runtime_overlay::set_skill_extras(
		"captest-session",
		"captest-skill",
		"captest-static-shared",
		std::collections::HashMap::from([("orchestration".to_string(), vec!["tap".to_string()])]),
	);

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "disable", "name": "captest-static-shared"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "disable failed: {}", text_of(&result));
	assert!(
		crate::mcp::tool_map::get_server_for_tool("tap").is_some(),
		"the skill still grants tap"
	);

	crate::config::runtime_overlay::clear_session_skill_extras("captest-session");
	crate::mcp::tool_map::unregister_dynamic_server_tools("orchestration", &["tap".to_string()]);
	crate::mcp::runtime::dynamic::clear_all();
}

// ---------------------------------------------------------------------------
// The dynamic register-then-connect arm of `handle_enable`, the "filter
// matched nothing" summary, `already_scriptable` rejections, and the scoring
// outcomes of `auto_activate_capabilities_for_intent`.
// ---------------------------------------------------------------------------

/// A stdio server that can never spawn: the command does not exist, so every
/// connect attempt fails immediately and offline.
fn unconnectable_server(name: &str) -> crate::config::McpServerConfig {
	toml::from_str(&format!(
		"name = \"{name}\"\ntype = \"stdio\"\ncommand = \"captest-no-such-binary\"\nargs = []\ntimeout_seconds = 5\ntools = []\n"
	))
	.expect("stdio server config parses")
}

/// A capability whose server the role does not run: its tools are not in the
/// script catalog, so code mode must not treat it as already scriptable.
#[tokio::test]
#[serial]
async fn test_already_scriptable_rejects_server_the_role_does_not_run() {
	let _registry = RegistryGuard;
	let mut config = test_config();
	config.mcp.servers.push(crate::config::McpServerConfig::builtin(
		"captest-scriptable-role-srv",
		30,
		vec![],
	));
	let mut cap = judged_cap("captest-scriptable");
	cap.mcp_servers = vec![crate::config::McpServerConfig::builtin(
		"captest-scriptable-other-srv",
		30,
		vec![],
	)];

	assert!(!already_scriptable(&cap, &config).await);
}

/// A builtin server never reaches the script catalog through an external
/// server entry, so a capability wired to one is not already scriptable.
#[tokio::test]
#[serial]
async fn test_already_scriptable_rejects_builtin_server() {
	let _registry = RegistryGuard;
	let mut config = test_config();
	config.mcp.servers.push(crate::config::McpServerConfig::builtin(
		"captest-scriptable-role-srv",
		30,
		vec![],
	));
	let mut cap = judged_cap("captest-scriptable");
	cap.mcp_servers = vec![crate::config::McpServerConfig::builtin(
		"captest-scriptable-role-srv",
		30,
		vec![],
	)];

	assert!(!already_scriptable(&cap, &config).await);
}

/// A role server that grants the capability no tool at all (here: one that
/// cannot even be reached) leaves nothing in the catalog to script.
#[tokio::test]
#[serial]
async fn test_already_scriptable_rejects_server_that_grants_no_tools() {
	let _registry = RegistryGuard;
	let mut config = test_config();
	config
		.mcp
		.servers
		.push(unconnectable_server("captest-scriptable-stdio-srv"));
	let mut cap = judged_cap("captest-scriptable");
	cap.mcp_servers = vec![unconnectable_server("captest-scriptable-stdio-srv")];
	cap.allowed_tools = vec!["captest-scriptable-stdio-srv:*".to_string()];

	let scriptable = tokio::time::timeout(std::time::Duration::from_secs(30), already_scriptable(&cap, &config))
		.await
		.expect("an unspawnable server must fail fast, not hang");
	assert!(!scriptable);
}

/// A fully dynamic server is registered before it is connected: a server that
/// cannot spawn reports the connect failure, and the capability stays inactive.
#[tokio::test]
#[serial]
async fn test_handle_enable_dynamic_server_registers_before_it_connects() {
	let _registry = RegistryGuard;
	let sb = CapSandbox::new("dynstdio");
	sb.cap(
		"captest-dynstdio",
		"triggers = [\"use the dynstdio cap\"]\n",
		"[[mcp.servers]]\nname = \"captest-dynstdio-srv\"\ntype = \"stdio\"\ncommand = \"captest-no-such-binary\"\nargs = []\ntimeout_seconds = 5\ntools = []\n",
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();

	let result = tokio::time::timeout(
		std::time::Duration::from_secs(30),
		execute_capability_command(
			&cap_call(serde_json::json!({"action": "enable", "name": "captest-dynstdio"})),
			&config,
		),
	)
	.await
	.expect("an unspawnable server must fail fast, not hang")
	.expect("dispatch");
	assert!(is_err(&result));
	assert!(
		text_of(&result).contains("Failed to enable server 'captest-dynstdio-srv'"),
		"got: {}",
		text_of(&result)
	);
	assert!(!is_active("captest-dynstdio"));
}

/// A filter that matches no tool the static server reports still activates the
/// capability, and says so instead of claiming "Tools available: none".
#[tokio::test]
#[serial]
async fn test_handle_enable_filter_matching_no_tool_reports_none() {
	let _registry = RegistryGuard;
	let sb = CapSandbox::new("static-nofilter");
	sb.cap(
		"captest-static-nofilter",
		"triggers = [\"use the static nofilter cap\"]\n",
		"[[mcp.servers]]\nname = \"captest-static-nofilter-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n\n[roles.mcp]\nallowed_tools = [\"captest-static-nofilter-srv:captest_no_such_tool_*\"]\n",
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let mut config = test_config();
	config.mcp.servers.push(crate::config::McpServerConfig::builtin(
		"captest-static-nofilter-srv",
		30,
		vec![],
	));
	crate::mcp::tool_map::initialize_tool_map(&config)
		.await
		.expect("init tool map");

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-static-nofilter"})),
		&config,
	)
	.await
	.expect("dispatch");
	assert!(!is_err(&result), "enable failed: {}", text_of(&result));
	let msg = text_of(&result);
	assert!(
		msg.contains("Activated 1 server(s): captest-static-nofilter-srv"),
		"got: {msg}"
	);
	assert!(
		msg.contains(
			"Tools available: none — the configured allowed_tools filter excluded every tool the server reported"
		),
		"got: {msg}"
	);
	assert!(is_active("captest-static-nofilter"));
	assert!(crate::mcp::tool_map::get_server_for_tool("captest_no_such_tool_x").is_none());
}

/// The clear winner activates — and an authored role, whose tool set is fixed,
/// activates nothing at all for the same intent.
#[tokio::test]
#[serial]
#[serial_test::serial(embed_model)]
async fn test_auto_activate_winner_activates_and_authored_role_does_not() {
	let _registry = RegistryGuard;
	let sb = CapSandbox::new("autowin");
	sb.cap(
		"captest-autowin",
		"triggers = [\"inspect the postgres query plan for slow selects\"]\n",
		"[[mcp.servers]]\nname = \"captest-autowin-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n\n[roles.mcp]\nallowed_tools = [\"captest-autowin-srv:tool_alpha\"]\n",
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let mut config = test_config();
	config.mcp.servers.push(crate::config::McpServerConfig::builtin(
		"captest-autowin-srv",
		30,
		vec![],
	));
	crate::mcp::tool_map::initialize_tool_map(&config)
		.await
		.expect("init tool map");

	// Scoring runs only once the embedding model is live.
	crate::embeddings::embed("warm up the embedding model")
		.await
		.expect("embedding model loads");

	let intent = "please inspect the postgres query plan for slow selects";
	let activated = auto_activate_capabilities_for_intent(intent, &config).await;
	assert_eq!(activated, vec!["captest-autowin".to_string()]);
	assert!(is_active("captest-autowin"));

	reset_registry();
	config.authored_grants = Some([("captest-autowin".to_string(), "captest-autowin-srv".to_string())].into());
	let activated = auto_activate_capabilities_for_intent(intent, &config).await;
	assert!(activated.is_empty());
	assert!(!is_active("captest-autowin"));
}

/// An intent unrelated to every installed trigger clears neither the threshold
/// nor the margin, so nothing activates.
#[tokio::test]
#[serial]
#[serial_test::serial(embed_model)]
async fn test_auto_activate_unrelated_intent_activates_nothing() {
	let _registry = RegistryGuard;
	let sb = CapSandbox::new("autounrelated");
	sb.cap(
		"captest-autounrelated",
		"triggers = [\"inspect the postgres query plan for slow selects\"]\n",
		"[[mcp.servers]]\nname = \"captest-autounrelated-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n",
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();

	crate::embeddings::embed("warm up the embedding model")
		.await
		.expect("embedding model loads");

	let activated =
		auto_activate_capabilities_for_intent("bake a chocolate souffle with butter and eggs in the oven", &config)
			.await;
	assert!(activated.is_empty());
	assert!(!is_active("captest-autounrelated"));
}

/// A capability whose config declares no triggers is rejected when the
/// registry enumerates it (`read_capability_config` bails on an empty list),
/// so the turn gets no capability and the cap never becomes active.
#[tokio::test]
#[serial]
#[serial_test::serial(embed_model)]
async fn test_auto_activate_capability_without_triggers_activates_nothing() {
	let _registry = RegistryGuard;
	let sb = CapSandbox::new("autonotriggers");
	sb.cap(
		"captest-autonotriggers",
		"triggers = []\n",
		"[[mcp.servers]]\nname = \"captest-autonotriggers-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n",
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();

	crate::embeddings::embed("warm up the embedding model")
		.await
		.expect("embedding model loads");

	let activated =
		auto_activate_capabilities_for_intent("please inspect the postgres query plan for slow selects", &config).await;
	assert!(activated.is_empty());
	assert!(!is_active("captest-autonotriggers"));
}

/// A capability whose required env keys are unset never activates: the
/// pre-scoring filter and the re-check in `activate_capability_inline` both
/// drop it, so however close the intent is to its trigger the turn gets no
/// capability. Its server is a builtin that would start, so an unset key is the
/// only reason nothing activates. The placeholder anywhere in the wiring marks
/// the capability env-gated (`capability_env_keys` scans the whole provider
/// file).
#[tokio::test]
#[serial]
#[serial_test::serial(embed_model)]
async fn test_auto_activate_env_gated_capability_never_activates_while_its_key_is_unset() {
	let _registry = RegistryGuard;
	let sb = CapSandbox::new("autoenv");
	sb.cap(
		"captest-autoenv",
		"triggers = [\"inspect the postgres query plan for slow selects\"]\n",
		"[[mcp.servers]]\nname = \"captest-autoenv-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\nenv = { API_KEY = \"{{ENV:CAPTEST_AUTOENV_KEY}}\" }\n",
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let _env = EnvGuard::new(&["CAPTEST_AUTOENV_KEY"]);
	std::env::remove_var("CAPTEST_AUTOENV_KEY");
	let mut config = test_config();
	config.mcp.servers.push(crate::config::McpServerConfig::builtin(
		"captest-autoenv-srv",
		30,
		vec![],
	));
	crate::mcp::tool_map::initialize_tool_map(&config)
		.await
		.expect("init tool map");

	crate::embeddings::embed("warm up the embedding model")
		.await
		.expect("embedding model loads");

	let activated =
		auto_activate_capabilities_for_intent("please inspect the postgres query plan for slow selects", &config).await;
	assert!(activated.is_empty());
	assert!(!is_active("captest-autoenv"));
}

/// The cosine winner whose server cannot start is not activated: the failure
/// is logged and the turn gets no capability.
#[tokio::test]
#[serial]
#[serial_test::serial(embed_model)]
async fn test_auto_activate_capability_whose_server_cannot_start_activates_nothing() {
	let _registry = RegistryGuard;
	let sb = CapSandbox::new("autofail");
	sb.cap(
		"captest-autofail",
		"triggers = [\"start the unconnectable capability server now\"]\n",
		"[[mcp.servers]]\nname = \"captest-autofail-srv\"\ntype = \"stdio\"\ncommand = \"captest-no-such-binary\"\nargs = []\ntimeout_seconds = 5\ntools = []\n",
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();

	crate::embeddings::embed("warm up the embedding model")
		.await
		.expect("embedding model loads");

	let activated = tokio::time::timeout(
		std::time::Duration::from_secs(30),
		auto_activate_capabilities_for_intent("start the unconnectable capability server now", &config),
	)
	.await
	.expect("an unspawnable server must fail fast, not hang");
	assert!(activated.is_empty());
	assert!(!is_active("captest-autofail"));
}

// ---------------------------------------------------------------------------
// Inline activation: a capability-declared server the role does not run, and
// the env gate in front of it.
// ---------------------------------------------------------------------------

/// Inline activation brings up a server the role never declared: it registers
/// the server the capability declares and enables it, so the capability tools
/// are callable without a role config entry. Fails if `activate_capability_inline`
/// stops registering (capability.rs:1416-1419) or stops recording the server it
/// enabled (1420-1422).
#[tokio::test]
#[serial]
async fn inline_activation_brings_up_a_server_the_role_does_not_run() {
	let _registry = RegistryGuard;
	let server = crate::mcp::runtime::fake_mcp_server::spawn_fake_mcp_server().await;
	let sb = CapSandbox::new("inlinehttp");
	sb.cap(
		"captest-inline-http",
		"triggers = [\"use the inline http cap\"]\n",
		&format!(
			"[[mcp.servers]]\nname = \"captest-inline-srv\"\ntype = \"http\"\nurl = \"{}\"\ntimeout_seconds = 10\ntools = []\n",
			&*server
		),
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();

	{
		let _connected = ConnectedServerGuard("captest-inline-srv".to_string());

		let servers = activate_capability_inline("captest-inline-http", &config)
			.await
			.expect("inline activation brings a capability-declared server up");

		assert_eq!(servers, vec!["captest-inline-srv".to_string()]);
		assert!(is_active("captest-inline-http"));
		assert!(
			crate::mcp::runtime::dynamic::list_servers()
				.iter()
				.any(|(name, _, enabled)| name == "captest-inline-srv" && *enabled),
			"the server the capability declares is registered and enabled"
		);
	}

	assert!(
		!crate::mcp::runtime::dynamic::list_servers()
			.iter()
			.any(|(name, _, _)| name == "captest-inline-srv"),
		"the guard unregisters the server it brought up"
	);
}

/// Inline activation refuses a capability whose required env var is unset and
/// names the key, exactly as `capability enable` does: auto-activation can never
/// bring up a server that would fail on its first call. Fails if the gate at
/// capability.rs:1364-1375 is removed.
#[tokio::test]
#[serial]
async fn inline_activation_refuses_a_capability_whose_env_key_is_missing() {
	let _registry = RegistryGuard;
	let _env = EnvGuard::new(&["CAPTEST_INLINE_MISSING"]);
	std::env::remove_var("CAPTEST_INLINE_MISSING");
	let sb = CapSandbox::new("inlineenv");
	sb.cap(
		"captest-inline-env",
		"triggers = [\"use the inline env cap\"]\n",
		"[[mcp.servers]]\nname = \"captest-inline-env-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\nenv = { API_KEY = \"{{ENV:CAPTEST_INLINE_MISSING}}\" }\n",
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();

	let error = activate_capability_inline("captest-inline-env", &config)
		.await
		.expect_err("a capability whose env key is missing must not activate");

	assert!(
		error.to_string().contains("CAPTEST_INLINE_MISSING"),
		"the refusal names the missing key: {error:#}"
	);
	assert!(!is_active("captest-inline-env"));
}

/// An authored role has a fixed set of tools, so `OCTOMIND_CAPABILITIES` must
/// not even attempt a capability for it: no progress event, nothing active.
/// Fails if the authored-role gate at capability.rs:915-917 is removed.
#[tokio::test]
#[serial]
async fn an_authored_role_never_loads_env_capabilities() {
	let _registry = RegistryGuard;
	let _env = EnvGuard::new(&["OCTOMIND_CAPABILITIES"]);
	let sb = CapSandbox::new("envauthored");
	install_fixture_caps(&sb);
	std::env::set_var("OCTOMIND_CAPABILITIES", "captest-deps-ok");
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();

	let mut config = test_config();
	config.authored_grants = Some([("captest-deps-ok".to_string(), "captest-deps-ok-srv".to_string())].into());

	let events = std::sync::atomic::AtomicUsize::new(0);
	load_env_capabilities(
		&config,
		Some(&|_progress| {
			events.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
		}),
	)
	.await;

	assert_eq!(
		events.load(std::sync::atomic::Ordering::SeqCst),
		0,
		"an authored role gets no capability attempt at all"
	);
	assert!(!is_active("captest-deps-ok"));
}

/// In code mode a winner whose tools are already in the script catalog needs no
/// second, runtime grant: nothing activates. Fails if the code-mode short
/// circuit at capability.rs:1165-1167 is removed.
#[tokio::test]
#[serial]
#[serial_test::serial(embed_model)]
async fn a_code_mode_winner_already_in_the_script_catalog_is_not_activated() {
	let _registry = RegistryGuard;
	let server = crate::mcp::runtime::fake_mcp_server::spawn_fake_mcp_server().await;
	let _connected = ConnectedServerGuard("captest-scriptwin-srv".to_string());
	let sb = CapSandbox::new("scriptwin");
	sb.cap(
		"captest-scriptwin",
		"triggers = [\"inspect the postgres query plan for slow selects\"]\n",
		&format!(
			"[[mcp.servers]]\nname = \"captest-scriptwin-srv\"\ntype = \"http\"\nurl = \"{}\"\ntimeout_seconds = 10\ntools = []\n\n[roles.mcp]\nallowed_tools = [\"captest-scriptwin-srv:echo\"]\n",
			&*server
		),
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();

	let mut config = test_config();
	config.mcp.code_mode = true;
	config.mcp.servers = vec![crate::config::McpServerConfig::http(
		"captest-scriptwin-srv",
		&server,
		10,
		vec!["echo".into()],
	)];

	let sid = format!("cap-scriptwin-{}", uuid::Uuid::new_v4());
	let _session = SessionScopeGuard(sid.clone());
	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		crate::mcp::tool_map::initialize_tool_map(&config)
			.await
			.expect("init tool map");
		crate::embeddings::embed("warm up the embedding model")
			.await
			.expect("embedding model loads");

		let intent = "please inspect the postgres query plan for slow selects";

		// Positive control: in direct mode the same intent activates the winner, so
		// an empty result in code mode can only come from the short circuit, never
		// from "there was no winner".
		let mut direct = config.clone();
		direct.mcp.code_mode = false;
		reset_registry();
		crate::mcp::runtime::dynamic::clear_all();
		let activated_direct = auto_activate_capabilities_for_intent(intent, &direct).await;
		assert_eq!(
			activated_direct,
			vec!["captest-scriptwin".to_string()],
			"direct mode grants the winner a runtime activation"
		);
		assert!(is_active("captest-scriptwin"));
		assert!(
			crate::config::runtime_overlay::snapshot().contains_key("captest-scriptwin"),
			"the direct phase installs the capability's tool grants in the runtime overlay"
		);

		// Code mode: the same winner is already scriptable, so nothing activates.
		reset_registry();
		crate::mcp::runtime::dynamic::clear_all();
		let activated = auto_activate_capabilities_for_intent(intent, &config).await;

		assert!(
			activated.is_empty(),
			"a capability already scriptable needs no runtime grant: {activated:?}"
		);
		assert!(!is_active("captest-scriptwin"));
		assert!(
			!crate::config::runtime_overlay::snapshot().contains_key("captest-scriptwin"),
			"reset_registry drops the overlay entry of every name it drops"
		);
	})
	.await;
}

/// Auto-activation drops a candidate whose env key is missing before scoring and
/// still activates the best-scoring ready candidate: one unconfigured capability
/// never costs the session the capability it can use. Fails if the env filter at
/// capability.rs:1072-1079 or the winner path at 1161-1176 changes.
#[tokio::test]
#[serial]
#[serial_test::serial(embed_model)]
async fn auto_activation_skips_an_env_gated_candidate_and_activates_the_ready_winner() {
	let _registry = RegistryGuard;
	let _env = EnvGuard::new(&["CAPTEST_AUTOFILTER_MISSING"]);
	std::env::remove_var("CAPTEST_AUTOFILTER_MISSING");
	let server = crate::mcp::runtime::fake_mcp_server::spawn_fake_mcp_server().await;
	let _connected = ConnectedServerGuard("captest-autowin-srv".to_string());
	let sb = CapSandbox::new("autowin");
	sb.cap(
		"captest-autowin",
		"triggers = [\"inspect the postgres query plan for slow selects\"]\n",
		&format!(
			"[[mcp.servers]]\nname = \"captest-autowin-srv\"\ntype = \"http\"\nurl = \"{}\"\ntimeout_seconds = 10\ntools = []\n",
			&*server
		),
	);
	sb.cap(
		"captest-autofilter",
		"triggers = [\"inspect the postgres query plan for slow selects\"]\n",
		"[[mcp.servers]]\nname = \"captest-autofilter-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\nenv = { API_KEY = \"{{ENV:CAPTEST_AUTOFILTER_MISSING}}\" }\n",
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();

	let mut config = test_config();
	// Direct mode, and a debug log level so the filter and winner logs evaluate
	// their arguments.
	config.mcp.code_mode = false;
	config.log_level = crate::config::LogLevel::Debug;

	let sid = format!("cap-autowin-{}", uuid::Uuid::new_v4());
	let _session = SessionScopeGuard(sid.clone());
	crate::session::context::set_session_config(&sid, &config);
	crate::session::context::with_session_id(sid.clone(), async {
		crate::embeddings::embed("warm up the embedding model")
			.await
			.expect("embedding model loads");

		let activated =
			auto_activate_capabilities_for_intent("please inspect the postgres query plan for slow selects", &config)
				.await;

		assert_eq!(activated, vec!["captest-autowin".to_string()]);
		assert!(is_active("captest-autowin"));
		assert!(
			!is_active("captest-autofilter"),
			"a candidate whose env key is missing is never activated"
		);
	})
	.await;
}

/// `capability enable` registers and enables a capability-declared server the
/// role does not run, and reports its tools. Fails if the fully-dynamic branch
/// at capability.rs:600-608 stops registering the server.
#[tokio::test]
#[serial]
async fn enable_brings_up_a_server_the_role_does_not_run() {
	let _registry = RegistryGuard;
	let server = crate::mcp::runtime::fake_mcp_server::spawn_fake_mcp_server().await;
	let _connected = ConnectedServerGuard("captest-enable-srv".to_string());
	let sb = CapSandbox::new("enabledyn");
	sb.cap(
		"captest-enable-dyn",
		"triggers = [\"use the enable dyn cap\"]\n",
		&format!(
			"[[mcp.servers]]\nname = \"captest-enable-srv\"\ntype = \"http\"\nurl = \"{}\"\ntimeout_seconds = 10\ntools = [\"echo\"]\n",
			&*server
		),
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let config = test_config();

	let result = execute_capability_command(
		&cap_call(serde_json::json!({"action": "enable", "name": "captest-enable-dyn"})),
		&config,
	)
	.await
	.expect("dispatch");

	assert!(!is_err(&result), "got: {}", text_of(&result));
	assert!(is_active("captest-enable-dyn"));
	assert!(
		crate::mcp::client::is_connected("captest-enable-srv"),
		"the capability-declared server is really connected"
	);
	assert!(
		crate::mcp::runtime::dynamic::list_servers()
			.iter()
			.any(|(name, tools, enabled)| {
				name == "captest-enable-srv" && *enabled && tools.iter().any(|tool| tool == "echo")
			}),
		"the server the capability declares is up with its tools"
	);
}

/// Auto-activation fires only on a fresh user message: a session whose last
/// message is a tool-loop turn activates nothing, and one whose last message is
/// a user task activates the capability that matches it. Fails if the message
/// gate at capability.rs:1002-1005 or the call at 1007 changes.
#[tokio::test]
#[serial]
#[serial_test::serial(embed_model)]
async fn auto_activation_fires_only_on_a_fresh_user_message() {
	let _registry = RegistryGuard;
	let sb = CapSandbox::new("msgfire");
	sb.cap(
		"captest-msgfire",
		"triggers = [\"inspect the postgres query plan for slow selects\"]\n",
		"[[mcp.servers]]\nname = \"captest-msgfire-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n",
	);
	crate::mcp::runtime::dynamic::clear_all();
	reset_registry();
	let mut config = test_config();
	config.mcp.servers.push(crate::config::McpServerConfig::builtin(
		"captest-msgfire-srv",
		30,
		vec![],
	));
	let sid = format!("cap-msgfire-{}", uuid::Uuid::new_v4());
	let _session = SessionScopeGuard(sid.clone());
	crate::session::context::with_session_id(sid.clone(), async {
		// A tool map of its own, so this test never rewrites the process map the
		// other tests in the binary share.
		crate::mcp::tool_map::isolate_session_tool_map(&sid);
		crate::mcp::tool_map::initialize_tool_map(&config)
			.await
			.expect("init tool map");

		// Scoring runs only once the embedding model is live.
		crate::embeddings::embed("warm up the embedding model")
			.await
			.expect("embedding model loads");

		let mut tool_loop_turn = crate::session::chat::session::ChatSession::for_tests(vec![crate::session::Message {
			role: "assistant".into(),
			content: "please inspect the postgres query plan for slow selects".into(),
			..Default::default()
		}]);
		auto_activate_capabilities(&mut tool_loop_turn, &config).await;
		assert!(
			!is_active("captest-msgfire"),
			"a tool-loop turn carries no user intent, so nothing activates"
		);

		let mut user_turn = crate::session::chat::session::ChatSession::for_tests(vec![crate::session::Message {
			role: "user".into(),
			content: "please inspect the postgres query plan for slow selects".into(),
			..Default::default()
		}]);
		auto_activate_capabilities(&mut user_turn, &config).await;
		assert!(
			is_active("captest-msgfire"),
			"a fresh user message activates the capability that matches it"
		);
	})
	.await;
}
