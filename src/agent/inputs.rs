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

//! Handles `{{INPUT:KEY}}` and `{{ENV:KEY}}` placeholders in agent manifests.
//!
//! **`{{INPUT:KEY}}`** — persistent credential store:
//! 1. Loads previously stored values from `~/.local/share/octomind/inputs.toml`
//! 2. Prompts the user for any missing values (once, then saves them)
//! 3. Substitutes all placeholders and returns the resolved string
//!
//! **`{{ENV:KEY}}`** — environment variable with `.env` fallback:
//! 1. If `KEY` is set in the environment (and non-empty), use it directly
//! 2. Otherwise prompt the user, then persist to `./.env` in the current directory
//!    (the tool already loads `.env` automatically on next run)
//!
//! ENV resolution always runs after INPUT resolution.

use anyhow::{Context, Result};
use std::collections::HashMap;
use std::fs;
use std::future::Future;
use std::io::{self, Write};

const INPUT_PLACEHOLDER_PREFIX: &str = "{{INPUT:";
const INPUT_PLACEHOLDER_SUFFIX: &str = "}}";

const ENV_PLACEHOLDER_PREFIX: &str = "{{ENV:";
const ENV_PLACEHOLDER_SUFFIX: &str = "}}";

// ---------------------------------------------------------------------------
// Non-interactive scope
//
// When set, `prompt_user` fails fast instead of blocking on stdin. Used by
// `tap run` so a missing INPUT/ENV value
// surfaces as a structured error in the parent agent's tool result rather
// than deadlocking on a prompt the user can't answer.
// ---------------------------------------------------------------------------

tokio::task_local! {
	static NON_INTERACTIVE: bool;
}

/// Run `f` with the non-interactive flag set. Any `prompt_user` call inside
/// the future returns a `Missing …` error instead of reading stdin. CLI
/// entry points never call this, so the interactive flow is unchanged.
///
/// Not an `async fn`: its state would hold `f` twice, doubling the size of what it wraps.
pub fn with_non_interactive<F, T>(f: F) -> impl Future<Output = T>
where
	F: Future<Output = T>,
{
	NON_INTERACTIVE.scope(true, f)
}

/// Set for the whole process by entry points that have no person at stdin:
/// `octomind server` (stdin is nothing) and `octomind acp` (stdin is the
/// protocol stream). A prompt there would read EOF or a protocol frame as the
/// answer, and `resolve_env_vars` would save that into `./.env` — where, loaded
/// with override on every later start, it shadows the real environment.
static PROCESS_NON_INTERACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Make every later `prompt_user` in this process fail instead of reading stdin.
pub fn set_process_non_interactive() {
	PROCESS_NON_INTERACTIVE.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Returns `true` if prompts are refused here: the current async task is inside
/// `with_non_interactive`, the process was marked non-interactive, or the caller works
/// for an agent hosted in this process, whose stdin is its host's.
pub fn is_non_interactive() -> bool {
	PROCESS_NON_INTERACTIVE.load(std::sync::atomic::Ordering::Relaxed)
		|| in_non_interactive_scope()
		|| crate::acp::hosted::is_hosted()
}

/// Returns `true` inside `with_non_interactive` only. MCP elicitation uses this
/// rather than [`is_non_interactive`]: a server or ACP process has no terminal,
/// yet its sessions' clients can still answer.
pub fn in_non_interactive_scope() -> bool {
	NON_INTERACTIVE.try_with(|v| *v).unwrap_or(false)
}

/// One ACP process serves one client, so the client's identity is process-wide: set when that
/// client is another octomind agent (see `AGENT_CLIENT_NAME`), never cleared in production.
static PROCESS_DELEGATED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Mark this process as started by another agent, so its sessions answer as a tool result.
pub fn set_process_delegated() {
	PROCESS_DELEGATED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Returns `true` if the caller's client is another octomind agent: the one that started
/// this process, or the one that hosts the caller's agent inside its own process.
pub fn is_delegated() -> bool {
	PROCESS_DELEGATED.load(std::sync::atomic::Ordering::Relaxed) || crate::acp::hosted::is_hosted()
}

/// Tests share one process; each `#[serial]` test that sets the flag starts and ends clear.
#[cfg(test)]
pub(crate) fn reset_process_delegated() {
	PROCESS_DELEGATED.store(false, std::sync::atomic::Ordering::Relaxed);
}

/// Extract all unique `{{INPUT:KEY}}` keys from a raw string.
fn extract_input_keys(raw: &str) -> Vec<String> {
	let mut keys = Vec::new();
	let mut search = raw;
	while let Some(start) = search.find(INPUT_PLACEHOLDER_PREFIX) {
		let after_prefix = &search[start + INPUT_PLACEHOLDER_PREFIX.len()..];
		if let Some(end) = after_prefix.find(INPUT_PLACEHOLDER_SUFFIX) {
			let key = after_prefix[..end].to_string();
			if !key.is_empty() && !keys.contains(&key) {
				keys.push(key);
			}
			search = &after_prefix[end + INPUT_PLACEHOLDER_SUFFIX.len()..];
		} else {
			break;
		}
	}
	keys
}

/// Path to the persistent inputs store.
fn inputs_file_path() -> Result<std::path::PathBuf> {
	Ok(crate::directories::get_octomind_data_dir()?.join("inputs.toml"))
}

/// Load all stored inputs from disk. Returns empty map if file doesn't exist.
fn load_inputs() -> Result<HashMap<String, String>> {
	let path = inputs_file_path()?;
	if !path.exists() {
		return Ok(HashMap::new());
	}
	let content = fs::read_to_string(&path).context(format!("Failed to read inputs file: {}", path.display()))?;
	let table: toml::Table = toml::from_str(&content).context("Failed to parse inputs.toml")?;
	Ok(table
		.into_iter()
		.filter_map(|(k, v)| {
			if let toml::Value::String(s) = v {
				Some((k, s))
			} else {
				None
			}
		})
		.collect())
}

/// Persist a single key=value to the inputs store (upsert).
fn save_input(key: &str, value: &str) -> Result<()> {
	let path = inputs_file_path()?;
	let mut inputs = load_inputs()?;
	inputs.insert(key.to_string(), value.to_string());

	let mut table = toml::Table::new();
	for (k, v) in &inputs {
		table.insert(k.clone(), toml::Value::String(v.clone()));
	}
	let content = toml::to_string_pretty(&toml::Value::Table(table)).context("Failed to serialize inputs")?;
	fs::write(&path, content).context(format!("Failed to write inputs file: {}", path.display()))?;
	Ok(())
}

/// Prompt the user for a value on stderr (so stdout stays clean for piped output).
///
/// In non-interactive scope (see `with_non_interactive`), blocks would
/// deadlock the parent agent's tool dispatch — return a structured error
/// instead so the caller can surface a remediation message. `remedy` says how
/// to supply the value without a prompt; it differs for INPUT and ENV keys.
fn prompt_user(key: &str, remedy: &str) -> Result<String> {
	if is_non_interactive() {
		anyhow::bail!("Missing required value '{key}' and this run is non-interactive. {remedy}");
	}

	let stderr = io::stderr();
	let mut err = stderr.lock();
	write!(err, "Enter value for {key}: ").ok();
	err.flush().ok();

	let mut value = String::new();
	io::stdin()
		.read_line(&mut value)
		.context(format!("Failed to read input for {key}"))?;
	Ok(value.trim().to_string())
}

/// Resolve `{{INPUT:KEY}}` then `{{ENV:KEY}}` placeholders in one escape scope.
///
/// Escaped `{{{{…}}}}` literals are protected once before both passes and
/// restored once after them. Resolving the two separately would let the INPUT
/// pass unescape `{{{{ENV:KEY}}}}` into a live `{{ENV:KEY}}`, which the ENV
/// pass would then prompt for — e.g. placeholder syntax quoted in prose.
pub async fn resolve_manifest_placeholders(raw: &str) -> Result<String> {
	let protected = protect_escaped_braces(raw);
	let resolved = substitute_inputs(protected)?;
	let resolved = substitute_env_vars(resolved)?;
	Ok(restore_escaped_braces(&resolved))
}

/// Resolve all `{{INPUT:KEY}}` placeholders in `raw`.
///
/// For each key:
/// - If already stored in `~/.local/share/octomind/inputs.toml`, use that value.
/// - Otherwise prompt the user, then save for future runs.
pub async fn resolve_inputs(raw: &str) -> Result<String> {
	// Protect escaped braces BEFORE extracting keys so that
	// `{{{{INPUT:KEY}}}}` (escaped literal) is not mistaken for `{{INPUT:KEY}}`.
	let resolved = substitute_inputs(protect_escaped_braces(raw))?;
	Ok(restore_escaped_braces(&resolved))
}

/// INPUT substitution on text whose escaped braces are already protected.
fn substitute_inputs(mut result: String) -> Result<String> {
	let keys = extract_input_keys(&result);
	if keys.is_empty() {
		return Ok(result);
	}

	let mut stored = load_inputs()?;
	refuse_missing_when_non_interactive(
		keys.iter().filter(|key| !stored.contains_key(*key)),
		"Pre-populate them once by running the role interactively \
		 (`octomind run <role>`) or store them directly in \
		 `~/.local/share/octomind/inputs.toml`, then retry.",
	)?;

	for key in &keys {
		let value = if let Some(v) = stored.get(key) {
			v.clone()
		} else {
			let v = prompt_user(
				key,
				"Pre-populate it once by running the role interactively \
				 (`octomind run <role>`) or store it directly in \
				 `~/.local/share/octomind/inputs.toml`, then retry.",
			)?;
			save_input(key, &v)?;
			stored.insert(key.clone(), v.clone());
			v
		};
		let placeholder = format!("{INPUT_PLACEHOLDER_PREFIX}{key}{INPUT_PLACEHOLDER_SUFFIX}");
		result = result.replace(&placeholder, &value);
	}

	Ok(result)
}

/// Fail with every missing key at once when nobody can answer a prompt, so the
/// caller — often a parent agent reading this as a tool result — can ask for all
/// of them in one go instead of discovering them one failed run at a time.
fn refuse_missing_when_non_interactive<'a>(missing: impl Iterator<Item = &'a String>, remedy: &str) -> Result<()> {
	if !is_non_interactive() {
		return Ok(());
	}
	let missing: Vec<&str> = missing.map(String::as_str).collect();
	if missing.is_empty() {
		return Ok(());
	}
	anyhow::bail!(
		"Missing required values {} and this run is non-interactive. {remedy}",
		missing.join(", ")
	);
}

/// Protect escaped `{{{{...}}}}` sequences before substitution by replacing them
/// with a sentinel that contains no `{{` so the substitution engine ignores them.
/// Call `restore_escaped_braces` after all substitutions to get the final `{{...}}`.
pub fn protect_escaped_braces(s: &str) -> String {
	s.replace("{{{{", "\x00LBRACE\x00").replace("}}}}", "\x00RBRACE\x00")
}

/// Restore sentinels inserted by `protect_escaped_braces` back to literal `{{` / `}}`.
pub fn restore_escaped_braces(s: &str) -> String {
	s.replace("\x00LBRACE\x00", "{{").replace("\x00RBRACE\x00", "}}")
}

/// Extract all unique `{{ENV:KEY}}` keys from a raw string.
pub(crate) fn extract_env_keys(raw: &str) -> Vec<String> {
	let mut keys = Vec::new();
	let mut search = raw;
	while let Some(start) = search.find(ENV_PLACEHOLDER_PREFIX) {
		let after_prefix = &search[start + ENV_PLACEHOLDER_PREFIX.len()..];
		if let Some(end) = after_prefix.find(ENV_PLACEHOLDER_SUFFIX) {
			let key = after_prefix[..end].to_string();
			if !key.is_empty() && !keys.contains(&key) {
				keys.push(key);
			}
			search = &after_prefix[end + ENV_PLACEHOLDER_SUFFIX.len()..];
		} else {
			break;
		}
	}
	keys
}

/// Append `KEY=VALUE` to `./.env` in the current working directory.
///
/// Creates the file if it doesn't exist. Appends so existing entries are preserved.
fn save_env_to_dotenv(key: &str, value: &str) -> Result<()> {
	let dotenv_path = std::path::Path::new(".env");
	let needs_leading_newline = match fs::read(dotenv_path) {
		Ok(bytes) => !bytes.is_empty() && bytes.last() != Some(&b'\n'),
		Err(_) => false,
	};
	// Quoting prevents dotenv from treating characters of the value as expansion or comments.
	let value = if value.is_empty() {
		String::new()
	} else {
		let escaped = value.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "\\$");
		format!("\"{escaped}\"")
	};
	let line = if needs_leading_newline {
		format!("\n{}={}\n", key, value)
	} else {
		format!("{}={}\n", key, value)
	};
	let mut file = fs::OpenOptions::new()
		.create(true)
		.append(true)
		.open(dotenv_path)
		.context(format!("Failed to open .env for writing: {}", dotenv_path.display()))?;
	file.write_all(line.as_bytes())
		.context(format!("Failed to write {key} to .env"))?;
	Ok(())
}

/// Resolve all `{{ENV:KEY}}` placeholders in `raw`.
///
/// For each key:
/// - If already set in the environment (and non-empty), use it directly.
/// - Otherwise prompt the user, persist to `./.env`, then substitute.
///
/// Manifest loading uses [`resolve_manifest_placeholders`], which runs INPUT
/// and ENV under a single escape scope.
pub async fn resolve_env_vars(raw: &str) -> Result<String> {
	// Protect escaped braces BEFORE extracting keys so that
	// `{{{{ENV:KEY}}}}` (escaped literal) is not mistaken for `{{ENV:KEY}}`.
	let resolved = substitute_env_vars(protect_escaped_braces(raw))?;
	Ok(restore_escaped_braces(&resolved))
}

/// ENV substitution on text whose escaped braces are already protected.
fn substitute_env_vars(mut result: String) -> Result<String> {
	let keys = extract_env_keys(&result);
	if keys.is_empty() {
		return Ok(result);
	}
	refuse_missing_when_non_interactive(
		keys.iter().filter(|key| std::env::var_os(key).is_none()),
		"They are read from the environment: set them where this process starts \
		 (or in `./.env`), then retry.",
	)?;

	for key in &keys {
		// `Ok(v)` covers any value the user has explicitly set — including
		// the empty string. An empty stored value is a valid, intentional
		// configuration (e.g. "no token configured for this optional API");
		// re-prompting would be a regression. Only `Err` (truly unset) is
		// treated as missing.
		let value = match std::env::var(key) {
			Ok(v) => v,
			Err(_) => {
				let v = prompt_user(
					key,
					"It is read from the environment: set it where this process starts \
					 (or in `./.env`), then retry.",
				)?;
				save_env_to_dotenv(key, &v)?;
				// Also set in current process so the session can use it immediately.
				std::env::set_var(key, &v);
				v
			}
		};
		let placeholder = format!("{ENV_PLACEHOLDER_PREFIX}{key}{ENV_PLACEHOLDER_SUFFIX}");
		result = result.replace(&placeholder, &value);
	}

	Ok(result)
}

#[cfg(test)]
#[path = "inputs_inline_tests.rs"]
mod inline_tests;

#[cfg(test)]
#[path = "inputs_tests.rs"]
mod external_tests;
