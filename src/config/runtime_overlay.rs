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

//! Runtime tool-allowlist overlay for dynamic capability activation.
//!
//! When a capability is activated at runtime via `capability enable <name>`,
//! its `[roles.mcp] allowed_tools` patterns must extend the role's effective
//! per-server tool filter for *that session*, without mutating the role's
//! authored config. This module owns that overlay.
//!
//! The overlay is consulted by [`crate::config::RoleMcpConfig::get_enabled_servers`]
//! during config merge: when the role's filter is restrictive (non-empty
//! `allowed_tools`), runtime extras for each affected server are unioned into
//! the per-server `tools` field. Capabilities declared in the role manifest
//! (`capabilities = [...]`) bypass this — they were already merged at boot
//! by `agent::registry::resolve_capabilities`.
//!
//! A skill that names a capability in its `capabilities:` line installs the same
//! kind of grant for as long as the skill is active. A capability and a skill can
//! grant the same tool on one server; each owner removes only its own entry.
//!
//! Lifecycle:
//! - `set_capability_extras(cap_name, per_server)` — install on activation.
//! - `clear_capability_extras(cap_name)` — remove on deactivation/eviction.
//! - `set_skill_extras(session_id, skill, cap_name, per_server)` — install on skill use.
//! - `take_skill_extras(session_id, skill)` — remove on skill forget.
//! - `clear_session_skill_extras(session_id)` — remove when the session ends.
//! - `extras_for_server(server_name)` — union of bare tool names contributed
//!   by every current owner for that server. Stable order, no duplicates.
//! - `ungranted(server_name, tools)` — the tools no remaining owner grants, which
//!   are the ones to strip from the tool map after an owner left.
//!
//! Storage is process-global to mirror `ACTIVE_CAPABILITIES` in
//! `src/mcp/core/capability.rs`. Both are runtime registries with the same
//! lifetime; tying them to per-session scope would only matter for multi-
//! session daemon mode, which is out of scope here.

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

/// Who installed a grant.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Owner {
	Capability,
	Skill { session_id: String, skill: String },
}

/// `(owner, cap_name) -> server_name -> bare tool names contributed for that server`.
type Registry = HashMap<(Owner, String), HashMap<String, Vec<String>>>;

static OVERLAY: OnceLock<RwLock<Registry>> = OnceLock::new();

fn registry() -> &'static RwLock<Registry> {
	OVERLAY.get_or_init(|| RwLock::new(HashMap::new()))
}

fn set_extras(key: (Owner, String), per_server: HashMap<String, Vec<String>>) {
	let mut reg = match registry().write() {
		Ok(r) => r,
		Err(_) => return,
	};
	if per_server.is_empty() {
		reg.remove(&key);
	} else {
		reg.insert(key, per_server);
	}
}

fn push_unique(out: &mut Vec<String>, tools: &[String]) {
	for tool in tools {
		if !out.contains(tool) {
			out.push(tool.clone());
		}
	}
}

/// Install or replace this capability's per-server tool contributions.
/// Subsequent merges of any role that enables one of these servers will
/// expose the union of static + runtime extras for it.
pub fn set_capability_extras(cap_name: &str, per_server: HashMap<String, Vec<String>>) {
	set_extras((Owner::Capability, cap_name.to_string()), per_server);
}

/// Drop every server contribution for this capability. Called on
/// `capability disable` and on LRU eviction.
pub fn clear_capability_extras(cap_name: &str) {
	if let Ok(mut reg) = registry().write() {
		reg.remove(&(Owner::Capability, cap_name.to_string()));
	}
}

/// Install or replace the contributions of one capability that a skill loaded.
pub fn set_skill_extras(session_id: &str, skill: &str, cap_name: &str, per_server: HashMap<String, Vec<String>>) {
	let owner = Owner::Skill {
		session_id: session_id.to_string(),
		skill: skill.to_string(),
	};
	set_extras((owner, cap_name.to_string()), per_server);
}

/// Remove everything a skill contributed and return it as
/// `server_name -> tool names`, so the caller can strip those tools.
pub fn take_skill_extras(session_id: &str, skill: &str) -> HashMap<String, Vec<String>> {
	let mut taken: HashMap<String, Vec<String>> = HashMap::new();
	let Ok(mut reg) = registry().write() else {
		return taken;
	};
	reg.retain(|(owner, _), per_server| {
		let owned = matches!(owner, Owner::Skill { session_id: s, skill: k } if s == session_id && k == skill);
		if owned {
			for (server, tools) in per_server.iter() {
				push_unique(taken.entry(server.clone()).or_default(), tools);
			}
		}
		!owned
	});
	taken
}

/// Drop every skill contribution of a session. Called when the session ends.
pub fn clear_session_skill_extras(session_id: &str) {
	if let Ok(mut reg) = registry().write() {
		reg.retain(|(owner, _), _| !matches!(owner, Owner::Skill { session_id: s, .. } if s == session_id));
	}
}

/// Snapshot of the overlay: `cap_name -> server_name -> tool names`.
/// Used by the guardrail capability resolver to find which dynamically
/// activated capability owns a `(server, tool)` pair when the static tap
/// map doesn't already cover it. A grant a skill installed is reported under
/// its capability.
pub fn snapshot() -> HashMap<String, HashMap<String, Vec<String>>> {
	let reg = match registry().read() {
		Ok(r) => r,
		Err(_) => return HashMap::new(),
	};
	let mut out: HashMap<String, HashMap<String, Vec<String>>> = HashMap::new();
	for ((_, cap_name), per_server) in reg.iter() {
		let merged = out.entry(cap_name.clone()).or_default();
		for (server, tools) in per_server {
			push_unique(merged.entry(server.clone()).or_default(), tools);
		}
	}
	out
}

/// Union of bare tool names contributed by every owner for `server_name`.
/// Order is insertion order across owners; duplicates are deduplicated.
/// Empty when nothing has registered an extra for this server.
pub fn extras_for_server(server_name: &str) -> Vec<String> {
	let reg = match registry().read() {
		Ok(r) => r,
		Err(_) => return Vec::new(),
	};
	let mut out: Vec<String> = Vec::new();
	for per_server in reg.values() {
		if let Some(tools) = per_server.get(server_name) {
			push_unique(&mut out, tools);
		}
	}
	out
}

/// The subset of `tools` that no remaining owner grants on `server_name`.
/// Call it after an owner's entry is removed: these are the tools to strip.
pub fn ungranted(server_name: &str, tools: &[String]) -> Vec<String> {
	let still_granted = extras_for_server(server_name);
	tools
		.iter()
		.filter(|tool| !still_granted.contains(tool))
		.cloned()
		.collect()
}

#[cfg(test)]
#[path = "runtime_overlay_tests.rs"]
mod tests;
