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

//! Registry client: fetch and cache agent manifests.
//!
//! Tag format: `name` or `name@version`; a name is lowercase letters, digits and hyphens.
//! Example:    `developer`, `developer@1.2`
//!
//! Manifests are cached at `~/.local/share/octomind/agents/<tag>.<tap and ref>.toml`, with the `:` of a variant tag written as `_`.
//! If the cached file is older than `cache_ttl_hours`, it is refreshed in the background
//! while the cached copy is returned immediately.
//!
//! Sources are resolved from user taps (see `agent::taps`) — user taps first, built-in last.

use anyhow::{Context, Result};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::config::registry::RegistryConfig;

/// The variant that is the base agent of its namespace: `agents/<ns>/default.toml`.
pub const DEFAULT_VARIANT: &str = "default";

/// Whether `name` is a valid namespace or variant: it starts with a lowercase letter and holds
/// lowercase letters, digits and hyphens.
pub fn is_valid_agent_name(name: &str) -> bool {
	name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
		&& name
			.chars()
			.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The canonical form of a tag: `<ns>:default` is the base agent `<ns>`.
pub fn canonical_tag(tag: &str) -> &str {
	tag.strip_suffix(":default").unwrap_or(tag)
}

/// The namespace of a tag: `<ns>` for both `<ns>` and `<ns>:<variant>`.
pub fn namespace_of(tag: &str) -> &str {
	tag.split_once(':').map_or(tag, |(namespace, _)| namespace)
}

/// Split a canonical tag into its namespace and the manifest file stem: `<ns>` is
/// `("<ns>", "default")`, `<ns>:<variant>` is `("<ns>", "<variant>")`.
pub fn manifest_parts(tag: &str) -> (&str, &str) {
	tag.split_once(':').unwrap_or((tag, DEFAULT_VARIANT))
}

/// The community agent tags that were retired, one `old tag<TAB>current agent` row each. A tag
/// of a private tap (`acme:reviewer`) is not in it.
const RETIRED_AGENT_TAGS: &str = include_str!("retired_agent_tags.tsv");

/// The lead agent of a retired domain: a bare domain name (`content`) started `content:chief`.
const RETIRED_LEAD_VARIANT: &str = "chief";

/// The agent that replaced the retired tag `tag`; `None` for every other tag. A bare name of a
/// retired domain names the agent that replaced its lead; a name that is still an agent
/// (`developer`) is not retired.
pub fn current_agent_tag(tag: &str) -> Option<&'static str> {
	let replaced = |retired_tag: &str| {
		RETIRED_AGENT_TAGS
			.lines()
			.filter_map(|row| row.split_once('\t'))
			.find_map(|(retired, current)| (retired == retired_tag).then_some(current))
	};
	if tag.contains(':') {
		return replaced(tag);
	}
	replaced(&format!("{tag}:{RETIRED_LEAD_VARIANT}")).filter(|current| *current != tag)
}

/// Parse a tag string into `(canonical tag, version)`. A tag is `<ns>` or `<ns>:<variant>`.
///
/// - `developer`          → `("developer", None)`
/// - `developer:default`  → `("developer", None)`
/// - `developer:rust@1.2` → `("developer:rust", Some("1.2"))`
pub fn parse_tag(tag: &str) -> Result<(String, Option<String>)> {
	let (name, version) = match tag.split_once('@') {
		Some((name, version)) => (name, Some(version)),
		None => (tag, None),
	};

	let mut parts = name.split(':');
	let valid = version.is_none_or(|version| !version.is_empty())
		&& parts.by_ref().take(2).all(is_valid_agent_name)
		&& parts.next().is_none();
	if !valid {
		anyhow::bail!(
			"Invalid agent tag '{tag}': a tag is '<namespace>' or '<namespace>:<variant>', each lowercase letters, digits and hyphens, starting with a letter"
		);
	}

	Ok((canonical_tag(name).to_string(), version.map(str::to_string)))
}

/// What a cached manifest was read from: the tap, and for the built-in tap the ref as well. A
/// manifest cached from another tap or ref is a different cache entry, so changing
/// `[registry] tap` or `ref` never serves the old file.
fn cache_source(tap: &crate::agent::taps::Tap) -> Result<String> {
	if tap.local_path.is_none() && tap.name == crate::agent::taps::built_in_tap()?.name {
		return Ok(format!("{}@{}", tap.name, crate::agent::taps::built_in_tap_ref()?));
	}
	Ok(tap.name.clone())
}

/// Local cache path for a manifest of `name` read from `source` (see [`cache_source`]).
fn cache_path(name: &str, source: &str) -> Result<PathBuf> {
	let dir = crate::directories::get_octomind_data_dir()?.join("agents");
	fs::create_dir_all(&dir).context(format!("Failed to create agent cache dir: {}", dir.display()))?;
	// A name is letters, digits, hyphens and one `:` (not valid in a file name on Windows), so
	// the `_` it becomes cannot be mistaken for part of the name.
	let file_part = |text: &str| -> String {
		text.chars()
			.map(|c| {
				if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
					c
				} else {
					'_'
				}
			})
			.collect()
	};
	Ok(dir.join(format!("{}.{}.toml", file_part(name), file_part(source))))
}
/// Write the manifest cache atomically: temp file in the same directory, fsync, then rename over the destination.
///
/// A plain `fs::write` truncates the destination first, so a concurrent reader (another process refreshing the
/// same manifest) can observe a half-written TOML and fail to parse it. `rename()` over the destination is atomic on
/// POSIX, so readers always see either the old or the new content.
fn write_cache_atomic(path: &Path, content: &str) -> Result<()> {
	let dir = path.parent().context("cache path has no parent directory")?;
	let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
	use std::io::Write;
	tmp.write_all(content.as_bytes())?;
	tmp.flush()?;
	tmp.as_file().sync_all()?;
	tmp.persist(path).map_err(|e| e.error)?;
	Ok(())
}

/// Check whether a cached file is stale (older than ttl).
fn is_stale(path: &PathBuf, ttl_hours: u64) -> bool {
	let Ok(meta) = fs::metadata(path) else {
		return true;
	};
	let Ok(modified) = meta.modified() else {
		return true;
	};
	let age = SystemTime::now().duration_since(modified).unwrap_or(Duration::MAX);
	age > Duration::from_secs(ttl_hours * 3600)
}

/// Fetch raw TOML from a tap for the given agent name.
///
/// For GitHub taps: reads from cloned repo at `~/.local/share/octomind/taps/user/octomind-repo/`
/// For local taps: reads from the specified local path
async fn fetch_from_tap(tap: &crate::agent::taps::Tap, name: &str) -> Result<String> {
	let manifest_path = tap.agent_manifest(name)?;
	fs::read_to_string(&manifest_path).context(format!(
		"Failed to read manifest from tap '{}': {}",
		tap.name,
		manifest_path.display()
	))
}

/// Fetch a manifest for `tag` from the registry, using cache when fresh.
///
/// Sources are loaded from user taps (user taps first, built-in default last).
/// If the same manifest is found in multiple taps, the first one wins and a
/// warning is printed.
///
/// Returns `(raw_toml, tap_root)` — the TOML string and the root directory of
/// the tap that provides it (used to locate dep scripts at `<tap_root>/deps/`).
pub async fn fetch_manifest(tag: &str, registry: &RegistryConfig) -> Result<(String, PathBuf)> {
	let (name, _version) = parse_tag(tag)?;
	let taps = crate::agent::taps::load_taps().context("Failed to load taps")?;

	// Find the first tap that provides this manifest — this is always the tap root
	// used for dep scripts, regardless of whether we serve TOML from cache.
	let provides_manifest =
		|tap: &crate::agent::taps::Tap| tap.agent_manifest(&name).map(|path| path.exists()).unwrap_or(false);
	let providing_tap = taps.iter().find(|tap| provides_manifest(tap)).cloned();
	if providing_tap.is_none() {
		crate::agent::taps::explain_missing_agent(&name)?;
	}
	// Without a provider a cached copy is still served, read from the built-in tap's entry.
	let cache = match &providing_tap {
		Some(tap) => cache_path(&name, &cache_source(tap)?)?,
		None => cache_path(&name, &cache_source(&crate::agent::taps::built_in_tap()?)?)?,
	};

	// Warn if multiple taps provide this manifest (first wins, like Homebrew)
	let providing_count = taps.iter().filter(|tap| provides_manifest(tap)).count();
	if providing_count > 1 {
		if let Some(ref tap) = providing_tap {
			crate::log_debug!("'{}' found in multiple taps — using first match: {}", tag, tap.name);
		}
	}

	// Resolve tap root — fall back to default tap dir if no live tap found
	let tap_root = providing_tap
		.as_ref()
		.and_then(|t| t.local_dir().ok())
		.unwrap_or_else(|| {
			crate::agent::taps::built_in_tap()
				.and_then(|tap| tap.local_dir())
				.unwrap_or_default()
		});

	// Return cached copy if fresh
	if cache.exists() && !is_stale(&cache, registry.cache_ttl_hours) {
		let toml =
			fs::read_to_string(&cache).context(format!("Failed to read cached manifest: {}", cache.display()))?;
		return Ok((toml, tap_root));
	}

	// If stale but exists, return cached and refresh in background
	if cache.exists() {
		let cached =
			fs::read_to_string(&cache).context(format!("Failed to read cached manifest: {}", cache.display()))?;

		let name_bg = name.clone();
		let cache_path_bg = cache.clone();
		let taps_bg = taps.clone();
		tokio::spawn(async move {
			for tap in &taps_bg {
				if let Ok(content) = fetch_from_tap(tap, &name_bg).await {
					let _ = write_cache_atomic(&cache_path_bg, &content);
					return;
				}
			}
		});

		return Ok((cached, tap_root));
	}

	// No cache — fetch synchronously from taps in order. A miss is repeated once after the
	// refreshes this process started have ended: a tag published since the last refresh
	// (a renamed agent on the first run after an upgrade) is in the clone only then.
	let mut waited_for_refresh = false;
	loop {
		let mut tap_errors: Vec<String> = Vec::new();
		for tap in &taps {
			match fetch_from_tap(tap, &name).await {
				Ok(content) => {
					let _ = cache_source(tap)
						.and_then(|source| cache_path(&name, &source))
						.and_then(|path| write_cache_atomic(&path, &content));
					let root = tap.local_dir().unwrap_or_default();
					return Ok((content, root));
				}
				Err(e) => {
					tap_errors.push(format!("  - {}: {}", tap.name, e));
				}
			}
		}

		if !waited_for_refresh
			&& tokio::task::spawn_blocking(crate::agent::taps::wait_for_started_refreshes)
				.await
				.context("Failed to wait for the tap refresh")?
		{
			waited_for_refresh = true;
			continue;
		}

		let detail = if tap_errors.is_empty() {
			"No taps configured".to_string()
		} else {
			tap_errors.join("\n")
		};
		anyhow::bail!(
			"Failed to fetch agent manifest for '{}' from all taps:\n{}",
			tag,
			detail
		)
	}
}

/// Metadata header for a tap agent manifest.
///
/// Every `<tap>/agents/<ns>/<variant>.toml` opens with required
/// `# Title:` and `# Description:` header comments. That convention IS the
/// schema — we don't carry parallel structured fields. `parse_agent_meta`
/// reads those header lines directly; missing values are a hard error.
#[derive(Debug, Clone)]
pub struct AgentMeta {
	pub title: String,
	pub description: String,
}

/// One role enumerated from a tap. Naming follows the agent-facing surface:
/// callers refer to these as "roles" (the unit they `run`); internally the
/// string is still the agent's tag, `<ns>` or `<ns>:<variant>`.
#[derive(Debug, Clone)]
pub struct TapAgent {
	/// Role identifier: the agent's tag — e.g. `developer` or `developer:rust`.
	pub role: String,
	pub meta: AgentMeta,
	/// Tap that provides this manifest (first-wins precedence).
	pub source_tap: String,
}

const HEADER_TITLE: &str = "# Title:";
const HEADER_DESCRIPTION: &str = "# Description:";
const HEADER_USES: &str = "# Uses:";
const USES_SEPARATOR: char = ',';

/// Header fields of a manifest as written. Absent or empty fields stay `None`.
#[derive(Debug, Clone, Default)]
pub struct AgentHeader {
	pub title: Option<String>,
	pub description: Option<String>,
	/// Entries of `# Uses:` as written, trimmed, empty ones included: a malformed line must
	/// break only the agent that declares it, so the reachable-agents lookup rejects them.
	pub uses: Vec<String>,
}

/// Read `Title`, `Description` and `Uses` from the manifest's header comment block.
///
/// Scans the leading comment block (everything before the first non-comment,
/// non-blank line) for lines of the form:
///
/// ```text
/// # Title: <title>
/// # Description: <description>
/// # Uses: <entry>[, <entry>…]
/// ```
pub fn parse_agent_header(raw_toml: &str) -> AgentHeader {
	let mut header = AgentHeader::default();
	let non_empty = |rest: &str| Some(rest.trim().to_string()).filter(|v| !v.is_empty());
	for line in raw_toml.lines() {
		let trimmed = line.trim_start();
		// Stop at first non-comment, non-blank line — header block ends here.
		if !trimmed.is_empty() && !trimmed.starts_with('#') {
			break;
		}
		if let Some(rest) = trimmed.strip_prefix(HEADER_TITLE) {
			header.title = non_empty(rest).or(header.title);
		} else if let Some(rest) = trimmed.strip_prefix(HEADER_DESCRIPTION) {
			header.description = non_empty(rest).or(header.description);
		} else if let Some(rest) = trimmed.strip_prefix(HEADER_USES) {
			header.uses = rest
				.split(USES_SEPARATOR)
				.map(|entry| entry.trim().to_string())
				.collect();
		}
	}
	header
}

/// Extract `Title` and `Description` from the manifest's header comment block.
///
/// Both are required. Returns an error if either is absent — we own the
/// authoring convention, so there's no fallback.
pub fn parse_agent_meta(raw_toml: &str, tag: &str) -> Result<AgentMeta> {
	let header = parse_agent_header(raw_toml);
	let title = header
		.title
		.ok_or_else(|| anyhow::anyhow!("Agent '{tag}' is missing required `# Title:` header comment."))?;
	let description = header
		.description
		.ok_or_else(|| anyhow::anyhow!("Agent '{tag}' is missing required `# Description:` header comment."))?;
	Ok(AgentMeta { title, description })
}

#[cfg(test)]
#[path = "registry_meta_tests.rs"]
mod meta_tests;

/// Enumerate every agent installed across all configured taps.
///
/// Walks each tap's `agents/` directory, reads `<ns>/default.toml` and `<ns>/<variant>.toml`,
/// extracts the `# Title:` / `# Description:` header comments (required by
/// tap-level linting), and returns `TapAgent` entries in first-tap-wins
/// order (later taps with same tag are skipped). Used by the `tap` core
/// tool to power `discover`.
pub fn list_all_tap_agents() -> Result<Vec<TapAgent>> {
	let taps = crate::agent::taps::get_taps().context("Failed to load taps for agent enumeration")?;

	let mut seen: HashSet<String> = HashSet::new();
	let mut out: Vec<TapAgent> = Vec::new();

	for tap in &taps {
		for (role, path) in tap.agent_manifests().unwrap_or_default() {
			if seen.contains(&role) {
				continue;
			}
			let raw = match fs::read_to_string(&path) {
				Ok(s) => s,
				Err(_) => continue,
			};
			let meta = parse_agent_meta(&raw, &role)?;
			seen.insert(role.clone());
			out.push(TapAgent {
				role,
				meta,
				source_tap: tap.name.clone(),
			});
		}
	}

	out.sort_by(|a, b| a.role.cmp(&b.role));
	Ok(out)
}

/// One public workflow enumerated from a tap. The invocable identifier is the
/// file stem (what you pass to `octomind workflow <name>`); `description` comes
/// from the workflow's top-level `description` field.
#[derive(Debug, Clone)]
pub struct TapWorkflow {
	/// Invocable name = file stem of `<tap>/workflows/<name>.toml`.
	pub name: String,
	pub description: String,
	/// Tap that provides this workflow (first-wins precedence).
	pub source_tap: String,
}

/// Enumerate every public workflow installed across all configured taps.
///
/// Walks each tap's `workflows/` directory, reads `<name>.toml`, and extracts
/// the top-level `description` field. First-tap-wins on duplicate names (same
/// precedence as `taps::fetch_workflow`). Used to power `octomind workflow`
/// (no arg) listing and shell completion.
pub fn list_all_tap_workflows() -> Result<Vec<TapWorkflow>> {
	let taps = crate::agent::taps::get_taps().context("Failed to load taps for workflow enumeration")?;

	let mut seen: HashSet<String> = HashSet::new();
	let mut out: Vec<TapWorkflow> = Vec::new();

	for tap in &taps {
		let dir = match tap.workflows_dir() {
			Ok(d) if d.is_dir() => d,
			_ => continue,
		};
		let entries = match fs::read_dir(&dir) {
			Ok(e) => e,
			Err(_) => continue,
		};
		for entry in entries.flatten() {
			let path = entry.path();
			if path.extension().and_then(|s| s.to_str()) != Some("toml") {
				continue;
			}
			let name = match path.file_stem().and_then(|s| s.to_str()) {
				Some(s) => s.to_string(),
				None => continue,
			};
			if seen.contains(&name) {
				continue;
			}
			let raw = match fs::read_to_string(&path) {
				Ok(s) => s,
				Err(_) => continue,
			};
			// Best-effort description; skip files that don't parse as TOML.
			let description = match toml::from_str::<toml::Value>(&raw) {
				Ok(v) => v.get("description").and_then(|d| d.as_str()).unwrap_or("").to_string(),
				Err(_) => continue,
			};
			seen.insert(name.clone());
			out.push(TapWorkflow {
				name,
				description,
				source_tap: tap.name.clone(),
			});
		}
	}

	out.sort_by(|a, b| a.name.cmp(&b.name));
	Ok(out)
}

/// A resolved capability — split across two files in the tap:
///
/// - `<tap>/capabilities/<name>/config.toml` — capability-level metadata
///   (`triggers = [...]`). Required, shared across all providers.
/// - `<tap>/capabilities/<name>/<provider>.toml` — provider-specific MCP
///   wiring (deps, server_refs, allowed_tools, mcp.servers).
///
/// The deterministic routing layer uses triggers; `description` (the provider
/// file's `# Title:` and `# Description:` header comments) is what the
/// evaluation seam's Choice shows the model. `capability list` shows name +
/// first few triggers as preview.
#[derive(Debug, Clone)]
pub struct ResolvedCapability {
	pub name: String,
	/// `<title>. <description>` from the provider file's header block; the
	/// trigger phrases when a tap author left the headers out.
	pub description: String,
	/// Required. Phrases a user might write to trigger this capability —
	/// drive the deterministic auto-activation path (mean-of-top-K cosine
	/// + margin gate). Authored in `<tap>/capabilities/<name>/config.toml`.
	pub triggers: Vec<String>,
	/// Optional domain bindings from `<tap>/capabilities/<name>/config.toml`.
	/// Empty = capability is available in every role (filesystem-style universal
	/// utility). Non-empty = capability only loads when the active role's
	/// name (`developer`) is in this list.
	/// Hard-bound: applies to auto-activation, `capability list`, `capability
	/// discover`, manual `capability enable`, and `OCTOMIND_CAPABILITIES`
	/// env loading. There is no bypass — out-of-domain access is rejected
	/// everywhere so a `medical:*` role never sees code-search and a
	/// `developer:*` role never sees medical-reference.
	pub domains: Vec<String>,
	pub deps: Vec<String>,
	pub server_refs: Vec<String>,
	pub allowed_tools: Vec<String>,
	pub mcp_servers: Vec<crate::config::McpServerConfig>,
	/// Env keys this capability's wiring references (`capability_env_keys`).
	/// Every load path gates on all of them being set and non-empty.
	pub required_env_keys: Vec<String>,
	/// Root of the tap that provided this capability (first-wins across
	/// `get_taps()`). Used to resolve `<tap_root>/deps/<org>/<tool>.sh`
	/// paths when activation needs to run dep installers.
	pub tap_root: PathBuf,
}

/// True when the capability is available to the given runtime domain.
/// Empty `cap_domains` means universal (no restriction). Non-empty restricts
/// to namespaces: a session of an agent matches when the namespace of its tag is listed. A
/// listed name of a retired domain (`content`) is the agent that replaced it.
///
/// The single shared filter — used at every consumption site so the rule is
/// consistent (auto-activation, list, discover, enable, env-load).
pub fn cap_available_in_domain(cap_domains: &[String], current: &str) -> bool {
	let namespace = namespace_of(current);
	cap_domains.is_empty()
		|| cap_domains
			.iter()
			.any(|d| d == namespace || current_agent_tag(d) == Some(namespace))
}

/// Every `{{ENV:KEY}}` in a capability's provider wiring — server env,
/// headers, command, args, and URL — since a server can't start with any of
/// them unset. Read from the parsed TOML so commented-out examples don't
/// count; escaped `{{{{ENV:…}}}}` literals are not keys.
fn capability_env_keys(cap: &toml::Value) -> Result<Vec<String>> {
	let wiring = toml::to_string(cap).context("Failed to re-serialize capability wiring")?;
	Ok(crate::agent::inputs::extract_env_keys(
		&crate::agent::inputs::protect_escaped_braces(&wiring),
	))
}

/// Read `triggers` (required) and `domains` (optional) arrays from
/// `<cap_dir>/config.toml`. Returns `(triggers, domains)`.
///
/// `triggers` errors when absent or empty — we own the schema in the tap, so
/// triggers are required. `domains` defaults to empty (universal availability)
/// when absent. Both arrays trim whitespace and drop empty entries silently.
fn read_capability_config(cap_dir: &Path, cap_name: &str) -> Result<(Vec<String>, Vec<String>)> {
	let config_path = cap_dir.join("config.toml");
	if !config_path.exists() {
		anyhow::bail!(
			"Capability '{cap_name}' is missing `config.toml` (expected at {})",
			config_path.display()
		);
	}
	let raw = fs::read_to_string(&config_path).with_context(|| format!("Failed to read {}", config_path.display()))?;
	let value: toml::Value =
		toml::from_str(&raw).with_context(|| format!("Failed to parse {}", config_path.display()))?;

	let read_string_array = |field: &str| -> Vec<String> {
		value
			.get(field)
			.and_then(|u| u.as_array())
			.map(|arr| {
				arr.iter()
					.filter_map(|v| v.as_str())
					.map(str::trim)
					.filter(|s| !s.is_empty())
					.map(String::from)
					.collect()
			})
			.unwrap_or_default()
	};

	let triggers = read_string_array("triggers");
	if triggers.is_empty() {
		anyhow::bail!(
			"Capability '{cap_name}' has no `triggers = [...]` in {}. \
			 Author 5–15 short trigger phrases — they drive the deterministic \
			 routing layer that activates this capability when the user's \
			 message embeds close to one of them.",
			config_path.display()
		);
	}
	let domains = read_string_array("domains");
	Ok((triggers, domains))
}

/// Parse a capability and return its resolved components.
///
/// `cap_ref` takes the same forms as `capabilities = [...]` in an agent
/// manifest — bare name, `octomind/<name>` or `<org>/<name>` — resolved by
/// `capability_source`. Reads two files from the owning tap:
/// - `<tap>/capabilities/<name>/config.toml` — `triggers` (required)
/// - `<tap>/capabilities/<name>/<provider>.toml` — provider wiring
///
/// `<provider>` is taken from `config.capabilities` overrides (keyed by bare
/// name), defaulting to `"default"`. Used at runtime when a skill declares
/// `capabilities: [...]`, by `capability enable`, or when
/// `auto_activate_capabilities` flips a capability on. The returned `name`
/// is always the bare name.
pub fn parse_capability_toml(cap_ref: &str, overrides: &HashMap<String, String>) -> Result<ResolvedCapability> {
	let (provider_path, tap_root) = capability_source(cap_ref, None, overrides)?;
	let cap_name = capability_bare_name(cap_ref);
	let cap_dir = provider_path
		.parent()
		.expect("provider file lives inside its capability directory");

	let (triggers, domains) = read_capability_config(cap_dir, cap_name)?;

	let cap_str = fs::read_to_string(&provider_path)
		.with_context(|| format!("Failed to read provider file: {}", provider_path.display()))?;
	let cap: toml::Value = toml::from_str(&cap_str)
		.with_context(|| format!("Failed to parse provider file: {}", provider_path.display()))?;

	let description = match parse_agent_meta(&cap_str, cap_name) {
		Ok(meta) => format!("{}. {}", meta.title, meta.description),
		Err(_) => triggers.join("; "),
	};

	let mut resolved = ResolvedCapability {
		name: cap_name.to_string(),
		description,
		triggers,
		domains,
		deps: Vec::new(),
		server_refs: Vec::new(),
		allowed_tools: Vec::new(),
		mcp_servers: Vec::new(),
		required_env_keys: capability_env_keys(&cap)?,
		tap_root,
	};

	// [deps] require
	if let Some(deps) = cap
		.get("deps")
		.and_then(|d| d.get("require"))
		.and_then(|r| r.as_array())
	{
		resolved.deps = deps.iter().filter_map(|v| v.as_str().map(String::from)).collect();
	}

	// [roles.mcp] server_refs
	if let Some(refs) = cap
		.get("roles")
		.and_then(|r| r.get("mcp"))
		.and_then(|m| m.get("server_refs"))
		.and_then(|s| s.as_array())
	{
		resolved.server_refs = refs.iter().filter_map(|v| v.as_str().map(String::from)).collect();
	}

	// [roles.mcp] allowed_tools
	if let Some(tools) = cap
		.get("roles")
		.and_then(|r| r.get("mcp"))
		.and_then(|m| m.get("allowed_tools"))
		.and_then(|a| a.as_array())
	{
		resolved.allowed_tools = tools.iter().filter_map(|v| v.as_str().map(String::from)).collect();
	}

	// [[mcp.servers]] blocks — deserialize into McpServerConfig
	if let Some(servers) = cap.get("mcp").and_then(|m| m.get("servers")).and_then(|s| s.as_array()) {
		for server_val in servers {
			let server_str = toml::to_string(server_val).unwrap_or_default();
			match toml::from_str::<crate::config::McpServerConfig>(&server_str) {
				Ok(server_config) => {
					resolved.mcp_servers.push(server_config);
				}
				// Don't silently drop — a malformed block means the capability
				// activates without the server it needs. Surface it.
				Err(e) => crate::log_error!(
					"Capability '{}': skipping malformed [[mcp.servers]] block: {}",
					cap_name,
					e
				),
			}
		}
	}

	Ok(resolved)
}

/// How long a process reuses its capability list before reading the taps again.
/// Octomind's own tap changes clear the list at once; this bounds how long a
/// change written from outside the process (the cloud editing a personal tap)
/// stays unseen.
const CAPABILITY_CATALOG_TTL: Duration = Duration::from_secs(60);

/// The installed capabilities as last read, and what they were read for.
struct CapabilityCatalog {
	read_at: Instant,
	tap_dirs: Vec<PathBuf>,
	overrides: HashMap<String, String>,
	capabilities: Vec<ResolvedCapability>,
}

/// Reading every capability costs a file open per capability per tap, which is
/// seconds when the data dir is a network mount. Startup, every turn's
/// auto-activation and `capability discover` all need the same list.
static CAPABILITY_CATALOG: parking_lot::Mutex<Option<CapabilityCatalog>> = parking_lot::Mutex::new(None);

/// Enumerate every capability installed across all configured taps.
///
/// Collects unique capability names across each tap's `capabilities/`
/// directory (first-tap-wins precedence — same as `parse_capability_toml`) and
/// returns the resolved metadata for each, sorted by name. Used at runtime by
/// the `capability` tool to answer `list` and `discover` queries without the
/// agent needing to know which tap provides what. The list is read once per
/// [`CAPABILITY_CATALOG_TTL`] and shared by every caller in the process.
pub fn list_all_capabilities(overrides: &HashMap<String, String>) -> Result<Vec<ResolvedCapability>> {
	let taps = crate::agent::taps::get_taps().context("Failed to load taps for capability enumeration")?;
	let tap_dirs: Vec<PathBuf> = taps.iter().filter_map(|tap| tap.local_dir().ok()).collect();

	// Held while reading, so concurrent callers wait for one read instead of
	// each walking the taps.
	let mut catalog = CAPABILITY_CATALOG.lock();
	if let Some(current) = catalog
		.as_ref()
		.filter(|c| c.read_at.elapsed() < CAPABILITY_CATALOG_TTL && c.tap_dirs == tap_dirs && &c.overrides == overrides)
	{
		return Ok(current.capabilities.clone());
	}

	let capabilities = read_all_capabilities(&tap_dirs, overrides);
	*catalog = Some(CapabilityCatalog {
		read_at: Instant::now(),
		tap_dirs,
		overrides: overrides.clone(),
		capabilities: capabilities.clone(),
	});
	Ok(capabilities)
}

/// Drop the shared capability list so the next caller reads the taps again.
/// Called after octomind itself changes a tap (add, remove, clone, pull).
pub fn invalidate_capability_catalog() {
	*CAPABILITY_CATALOG.lock() = None;
}

fn read_all_capabilities(tap_dirs: &[PathBuf], overrides: &HashMap<String, String>) -> Vec<ResolvedCapability> {
	let mut seen_names: HashSet<String> = HashSet::new();
	let mut resolved: Vec<ResolvedCapability> = Vec::new();

	for tap_root in tap_dirs {
		let cap_dir = tap_root.join("capabilities");
		if !cap_dir.is_dir() {
			continue;
		}
		let entries = match fs::read_dir(&cap_dir) {
			Ok(e) => e,
			Err(_) => continue,
		};
		for entry in entries.flatten() {
			let is_dir = entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
			if !is_dir {
				continue;
			}
			let cap_name = entry.file_name().to_string_lossy().to_string();
			if seen_names.contains(&cap_name) {
				continue;
			}
			// parse_capability_toml iterates taps internally and applies the same
			// first-wins precedence; we just collect unique names here.
			if let Ok(r) = parse_capability_toml(&cap_name, overrides) {
				seen_names.insert(cap_name);
				resolved.push(r);
			}
		}
	}

	resolved.sort_by(|a, b| a.name.cmp(&b.name));
	resolved
}

/// Prefix that points a capability reference at the built-in baseline tap.
/// Named for the tap's own identity, not the org that hosts it — the tap is
/// `octomind`, regardless of which GitHub account the configured built-in tap lives under.
pub const BASELINE_TAP_PREFIX: &str = "octomind";

/// The bare capability name behind a reference: `octomind/memory-read` and
/// `memory-read` both name the capability `memory-read`. Provider overrides
/// and the runtime active-capability registry are keyed by it.
pub fn capability_bare_name(cap_ref: &str) -> &str {
	cap_ref.split_once('/').map_or(cap_ref, |(_, name)| name)
}

/// Locate a capability reference: `(provider file, owning tap root)`.
///
/// - `memory-read` — searched across taps in order, first hit wins; when
///   expanding an agent manifest (`agent_tap_root`) its own tap goes first.
///   Same rule `fetch_manifest` uses for agent tags, so a tap can pull in
///   capabilities it doesn't ship itself.
/// - `octomind/memory-read` — pinned to the baseline tap, no search.
/// - `acme/memory-read` — pinned to the connected tap named `acme/<repo>`. Taps
///   are addressed by their org segment; if an org has several, the first wins.
///
/// Pinning exists because search means a third-party tap shipping its own
/// `core` would otherwise shadow the baseline for someone else's agent.
///
/// Shared by manifest expansion (`resolve_capabilities`) and runtime
/// activation (`parse_capability_toml`) so every entry point that names a
/// capability accepts the same three forms.
///
/// The owning root is returned alongside the file, not just the file, because
/// the capability's `[deps] require` scripts live in *its* tap — resolving them
/// against the agent's tap is how a cross-tap capability breaks at dep time.
fn capability_source(
	cap_ref: &str,
	agent_tap_root: Option<&Path>,
	overrides: &HashMap<String, String>,
) -> Result<(PathBuf, PathBuf)> {
	// Overrides are keyed by bare capability name — a provider swap applies to
	// the capability, not to the tap it was reached through.
	let provider_file = |name: &str| format!("{}.toml", overrides.get(name).map(|s| s.as_str()).unwrap_or("default"));
	let candidate = |root: &Path, name: &str| root.join("capabilities").join(name).join(provider_file(name));

	let Some((prefix, name)) = cap_ref.split_once('/') else {
		// Unprefixed: agent's own tap first so a tap always wins for its own
		// agents, then every connected tap in order.
		if let Some(own_root) = agent_tap_root {
			let own = candidate(own_root, cap_ref);
			if own.exists() {
				return Ok((own, own_root.to_path_buf()));
			}
		}
		let taps = crate::agent::taps::get_taps().context("Failed to load taps for capability resolution")?;
		for tap in &taps {
			let Ok(root) = tap.local_dir() else { continue };
			let path = candidate(&root, cap_ref);
			if path.exists() {
				return Ok((path, root));
			}
		}
		anyhow::bail!(
			"Capability file not found: {} (searched {} connected tap(s) for capabilities/{}/{})",
			cap_ref,
			taps.len(),
			cap_ref,
			provider_file(cap_ref)
		);
	};

	if name.is_empty() {
		anyhow::bail!("Capability reference '{cap_ref}' has an empty name after '{prefix}/'");
	}

	let root = if prefix == BASELINE_TAP_PREFIX {
		crate::agent::taps::built_in_tap()?
			.local_dir()
			.context("Failed to locate the baseline tap")?
	} else {
		let taps = crate::agent::taps::get_taps().context("Failed to load taps for capability resolution")?;
		taps.iter()
			.find(|tap| tap.name.split('/').next() == Some(prefix))
			.map(|tap| tap.local_dir())
			.transpose()?
			.ok_or_else(|| {
				anyhow::anyhow!(
					"No connected tap for prefix '{prefix}/' in '{cap_ref}' — \
					 use a bare name to search every tap, '{BASELINE_TAP_PREFIX}/' for the \
					 baseline tap, or add the tap with `octomind tap {prefix}/<repo>`"
				)
			})?
	};

	let path = candidate(&root, name);
	if !path.exists() {
		anyhow::bail!(
			"Capability file not found: {} (pinned to {}, looked in {})",
			cap_ref,
			prefix,
			path.display()
		);
	}
	Ok((path, root))
}

/// Resolve `capabilities = [...]` declared in an agent manifest.
///
/// Each entry is either `<name>` (this agent's tap) or `octomind/<name>` (the
/// baseline tap) — see `capability_source`. The file loaded is
/// `<owning tap>/capabilities/<name>/<provider>.toml`, where `<provider>`
/// comes from the user's `[capabilities]` config overrides, falling back to
/// `"default"` when not overridden.
///
/// Merges into the agent TOML:
/// - `[deps] require` → union
/// - `[roles.mcp] server_refs` → union
/// - `[roles.mcp] allowed_tools` → union
/// - `[[mcp.servers]]` blocks → append (deduplicated by name)
///
/// Strips the `capabilities = [...]` line from the output.
///
/// Returns the rewritten TOML plus every dep entry paired with the tap root it
/// must run against. Callers must use those pairs rather than re-parsing
/// `[deps] require` from the output, which no longer records where each dep
/// came from.
pub fn resolve_capabilities(
	raw_toml: &str,
	tap_root: &Path,
	overrides: &HashMap<String, String>,
) -> Result<(String, Vec<(String, PathBuf)>)> {
	let mut value: toml::Value = toml::from_str(raw_toml).context("Failed to parse agent manifest TOML")?;

	// Deps declared by the agent itself always belong to the agent's own tap.
	let own_deps: Vec<(String, PathBuf)> = value
		.get("deps")
		.and_then(|d| d.get("require"))
		.and_then(|r| r.as_array())
		.map(|arr| {
			arr.iter()
				.filter_map(|v| v.as_str().map(|s| (s.to_string(), tap_root.to_path_buf())))
				.collect()
		})
		.unwrap_or_default();

	// Extract and remove capabilities list
	let cap_names: Vec<String> = match value.get("capabilities") {
		Some(toml::Value::Array(arr)) => arr.iter().filter_map(|v| v.as_str().map(String::from)).collect(),
		_ => return Ok((raw_toml.to_string(), own_deps)), // No capabilities declared — pass through
	};
	if let toml::Value::Table(t) = &mut value {
		t.remove("capabilities");
	}

	// Collect merged values from all capability files
	let mut all_deps: Vec<(String, PathBuf)> = own_deps;
	let mut all_server_refs: Vec<String> = Vec::new();
	let mut all_allowed_tools: Vec<String> = Vec::new();
	let mut all_mcp_servers: Vec<toml::Value> = Vec::new();
	let mut seen_server_names: HashSet<String> = HashSet::new();

	// Track server names already in the agent manifest
	if let Some(servers) = value
		.get("mcp")
		.and_then(|m| m.get("servers"))
		.and_then(|s| s.as_array())
	{
		for s in servers {
			if let Some(name) = s.get("name").and_then(|n| n.as_str()) {
				seen_server_names.insert(name.to_string());
			}
		}
	}

	for cap_ref in &cap_names {
		let (cap_path, cap_root) = capability_source(cap_ref, Some(tap_root), overrides)?;

		let cap_str = fs::read_to_string(&cap_path)
			.with_context(|| format!("Failed to read capability file: {}", cap_path.display()))?;
		let cap: toml::Value = toml::from_str(&cap_str)
			.with_context(|| format!("Failed to parse capability file: {}", cap_path.display()))?;

		// Same gate as the runtime load paths: a listed capability whose keys
		// are unset is skipped, so the agent starts without that tool instead
		// of stopping to ask for a key it may never need.
		if let Err(missing) = crate::mcp::runtime::capability::check_env_readiness(&capability_env_keys(&cap)?) {
			crate::log_info!(
				"Capability '{}' skipped — set {} to enable it",
				cap_ref,
				missing.join(", ")
			);
			continue;
		}

		// [deps] require
		if let Some(deps) = cap
			.get("deps")
			.and_then(|d| d.get("require"))
			.and_then(|r| r.as_array())
		{
			for d in deps {
				if let Some(s) = d.as_str() {
					if !all_deps.iter().any(|(name, _)| name == s) {
						all_deps.push((s.to_string(), cap_root.clone()));
					}
				}
			}
		}

		// [roles.mcp] server_refs
		if let Some(refs) = cap
			.get("roles")
			.and_then(|r| r.get("mcp"))
			.and_then(|m| m.get("server_refs"))
			.and_then(|s| s.as_array())
		{
			for r in refs {
				if let Some(s) = r.as_str() {
					if !all_server_refs.contains(&s.to_string()) {
						all_server_refs.push(s.to_string());
					}
				}
			}
		}

		// [roles.mcp] allowed_tools
		if let Some(tools) = cap
			.get("roles")
			.and_then(|r| r.get("mcp"))
			.and_then(|m| m.get("allowed_tools"))
			.and_then(|a| a.as_array())
		{
			for t in tools {
				if let Some(s) = t.as_str() {
					if !all_allowed_tools.contains(&s.to_string()) {
						all_allowed_tools.push(s.to_string());
					}
				}
			}
		}

		// [[mcp.servers]] blocks — deduplicate by name
		if let Some(servers) = cap.get("mcp").and_then(|m| m.get("servers")).and_then(|s| s.as_array()) {
			for server in servers {
				let name = server.get("name").and_then(|n| n.as_str()).unwrap_or("");
				if !name.is_empty() && seen_server_names.insert(name.to_string()) {
					all_mcp_servers.push(server.clone());
				}
			}
		}
	}

	// Merge deps into agent value. `all_deps` is already seeded with the
	// agent's own deps, so this is the full set — the per-dep tap root is
	// dropped here and returned separately.
	if !all_deps.is_empty() {
		let merged: Vec<String> = all_deps.iter().map(|(name, _)| name.clone()).collect();

		let deps_table = value
			.as_table_mut()
			.unwrap()
			.entry("deps")
			.or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
		if let toml::Value::Table(t) = deps_table {
			t.insert(
				"require".to_string(),
				toml::Value::Array(merged.into_iter().map(toml::Value::String).collect()),
			);
		}
	}

	// Merge server_refs and allowed_tools into [roles] entries
	// The agent manifest has [[roles]] as an array — merge into each entry's mcp section
	if let Some(toml::Value::Array(roles)) = value.get_mut("roles") {
		for role in roles.iter_mut() {
			if let toml::Value::Table(role_table) = role {
				let mcp = role_table
					.entry("mcp")
					.or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
				if let toml::Value::Table(mcp_table) = mcp {
					// server_refs
					merge_string_array(mcp_table, "server_refs", &all_server_refs);
					// allowed_tools
					merge_string_array(mcp_table, "allowed_tools", &all_allowed_tools);
				}
			}
		}
	}

	// Append [[mcp.servers]] blocks
	if !all_mcp_servers.is_empty() {
		let mcp = value
			.as_table_mut()
			.unwrap()
			.entry("mcp")
			.or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
		if let toml::Value::Table(mcp_table) = mcp {
			let servers = mcp_table
				.entry("servers")
				.or_insert_with(|| toml::Value::Array(Vec::new()));
			if let toml::Value::Array(arr) = servers {
				arr.extend(all_mcp_servers);
			}
		}
	}

	let rendered =
		toml::to_string(&value).context("Failed to re-serialize agent manifest after capability resolution")?;
	Ok((rendered, all_deps))
}

/// Merge a list of strings into an existing TOML array field, deduplicating.
fn merge_string_array(table: &mut toml::map::Map<String, toml::Value>, key: &str, additions: &[String]) {
	let existing: Vec<String> = table
		.get(key)
		.and_then(|v| v.as_array())
		.map(|arr| arr.iter().filter_map(|v| v.as_str().map(String::from)).collect())
		.unwrap_or_default();

	let mut merged = existing;
	for item in additions {
		if !merged.contains(item) {
			merged.push(item.clone());
		}
	}

	table.insert(
		key.to_string(),
		toml::Value::Array(merged.into_iter().map(toml::Value::String).collect()),
	);
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
