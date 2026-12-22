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

//! Skill tool — tap-integrated skill discovery and context injection.
//!
//! Skills are reusable instruction packs stored in taps under
//! `<tap>/agents/<ns>/skills/<skill-name>/SKILL.md` (owned by that namespace),
//! following the AgentSkills specification
//! (https://agentskills.io/specification).
//!
//! Actions:
//! - `list`   — the session's skills by bare name, every other tap namespace's as
//!   `<namespace>/<name>` (filterable, paginated)
//! - `use`    — inject a skill's content into the current session context; another
//!   namespace's skill loads by its reference, instructions only.
//! - `forget` — remove a skill from context (triggers forced compression)

use crate::agent::taps::Tap;
use crate::config::Config;
use crate::mcp::{McpFunction, McpToolCall, McpToolResult};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::sync::Once;

#[path = "skill_remote.rs"]
mod remote;

// Thread-local to pass skill content from execute_use(silent=true) to caller.
thread_local! {
	static LAST_SKILL_CONTENT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Take the last silently-activated skill's content (if any).
/// Returns None if no silent activation happened or content was already taken.
pub fn take_silent_skill_content() -> Option<String> {
	LAST_SKILL_CONTENT.with(|cell| cell.borrow_mut().take())
}

// ---------------------------------------------------------------------------
// Skill metadata (parsed from SKILL.md frontmatter)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SkillMeta {
	pub name: String,
	pub description: String,
	pub compatibility: Option<String>,
	pub license: Option<String>,
	pub allowed_tools: Vec<String>,
	pub capabilities: Vec<String>,
	pub domains: Vec<String>,
	/// Declarative activation rules. Empty = manual only.
	pub rules: Vec<Vec<ActivateCheck>>,
}
/// Default cosine floor for `semantic(phrase)` checks. Tuned for
/// `muvon/octomind-embed` (granite-embedding-30m fine-tune).
///
/// 0.68 is the 2026-11 calibration for the granite fine-tune (the BGE
/// fine-tune ran at 0.45, the 2026-09 granite soup at 0.65). Lexical-overlap
/// noise (a "humanize the landing page" prompt clearing
/// `marketing-guest-posting` paraphrases on "blogs"/"landing" alone) is
/// filtered by this absolute floor plus the `_oos` cluster learned at
/// training time. The precision lever is the margin gate
/// (`SEMANTIC_MARGIN`) applied across candidate skills in `skill_auto`.
/// Authors override per check via `semantic(phrase, 0.7)`.
///
/// Re-calibrate after every embed retrain with
/// `octomind-tap/model/scripts/calibrate_cpus.py`. Keep this in
/// sync with `capability::AUTO_ACTIVATE_THRESHOLD`.
pub const SEMANTIC_DEFAULT_THRESHOLD: f32 = 0.68;

/// Required gap between top-1 and top-2 semantic-only skill scores in a
/// single activation cycle. Mirrors `capability::AUTO_ACTIVATE_MARGIN`. When
/// two skills are near-tied on cosine (typical for ambiguous prompts where
/// "landing page" pulls marketing/copy/ad skills together), neither fires
/// — better to abstain than activate the wrong one. Skills that match via
/// any deterministic check (file/content/grep/match/etc.) bypass this gate;
/// hand-authored regex/keyword rules are precise by construction. 0.05 →
/// 0.08 for the BGE fine-tune → 0.06 for the 2026-09 granite soup → 0.05 for
/// the 2026-11 fine-tune, calibrated with `SEMANTIC_DEFAULT_THRESHOLD`.
pub const SEMANTIC_MARGIN: f32 = 0.05;

/// Individual activation check within a group.
#[derive(Debug, Clone)]
pub enum ActivateCheck {
	/// file(Cargo.toml) — file or glob exists in workdir
	File(String),
	/// content(rust) — word-boundary match against user message content
	Content(String),
	/// grep(pattern) or grep(pattern, path_glob) — search inside files
	Grep { pattern: String, path: Option<String> },
	/// env(VAR) — environment variable is set and non-empty
	/// env(VAR=val) — environment variable equals value
	Env { var: String, value: Option<String> },
	/// match(\bdeploy\b) — regex match against user message content
	Match(String),
	/// bin(cargo) — executable is findable on PATH
	Bin(String),
	/// session(octomind) — case-insensitive substring match on current session name
	Session(String),
	/// workdir(rust) — case-insensitive substring match on working directory path
	Workdir(String),
	/// semantic(deploying to production) — BGE-small cosine vs user message
	/// must clear `threshold`. Catches paraphrases that regex/content miss
	/// ("ship to prod", "release process" → matches `deploying`).
	/// Authors compose via DNF for OR across paraphrases; one phrase per check.
	Semantic { phrase: String, threshold: f32 },
}

impl ActivateCheck {
	/// Parse a check from `type(args)` syntax.
	pub(crate) fn parse(s: &str) -> Option<Self> {
		let s = s.trim();
		let open = s.find('(')?;
		let close = s.rfind(')')?;
		if close <= open {
			return None;
		}
		let check_type = &s[..open];
		let args = &s[open + 1..close];

		match check_type {
			"file" => Some(Self::File(args.trim().to_string())),
			"content" => Some(Self::Content(args.trim().to_string())),
			"grep" => {
				let (pattern, path) = split_grep_args(args)?;
				Some(Self::Grep {
					pattern: pattern.to_string(),
					path: path.map(str::to_string),
				})
			}
			"env" => {
				if let Some((var, val)) = args.trim().split_once('=') {
					Some(Self::Env {
						var: var.trim().to_string(),
						value: Some(val.trim().to_string()),
					})
				} else {
					Some(Self::Env {
						var: args.trim().to_string(),
						value: None,
					})
				}
			}
			"match" => Some(Self::Match(args.trim().to_string())),
			"bin" => Some(Self::Bin(args.trim().to_string())),
			"session" => Some(Self::Session(args.trim().to_string())),
			"workdir" => Some(Self::Workdir(args.trim().to_string())),
			"semantic" => {
				let trimmed = args.trim();
				if trimmed.is_empty() {
					return None;
				}
				// `semantic(phrase, 0.5)` — last comma-separated piece is the
				// threshold iff it parses as f32. Otherwise the whole arg is
				// the phrase (which may legitimately contain commas).
				if let Some((phrase_raw, tail)) = trimmed.rsplit_once(',') {
					if let Ok(threshold) = tail.trim().parse::<f32>() {
						let phrase = phrase_raw.trim();
						if phrase.is_empty() {
							return None;
						}
						return Some(Self::Semantic {
							phrase: phrase.to_string(),
							threshold,
						});
					}
				}
				Some(Self::Semantic {
					phrase: trimmed.to_string(),
					threshold: SEMANTIC_DEFAULT_THRESHOLD,
				})
			}
			_ => None,
		}
	}

	/// Evaluate this check against current context.
	/// `session_name` is the current session name (e.g., "260421-141708-octomind-a1b2c3").
	/// `semantic_scores` is a precomputed cosine-similarity table for
	/// `Semantic` checks (phrase → cosine vs user message). Pass `None`
	/// when the embedding model isn't ready or no semantic checks exist;
	/// `Semantic` then evaluates to `false` (skill won't activate via
	/// semantic alone, but DNF allows other checks to still fire).
	pub fn matches(
		&self,
		content: &str,
		workdir: &std::path::Path,
		session_name: &str,
		semantic_scores: Option<&std::collections::HashMap<String, f32>>,
	) -> bool {
		match self {
			Self::File(pattern) => {
				let path = workdir.join(pattern);
				if path.exists() {
					return true;
				}
				// Try as glob
				glob::glob(&workdir.join(pattern).to_string_lossy())
					.map(|mut iter| iter.next().is_some())
					.unwrap_or(false)
			}
			Self::Content(pattern) => match_word_pattern(pattern, content),
			Self::Grep { pattern, path } => grep_workdir(pattern, path.as_deref(), workdir),
			Self::Env { var, value } => match value {
				Some(expected) => std::env::var(var).is_ok_and(|v| v == *expected),
				None => std::env::var(var).is_ok_and(|v| !v.is_empty()),
			},
			Self::Match(pattern) => regex::Regex::new(pattern)
				.map(|re| re.is_match(content))
				.unwrap_or(false),
			Self::Bin(name) => which::which(name).is_ok(),
			Self::Session(pattern) => session_name.to_lowercase().contains(&pattern.to_lowercase()),
			Self::Workdir(pattern) => workdir
				.to_string_lossy()
				.to_lowercase()
				.contains(&pattern.to_lowercase()),
			Self::Semantic { phrase, threshold } => semantic_scores
				.and_then(|scores| scores.get(phrase))
				.is_some_and(|cosine| *cosine >= *threshold),
		}
	}
}

impl std::fmt::Display for ActivateCheck {
	/// Render back into the original `type(args)` syntax.
	/// Used for user-facing activation messages (`Using skill: foo [file(Cargo.toml)]`).
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		match self {
			Self::File(p) => write!(f, "file({})", p),
			Self::Content(p) => write!(f, "content({})", p),
			Self::Grep { pattern, path } => match path {
				Some(p) => write!(f, "grep({}, {})", pattern, p),
				None => write!(f, "grep({})", pattern),
			},
			Self::Env { var, value } => match value {
				Some(v) => write!(f, "env({}={})", var, v),
				None => write!(f, "env({})", var),
			},
			Self::Match(p) => write!(f, "match({})", p),
			Self::Bin(n) => write!(f, "bin({})", n),
			Self::Session(p) => write!(f, "session({})", p),
			Self::Workdir(p) => write!(f, "workdir({})", p),
			Self::Semantic { phrase, threshold } => {
				if (*threshold - SEMANTIC_DEFAULT_THRESHOLD).abs() < 1e-6 {
					write!(f, "semantic({})", phrase)
				} else {
					write!(f, "semantic({}, {})", phrase, threshold)
				}
			}
		}
	}
}

fn is_word_char(c: char) -> bool {
	c.is_alphanumeric() || c == '_'
}

/// Split `grep(pattern[, path_glob])` on its last top-level comma, ignoring
/// commas inside regex quantifiers (`{m,n}`), groups (`(...)`), character
/// classes (`[...]`), or backslash escapes.
fn split_grep_args(args: &str) -> Option<(&str, Option<&str>)> {
	let mut escaped = false;
	let mut in_class = false;
	let mut class_start = false;
	let mut paren_depth = 0usize;
	let mut brace_depth = 0usize;
	let mut last_comma = None;

	for (idx, c) in args.char_indices() {
		if escaped {
			escaped = false;
			class_start = false;
			continue;
		}
		if c == '\\' {
			escaped = true;
			class_start = false;
			continue;
		}
		if in_class {
			if c == ']' && !class_start {
				in_class = false;
			} else if !(c == '^' && class_start) {
				class_start = false;
			}
			continue;
		}
		match c {
			'[' => {
				in_class = true;
				class_start = true;
			}
			'(' => paren_depth += 1,
			')' => paren_depth = paren_depth.saturating_sub(1),
			'{' => brace_depth += 1,
			'}' => brace_depth = brace_depth.saturating_sub(1),
			',' if paren_depth == 0 && brace_depth == 0 => last_comma = Some(idx),
			_ => {}
		}
	}

	let (pattern, path) = match last_comma {
		Some(idx) => {
			let pat = args[..idx].trim();
			let path = args[idx + 1..].trim();
			(pat, (!path.is_empty()).then_some(path))
		}
		None => (args.trim(), None),
	};
	if pattern.is_empty() {
		return None;
	}
	Some((pattern, path))
}

/// Word-boundary match: case-insensitive regex with `\b` on word edges and
/// non-word boundaries on symbol edges (so tokens like `c++`, `c#`, and `.net`
/// match as standalone terms), fallback to contains.
fn match_word_pattern(pattern: &str, text: &str) -> bool {
	let (Some(first), Some(last)) = (pattern.chars().next(), pattern.chars().next_back()) else {
		return false;
	};
	let left = if is_word_char(first) { r"\b" } else { r"(?:^|\W)" };
	let right = if is_word_char(last) { r"\b" } else { r"(?:$|\W)" };
	let re_pattern = format!(r"(?i){left}{}{right}", regex::escape(pattern));
	regex::Regex::new(&re_pattern)
		.map(|re| re.is_match(text))
		.unwrap_or_else(|_| text.to_lowercase().contains(&pattern.to_lowercase()))
}

/// Search file contents in workdir for pattern, respecting .gitignore.
fn grep_workdir(pattern: &str, path_filter: Option<&str>, workdir: &std::path::Path) -> bool {
	let path_matcher = match path_filter {
		Some(filter) => {
			let normalized = filter.replace('\\', "/");
			let normalized = normalized.strip_prefix("./").unwrap_or(&normalized);
			let Ok(compiled) = glob::Pattern::new(normalized) else {
				return false;
			};
			Some((compiled, normalized.contains('/')))
		}
		None => None,
	};
	let rel_opts = glob::MatchOptions {
		require_literal_separator: true,
		..Default::default()
	};

	let walker = ignore::WalkBuilder::new(workdir).hidden(true).git_ignore(true).build();

	let re = regex::Regex::new(pattern).ok();

	for entry in walker.flatten() {
		if !entry.file_type().map(|ft| ft.is_file()).unwrap_or(false) {
			continue;
		}
		// Apply path filter if specified: relative path when the filter includes
		// directory separators, otherwise basename.
		if let Some((ref compiled, match_relative)) = path_matcher {
			let matched = if match_relative {
				entry.path().strip_prefix(workdir).ok().is_some_and(|rel| {
					let rel_str = rel.to_string_lossy().replace('\\', "/");
					compiled.matches_with(&rel_str, rel_opts)
				})
			} else {
				let fname = entry.file_name().to_string_lossy();
				compiled.matches(&fname)
			};
			if !matched {
				continue;
			}
		}
		// Read and search
		if let Ok(contents) = std::fs::read_to_string(entry.path()) {
			let found = if let Some(ref re) = re {
				re.is_match(&contents)
			} else {
				contents.to_lowercase().contains(&pattern.to_lowercase())
			};
			if found {
				return true;
			}
		}
	}
	false
}

/// Parse the `rule:` line into a list of checks.
/// Format: `file(Cargo.toml) content(rust) grep(fn main, *.rs)`
pub(crate) fn parse_rule_line(line: &str) -> Vec<ActivateCheck> {
	let mut checks = Vec::new();
	let mut rest = line.trim();
	while !rest.is_empty() {
		let Some(open) = rest.find('(') else { break };
		// Scan for the paren that CLOSES this check, ignoring escaped parens
		// (`\(`, `\)`) and parens inside regex character classes (`[()]`) as
		// well as balanced nested groups (`match(\b(deploy|ship)\b)`).
		let mut depth = 0usize;
		let mut escaped = false;
		let mut in_class = false;
		let mut class_start = false;
		let mut close = None;
		for (offset, c) in rest[open..].char_indices() {
			if escaped {
				escaped = false;
				class_start = false;
				continue;
			}
			if c == '\\' {
				escaped = true;
				class_start = false;
				continue;
			}
			if in_class {
				if c == ']' && !class_start {
					in_class = false;
				} else if !(c == '^' && class_start) {
					class_start = false;
				}
				continue;
			}
			match c {
				'[' if depth > 0 => {
					in_class = true;
					class_start = true;
				}
				'(' => depth += 1,
				')' => {
					depth -= 1;
					if depth == 0 {
						close = Some(open + offset);
						break;
					}
				}
				_ => {}
			}
		}
		let Some(close) = close else { break };
		if let Some(check) = ActivateCheck::parse(&rest[..=close]) {
			checks.push(check);
		}
		rest = rest[close + 1..].trim_start();
	}
	checks
}

/// Parse a value that may be space-delimited (`git memory`) or YAML-array-like
/// (`["git", "memory"]`). Returns the list of items.
fn parse_space_or_array(value: &str) -> Vec<String> {
	let trimmed = value.trim();
	if trimmed.starts_with('[') && trimmed.ends_with(']') {
		// YAML array syntax: ["git", "memory"] or [git, memory]
		trimmed[1..trimmed.len() - 1]
			.split(',')
			.map(|s| s.trim().trim_matches('"').trim_matches('\'').to_string())
			.filter(|s| !s.is_empty())
			.collect()
	} else {
		// Space-delimited: git memory
		trimmed.split_whitespace().map(|s| s.to_string()).collect()
	}
}

/// Check if a skill directory contains an `activate` script.
pub(crate) fn has_activate_script(skill_dir: &std::path::Path) -> bool {
	skill_dir.join("activate").exists()
}

/// Check if a skill directory contains a `validate` script.
pub(crate) fn has_validate_script(skill_dir: &std::path::Path) -> bool {
	skill_dir.join("validate").exists()
}

/// Check if a session message contains a skill injection by tag.
pub fn is_skill_message(content: &str) -> bool {
	content.trim_start().starts_with("<skill name=\"")
}

/// Extract skill name from a skill-tagged message.
pub fn extract_skill_name(content: &str) -> Option<&str> {
	let trimmed = content.trim_start();
	let after = trimmed.strip_prefix("<skill name=\"")?;
	let end = after.find('"')?;
	Some(&after[..end])
}

/// The owner of a runtime-generated TAP injection. Older injections have no source marker.
pub(crate) fn message_tap_namespace(content: &str) -> Option<&str> {
	let (_, attrs) = content.trim_start().strip_prefix("<skill name=\"")?.split_once('\"')?;
	attrs
		.strip_prefix(" tap_namespace=\"")?
		.split_once('\"')
		.map(|(ns, _)| ns)
}

/// Split a SKILL.md into its YAML frontmatter block and body. A fence is a line
/// that is `---` apart from trailing whitespace, so CRLF files and editors that
/// leave spaces after the fence still open and close it.
fn split_frontmatter(content: &str) -> Option<(&str, &str)> {
	let trimmed = content.trim_start();
	let (open_fence, after_open) = trimmed.split_once('\n')?;
	if open_fence.trim_end() != "---" {
		return None;
	}

	let mut pos = 0;
	while pos <= after_open.len() {
		let line_end = match after_open[pos..].find('\n') {
			Some(rel) => pos + rel,
			None => after_open.len(),
		};
		if after_open[pos..line_end].trim_end() == "---" {
			let fm = after_open[..pos].trim_end_matches(['\r', '\n']);
			let body_start = if line_end < after_open.len() {
				line_end + 1
			} else {
				line_end
			};
			let body = after_open[body_start..].trim_start_matches(['\r', '\n']);
			return Some((fm, body));
		}
		if line_end == after_open.len() {
			break;
		}
		pos = line_end + 1;
	}
	None
}

/// Strip frontmatter from SKILL.md content, returning only the body.
pub(crate) fn strip_frontmatter(content: &str) -> &str {
	split_frontmatter(content).map_or(content, |(_, body)| body)
}

/// Parse YAML frontmatter from a SKILL.md file.
/// Frontmatter is delimited by `---` lines at the start of the file.
/// Returns None if the file has no valid frontmatter or missing required fields.
pub(crate) fn parse_skill_meta(content: &str) -> Option<SkillMeta> {
	parse_skill_meta_with_owner(content, None)
}

/// The frontmatter block of a SKILL.md, between its `---` fences and without
/// them. `None` when the file opens with no fence or the block never closes.
fn frontmatter(content: &str) -> Option<&str> {
	split_frontmatter(content).map(|(fm, _)| fm)
}

/// The `title` of a SKILL.md's frontmatter, when it is not empty. The
/// AgentSkills frontmatter has no such field, so `SkillMeta` leaves it to the
/// readers that want it (tap routing).
fn frontmatter_title(content: &str) -> Option<String> {
	frontmatter(content)?.lines().find_map(|line| {
		let (key, value) = line.split_once(':')?;
		let title = value.trim().trim_matches('"').trim_matches('\'').trim();
		(key.trim() == "title" && !title.is_empty()).then(|| title.to_string())
	})
}

fn parse_skill_meta_with_owner(content: &str, owner: Option<&str>) -> Option<SkillMeta> {
	let frontmatter = frontmatter(content)?;

	let mut name = None;
	let mut description = None;
	let mut compatibility = None;
	let mut license = None;
	let mut allowed_tools = Vec::new();
	let mut capabilities = Vec::new();
	let mut domains: Vec<_> = owner.into_iter().map(str::to_string).collect();
	let mut rules = Vec::new();

	let lines: Vec<&str> = frontmatter.lines().collect();
	let mut i = 0;
	while i < lines.len() {
		let line = lines[i];

		if line.trim() == "rules:" {
			i += 1;
			// Parse indented lines: each `- ` line is one AND-group
			while i < lines.len() {
				let entry_line = lines[i];
				// Stop if not indented (back to top-level)
				if !entry_line.starts_with(' ') && !entry_line.starts_with('\t') {
					break;
				}
				let trimmed = entry_line.trim();
				if let Some(rest) = trimmed.strip_prefix("- ") {
					let checks = parse_rule_line(rest);
					if !checks.is_empty() {
						rules.push(checks);
					}
				}
				i += 1;
			}
			continue;
		}

		// Regular key: value line
		if let Some((key, value)) = line.split_once(':') {
			let key = key.trim();
			let value = value.trim().trim_matches('"').trim_matches('\'').to_string();
			match key {
				"name" => name = Some(value),
				"description" => description = Some(value),
				"compatibility" => compatibility = Some(value),
				"license" => license = Some(value),
				"allowed-tools" => {
					allowed_tools = value.split_whitespace().map(|s| s.to_string()).collect();
				}
				"capabilities" => {
					capabilities = parse_space_or_array(&value);
				}
				"domains" if owner.is_none() => {
					// For non-tap skills only. A skill written before the community agents were merged names their old
					// domains (`content`), which bind it to the agents that replaced them.
					domains = parse_space_or_array(&value)
						.into_iter()
						.map(|domain| match crate::agent::registry::current_agent_tag(&domain) {
							Some(current) => current.to_string(),
							None => domain,
						})
						.collect();
				}
				_ => {}
			}
		}
		i += 1;
	}

	Some(SkillMeta {
		name: name?,
		description: description?,
		compatibility,
		license,
		allowed_tools,
		capabilities,
		domains,
		rules,
	})
}

// ---------------------------------------------------------------------------
// Resource catalog — Tier 3 (scripts/, references/, assets/)
// ---------------------------------------------------------------------------

/// Scan a skill directory for Tier 3 resources and build a catalog string.
///
/// All resources (scripts/, references/, assets/) are listed with their
/// absolute paths. The AI uses `shell` / `view` to access them on demand.
///
/// Returns an empty string when no resources are found.
pub(crate) fn build_resource_catalog(skill_dir: &Path, tap_owned: bool) -> String {
	let subdirs = ["scripts", "references", "assets"];

	let mut sections: Vec<String> = Vec::new();

	for subdir_name in &subdirs {
		let subdir = skill_dir.join(subdir_name);
		let is_dir = if tap_owned {
			subdir.symlink_metadata().is_ok_and(|meta| meta.is_dir())
		} else {
			subdir.is_dir()
		};
		if !is_dir {
			continue;
		}

		let mut entries: Vec<_> = match std::fs::read_dir(&subdir) {
			Ok(e) => e.flatten().collect(),
			Err(_) => continue,
		};
		// Sort for deterministic output
		entries.sort_by_key(|e| e.file_name());

		if entries.is_empty() {
			continue;
		}

		let mut section_lines = vec![format!("**{}/**", subdir_name)];

		for entry in &entries {
			let path = entry.path();
			let is_file = if tap_owned {
				entry.file_type().is_ok_and(|kind| kind.is_file())
			} else {
				path.is_file()
			};
			if !is_file {
				continue;
			}
			let fname = path
				.file_name()
				.map(|n| n.to_string_lossy().to_string())
				.unwrap_or_default();
			section_lines.push(format!("- `{}` — {}", fname, path.display()));
		}

		if section_lines.len() > 1 {
			sections.push(section_lines.join("\n"));
		}
	}

	if sections.is_empty() {
		return String::new();
	}

	format!("\n\n## Skill Resources\n\n{}", sections.join("\n\n"))
}

// ---------------------------------------------------------------------------
// Tool compatibility check
// ---------------------------------------------------------------------------

/// Returns the subset of `allowed_tools` that are NOT available in the current
/// session's tool map. An empty result means the skill is fully compatible.
fn missing_tools(allowed_tools: &[String]) -> Vec<String> {
	allowed_tools
		.iter()
		.filter(|t| crate::mcp::tool_map::get_server_for_tool(t).is_none())
		.cloned()
		.collect()
}

// ---------------------------------------------------------------------------
// Skill discovery across all taps
// ---------------------------------------------------------------------------

/// One skill of the manual union listed by /skill and skill(action=list).
#[derive(Debug, Clone)]
pub struct SkillEntry {
	pub meta: SkillMeta,
	pub dir: PathBuf,
	/// The bare name for a skill of the session's namespace and for a non-tap skill;
	/// `<namespace>/<name>` for a skill another namespace owns.
	pub reference: String,
}

impl SkillEntry {
	/// The namespace owning this skill when it is not the session's. Such a skill
	/// is listed and loaded by its reference only, as instructions (see execute_use).
	pub fn foreign_namespace(&self) -> Option<&str> {
		if self.reference == self.meta.name {
			return None;
		}
		Some(self.meta.domains[0].as_str())
	}
}

/// Every skill the manual surfaces offer in the current session.
pub fn find_all_skills_with_details() -> Vec<SkillEntry> {
	find_all_skills_for_namespace(crate::session::context::current_session_domain().as_deref())
}

pub(super) fn migrate_legacy_global_skills(home: &Path) {
	let legacy = home.join(".config/agents/skills");
	let entries = match fs::read_dir(&legacy) {
		Ok(entries) => entries,
		Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => return,
		Err(e) => {
			crate::log_error!("Failed to read legacy skills directory {}: {}", legacy.display(), e);
			return;
		}
	};

	let global = home.join(".agents/skills");
	if let Err(e) = fs::create_dir_all(&global) {
		crate::log_error!("Failed to create global skills directory {}: {}", global.display(), e);
		return;
	}

	let mut moved = 0;
	for entry in entries {
		let entry = match entry {
			Ok(entry) => entry,
			Err(e) => {
				crate::log_error!(
					"Failed to read an entry in legacy skills directory {}: {}",
					legacy.display(),
					e
				);
				continue;
			}
		};
		let source = entry.path();
		let destination = global.join(entry.file_name());
		match fs::symlink_metadata(&destination) {
			Ok(_) => {
				crate::log_info!(
					"Keeping legacy skill {} because {} already exists",
					source.display(),
					destination.display()
				);
				continue;
			}
			Err(e) if e.kind() == ErrorKind::NotFound => {}
			Err(e) => {
				crate::log_error!("Failed to check skill destination {}: {}", destination.display(), e);
				continue;
			}
		}
		match fs::rename(&source, &destination) {
			Ok(()) => moved += 1,
			Err(e) => crate::log_error!(
				"Failed to move legacy skill {} to {}: {}",
				source.display(),
				destination.display(),
				e
			),
		}
	}
	if let Err(e) = fs::remove_dir(&legacy) {
		if !matches!(e.kind(), ErrorKind::DirectoryNotEmpty | ErrorKind::NotFound) {
			crate::log_error!("Failed to remove legacy skills directory {}: {}", legacy.display(), e);
		}
	}
	if moved > 0 {
		crate::log_info!(
			"Moved {} entries from {} to {}",
			moved,
			legacy.display(),
			global.display()
		);
	}
}

/// Returns existing shared agent skill directories in precedence order.
/// `<workdir>/.agents/skills/` comes before `~/.agents/skills/`, so a project's
/// skill wins over a global one of the same name. Both are scanned after taps.
pub(crate) fn universal_skill_dirs(workdir: &std::path::Path) -> Vec<PathBuf> {
	static MIGRATE_LEGACY_SKILLS: Once = Once::new();
	let home = dirs::home_dir();
	MIGRATE_LEGACY_SKILLS.call_once(|| {
		if let Some(home) = &home {
			migrate_legacy_global_skills(home);
		}
	});

	let mut dirs = Vec::new();

	let project_skills = workdir.join(".agents/skills");
	if project_skills.is_dir() {
		dirs.push(project_skills);
	}

	if let Some(global_skills) = home.map(|home| home.join(".agents/skills")) {
		if global_skills.is_dir() {
			dirs.push(global_skills);
		}
	}

	dirs
}

/// Every skill a manual surface may list for a session in `namespace`: the skills
/// of that namespace and the non-tap skills by bare name (a tap skill wins a name
/// clash, as in lookup), then every other namespace's tap skills as
/// `<namespace>/<name>`, the first tap that has that namespace and name winning.
pub fn find_all_skills_for_namespace(namespace: Option<&str>) -> Vec<SkillEntry> {
	let taps = match crate::agent::taps::get_taps() {
		Ok(t) => t,
		Err(e) => {
			crate::log_debug!("skill: failed to load taps: {}", e);
			return Vec::new();
		}
	};

	let mut skills: Vec<SkillEntry> = owned_and_local_skills(&taps, namespace)
		.into_iter()
		.map(|(meta, dir)| SkillEntry {
			reference: meta.name.clone(),
			meta,
			dir,
		})
		.collect();

	// 4. Other namespaces' tap skills: explicit references, one identity per namespace.
	let mut seen_references = std::collections::HashSet::new();
	for tap in &taps {
		for owner in tap.skill_namespaces().unwrap_or_default() {
			if Some(owner.as_str()) == namespace {
				continue;
			}
			for skill in skills_in_dirs(tap.skill_dirs(&owner).unwrap_or_default().into_iter(), &owner, None) {
				let reference = format!("{owner}/{}", skill.meta.name);
				// Only a reference that use accepts, so every listed entry is loadable.
				if qualified_skill_reference(&reference).is_some() && seen_references.insert(reference.clone()) {
					skills.push(SkillEntry {
						reference,
						meta: skill.meta,
						dir: skill.dir,
					});
				}
			}
		}
	}

	skills
}

/// The skills of `namespace` and the non-tap skills, by bare name: the session's
/// own tap skills first, then shared dirs, plugins and plugin-registered dirs.
fn owned_and_local_skills(taps: &[Tap], namespace: Option<&str>) -> Vec<(SkillMeta, PathBuf)> {
	let mut skills = Vec::new();
	let mut seen_names = std::collections::HashSet::new();

	// 1. Tap skills (highest priority)
	if let Some(namespace) = namespace {
		for skill in tap_skills(taps, namespace, None) {
			if seen_names.insert(skill.meta.name.clone()) {
				skills.push((skill.meta, skill.dir));
			}
		}
	}

	// 2. Shared agent skill directories, project before global
	let workdir = crate::mcp::workdir::get_thread_working_directory();
	for dir in universal_skill_dirs(&workdir) {
		let entries = match std::fs::read_dir(&dir) {
			Ok(e) => e,
			Err(_) => continue,
		};

		for entry in entries.flatten() {
			let skill_dir = entry.path();
			if !skill_dir.is_dir() {
				continue;
			}

			let skill_md = skill_dir.join("SKILL.md");
			if !skill_md.exists() {
				continue;
			}

			let content = match std::fs::read_to_string(&skill_md) {
				Ok(c) => c,
				Err(_) => continue,
			};

			if let Some(meta) = parse_skill_meta(&content) {
				if seen_names.insert(meta.name.clone()) {
					skills.push((meta, skill_dir));
				}
			}
		}
	}

	// 3. Agent Plugins (tap plugins/, .agents/plugins/, ~/.config/agents/plugins/)
	for plugin in crate::mcp::runtime::plugin::find_plugins() {
		for skill_dir in crate::mcp::runtime::plugin::skill_dirs(&plugin) {
			let skill_md = skill_dir.join("SKILL.md");
			let content = match std::fs::read_to_string(&skill_md) {
				Ok(c) => c,
				Err(_) => continue,
			};

			if let Some(meta) = parse_skill_meta(&content) {
				if seen_names.insert(meta.name.clone()) {
					skills.push((meta, skill_dir));
				}
			}
		}
	}

	// 4. Skill directories plugins registered — always lowest authority.
	for skill_dir in super::skill_auto::plugin_skill_dirs() {
		let skill_md = skill_dir.join("SKILL.md");
		let Ok(content) = std::fs::read_to_string(&skill_md) else {
			continue;
		};
		if let Some(meta) = parse_skill_meta(&content) {
			if seen_names.insert(meta.name.clone()) {
				skills.push((meta, skill_dir));
			}
		}
	}

	skills
}

/// Find a specific available skill by name, reading SKILL.md only once.
pub fn find_skill_by_name_pub(name: &str) -> Option<(SkillMeta, PathBuf, String)> {
	find_skill_by_name(name).map(|skill| (skill.meta, skill.dir, skill.content))
}

/// A skill directory name per the AgentSkills specification: lowercase letters,
/// digits and hyphens, no leading or trailing hyphen. The namespace of a reference
/// is an agent name, which is what a tap may own skills under.
fn is_valid_skill_name(name: &str) -> bool {
	!name.is_empty()
		&& name.len() <= 64
		&& name
			.chars()
			.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
		&& !name.starts_with('-')
		&& !name.ends_with('-')
}

/// Split a `<namespace>/<name>` reference to another namespace's tap skill. Both
/// parts must be names a tap can own, so a reference never becomes a path.
pub(crate) fn qualified_skill_reference(reference: &str) -> Option<(&str, &str)> {
	let (namespace, name) = reference.split_once('/')?;
	(crate::agent::registry::is_valid_agent_name(namespace) && is_valid_skill_name(name)).then_some((namespace, name))
}

/// The key an explicitly loaded skill is active under. A skill of another namespace
/// is `<namespace>/<name>` — the reference `list` shows — so its body keeps its
/// owner while the bare name stays the current namespace's own.
pub(crate) fn active_key(reference: &str) -> &str {
	match qualified_skill_reference(reference) {
		Some((namespace, _)) if Some(namespace) != crate::session::context::current_session_domain().as_deref() => {
			reference
		}
		Some((_, name)) => name,
		None => reference,
	}
}

pub(super) struct LocalSkill {
	pub(super) meta: SkillMeta,
	pub(super) dir: PathBuf,
	content: String,
	pub(super) tap_owned: bool,
}

/// Shared discovery and resolution for tap skills. Filter on path ownership before reading
/// frontmatter, and require the same name in the directory and in SKILL.md.
pub(super) fn tap_skills<'a>(
	taps: &'a [Tap],
	namespace: &'a str,
	name: Option<&'a str>,
) -> impl Iterator<Item = LocalSkill> + 'a {
	skills_in_dirs(
		taps.iter()
			.flat_map(move |tap| tap.skill_dirs(namespace).unwrap_or_default()),
		namespace,
		name,
	)
}

/// The parse half of tap_skills: skill directories already known to belong to `namespace`.
fn skills_in_dirs<'a>(
	dirs: impl Iterator<Item = PathBuf> + 'a,
	namespace: &'a str,
	name: Option<&'a str>,
) -> impl Iterator<Item = LocalSkill> + 'a {
	dirs.filter_map(move |dir| {
		let dir_name = dir.file_name()?.to_str()?;
		if name.is_some_and(|name| name != dir_name) {
			return None;
		}
		let skill_md = dir.join("SKILL.md");
		if !skill_md.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
			return None;
		}
		let content = fs::read_to_string(skill_md).ok()?;
		let meta = parse_skill_meta_with_owner(&content, Some(namespace))?;
		if meta.name != dir_name {
			return None;
		}
		Some(LocalSkill {
			meta,
			dir,
			content,
			tap_owned: true,
		})
	})
}

/// What tap routing matches the skills of `namespace` on: `"<title>. <description>"`
/// from the SKILL.md frontmatter, one text per bare name in `taps` order, each
/// tap's skills by name. Only `tap_skills` are read, so a project, user, remote
/// or tap-wide shared skill is never a candidate. The first valid skill of a name
/// claims it even without a title: the entries it shadows never stand in, and a
/// skill without a title is no candidate. Nothing is loaded or activated.
pub(crate) fn tap_routing_texts(taps: &[Tap], namespace: &str) -> Vec<String> {
	let mut seen_names = std::collections::HashSet::new();
	tap_skills(taps, namespace, None)
		.filter(|skill| seen_names.insert(skill.meta.name.clone()))
		.filter_map(|skill| {
			let title = frontmatter_title(&skill.content)?;
			Some(if skill.meta.description.is_empty() {
				title
			} else {
				format!("{title}. {}", skill.meta.description)
			})
		})
		.collect()
}

pub(super) fn find_tap_skill(name: &str) -> Option<LocalSkill> {
	let namespace = crate::session::context::current_session_domain()?;
	let taps = match crate::agent::taps::get_taps() {
		Ok(t) => t,
		Err(e) => {
			crate::log_debug!("skill: failed to get taps: {}", e);
			return None;
		}
	};
	let mut skills = tap_skills(&taps, &namespace, Some(name));
	skills.next()
}

pub(super) fn find_skill_by_name(name: &str) -> Option<LocalSkill> {
	// Name-based lookup must not turn into a path into another skill source.
	if !matches!(Path::new(name).components().next(), Some(Component::Normal(component)) if component == name) {
		return None;
	}

	// 1. Tap skills (highest priority)
	if let Some(skill) = find_tap_skill(name) {
		return Some(skill);
	}

	find_non_tap_skill(name)
}

fn find_non_tap_skill(name: &str) -> Option<LocalSkill> {
	if !matches!(Path::new(name).components().next(), Some(Component::Normal(component)) if component == name) {
		return None;
	}

	// 2. Shared agent skill directories, project before global
	let workdir = crate::mcp::workdir::get_thread_working_directory();
	for dir in universal_skill_dirs(&workdir) {
		let skill_dir = dir.join(name);
		if !skill_dir.is_dir() {
			continue;
		}

		let skill_md = skill_dir.join("SKILL.md");
		let content = match std::fs::read_to_string(&skill_md) {
			Ok(c) => c,
			Err(_) => continue,
		};

		if let Some(meta) = parse_skill_meta(&content) {
			if meta.name == name {
				return Some(LocalSkill {
					meta,
					dir: skill_dir,
					content,
					tap_owned: false,
				});
			}
		}
	}

	// 3. Plugin skills — lowest priority
	for plugin in crate::mcp::runtime::plugin::find_plugins() {
		let skill_dir = plugin.root.join("skills").join(name);
		if !skill_dir.is_dir() {
			continue;
		}

		let skill_md = skill_dir.join("SKILL.md");
		let content = match std::fs::read_to_string(&skill_md) {
			Ok(c) => c,
			Err(_) => continue,
		};

		if let Some(meta) = parse_skill_meta(&content) {
			if meta.name == name {
				return Some(LocalSkill {
					meta,
					dir: skill_dir,
					content,
					tap_owned: false,
				});
			}
		}
	}

	// 4. Skill directories plugins registered — never shadow authored sources.
	for skill_dir in super::skill_auto::plugin_skill_dirs() {
		let skill_md = skill_dir.join("SKILL.md");
		let Ok(content) = std::fs::read_to_string(&skill_md) else {
			continue;
		};
		if let Some(meta) = parse_skill_meta(&content) {
			if meta.name == name {
				return Some(LocalSkill {
					meta,
					dir: skill_dir,
					content,
					tap_owned: false,
				});
			}
		}
	}

	None
}

/// A skill whose instructions a resumed session still holds.
pub(crate) struct RestoredSkill {
	name: String,
	tap_namespace: Option<String>,
}

/// Sort out the skill bodies of a session loaded from disk and return the skills to
/// activate again (see [`reactivate_skills`]). A body that is exactly what its installed
/// skill injects today stays where it is: the history keeps its text, so the provider's
/// prompt cache still matches, and no rule loads the skill a second time. Any other body
/// is retired (changed, forgotten, of another namespace, an older copy) and its skill has
/// to be activated anew.
pub(crate) fn restore_skill_bodies(messages: &mut [crate::session::Message], namespace: &str) -> Vec<RestoredSkill> {
	let taps = crate::agent::taps::get_taps().unwrap_or_else(|error| {
		crate::log_debug!("skill: failed to get taps: {}", error);
		Vec::new()
	});
	let mut restored: Vec<RestoredSkill> = Vec::new();
	let mut kept = std::collections::HashSet::new();
	for index in (0..messages.len())
		.rev()
		.filter(|index| messages[*index].role == "user")
	{
		let content = &messages[index].content;
		let Some(name) = extract_skill_name(content) else {
			continue;
		};
		if restored.iter().any(|skill| skill.name == name) {
			continue;
		}
		let owner = message_tap_namespace(content);
		let installed = match owner {
			Some(owner) if owner == namespace => tap_skills(&taps, namespace, Some(name)).next(),
			Some(_) => None,
			None => find_non_tap_skill(name),
		};
		let current = installed.is_some_and(|skill| {
			let resources = build_resource_catalog(&skill.dir, skill.tap_owned);
			*content == skill_message(name, &skill.meta, &skill.content, &resources, owner)
		});
		let forgotten = messages[index + 1..].iter().any(|message| {
			(message.role == "tool" || message.content.starts_with("<system-note>"))
				&& message.content.contains(&forgotten_text(name))
		});
		if current && !forgotten {
			kept.insert(index);
			restored.push(RestoredSkill {
				name: name.to_string(),
				tap_namespace: owner.map(str::to_string),
			});
		}
	}
	for (index, message) in messages.iter_mut().enumerate() {
		if !kept.contains(&index) {
			retire_tap_skill_bodies(std::slice::from_mut(message), None);
		}
	}
	restored
}

/// Mark restored skills active. Their servers come with the next user turn, as after a
/// cancelled setup: the log gives no grant, only the installed skill file does.
pub(crate) fn reactivate_skills(session_id: &crate::session::context::SessionId, skills: &[RestoredSkill]) {
	for skill in skills {
		crate::session::context::register_active_skill(session_id, &skill.name, skill.tap_namespace.as_deref());
		crate::session::context::set_skill_setup_pending(session_id, &skill.name, true);
	}
}

/// The message that carries a skill's instructions. It names where the skill comes from,
/// so a role change can retire tap skills even when another namespace reuses their names.
fn skill_message(key: &str, meta: &SkillMeta, content: &str, resources: &str, owner: Option<&str>) -> String {
	let body = strip_frontmatter(content);
	let description = meta.description.replace('"', "&quot;");
	let source = owner.map_or_else(
		|| "source=\"local\"".to_string(),
		|ns| format!("tap_namespace=\"{ns}\""),
	);
	format!("<skill name=\"{key}\" {source} description=\"{description}\">\n{body}{resources}\n</skill>")
}

/// How the history says that a skill was forgotten; a resume looks for it.
fn forgotten_text(key: &str) -> String {
	format!("Skill '{key}' removed from context")
}

/// Replace expired runtime instructions in the live context, not in the append-only log.
pub(crate) fn retire_tap_skill_bodies(messages: &mut [crate::session::Message], keep_namespace: Option<&str>) {
	for message in messages.iter_mut().filter(|message| message.role == "user") {
		// TAP validator follow-ups are actionable instructions too. Guardrail
		// validations use `validator=`, not `skill=`, and are not retired here.
		if message.content.trim_start().starts_with("<validation skill=\"") {
			message.content = "<system-note>An earlier TAP skill validator is no longer active.</system-note>".into();
			message.cached = false;
			message.cache_ttl = None;
			continue;
		}
		let Some(name) = extract_skill_name(&message.content) else {
			continue;
		};
		let retire = if let Some(owner) = message_tap_namespace(&message.content) {
			// A skill browsed under another namespace's reference does not survive a namespace
			// change, not even into its owner's: from there it is known by its bare name alone,
			// so the qualified body would be unreachable and could be loaded a second time.
			qualified_skill_reference(name).is_some() || Some(owner) != keep_namespace
		} else if message
			.content
			.trim_start()
			.starts_with(&format!("<skill name=\"{name}\" source=\"local\""))
		{
			false
		} else {
			// A legacy name alone cannot prove provenance (including if the old
			// tap no longer exists). Keep only positively identified local bodies.
			!find_non_tap_skill(name).is_some_and(|skill| {
				let content = message.content.trim_start().split_once("\">\n").map(|(_, body)| body);
				let body = strip_frontmatter(&skill.content);
				let resources = build_resource_catalog(&skill.dir, false);
				content.is_some_and(|content| content == format!("{body}{resources}\n</skill>"))
			})
		};
		if retire {
			message.content = format!("<system-note>Earlier skill '{name}' is no longer active; its instructions are not replayed.</system-note>");
			message.cached = false;
			message.cache_ttl = None;
		}
	}
}

/// Retire grants and queued instructions before building the destination role's tool filter.
pub(crate) fn revoke_tap_skills_except(session_id: &crate::session::context::SessionId, keep_namespace: Option<&str>) {
	for (name, owner) in crate::session::context::active_tap_skills(session_id) {
		// The active key of a reference load is retired with any namespace change (see
		// retire_tap_skill_bodies); its owner alone would keep it into its own namespace.
		if qualified_skill_reference(&name).is_some() || Some(owner.as_str()) != keep_namespace {
			release_skill(session_id, &name);
			crate::session::context::remove_env_skill(session_id, &name);
			crate::session::inbox::remove_skill_messages(session_id, &name);
		}
	}
}

// ---------------------------------------------------------------------------
// MCP tool definition
// ---------------------------------------------------------------------------

pub fn get_skill_function() -> McpFunction {
	McpFunction {
		name: "skill".to_string(),
		freeform: None,
		annotations: None,
		description: r#"Manage local, tap, and MCP skills. Skills are reusable instruction packs that inject domain knowledge into context.

Actions:
- list: discover available skills: your own by name, other tap namespaces' as <namespace>/<name>, and server-qualified MCP skill references. Supports optional pattern (substring filter on name/description), offset, and limit (default 20).
- use: activate a local skill or load an MCP skill as tool output. A skill of another tap namespace is loaded by its <namespace>/<name> reference from list, as instructions only: none of its capabilities, servers or scripts are enabled. For an MCP skill, use the server-qualified reference from list, or a direct skill:// URI when only one MCP skills server is connected.
- forget: remove an activated local skill from context, by the name or <namespace>/<name> reference it was loaded under. The injected text is cleaned up at the next compression, not at once.

Workflow: list to explore and use to load a skill. Your own tap skills load by bare name; another namespace's skill needs its qualified reference, and work that needs that namespace's tools is still delegated to an agent in that namespace. Forget a local skill when it is no longer needed."#.to_string(),
		parameters: json!({
			"type": "object",
			"properties": {
				"action": {
					"type": "string",
					"enum": ["list", "use", "forget"],
					"description": "Action to perform: list (discover skills), use (inject skill into context), forget (remove skill from context)"
				},
				"name": {
					"type": "string",
					"description": "Skill name, <namespace>/<name> reference of another tap namespace's skill, or server-qualified MCP skill reference (required for use and local forget)"
				},
				"resource": {
					"type": "string",
					"description": "With use on an MCP skill, read a supporting file by its URI"
				},
				"manifest": {
					"type": "string",
					"description": "Manifest identifier returned by the MCP skill. Required when reading a supporting file"
				},
				"pattern": {
					"type": "string",
					"description": "Optional substring filter applied to skill name and description (for list action)"
				},
				"offset": {
					"type": "integer",
					"description": "Pagination offset for list action (default: 0)"
				},
				"limit": {
					"type": "integer",
					"description": "Maximum number of skills to return for list action (default: 20)"
				}
			},
			"required": ["action"]
		}),
	}
}

// ---------------------------------------------------------------------------
// Tool handler
// ---------------------------------------------------------------------------

pub async fn execute_skill_tool(call: &McpToolCall, config: &Config) -> Result<McpToolResult, String> {
	let action = match call.parameters.get("action") {
		Some(Value::String(a)) if !a.trim().is_empty() => a.clone(),
		Some(_) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"action must be a string".to_string(),
			))
		}
		None => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"missing required parameter: action".to_string(),
			))
		}
	};

	match action.as_str() {
		"list" => execute_list(call).await,
		"use" => execute_use(call, UseRequest::Model, config).await,
		"use_manual_silent" => execute_use(call, UseRequest::Command, config).await,
		"use_silent" => execute_use(call, UseRequest::Preload, config).await,
		"forget" => execute_forget(call),
		other => Ok(McpToolResult::error(
			call.tool_name.clone(),
			call.tool_id.clone(),
			format!("unknown action '{}'. Valid actions: list, use, forget", other),
		)),
	}
}

async fn execute_list(call: &McpToolCall) -> Result<McpToolResult, String> {
	let pattern = match call.parameters.get("pattern") {
		Some(Value::String(p)) => Some(p.to_lowercase()),
		_ => None,
	};

	let offset = match call.parameters.get("offset") {
		Some(Value::Number(n)) => n.as_u64().unwrap_or(0) as usize,
		_ => 0,
	};

	let limit = match call.parameters.get("limit") {
		Some(Value::Number(n)) => n.as_u64().unwrap_or(20) as usize,
		_ => 20,
	};

	let local = find_all_skills_with_details();
	let remote = match remote::list().await {
		Ok(skills) => skills,
		Err(error) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				format!("{error:#}"),
			))
		}
	};
	let filtered: Vec<_> = local
		.iter()
		.map(|entry| (entry.reference.clone(), entry.meta.description.as_str(), Some(entry)))
		.chain(remote.iter().map(|(server, skill)| {
			(
				format!("{server}:{}", skill.uri),
				skill.frontmatter.description.as_str(),
				None,
			)
		}))
		.filter(|(name, description, _)| {
			pattern.as_ref().is_none_or(|pattern| {
				name.to_lowercase().contains(pattern) || description.to_lowercase().contains(pattern)
			})
		})
		.collect();

	let total = filtered.len();

	if total == 0 {
		let msg = if pattern.is_some() {
			"No skills found matching the pattern.".to_string()
		} else {
			"No skills found. Add tap skills under agents/<namespace>/skills/<name>/SKILL.md for the owning agent namespace.".to_string()
		};
		return Ok(McpToolResult::success(
			call.tool_name.clone(),
			call.tool_id.clone(),
			msg,
		));
	}

	// Paginate
	let page: Vec<_> = filtered.iter().skip(offset).take(limit).collect();
	let page_len = page.len();

	// Get active skills for current session to mark them
	let active_skills = crate::session::context::current_session_id()
		.map(|sid| crate::session::context::get_active_skills(&sid))
		.unwrap_or_default();

	// Format as table
	let mut lines = vec![format!(
		"Found {} skill(s){}:",
		total,
		if pattern.is_some() { " matching pattern" } else { "" }
	)];
	lines.push(String::new());

	for (name, description, entry) in page {
		let active_marker = if active_skills.contains(name) {
			" ✓ [active]"
		} else {
			""
		};
		let compat_marker = match entry {
			// Another namespace's skill loads as instructions only: no capability
			// loading follows, so its tools and scripts are not announced.
			Some(entry) if entry.foreign_namespace().is_some() => {
				format!(
					" [{} · instructions only]",
					entry.foreign_namespace().unwrap_or_default()
				)
			}
			Some(entry) => {
				let unavailable = missing_tools(&entry.meta.allowed_tools);
				if unavailable.is_empty() {
					String::new()
				} else {
					format!(" ⚠️ [missing tools: {}]", unavailable.join(", "))
				}
			}
			None => " [MCP]".to_string(),
		};
		lines.push(format!("**{name}**{active_marker}{compat_marker}"));
		lines.push(format!("  {description}"));
		if let Some(compat) = entry.and_then(|entry| entry.meta.compatibility.as_ref()) {
			lines.push(format!("  Compatibility: {compat}"));
		}
		lines.push(String::new());
	}

	if offset + limit < total {
		lines.push(format!(
			"Showing {}-{} of {}. Use offset={} to see more.",
			offset + 1,
			offset + page_len,
			total,
			offset + limit
		));
	}

	Ok(McpToolResult::success(
		call.tool_name.clone(),
		call.tool_id.clone(),
		lines.join("\n"),
	))
}

/// Resolve the tools a capability grants on a server the role already runs.
/// The role's own filter may hide these tools, but an authored role has a
/// fixed set of tools and gets nothing.
async fn resolve_role_server_grant(
	role_server: &crate::config::McpServerConfig,
	allowed_tools: &[String],
	config: &Config,
) -> Vec<String> {
	if config.authored_grants.is_some() {
		return Vec::new();
	}
	let filter = super::capability::filter_for_server(allowed_tools, role_server.name());
	super::capability::static_server_grant(role_server, filter, config).await
}

/// Register + enable one dynamically-loaded server on behalf of a skill, with
/// capability refcounting so forget offloads it when the last skill releases
/// it. Returns the server name when the server is available (config-level
/// servers count as available but are not skill-owned), else the warning to show.
/// `tool_filter` holds the bare tool names the origin allows on this server;
/// `None` exposes them all.
async fn enable_skill_server(
	server_config: crate::config::McpServerConfig,
	tool_filter: Option<Vec<String>>,
	(origin, skill): (&str, &str),
	config: &Config,
	config_server_names: &std::collections::HashSet<String>,
) -> Result<String, String> {
	let server_name = server_config.name().to_string();

	// Domain-level server (loaded at session init) — skip, not our responsibility
	if config_server_names.contains(&server_name) {
		crate::log_debug!(
			"skill: {} server '{}' already config-level, skipping",
			origin,
			server_name
		);
		return Ok(server_name);
	}

	// Register only when needed; enabling filtered tools merges into the
	// session's function list without claiming another owner's functions.
	let registered = if crate::mcp::runtime::dynamic::is_dynamic(&server_name) {
		Ok(())
	} else {
		crate::mcp::runtime::dynamic::register_server(server_config)
	};
	let enabled = match registered {
		Ok(()) => {
			crate::mcp::runtime::dynamic::enable_server_with_owner(&server_name, tool_filter, config, Some(skill)).await
		}
		Err(e) => Err(e),
	};
	match enabled {
		Ok(_) => Ok(server_name),
		Err(e) => {
			crate::log_debug!("skill: {} server '{}' failed: {:#}", origin, server_name, e);
			Err(format!("⚠️ Server '{server_name}' of {origin} failed to load: {e:#}"))
		}
	}
}

/// Who asked for a skill. A preload (OCTOMIND_SKILLS, auto-activation) names its
/// skills by bare name in the owning namespace only; a model or `/skill` call may
/// also name another namespace's tap skill explicitly, as `<namespace>/<name>`.
enum UseRequest<'a> {
	Model,
	Command,
	Preload,
	Automatic(&'a mut crate::session::chat::session::ChatSession),
}

/// What a use reference names: the skill, the key it is active under (see active_key)
/// and, for another namespace's skill, its owner. That skill loads as instructions only.
struct UseTarget {
	skill: LocalSkill,
	key: String,
	foreign_owner: Option<String>,
}

fn resolve_use(reference: &str, request: &UseRequest<'_>) -> Option<UseTarget> {
	// A preload keeps the bare lookup: it never reaches another namespace's skill.
	let qualified = match request {
		UseRequest::Preload | UseRequest::Automatic(_) => None,
		_ => qualified_skill_reference(reference),
	};
	let skill = match qualified {
		Some((namespace, name)) => {
			let taps = match crate::agent::taps::get_taps() {
				Ok(taps) => taps,
				Err(e) => {
					crate::log_debug!("skill: failed to get taps: {}", e);
					return None;
				}
			};
			let mut skills = tap_skills(&taps, namespace, Some(name));
			skills.next()?
		}
		None => find_skill_by_name(reference)?,
	};
	let foreign_owner = match qualified {
		Some((namespace, _)) if Some(namespace) != crate::session::context::current_session_domain().as_deref() => {
			Some(namespace.to_string())
		}
		_ => None,
	};
	Some(UseTarget {
		skill,
		key: active_key(reference).to_string(),
		foreign_owner,
	})
}

/// Advice uses discovery for references, but takes identity and metadata from `skill(use)`.
pub(super) fn find_advice_skills() -> Vec<SkillEntry> {
	find_all_skills_with_details()
		.into_iter()
		.filter_map(|entry| {
			if remote::reference(&entry.reference).is_some() {
				return None;
			}
			let target = resolve_use(&entry.reference, &UseRequest::Model)?;
			Some(SkillEntry {
				reference: entry.reference,
				meta: target.skill.meta,
				dir: target.skill.dir,
			})
		})
		.collect()
}

/// The key the `/skill` toggle acts on for `reference`, when it names a loadable
/// skill: a bare name, the session's own `<namespace>/<name>` alias, or another
/// namespace's skill by its reference.
pub(crate) fn manual_toggle_key(reference: &str) -> Option<String> {
	resolve_use(reference, &UseRequest::Command).map(|target| target.key)
}

pub(super) async fn execute_automatic_use(
	call: &McpToolCall,
	session: &mut crate::session::chat::session::ChatSession,
	config: &Config,
) -> Result<McpToolResult, String> {
	execute_use(call, UseRequest::Automatic(session), config).await
}

async fn execute_use(call: &McpToolCall, request: UseRequest<'_>, config: &Config) -> Result<McpToolResult, String> {
	let silent = !matches!(request, UseRequest::Model);
	let name = match call.parameters.get("name") {
		Some(Value::String(n)) if !n.trim().is_empty() => n.clone(),
		Some(_) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"name must be a non-empty string".to_string(),
			))
		}
		None => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"missing required parameter: name".to_string(),
			))
		}
	};

	let session_id = match crate::session::context::current_session_id() {
		Some(id) => id,
		None => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"skill use requires an active session".to_string(),
			))
		}
	};

	if !silent {
		if let Some(reference) = remote::reference(&name) {
			return Ok(match remote::load(reference, call).await {
				Ok(content) => McpToolResult::success(call.tool_name.clone(), call.tool_id.clone(), content),
				Err(error) => McpToolResult::error(call.tool_name.clone(), call.tool_id.clone(), format!("{error:#}")),
			});
		}
	}

	let Some(UseTarget {
		skill: LocalSkill {
			meta,
			dir: skill_dir,
			content,
			tap_owned,
		},
		key,
		foreign_owner,
	}) = resolve_use(&name, &request)
	else {
		return Ok(McpToolResult::error(
			call.tool_name.clone(),
			call.tool_id.clone(),
			format!(
				"Skill '{}' not found. Use skill(action=\"list\") to see available skills.",
				name
			),
		));
	};

	// Already active — inform but don't re-inject. A skill whose setup was cancelled
	// midway goes on: its body is in the session, its servers are not all loaded.
	let setup_pending = crate::session::context::skills_pending_setup(&session_id).contains(&key);
	if !setup_pending && crate::session::context::has_active_skill(&session_id, &key) {
		if matches!(request, UseRequest::Automatic(_)) {
			return Err(format!("skill '{key}' is already active"));
		}
		return Ok(McpToolResult::success(
			call.tool_name.clone(),
			call.tool_id.clone(),
			format!(
				"Skill '{}' is already active in this session. Use forget to remove it first.",
				key
			),
		));
	}

	// Tier 3: append resource catalog (scripts/, references/, assets/). Another
	// namespace's skill brings instructions only: no scripts, capabilities or servers.
	let resources = if foreign_owner.is_some() {
		String::new()
	} else {
		build_resource_catalog(&skill_dir, tap_owned)
	};

	let owner = tap_owned.then(|| meta.domains[0].as_str());
	let injection_content = skill_message(&key, &meta, &content, &resources, owner);
	let injection_content = match request {
		_ if setup_pending => None,
		UseRequest::Automatic(session) => {
			// Commit body and active state together before best-effort capability setup
			// can yield. A failed write must not leave active state or grants behind.
			session
				.add_system_managed_user_message(&injection_content)
				.map_err(|error| format!("failed to inject auto-activated skill '{key}': {error}"))?;
			crate::session::context::register_active_skill(&session_id, &key, owner);
			crate::session::context::set_skill_setup_pending(&session_id, &key, true);
			None
		}
		_ => Some(injection_content),
	};

	// Auto-load required capabilities — resolves to MCP servers and enables them.
	// Uses refcounting so shared capabilities are only offloaded when the last skill forgets.
	let mut cap_messages = Vec::new();
	// Collect config-level server names to avoid touching domain-owned servers
	let config_server_names: std::collections::HashSet<String> = config
		.mcp
		.servers
		.iter()
		.map(|server| server.name().to_string())
		.collect();
	if !meta.capabilities.is_empty() && foreign_owner.is_none() {
		let overrides = config.capabilities.clone();

		for cap_name in &meta.capabilities {
			match crate::agent::registry::parse_capability_toml(cap_name, &overrides) {
				Ok(resolved) => {
					// Env readiness gate: skip capabilities whose required env
					// vars are not set. The skill still activates but without
					// the unconfigured capability.
					if let Err(missing) =
						crate::mcp::runtime::capability::check_env_readiness(&resolved.required_env_keys)
					{
						crate::log_debug!(
							"skill: skipping capability '{}' — missing env vars: {}",
							cap_name,
							missing.join(", ")
						);
						cap_messages.push(format!(
							"⚠️ Capability '{}' skipped — missing env vars: {}",
							cap_name,
							missing.join(", ")
						));
						continue;
					}
					// A capability can bring a command instead of a server: run its
					// install scripts, as `capability enable` does. On failure the
					// skill still activates, without this capability.
					if let Err(e) = crate::agent::deps::run_dep_entries(&resolved.deps, &resolved.tap_root, None).await
					{
						crate::log_debug!("skill: capability '{}' install failed: {:#}", cap_name, e);
						cap_messages.push(format!("⚠️ Capability '{}' install failed: {:#}", cap_name, e));
						continue;
					}
					let mut loaded_servers = Vec::new();
					let mut granted_on_role_servers = Vec::new();
					for server_config in resolved.mcp_servers {
						if let Some(role_server) = config.mcp.servers.iter().find(|s| s.name() == server_config.name())
						{
							let tools = resolve_role_server_grant(role_server, &resolved.allowed_tools, config).await;
							if !tools.is_empty() {
								granted_on_role_servers.push((role_server, tools));
							}
						}
						let tool_filter =
							super::capability::filter_for_server(&resolved.allowed_tools, server_config.name());
						match enable_skill_server(
							server_config,
							tool_filter,
							(&format!("capability '{}'", cap_name), &key),
							config,
							&config_server_names,
						)
						.await
						{
							Ok(loaded) => loaded_servers.push(loaded),
							Err(warning) => cap_messages.push(warning),
						}
					}
					if !granted_on_role_servers.is_empty() {
						// Publish routes and their ownership together, after all awaits.
						let grants = granted_on_role_servers
							.into_iter()
							.map(|(server, tools)| {
								crate::mcp::tool_map::register_dynamic_server_tools(server.name(), server, &tools);
								(server.name().to_string(), tools)
							})
							.collect::<std::collections::HashMap<_, _>>();
						let granted_servers: Vec<String> = grants.keys().cloned().collect();
						crate::config::runtime_overlay::set_skill_extras(&session_id, &key, &resolved.name, grants);
						// Only after the overlay is published: a tool list fetched
						// under the old grant must go.
						for server_name in &granted_servers {
							crate::mcp::server::clear_function_cache_for_server(server_name);
						}
					}
					if !loaded_servers.is_empty() {
						cap_messages.push(format!(
							"Loaded capability '{}' (servers: {})",
							cap_name,
							loaded_servers.join(", ")
						));
					} else if !resolved.deps.is_empty() {
						cap_messages.push(format!(
							"Loaded capability '{}' (installed: {})",
							cap_name,
							resolved.deps.join(", ")
						));
					}
				}
				Err(e) => {
					crate::log_debug!("skill: capability '{}' resolution failed: {}", cap_name, e);
					cap_messages.push(format!("⚠️ Capability '{}' not found: {}", cap_name, e));
				}
			}
		}
	}

	// Agent Plugins: a skill shipped inside a plugin brings the plugin's
	// mcp.json servers, refcounted like capability servers so forget offloads them.
	if let Some(plugin) =
		crate::mcp::runtime::plugin::plugin_for_skill_dir(&skill_dir).filter(|_| foreign_owner.is_none())
	{
		let mut loaded_servers = Vec::new();
		for server_config in crate::mcp::runtime::plugin::load_mcp_servers(&plugin) {
			match enable_skill_server(
				server_config,
				None,
				(&format!("plugin '{}'", plugin.name), &key),
				config,
				&config_server_names,
			)
			.await
			{
				Ok(loaded) => loaded_servers.push(loaded),
				Err(warning) => cap_messages.push(warning),
			}
		}
		if !loaded_servers.is_empty() {
			cap_messages.push(format!(
				"Loaded plugin '{}' (servers: {})",
				plugin.name,
				loaded_servers.join(", ")
			));
		}
	}

	// Tool compatibility: warn if required tools are still missing after capability
	// loading. Nothing is loaded for another namespace's skill, so nothing is promised.
	let unavailable = if foreign_owner.is_some() {
		Vec::new()
	} else {
		missing_tools(&meta.allowed_tools)
	};
	let tool_warning = if unavailable.is_empty() {
		String::new()
	} else {
		format!(
			"\n\n⚠️ Some tools still unavailable after capability loading: {}",
			unavailable.join(", ")
		)
	};

	if injection_content.is_some() {
		crate::session::context::register_active_skill(&session_id, &key, owner);
	} else {
		crate::session::context::set_skill_setup_pending(&session_id, &key, false);
	}

	match (injection_content, silent) {
		(Some(content), true) => {
			// Env loading and /skill inject directly and emit their own event.
			LAST_SKILL_CONTENT.with(|cell| {
				*cell.borrow_mut() = Some(content);
			});
			crate::log_debug!("skill: silently activated '{}' in session {}", key, session_id);
		}
		(Some(content), false) => {
			crate::session::inbox::push_inbox_message(crate::session::inbox::InboxMessage {
				source: crate::session::inbox::InboxSource::Skill { name: key.clone() },
				content,
			});
			crate::log_debug!("skill: queued '{}' for injection in session {}", key, session_id);
		}
		(None, _) => {} // Automatic activation already injected the body.
	}
	if !silent {
		crate::mcp::process::send_notification_message(crate::protocol::ServerMessage::skill(
			"use",
			&key,
			None,
			session_id.clone(),
		));
	}

	// Return short confirmation — the actual content is injected as a system message
	let mut msg = format!("Skill '{}' is now active.", key);
	if let Some(owner) = &foreign_owner {
		msg.push_str(&format!(
			"\nLoaded from namespace '{owner}' as instructions only: its capabilities, servers and scripts are not enabled."
		));
	}
	for cap_msg in &cap_messages {
		msg.push_str(&format!("\n{}", cap_msg));
	}
	if !tool_warning.is_empty() {
		msg.push_str(&tool_warning);
	}

	Ok(McpToolResult::success(
		call.tool_name.clone(),
		call.tool_id.clone(),
		msg,
	))
}

fn execute_forget(call: &McpToolCall) -> Result<McpToolResult, String> {
	let name = match call.parameters.get("name") {
		Some(Value::String(n)) if !n.trim().is_empty() => n.clone(),
		Some(_) => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"name must be a non-empty string".to_string(),
			))
		}
		None => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"missing required parameter: name".to_string(),
			))
		}
	};

	let session_id = match crate::session::context::current_session_id() {
		Some(id) => id,
		None => {
			return Ok(McpToolResult::error(
				call.tool_name.clone(),
				call.tool_id.clone(),
				"skill forget requires an active session".to_string(),
			))
		}
	};

	// Active under the bare name, or under the reference another namespace's skill was loaded by.
	let key = active_key(&name);
	if !crate::session::context::has_active_skill(&session_id, key) {
		return Ok(McpToolResult::error(
			call.tool_name.clone(),
			call.tool_id.clone(),
			format!(
				"Skill '{}' is not currently active. Use skill(action=\"list\") to see active skills.",
				name
			),
		));
	}

	let offloaded = release_skill(&session_id, key);

	crate::log_debug!("skill: forgot '{}' from session {}", key, session_id);

	// Emit structured lifecycle event for JSONL/WebSocket consumers
	crate::mcp::process::send_notification_message(crate::protocol::ServerMessage::skill(
		"forget",
		key,
		None,
		session_id.clone(),
	));

	let msg = if offloaded.is_empty() {
		format!(
			"{}. Injected content will be cleaned up at next compression.",
			forgotten_text(key)
		)
	} else {
		format!(
			"{} (offloaded servers: {}). Injected content will be cleaned up at next compression.",
			forgotten_text(key),
			offloaded.join(", ")
		)
	};

	Ok(McpToolResult::success(
		call.tool_name.clone(),
		call.tool_id.clone(),
		msg,
	))
}

fn release_skill(session_id: &crate::session::context::SessionId, name: &str) -> Vec<String> {
	crate::session::context::remove_active_skill(session_id, name);

	// Tools this skill's capabilities added to servers the role runs: strip the
	// ones no other owner (an active capability, another skill) still grants.
	for (server_name, tools) in crate::config::runtime_overlay::take_skill_extras(session_id, name) {
		let tools = crate::config::runtime_overlay::ungranted(&server_name, &tools);
		if let Err(e) = crate::mcp::runtime::dynamic::disable_server_tools(&server_name, &tools, false, None) {
			crate::log_debug!("skill: strip granted tools on '{}': {}", server_name, e);
		}
	}

	// Offload capability servers this skill loaded (refcount-aware)
	let servers = crate::session::context::take_skill_capability_servers(session_id, name);
	let mut offloaded = Vec::new();
	let mut touched = std::collections::HashSet::new();
	for server_name in &servers {
		let remaining = crate::session::context::decrement_capability_refcount(session_id, server_name);
		if !touched.insert(server_name) {
			continue;
		}
		match crate::session::context::revoke_dynamic_skill_grant(session_id, server_name, name) {
			Some((tools, has_other_owner)) => {
				let _ = crate::mcp::runtime::dynamic::disable_server_tools(server_name, &tools, !has_other_owner, None);
				if !has_other_owner {
					crate::mcp::runtime::dynamic::remove_server(server_name);
					offloaded.push(server_name.clone());
				}
			}
			// A removed or disabled server no longer has any tool grants.
			None if remaining == 0
				&& !crate::session::context::get_dynamic_server_for_session(session_id, server_name)
					.is_some_and(|(_, enabled)| enabled) =>
			{
				crate::mcp::runtime::dynamic::remove_server(server_name);
				offloaded.push(server_name.clone());
			}
			None => {}
		}
	}

	if !offloaded.is_empty() {
		crate::log_debug!("skill: forgot '{}' — offloaded servers: {}", name, offloaded.join(", "));
	}

	offloaded
}

#[cfg(test)]
#[path = "skill_inline_tests.rs"]
mod inline_tests;

#[cfg(test)]
#[path = "skill_command_tests.rs"]
mod command_tests;
