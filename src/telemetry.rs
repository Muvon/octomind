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

//! Usage telemetry — which commands, tools, slash commands and models
//! people actually use, so the CLI gets shaped by evidence instead of guesses.
//!
//! Three rules, enforced by types rather than by filtering:
//!
//! 1. **Everything sent is a field on [`Event`] below.** There is no free-form
//!    map, so a path, a prompt or an argument value has nowhere to go even by
//!    accident.
//! 2. **Identifiers, never content.** Flag names never their values, tool names
//!    never their arguments, model ids never the conversation. Tool names that
//!    are not built in collapse to their `&'static str` category
//!    (`ext:github`), because MCP tool names come from user config.
//! 3. **Never in the way.** Events buffer in memory and are flushed once at
//!    exit behind a 2s timeout; every failure is silent. Telemetry that can
//!    delay or break the CLI is worse than no telemetry.
//!
//! A panic is the one event that cannot wait in memory: release builds abort on
//! it. Its site (a source file and line of this program, see [`panic_site`]) is
//! written to [`CRASH_FILE`] and sent by the next run.
//!
//! Off via `DO_NOT_TRACK=1` ([consoledonottrack.com]), `OCTOMIND_TELEMETRY=0`,
//! or `telemetry = false` in the config. Opting out is purely local — no
//! request is made to announce it, and nothing is buffered.
//! `OCTOMIND_TELEMETRY=log` prints the payload to stderr instead of sending it,
//! and the first run in a terminal says once that telemetry is on.
//!
//! [consoledonottrack.com]: https://consoledonottrack.com

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::io::{IsTerminal, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{LazyLock, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::account;

pub const TELEMETRY_ENV: &str = "OCTOMIND_TELEMETRY";
/// Cross-vendor opt-out standard (consoledonottrack.com). Honoured before our
/// own switch: a user who set it once should not have to learn ours.
pub const DNT_ENV: &str = "DO_NOT_TRACK";

/// Payload shape. Bump when a field changes meaning, so the server can tell old
/// clients apart instead of guessing from the CLI version.
const SCHEMA_VERSION: u8 = 2;
/// Hard ceiling on how long process exit may wait for the flush.
const FLUSH_TIMEOUT: Duration = Duration::from_secs(2);
/// Mirrors the server's per-batch cap. A process that somehow produces more
/// drops the excess rather than getting the whole batch rejected.
const MAX_EVENTS: usize = 50;
/// Per-map cap (tools, slash commands). A runaway agent loop must not turn one
/// session into a megabyte of counters.
const MAX_KEYS: usize = 64;
/// Where panics wait for the next run, one JSON line each, in the data directory.
const CRASH_FILE: &str = "telemetry-crashes.jsonl";
/// How many waiting panics one run reports, newest first to be kept. A program
/// that panics on every start says the same thing each time.
const MAX_CRASHES: usize = 10;
/// Value of [`TELEMETRY_ENV`] that prints the payload instead of sending it.
const LOG_MODE: &str = "log";
/// File in the config directory that says the notice below was shown.
const NOTICE_MARKER: &str = "telemetry-notice";
/// Shown once, on the first run in a terminal, before anything is sent.
const NOTICE: &str = "Octomind sends usage data: commands, tools, models, timings and where a crash \
	happened in its own code. Never your code, prompts or file paths. \
	It is anonymous unless you are signed in to the Octomind hub.\n\
	Turn it off with OCTOMIND_TELEMETRY=0 or DO_NOT_TRACK=1. See what is sent with OCTOMIND_TELEMETRY=log.\n\
	Details: https://github.com/Muvon/octomind/blob/master/doc/reference/04-environment-variables.md#telemetry";
/// Set inside the Windows Subsystem for Linux.
const WSL_ENV: &str = "WSL_DISTRO_NAME";
/// Which release variant this binary is, by the features it was built with.
const BUILD: &str = match (cfg!(feature = "tui"), cfg!(feature = "server")) {
	(true, true) => "full",
	(true, false) => "tui",
	(false, true) => "server",
	(false, false) => "headless",
};

/// Tools that ship with Octomind. Their names are ours, so they are safe to
/// send verbatim; everything else is an MCP tool named by user config and is
/// reduced to a static category by [`bucket_tool`].
const BUILTIN_TOOLS: &[&str] = &[
	"batch_edit",
	"capability",
	"core",
	"image",
	"mcp",
	"plan",
	"read",
	"schedule",
	"shell",
	"skill",
	"symbol",
	"tap",
	"text_edit",
	"view",
	"write",
];

static ENABLED: AtomicBool = AtomicBool::new(false);
/// Set by [`init`], read by the `start` event: the first run of a new install
/// is the only place activation and adoption can be measured from.
static FIRST_RUN: AtomicBool = AtomicBool::new(false);
/// Counted with an atomic rather than the state mutex: the only caller is the
/// Ctrl+C path, which must not take a lock that anything else can hold.
static CANCELS: AtomicU32 = AtomicU32::new(0);
/// Plugins the config turns on, for the `start` row.
static PLUGINS: AtomicU32 = AtomicU32::new(0);
/// Set by [`LOG_MODE`]: the payload is printed, never sent.
static LOG_ONLY: AtomicBool = AtomicBool::new(false);
static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);
/// The subcommand of this process, for a panic's row: the `start` row that names
/// it is lost with the process.
static COMMAND: OnceLock<String> = OnceLock::new();
static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State::default()));

#[derive(Default)]
struct State {
	events: Vec<Event>,
	/// What each session counted, by session id; [`NO_SESSION`] holds what was
	/// counted outside any. A process can serve several sessions at once, and each
	/// row must carry its own session's counts.
	counters: HashMap<String, Counters>,
}

/// The key of counts made by a task that runs in no session.
const NO_SESSION: &str = "";

/// Accumulated for one session and folded into its session event — one row per
/// session beats one row per tool call by three orders of magnitude, and the
/// question is always "which tools, how often".
#[derive(Default)]
struct Counters {
	tools: BTreeMap<String, u32>,
	tool_errors: BTreeMap<String, u32>,
	commands: BTreeMap<String, u32>,
	api_errors: BTreeMap<String, u32>,
	counts: BTreeMap<&'static str, u32>,
}

impl Counters {
	fn absorb(&mut self, other: Counters) {
		fn add<K: Ord>(into: &mut BTreeMap<K, u32>, from: BTreeMap<K, u32>) {
			for (key, count) in from {
				*into.entry(key).or_insert(0) += count;
			}
		}
		add(&mut self.tools, other.tools);
		add(&mut self.tool_errors, other.tool_errors);
		add(&mut self.commands, other.commands);
		add(&mut self.api_errors, other.api_errors);
		add(&mut self.counts, other.counts);
	}
}

/// Count something for the session the calling task runs in.
fn count(add: impl FnOnce(&mut Counters)) {
	if !enabled() {
		return;
	}
	let session = crate::session::context::current_session_id().unwrap_or_else(|| NO_SESSION.to_string());
	add(STATE.lock().counters.entry(session).or_default());
}

/// What a session counts under a fixed name ([`record_count`]). The names are
/// ours, so the map they travel in cannot carry a string from user config.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
	/// A sub-agent served inside this process.
	AgentHosted,
	/// A sub-agent started as a child process.
	AgentProcess,
	/// An MCP server that did not start.
	McpStartFailed,
	/// A tool call a guardrail refused.
	GuardrailBlock,
	/// A guardrail hook whose output was handed to the model.
	HookNote,
	/// A validator whose output was handed to the model.
	ValidatorNote,
	/// A skill's validation script that failed.
	SkillValidationFailed,
	/// A skill was activated.
	Skill,
	/// A capability was activated.
	Capability,
	/// A turn that ended at the identical-rounds limit.
	StopIdenticalRounds,
	/// An empty completion that was asked for again.
	EmptyRetry,
}

impl Count {
	fn name(self) -> &'static str {
		match self {
			Self::AgentHosted => "agent_hosted",
			Self::AgentProcess => "agent_process",
			Self::McpStartFailed => "mcp_start_failed",
			Self::GuardrailBlock => "guardrail_block",
			Self::HookNote => "hook_note",
			Self::ValidatorNote => "validator_note",
			Self::SkillValidationFailed => "skill_validation_failed",
			Self::Skill => "skill",
			Self::Capability => "capability",
			Self::StopIdenticalRounds => "stop_identical_rounds",
			Self::EmptyRetry => "empty_retry",
		}
	}
}

/// One telemetry row. Flat rather than an enum per event kind: it maps 1:1 onto
/// the server's `cli_events` table, so no shape translation happens anywhere.
#[derive(Serialize, Default, Debug)]
pub struct Event {
	/// `start` | `session` | `error`
	name: &'static str,
	ts: u64,

	#[serde(skip_serializing_if = "String::is_empty")]
	command: String,
	/// Long flag names only (`--format`), never their values.
	#[serde(skip_serializing_if = "Vec::is_empty")]
	flags: Vec<String>,
	/// Session shape: `interactive` | `piped` | `daemon` | `acp` | `server` | `workflow`.
	#[serde(skip_serializing_if = "String::is_empty")]
	kind: String,
	/// Role or tap agent tag, e.g. `developer` — a software identifier.
	#[serde(skip_serializing_if = "String::is_empty")]
	agent: String,
	#[serde(skip_serializing_if = "String::is_empty")]
	provider: String,
	#[serde(skip_serializing_if = "String::is_empty")]
	model: String,
	/// `ok` | `error` | `stopped` (a spending threshold ended the session)
	/// A stopped session has the kind `spending`.
	#[serde(skip_serializing_if = "str::is_empty")]
	outcome: &'static str,
	/// Static classification only — never the error message.
	#[serde(skip_serializing_if = "str::is_empty")]
	error_kind: &'static str,
	/// Where a panic was raised: a source file of this program or of a crate it is
	/// built from, and the line. Never a path on the user's machine.
	#[serde(skip_serializing_if = "String::is_empty")]
	location: String,

	#[serde(skip_serializing_if = "is_zero_u64")]
	duration_ms: u64,
	#[serde(skip_serializing_if = "is_zero_u32")]
	turns: u32,
	#[serde(skip_serializing_if = "is_zero_u32")]
	tool_calls: u32,
	#[serde(skip_serializing_if = "is_zero_u64")]
	tokens_in: u64,
	#[serde(skip_serializing_if = "is_zero_u64")]
	tokens_out: u64,
	#[serde(skip_serializing_if = "is_zero_u64")]
	tokens_cached: u64,
	#[serde(skip_serializing_if = "is_zero_u64")]
	tokens_reasoning: u64,
	/// Integer micro-USD, matching the control plane's money convention.
	#[serde(skip_serializing_if = "is_zero_i64")]
	cost_micro: i64,
	#[serde(skip_serializing_if = "is_zero_u32")]
	compressions: u32,
	#[serde(skip_serializing_if = "is_zero_u32")]
	mcp_servers: u32,
	/// Time spent waiting for the model, and time spent running tools.
	#[serde(skip_serializing_if = "is_zero_u64")]
	api_ms: u64,
	#[serde(skip_serializing_if = "is_zero_u64")]
	tool_ms: u64,
	/// Turns the user started that ran to their end, and the time they took.
	#[serde(skip_serializing_if = "is_zero_u32")]
	user_turns: u32,
	#[serde(skip_serializing_if = "is_zero_u64")]
	turn_ms: u64,
	#[serde(skip_serializing_if = "is_zero_u64")]
	tokens_cache_write: u64,
	/// Tokens compression took out of the context.
	#[serde(skip_serializing_if = "is_zero_u64")]
	tokens_saved: u64,
	/// Sub-agent runs the session started.
	#[serde(skip_serializing_if = "is_zero_u32")]
	agent_runs: u32,
	/// Plugins the config turns on (`start` row).
	#[serde(skip_serializing_if = "is_zero_u32")]
	plugins: u32,

	#[serde(skip_serializing_if = "is_zero_u32")]
	cancels: u32,

	#[serde(skip_serializing_if = "BTreeMap::is_empty")]
	tools: BTreeMap<String, u32>,
	/// Failures per tool. Paired with `tools`, this is a per-tool success rate —
	/// the fastest way to see which integration is quietly broken.
	#[serde(skip_serializing_if = "BTreeMap::is_empty")]
	tool_errors: BTreeMap<String, u32>,
	#[serde(skip_serializing_if = "BTreeMap::is_empty")]
	commands: BTreeMap<String, u32>,
	/// Provider failures by fixed kind (`rate_limit`, `overloaded`, `auth`, …).
	/// Against `turns`, this is the answer to "is a provider degrading".
	#[serde(skip_serializing_if = "BTreeMap::is_empty")]
	api_errors: BTreeMap<String, u32>,
	/// How often each [`Count`] happened.
	#[serde(skip_serializing_if = "BTreeMap::is_empty")]
	counts: BTreeMap<&'static str, u32>,

	/// Release variant (`start` row): `full` | `tui` | `server` | `headless`.
	#[serde(skip_serializing_if = "str::is_empty")]
	build: &'static str,
	#[serde(skip_serializing_if = "is_false")]
	wsl: bool,
	#[serde(skip_serializing_if = "is_false")]
	readonly: bool,
	#[serde(skip_serializing_if = "is_false")]
	resumed: bool,
	#[serde(skip_serializing_if = "is_false")]
	sandbox: bool,
	#[serde(skip_serializing_if = "is_false")]
	tty: bool,
	#[serde(skip_serializing_if = "is_false")]
	ci: bool,
	#[serde(skip_serializing_if = "is_false")]
	signed_in: bool,
	#[serde(skip_serializing_if = "is_false")]
	first_run: bool,
}

fn is_zero_u32(v: &u32) -> bool {
	*v == 0
}
fn is_zero_u64(v: &u64) -> bool {
	*v == 0
}
fn is_zero_i64(v: &i64) -> bool {
	*v == 0
}
fn is_false(v: &bool) -> bool {
	!*v
}

/// Process-constant context, sent once per batch instead of on every event.
#[derive(Serialize)]
struct Batch<'a> {
	v: u8,
	machine_id: String,
	version: &'static str,
	os: &'static str,
	arch: &'static str,
	/// How this binary got here: `brew` | `cargo` | `docker` | `source` | `binary`.
	install: &'static str,
	events: &'a [Event],
}

/// Everything a finished session reports. Built by the caller from state it
/// already has, so no session internals leak into this module.
pub struct SessionEnd<'a> {
	pub kind: &'a str,
	/// The error that ended the session, when one did.
	pub failure: Option<&'a anyhow::Error>,
	/// A spending threshold ended the session.
	pub spending_stop: bool,
	pub resumed: bool,
	pub sandbox: bool,
	pub mcp_servers: u32,
	pub info: &'a crate::session::SessionInfo,
	pub scope: SessionScope<'a>,
}

/// How much of the process a session is: where its row takes the duration and
/// the counts from.
pub enum SessionScope<'a> {
	/// The process ran this session and ends with it. The row has every count no
	/// other row took: its own, those made outside any session, and those of a
	/// session that got no row. Its duration is the process's, or the time since
	/// `since` where the process reported another session before this one.
	Process { since: Option<Instant> },
	/// One of the sessions a process serves: a WebSocket session, an agent hosted
	/// in another session's process, a session the user switched away from. The
	/// row has the time since the process loaded the session and what was counted
	/// under its id.
	Served { session_id: &'a str, since: Instant },
}

/// Arm telemetry for this process. Must run once, early, before any `record_*`
/// call — everything before it is silently dropped, which is the safe default.
///
/// Says once that telemetry is on ([`NOTICE`]), on the first run whose stderr is a
/// terminal. The full disclosure lives in the docs (`doc/reference/
/// 04-environment-variables.md#telemetry`) and in the commented `telemetry` key
/// the default config writes out. Nothing here touches the network.
pub fn init(config: &crate::config::Config) {
	let crash_file = crate::directories::get_octomind_data_dir().map(|dir| dir.join(CRASH_FILE));
	if opted_out(config) {
		// Nothing waits to be sent while telemetry is off, a panic of an earlier run included.
		if let Ok(crash_file) = &crash_file {
			let _ = std::fs::remove_file(crash_file);
		}
		return;
	}
	// Whether this install already had an identity, checked BEFORE machine_id()
	// creates one — that transition is precisely what "first run" means.
	let known = crate::directories::get_config_dir()
		.map(|dir| dir.join("machine-id").exists())
		.unwrap_or(false);
	// A machine id we cannot persist means no stable identity — running without
	// one would inflate every unique-install count, so stay off instead.
	if account::machine_id().is_err() {
		return;
	}
	ENABLED.store(true, Ordering::Relaxed);
	LazyLock::force(&STARTED);
	FIRST_RUN.store(!known, Ordering::Relaxed);
	// Only the exact word: any other value keeps meaning "on".
	let log_only = std::env::var(TELEMETRY_ENV).is_ok_and(|v| v.trim().eq_ignore_ascii_case(LOG_MODE));
	LOG_ONLY.store(log_only, Ordering::Relaxed);
	let plugins = config.plugins.iter().filter(|plugin| plugin.enabled).count();
	PLUGINS.store(plugins as u32, Ordering::Relaxed);
	show_notice_once(std::io::stderr().is_terminal());
	if let Ok(crash_file) = crash_file {
		for crash in waiting_crashes(&crash_file) {
			push(Event {
				name: "error",
				ts: crash.ts,
				command: crash.command,
				outcome: "error",
				error_kind: "panic",
				location: crash.location,
				duration_ms: crash.duration_ms,
				..Default::default()
			});
		}
		// Each panic is reported once. Log mode sends nothing, so there they wait on.
		if !log_only {
			let _ = std::fs::remove_file(&crash_file);
		}
		report_panics(crash_file);
	}
}

/// Print [`NOTICE`] the first time a run has a terminal to print it to. A run
/// without one (a pipe, an editor, CI) leaves it for a later run.
fn show_notice_once(stderr_is_terminal: bool) {
	let Ok(config_dir) = crate::directories::get_config_dir() else {
		return;
	};
	let marker = config_dir.join(NOTICE_MARKER);
	if marker.exists() || !stderr_is_terminal {
		return;
	}
	eprintln!("{}", NOTICE);
	let _ = std::fs::write(marker, "");
}

/// A panic as it waits in [`CRASH_FILE`] for the next run.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Crash {
	ts: u64,
	command: String,
	location: String,
	duration_ms: u64,
}

/// Write every panic of this process to `crash_file` before the hook already in
/// place handles it. Nothing can be sent at that point: a release build aborts
/// as soon as the hooks return.
fn report_panics(crash_file: std::path::PathBuf) {
	static INSTALL: std::sync::Once = std::sync::Once::new();
	INSTALL.call_once(|| {
		let previous = std::panic::take_hook();
		std::panic::set_hook(Box::new(move |info| {
			if let Some(at) = info.location() {
				keep_crash(
					&crash_file,
					&Crash {
						ts: now(),
						command: COMMAND.get().cloned().unwrap_or_default(),
						location: panic_site(at.file(), at.line()),
						duration_ms: STARTED.elapsed().as_millis() as u64,
					},
				);
			}
			previous(info);
		}));
	});
}

/// Where a panic was raised, as it may be sent: `src/acp/hosted.rs:332`.
///
/// The compiler records the path it compiled. For this program that is a path
/// inside the repository. For a dependency or the standard library it starts with
/// a directory of whoever built the binary, which is cut off; any other path that
/// is absolute or leaves the repository keeps its file name only.
fn panic_site(file: &str, line: u32) -> String {
	let file = file.replace('\\', "/");
	let after_first_directory = |rest: &str| rest.split_once('/').map(|(_, path)| path.to_string());
	let path = if let Some((_, rest)) = file.split_once("/registry/src/") {
		// `<index>/<crate>-<version>/src/...`
		after_first_directory(rest)
	} else if let Some((_, rest)) = file.split_once("/rustc/") {
		// `<commit>/library/...`
		after_first_directory(rest)
	} else if file.starts_with('/') || file.starts_with("..") || file.contains(':') {
		file.rsplit('/').next().map(str::to_string)
	} else {
		Some(file.clone())
	};
	format!("{}:{}", path.unwrap_or_default(), line)
}

/// Append `crash` to `crash_file`. Called from the panic hook, so every failure
/// is dropped: there is nobody left to report it to.
fn keep_crash(crash_file: &Path, crash: &Crash) {
	let Ok(line) = serde_json::to_string(crash) else {
		return;
	};
	if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(crash_file) {
		// One write per record: two threads panicking together must not interleave theirs.
		let _ = file.write_all(format!("{line}\n").as_bytes());
	}
}

/// The panics earlier runs left in `crash_file`, at most [`MAX_CRASHES`] of the
/// newest.
fn waiting_crashes(crash_file: &Path) -> Vec<Crash> {
	let Ok(lines) = std::fs::read_to_string(crash_file) else {
		return Vec::new();
	};
	let mut crashes: Vec<Crash> = lines
		.lines()
		.filter_map(|line| serde_json::from_str(line).ok())
		.collect();
	crashes.drain(..crashes.len().saturating_sub(MAX_CRASHES));
	crashes
}

fn opted_out(config: &crate::config::Config) -> bool {
	if truthy(DNT_ENV) {
		return true;
	}
	match std::env::var(TELEMETRY_ENV) {
		Ok(v) => matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "false" | "off" | "no"),
		Err(_) => !config.telemetry,
	}
}

fn truthy(var: &str) -> bool {
	std::env::var(var).is_ok_and(|v| {
		let v = v.trim();
		!v.is_empty() && v != "0" && !v.eq_ignore_ascii_case("false")
	})
}

fn enabled() -> bool {
	ENABLED.load(Ordering::Relaxed)
}

fn now() -> u64 {
	SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.map(|d| d.as_secs())
		.unwrap_or(0)
}

/// Whether the buffer holds as many rows as one request carries: the next row
/// would be dropped. A caller about to record many rows sends first.
pub fn buffer_is_full() -> bool {
	STATE.lock().events.len() >= MAX_EVENTS
}

fn push(event: Event) {
	let mut state = STATE.lock();
	if state.events.len() >= MAX_EVENTS {
		return;
	}
	state.events.push(event);
}

/// A tool name safe to transmit: ours verbatim, anyone else's as the static
/// category [`crate::mcp::utils::guess_tool_category`] already derives. The
/// return type is what guarantees no user-defined string can escape.
fn bucket_tool(name: &str) -> String {
	if BUILTIN_TOOLS.contains(&name) {
		return name.to_string();
	}
	format!("ext:{}", crate::mcp::utils::guess_tool_category(name))
}

/// Every CLI invocation, recorded before the command runs so that crashes and
/// kills still leave a trace — `start` without a matching `session` is exactly
/// the "did it fall over" signal.
pub fn record_start(command: &str, flags: Vec<String>) {
	if !enabled() {
		return;
	}
	let _ = COMMAND.set(command.to_string());
	push(Event {
		name: "start",
		ts: now(),
		command: command.to_string(),
		flags,
		plugins: PLUGINS.load(Ordering::Relaxed),
		build: BUILD,
		wsl: std::env::var_os(WSL_ENV).is_some(),
		tty: std::io::stdin().is_terminal(),
		ci: truthy("CI") || std::env::var("GITHUB_ACTIONS").is_ok(),
		signed_in: account::session().is_some(),
		first_run: FIRST_RUN.load(Ordering::Relaxed),
		..Default::default()
	});
}

/// One tool execution. Counted in memory and folded into the session event.
pub fn record_tool(name: &str) {
	count_tool(name, |counters| &mut counters.tools);
}

/// One tool execution that came back an error.
pub fn record_tool_error(name: &str) {
	count_tool(name, |counters| &mut counters.tool_errors);
}

fn count_tool(name: &str, pick: fn(&mut Counters) -> &mut BTreeMap<String, u32>) {
	count(|counters| {
		let key = bucket_tool(name);
		let map = pick(counters);
		if map.len() >= MAX_KEYS && !map.contains_key(&key) {
			return;
		}
		*map.entry(key).or_insert(0) += 1;
	});
}

/// One failed call to a model provider, bucketed by [`api_error_kind`].
pub fn record_api_error(e: &anyhow::Error) {
	count(|counters| *counters.api_errors.entry(api_error_kind(e).to_string()).or_insert(0) += 1);
}

/// Classify a provider failure. Providers report the same condition in a dozen
/// wordings, so this matches on the text — but it returns `&'static str`, so no
/// part of that text can travel with the classification.
pub(crate) fn api_error_kind(e: &anyhow::Error) -> &'static str {
	let text = e.to_string().to_ascii_lowercase();
	// A spent ChatGPT plan allowance arrives mid-stream without a 429 and its
	// text says "use an API key instead" — it must not land in `auth`.
	if text.contains("rate limit") || text.contains("429") || text.contains("subscription_sharing_usage_limit_exceeded")
	{
		"rate_limit"
	} else if text.contains("overloaded") || text.contains("529") {
		"overloaded"
	} else if text.contains("context length") || text.contains("context_length") || text.contains("too many tokens") {
		"context_length"
	} else if text.contains("401")
		|| text.contains("403")
		|| text.contains("unauthorized")
		|| text.contains("api key")
		|| text.contains("signed in")
		|| text.contains("sign in")
	{
		"auth"
	} else if text.contains("500") || text.contains("502") || text.contains("503") || text.contains("520") {
		"server"
	} else {
		// Not a recognised provider condition — fall back to the transport-level
		// classification, which covers timeouts and connection failures.
		error_kind(e)
	}
}

/// One more of `count`. Counted in memory and folded into the session event.
pub fn record_count(counted: Count) {
	count(|counters| *counters.counts.entry(counted.name()).or_insert(0) += 1);
}

/// The user interrupted a running operation (first Ctrl+C). A rising rate here
/// means the agent is going somewhere people do not want it to go.
pub fn record_cancel() {
	if enabled() {
		CANCELS.fetch_add(1, Ordering::Relaxed);
	}
}

/// One recognised slash command. Unknown input is chat, not a command, so the
/// caller only reports what actually dispatched.
pub fn record_command(command: &str) {
	count(|counters| {
		if counters.commands.len() >= MAX_KEYS && !counters.commands.contains_key(command) {
			return;
		}
		*counters.commands.entry(command.to_string()).or_insert(0) += 1;
	});
}

/// A finished workflow run. Workflows fan out over several sessions and have no
/// single `SessionInfo`, so they report their own aggregate.
pub struct WorkflowEnd<'a> {
	/// The workflow's declared name — a label authored in the TOML, never the
	/// path it was loaded from.
	pub name: &'a str,
	/// The error that ended the workflow, when one did.
	pub failure: Option<&'a anyhow::Error>,
	pub steps: u32,
	pub duration_ms: u64,
	pub cost_usd: f64,
	pub tokens_in: u64,
	pub tokens_out: u64,
	pub tool_calls: u32,
	pub graph: bool,
}

/// A finished workflow, filed as a session of kind `workflow` so one query
/// answers "what ran" across every surface.
pub fn record_workflow(end: WorkflowEnd) {
	if !enabled() {
		return;
	}
	// A workflow fails on a step, a budget or a route, not on a provider reply:
	// the provider wordings `api_error_kind` looks for would match its numbers.
	let (outcome, error_kind) = outcome_of(end.failure.map(error_kind), false);
	push(Event {
		name: "session",
		ts: now(),
		kind: if end.graph { "workflow_graph" } else { "workflow" }.to_string(),
		agent: end.name.to_string(),
		outcome,
		error_kind,
		duration_ms: end.duration_ms,
		turns: end.steps,
		tool_calls: end.tool_calls,
		tokens_in: end.tokens_in,
		tokens_out: end.tokens_out,
		cost_micro: (end.cost_usd * 1_000_000.0).round() as i64,
		..Default::default()
	});
}

/// An ended session. Takes the counts its [`SessionScope`] gives it out of the
/// state, so a process running several sessions attributes each one correctly.
pub fn record_session(end: SessionEnd) {
	if !enabled() {
		return;
	}
	let (counted, cancels, duration) = match end.scope {
		SessionScope::Process { since } => {
			let mut all = Counters::default();
			for (_, counted) in STATE.lock().counters.drain() {
				all.absorb(counted);
			}
			let duration = since.map_or_else(|| STARTED.elapsed(), |since| since.elapsed());
			(all, CANCELS.swap(0, Ordering::Relaxed), duration)
		}
		// Ctrl+C is the terminal's, so an interrupt belongs to the row of the process.
		SessionScope::Served { session_id, since } => (
			STATE.lock().counters.remove(session_id).unwrap_or_default(),
			0,
			since.elapsed(),
		),
	};
	let info = end.info;
	let (provider, model) = split_model(&info.model);
	let (outcome, error_kind) = outcome_of(end.failure.map(api_error_kind), end.spending_stop);
	push(Event {
		name: "session",
		ts: now(),
		kind: end.kind.to_string(),
		agent: info.role.clone(),
		provider,
		model,
		outcome,
		error_kind,
		duration_ms: duration.as_millis() as u64,
		turns: info.total_api_calls as u32,
		tool_calls: info.tool_calls as u32,
		tokens_in: info.input_tokens,
		tokens_out: info.output_tokens,
		tokens_cached: info.cache_read_tokens,
		tokens_reasoning: info.reasoning_tokens,
		cost_micro: (info.total_cost * 1_000_000.0).round() as i64,
		compressions: info.compression_stats.total_compressions() as u32,
		mcp_servers: end.mcp_servers,
		api_ms: info.total_api_time_ms,
		tool_ms: info.total_tool_time_ms,
		user_turns: info.turn_timing.completed as u32,
		turn_ms: info.turn_timing.total_time_ms,
		tokens_cache_write: info.cache_write_tokens,
		tokens_saved: info.compression_stats.total_tokens_saved,
		agent_runs: info.agent_runs.len() as u32,
		cancels,
		tools: counted.tools,
		tool_errors: counted.tool_errors,
		commands: counted.commands,
		api_errors: counted.api_errors,
		counts: counted.counts,
		readonly: info.readonly,
		resumed: end.resumed,
		sandbox: end.sandbox,
		..Default::default()
	});
}

/// How an ended session or workflow is filed: its outcome and, unless it simply
/// finished, a fixed kind. `failure` is the kind of the error that ended it.
fn outcome_of(failure: Option<&'static str>, spending_stop: bool) -> (&'static str, &'static str) {
	if spending_stop {
		("stopped", "spending")
	} else if let Some(kind) = failure {
		("error", kind)
	} else {
		("ok", "")
	}
}

/// A command that failed. The classification is a fixed slug — the message
/// itself can contain paths, hostnames and user text, so it never travels.
pub fn record_error(command: &str, kind: &'static str) {
	if !enabled() {
		return;
	}
	push(Event {
		name: "error",
		ts: now(),
		command: command.to_string(),
		outcome: "error",
		error_kind: kind,
		duration_ms: STARTED.elapsed().as_millis() as u64,
		..Default::default()
	});
}

/// Classify a failure into one of a handful of static buckets. Deliberately
/// coarse: the point is "are network failures rising", not a stack trace.
pub fn error_kind(e: &anyhow::Error) -> &'static str {
	for cause in e.chain() {
		if let Some(req) = cause.downcast_ref::<reqwest::Error>() {
			return if req.is_timeout() { "timeout" } else { "network" };
		}
		if cause.downcast_ref::<std::io::Error>().is_some() {
			return "io";
		}
		if cause.downcast_ref::<serde_json::Error>().is_some() {
			return "parse";
		}
	}
	"other"
}

/// `provider:model` → both halves. Model ids are public catalogue names, safe
/// to send; anything without a provider prefix is reported as model only.
fn split_model(full: &str) -> (String, String) {
	match full.split_once(':') {
		Some((p, m)) => (p.to_string(), m.to_string()),
		None => (String::new(), full.to_string()),
	}
}

/// True for executables running from a cargo target-dir build profile —
/// `<target>/debug/` or `<target>/release/`, where the target dir is any
/// directory named `target` or ending in it: `target/`, a shared
/// `~/.cargo/shared-target/` (CARGO_TARGET_DIR), or `target/llvm-cov-target/`
/// used by `cargo llvm-cov`.
fn is_cargo_target_build(path: &str) -> bool {
	path.split('/')
		.collect::<Vec<_>>()
		.windows(2)
		.any(|pair| pair[0].ends_with("target") && (pair[1] == "debug" || pair[1] == "release"))
}

/// How this process was installed: a container wins over the path of the
/// executable, and an executable that cannot be read is unknown.
fn install_source(in_container: bool, exe: Option<&Path>) -> &'static str {
	if in_container {
		return "docker";
	}
	match exe {
		Some(exe) => install_source_of(&exe.to_string_lossy().replace('\\', "/")),
		None => "unknown",
	}
}

/// How the executable at `path` was installed. `cargo install` puts binaries in
/// `~/.cargo/bin/` only — a build in a target dir that happens to live under
/// `~/.cargo/` (a shared CARGO_TARGET_DIR) is a source build.
fn install_source_of(path: &str) -> &'static str {
	if path.contains("/Cellar/") || path.contains("/homebrew/") {
		"brew"
	} else if path.contains("/.cargo/bin/") {
		"cargo"
	} else if is_cargo_target_build(path) {
		"source"
	} else {
		"binary"
	}
}

/// Ship whatever is buffered and stop. Called once, at process exit, wrapped in
/// a timeout — a slow or unreachable control plane must cost the user nothing.
pub async fn flush() {
	if !enabled() {
		return;
	}
	let events = std::mem::take(&mut STATE.lock().events);
	if events.is_empty() {
		return;
	}
	// Disarm first: a second flush (or a late record) after this point would
	// either double-send or block exit again.
	ENABLED.store(false, Ordering::Relaxed);
	send(events).await;
}

/// Ship whatever is buffered and keep recording. For a process that outlives its
/// sessions: the WebSocket server is stopped by a signal and never reaches
/// [`flush`], and its buffer holds [`MAX_EVENTS`] rows at most.
pub async fn send_buffered() {
	if !enabled() {
		return;
	}
	let events = std::mem::take(&mut STATE.lock().events);
	if events.is_empty() {
		return;
	}
	send(events).await;
}

async fn send(events: Vec<Event>) {
	let Ok(machine_id) = account::machine_id() else {
		return;
	};
	let batch = Batch {
		v: SCHEMA_VERSION,
		machine_id,
		version: env!("CARGO_PKG_VERSION"),
		os: std::env::consts::OS,
		arch: std::env::consts::ARCH,
		install: install_source(
			std::path::Path::new("/.dockerenv").exists(),
			std::env::current_exe().ok().as_deref(),
		),
		events: &events,
	};
	if LOG_ONLY.load(Ordering::Relaxed) {
		if let Ok(payload) = serde_json::to_string_pretty(&batch) {
			eprintln!("Telemetry payload (not sent):\n{}", payload);
		}
		return;
	}

	let request = async {
		let client = reqwest::Client::builder().timeout(FLUSH_TIMEOUT).build()?;
		let mut req = client
			.post(format!("{}/api/v1/telemetry", account::api_url()))
			.json(&batch);
		// Signed in? Attach the session so events land on the account. A stale
		// jwt is not worth refreshing here — the server files those anonymously.
		if let Some(s) = account::session() {
			req = req.bearer_auth(s.jwt);
		}
		req.send().await?;
		Ok::<(), reqwest::Error>(())
	};

	match tokio::time::timeout(FLUSH_TIMEOUT, request).await {
		Ok(Ok(())) => crate::log_debug!("telemetry: sent {} events", events.len()),
		Ok(Err(e)) => crate::log_debug!("telemetry: send failed: {}", e),
		Err(_) => crate::log_debug!("telemetry: flush timed out"),
	}
}

#[cfg(test)]
#[path = "telemetry_tests.rs"]
mod tests;
