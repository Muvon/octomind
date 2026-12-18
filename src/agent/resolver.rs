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

//! Tag → (Config, role_name) resolution.
//!
//! Shared by the `octomind run/acp/server` commands AND by the runtime `/role`
//! command. A tag is `<ns>` (the base agent of a namespace) or `<ns>:<variant>`;
//! `<ns>:default` is `<ns>`. A role defined in the local config wins and the
//! config stays unchanged; otherwise a tap that has the agent triggers tap manifest
//! fetch, INPUT/ENV/dep resolution, and config merge; a name without `:` that is
//! neither is returned unchanged, and a tag with `:` that no tap has is an error.

use crate::agent::deps::RoleDeps;
use crate::agent::registry::{canonical_tag, namespace_of};
use crate::agent::{inputs, registry};
use crate::config::{loading::merge_agent_toml, Config};
use anyhow::{Context, Result};

/// `# Uses:` entry standing for every other agent.
const ALL_AGENTS_ENTRY: &str = "*";

/// Whether a tap has the agent `name`. A local config role never needs the tap, so callers
/// ask only after the config had no such role, which keeps local roles usable offline.
fn tap_has_agent(name: &str) -> Result<bool> {
	// The built-in tap has to exist before the lookup reads it, as a new user's first run
	// may name one of its agents. Idempotent: only the first clone blocks, later calls just
	// refresh in the background.
	crate::agent::taps::ensure_default_tap()?;
	if crate::agent::taps::has_agent(name)? {
		return Ok(true);
	}
	// The clone can predate the agent (first run after an upgrade): look once more when the
	// refresh this process started has ended.
	if crate::agent::taps::wait_for_started_refreshes() && crate::agent::taps::has_agent(name)? {
		return Ok(true);
	}
	crate::agent::taps::explain_missing_agent(name)?;
	Ok(false)
}

/// Resolve config and role from a TAG argument.
///
/// - `None` / default role → the config's `default`
/// - a role in `config.roles` → plain role, config unchanged
/// - an agent of a tap (`<ns>`, `<ns>:<variant>`, `<ns>:default` as `<ns>`) → fetch tap
///   manifest, merge into config
/// - a tag that is not valid (see `registry::parse_tag`) → error, before any path is built
/// - a name with `:` that no tap has → error naming the namespace's agents, if it has any
/// - any other valid name → plain role name, config unchanged
///
/// `[taps]` model overrides apply per tag, falling back to the namespace.
///
/// `status_cb` receives human-readable status strings (tap fetch, dep checks)
/// so callers can drive a spinner.
///
/// Returns `(resolved_config, role_name)`; the role name is the tag.
pub async fn resolve_config_and_role(
	tag: Option<&str>,
	config: &Config,
	status_cb: Option<&(dyn Fn(&str) + Send + Sync)>,
) -> Result<(Config, String)> {
	let (resolved, role, deps) = resolve_role_and_deps(tag, config, status_cb).await?;
	deps.run(status_cb).await?;
	Ok((resolved, role))
}

/// [`resolve_config_and_role`] without running the role's dependency scripts: they are returned
/// for the caller to run. An ACP agent answers `initialize` first and installs with its first
/// session, because an install can outlast the time a client waits for that answer.
pub async fn resolve_role_and_deps(
	tag: Option<&str>,
	config: &Config,
	status_cb: Option<&(dyn Fn(&str) + Send + Sync)>,
) -> Result<(Config, String, RoleDeps)> {
	let tag = tag.unwrap_or(config.default.as_str());

	if config.roles.iter().any(|r| r.name == tag) {
		return Ok((config.clone(), tag.to_string(), RoleDeps::default()));
	}
	// Canonicalise once: the local-role check, the tap lookup and the `[taps]` keys all use the
	// canonical tag, and no path is built from a tag that is not valid. A `@version` suffix asks
	// for a tap agent, so it skips the local roles and belongs to the fetch below. An alias (an
	// old name its tap keeps as a symlink) is the agent it points to, and a retired community tag
	// is the agent that replaced it.
	let (bare, version) = crate::agent::registry::parse_tag(tag)?;
	if version.is_none() && config.roles.iter().any(|r| r.name == bare) {
		return Ok((config.clone(), bare, RoleDeps::default()));
	}
	let resolved = crate::agent::taps::resolve_current_tag(&bare)?;
	let name = resolved.as_str();
	let versioned = version.map_or_else(|| resolved.clone(), |version| format!("{resolved}@{version}"));
	let tag = versioned.as_str();
	if !tap_has_agent(name)? {
		if name.contains(':') {
			anyhow::bail!("Agent '{name}' is not in any installed tap");
		}
		return Ok((config.clone(), tag.to_string(), RoleDeps::default()));
	}

	// Registry agent: fetch manifest, resolve inputs, merge config
	if let Some(cb) = status_cb {
		cb(&format!("Fetching agent: {tag}"));
	}
	let (raw_toml, tap_root) = registry::fetch_manifest(tag, &config.registry)
		.await
		.context(format!("Failed to fetch agent manifest for '{tag}'"))?;
	let manifest = super::manifest::Manifest {
		tag: name.to_owned(),
		root: tap_root,
		raw: raw_toml,
	};
	resolve_manifest(manifest, config).await
}

/// Load the manifest selected by the parent, without repeating a name lookup in child config.
/// The role's dependency scripts are returned, not run.
pub async fn resolve_manifest(
	manifest: super::manifest::Manifest,
	config: &Config,
) -> Result<(Config, String, RoleDeps)> {
	let name = manifest.tag.as_str();
	let (resolved_toml, deps) = if manifest.authored() {
		// Text authored by a model is literal; never expand credential placeholders in its prompt.
		(manifest.raw.clone(), RoleDeps::default())
	} else {
		let raw_toml = &manifest.raw;
		let tap_root = &manifest.root;
		// Resolve capabilities before input/env/dep resolution
		let (resolved_toml, dep_entries) = registry::resolve_capabilities(raw_toml, tap_root, &config.capabilities)
			.context("Failed to resolve agent capabilities")?;
		// INPUT first (persistent credential store), then ENV (environment / .env
		// fallback), under one escape scope so `{{{{ENV:KEY}}}}` stays literal.
		let resolved_toml = inputs::resolve_manifest_placeholders(&resolved_toml).await?;
		// A bad `# Uses:` header fails the load, not the agent's first delegation.
		(resolved_toml, RoleDeps::grouped(dep_entries))
	};
	let mut agents = crate::agent::taps::list_agent_headers().context("Failed to list tap agents")?;
	agents.retain(|a| a.tag != name);
	agents.push(manifest.header());
	reachable_agents(name, true, &agents)?;
	// Always inject the agent name as the role name — manifests never need to declare it. A
	// `@version` pinned the manifest fetched above; it is not part of the name that skills,
	// capabilities and `# Uses:` reach bind to.
	let tagged_toml = prepare_role_manifest(&resolved_toml, name).context("Failed to prepare agent manifest")?;
	let mut base = config.clone();
	base.roles.retain(|role| role.name != name);
	let mut merged = merge_agent_toml(&base, &tagged_toml).context("Failed to merge agent manifest into config")?;
	let role = merged
		.role_map
		.get(name)
		.with_context(|| format!("Agent manifest for '{name}' must define at least one new [[roles]] entry"))?;
	merged.authored_grants = manifest.grants(&role.mcp)?;
	if merged.authored_grants.is_some() {
		for server in &role.mcp.server_refs {
			anyhow::ensure!(
				config.mcp.servers.iter().any(|s| s.name() == server),
				"Required server '{server}' for authored role '{name}' is unavailable"
			);
		}
	}
	let role = role.name.clone();

	// Apply tap model override if configured: the exact tag first, then an alias of it (a key
	// written under the name the agent had before a rename), then its namespace
	let mut model_keys = vec![name.to_owned()];
	model_keys.extend(crate::agent::taps::alias_tags_of(name)?);
	model_keys.push(namespace_of(name).to_owned());
	merged.tap_model_override = model_keys.iter().find_map(|key| config.taps.get(key)).cloned();
	if let Some(tap_model) = &merged.tap_model_override {
		merged.model_profile.model.clone_from(tap_model);
		crate::log_debug!("Applied tap model override: {} -> {}", name, tap_model);
	}
	if config.reload.is_some() {
		merged
			.reload_manifests
			.push(std::sync::Arc::new(crate::config::reload::ManifestOverlay {
				role: name.to_owned(),
				toml: tagged_toml,
				model_keys,
			}));
	}
	merged.tap_manifest = Some(std::sync::Arc::new(manifest));
	Ok((merged, role, deps))
}

/// Prepare the role entry of a tap manifest: inject the tag (e.g. `"tap"`)
/// as the `name` field of the first `[[roles]]` entry. Manifests never need to
/// declare their own name — the tag IS the identity.
///
/// Works on the parsed value so descriptions with quotes or backslashes
/// cannot break the TOML.
fn prepare_role_manifest(toml_str: &str, tag: &str) -> Result<String> {
	// The tag IS the role identity — "doctor" becomes the role name.
	// This matches what resolve_config_and_role returns as the role string.
	let role_name = tag;

	let mut value: toml::Value = toml::from_str(toml_str).context("Failed to parse agent manifest TOML")?;

	if let Some(toml::Value::Array(roles)) = value.get_mut("roles") {
		if let Some(toml::Value::Table(table)) = roles.first_mut() {
			table.insert("name".to_string(), toml::Value::String(role_name.to_string()));
		}
	}

	toml::to_string(&value).context("Failed to re-serialize agent manifest TOML")
}

/// The agents `tag` may hand a task to, sorted by tag, each once.
///
/// A base agent (`<ns>`, `caller_is_tap_agent`) reaches the variants of its own namespace, as
/// if its `# Uses:` header listed them, plus what the header declares: `<ns>`, `<ns>:<variant>`,
/// or `*` for every other agent, variants included. A variant (`<ns>:<variant>`) reaches
/// nobody: its `# Uses:` header is not read. A caller that is not a tap agent (a role from the
/// local config, even one named like a tap agent) has no header and reaches every other agent.
pub fn reachable_agents<'a>(
	tag: &str,
	caller_is_tap_agent: bool,
	agents: &'a [crate::agent::taps::TapAgentHeader],
) -> Result<Vec<&'a crate::agent::taps::TapAgentHeader>> {
	if !caller_is_tap_agent {
		return Ok(agents.iter().filter(|a| a.tag != tag).collect());
	}
	let Some(caller) = agents.iter().find(|a| a.tag == tag) else {
		anyhow::bail!("`{tag}` is not an agent of an installed tap");
	};
	if tag.contains(':') {
		return Ok(Vec::new());
	}
	if caller.header.uses.iter().any(String::is_empty) {
		anyhow::bail!(
			"`{tag}` declares `# Uses: {}`, which has an empty entry",
			caller.header.uses.join(", ")
		);
	}
	let mut reachable: Vec<&crate::agent::taps::TapAgentHeader> = agents
		.iter()
		.filter(|a| namespace_of(&a.tag) == tag && a.tag != tag)
		.collect();
	for entry in &caller.header.uses {
		let declared = format!("`{tag}` declares `# Uses: {entry}`");
		if entry == ALL_AGENTS_ENTRY {
			reachable.extend(agents.iter().filter(|a| a.tag != tag));
			continue;
		}
		let entry = canonical_tag(entry);
		if entry == tag {
			anyhow::bail!("{declared}, which is its own name");
		}
		let callee = agents
			.iter()
			.find(|a| a.tag == entry)
			.with_context(|| format!("{declared}, but no such agent exists"))?;
		reachable.push(callee);
	}
	// An agent named explicitly and again through `*` or as a variant would otherwise appear twice.
	reachable.sort_by(|a, b| a.tag.cmp(&b.tag));
	reachable.dedup_by(|a, b| a.tag == b.tag);
	Ok(reachable)
}

#[cfg(test)]
#[path = "resolver_tests.rs"]
mod tests;
