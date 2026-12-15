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

//! An ACP agent served inside the process that drives it.
//!
//! A tap run and a `[[commands]]` entry both start `octomind acp <tag>` and
//! speak ACP to it. When that command line names this binary, the agent runs
//! here on a thread of its own and the two ends talk over an in-memory pipe:
//! no process starts, the binary is not loaded again, and the MCP servers this
//! process already runs are reused. The driver (`super::driver`) and the
//! protocol are the same either way; only the transport differs.
//!
//! A hosted agent shares the host's environment, working directory and MCP
//! connections, so [`AcpCommand::parse`] and [`Agent::start`] take only a
//! command line whose own process would have seen the same three. Every other
//! one still starts a process.
//!
//! Its sessions are ordinary sessions of this process, keyed by session id as
//! a server's are. What a process had to itself is kept apart by
//! [`is_hosted`]: nothing a hosted agent prints reaches the host's terminal,
//! it never asks at the host's stdin, and its log goes to the ACP log file.

use std::cell::RefCell;
use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{LazyLock, RwLock};

use anyhow::{Context, Result};
use clap::Parser;
use tokio::io::DuplexStream;
use tokio::sync::{oneshot, watch};

use super::agent::OctomindAgent;
use super::AcpArgs;
use crate::config::Config;
use crate::session::context::SessionId;

/// Bytes one direction of the pipe holds before its writer waits for the reader,
/// the capacity of an OS pipe on Linux.
const PIPE_BYTES: usize = 64 * 1024;

/// How long a stopped agent has to leave its thread. It stops at its next await,
/// so only code that never yields outlives this; the driver then stops waiting.
const STOP_GRACE: std::time::Duration = std::time::Duration::from_secs(5);

/// File name of this binary, the way a `[[commands]]` entry writes it.
const BINARY: &str = env!("CARGO_PKG_NAME");

thread_local! {
	/// Scope of the agent this thread serves; `None` on every other thread.
	static AGENT_SCOPE: RefCell<Option<SessionId>> = const { RefCell::new(None) };
}

/// Sessions of hosted agents, each with the scope of the agent that owns it. A
/// task one of them runs on a worker thread of the runtime is recognised here by
/// its session id.
static SESSIONS: LazyLock<RwLock<HashMap<SessionId, SessionId>>> = LazyLock::new(Default::default);

/// The scope of the agent served on this thread: the id its session is created
/// under, known before the session exists.
pub(crate) fn scope() -> Option<SessionId> {
	AGENT_SCOPE.with_borrow(Clone::clone)
}

/// Whether this thread serves a hosted agent.
pub(crate) fn on_agent_thread() -> bool {
	AGENT_SCOPE.with_borrow(Option::is_some)
}

/// Whether the caller works for a hosted agent: on its thread, or in a task of one
/// of its sessions.
pub(crate) fn is_hosted() -> bool {
	on_agent_thread()
		|| crate::session::context::current_session_id()
			.is_some_and(|session_id| SESSIONS.read().unwrap().contains_key(&session_id))
}

/// Take `scope` for a new agent. `false` when an agent already serves under it.
fn claim(scope: &SessionId) -> bool {
	match SESSIONS.write().unwrap().entry(scope.clone()) {
		Entry::Occupied(_) => false,
		Entry::Vacant(free) => {
			free.insert(scope.clone());
			true
		}
	}
}

/// Record a session the agent on this thread created or loaded.
pub(crate) fn adopt_session(session_id: &SessionId) {
	if let Some(scope) = scope() {
		SESSIONS.write().unwrap().insert(session_id.clone(), scope);
	}
}

/// End every session of the agent `scope`. The process lives on after a hosted
/// agent, so nothing else frees their session-scoped state.
fn release(scope: &SessionId) {
	let ended: Vec<SessionId> = SESSIONS
		.read()
		.unwrap()
		.iter()
		.filter(|(_, owner)| *owner == scope)
		.map(|(session_id, _)| session_id.clone())
		.collect();
	for session_id in &ended {
		crate::session::context::cleanup_session(session_id);
	}
	SESSIONS.write().unwrap().retain(|_, owner| *owner != *scope);
}

/// An `octomind acp` command line this process can serve itself.
pub(crate) struct AcpCommand {
	args: AcpArgs,
	scope: SessionId,
	workdir: PathBuf,
}

/// The flags of `octomind acp`, parsed from a command line without its first two words.
#[derive(Parser)]
#[command(no_binary_name = true)]
struct CommandLine {
	#[command(flatten)]
	args: AcpArgs,
}

impl AcpCommand {
	/// `Some` when `program args` is the `acp` command of this binary and a process
	/// started for it in `workdir` would see what this process sees. `None` leaves
	/// the command to a process, which also reports whatever is wrong with it.
	pub(crate) fn parse(program: &str, args: &[&str], workdir: &Path) -> Option<Self> {
		let (subcommand, flags) = args.split_first()?;
		if *subcommand != "acp" || !names_this_binary(program) {
			return None;
		}
		let args = CommandLine::try_parse_from(flags.iter().copied()).ok()?.args;
		Self::fit(args, workdir)
	}

	fn fit(mut args: AcpArgs, workdir: &Path) -> Option<Self> {
		// `--sandbox` confines a process from its start, and `--resume-recent` names
		// its session only once that session is found.
		if args.sandbox || args.resume_recent {
			return None;
		}
		// A process would run in `workdir` and load the `.env` there. This one did
		// both where it started, so only that directory gives the same result.
		let here = std::env::current_dir().and_then(|dir| dir.canonicalize()).ok()?;
		if workdir.canonicalize().ok()? != here {
			return None;
		}
		let scope = match (&args.name, &args.resume) {
			(Some(name), Some(resume)) if name != resume => return None,
			(Some(id), _) | (None, Some(id)) => id.clone(),
			(None, None) => crate::session::chat::session::generate_session_name().ok()?,
		};
		// An empty id is how the rest of the code spells "no session".
		if scope.is_empty() {
			return None;
		}
		if args.name.is_none() && args.resume.is_none() {
			args.name = Some(scope.clone());
		}
		Some(Self {
			args,
			scope,
			workdir: workdir.to_path_buf(),
		})
	}
}

/// Whether `file_name` is this binary's name: exact on Unix, or `octomind` /
/// `octomind.exe` (case-insensitive) on Windows. Wrapper scripts such as
/// `octomind.sh`, `octomind.py`, `octomind.bat`, or `octomind.cmd` must not match.
fn matches_binary_name(file_name: &str, windows: bool) -> bool {
	if !windows {
		return file_name == BINARY;
	}
	file_name.eq_ignore_ascii_case(BINARY)
		|| file_name
			.rsplit_once('.')
			.is_some_and(|(stem, ext)| stem.eq_ignore_ascii_case(BINARY) && ext.eq_ignore_ascii_case("exe"))
}

/// Whether `program` starts this binary: its bare name, or the path it runs from.
/// A `[[commands]]` entry that says `octomind` means the octomind that reads it,
/// so the bare name is not looked up on `PATH`. A binary under another file name
/// (a test binary, a renamed copy, or a wrapper script like `octomind.sh`) is not
/// recognised, and its commands keep starting processes.
fn names_this_binary(program: &str) -> bool {
	let program = Path::new(program);
	if !program
		.file_name()
		.and_then(|name| name.to_str())
		.is_some_and(|name| matches_binary_name(name, cfg!(windows)))
	{
		return false;
	}
	if program.parent().is_none_or(|dir| dir.as_os_str().is_empty()) {
		return true;
	}
	match (
		program.canonicalize(),
		std::env::current_exe().and_then(|exe| exe.canonicalize()),
	) {
		(Ok(program), Ok(exe)) => program == exe,
		_ => false,
	}
}

/// What the agent's thread reports once it knows whether it can serve here.
enum Launch {
	Serving,
	/// Why only a process of its own can serve this role.
	Declined(&'static str),
}

/// The driver's handle on a hosted agent, as a process handle is on a child:
/// dropping it stops the agent.
#[derive(Debug)]
pub(crate) struct Agent {
	stop_tx: watch::Sender<bool>,
	ended: Option<oneshot::Receiver<()>>,
}

impl Agent {
	/// Start serving `command` on a thread of its own and return the pipe to it: the
	/// end to write requests to, then the end its replies arrive on. `Ok(None)` when
	/// only a process can serve it: an agent already serves under its id, or its
	/// role, once known, needs a process.
	///
	/// `load_config` reads the configuration the way a process started for the
	/// command would.
	pub(crate) async fn start(
		command: AcpCommand,
		load_config: impl FnOnce() -> Result<Config> + Send + 'static,
	) -> Result<Option<(Self, DuplexStream, DuplexStream)>> {
		let scope = command.scope.clone();
		// Two agents under one id would free each other's sessions.
		if !claim(&scope) {
			crate::log_debug!(
				"ACP agent {} starts as a process: an agent already serves under that id",
				scope
			);
			return Ok(None);
		}
		let (to_agent, incoming) = tokio::io::duplex(PIPE_BYTES);
		let (outgoing, from_agent) = tokio::io::duplex(PIPE_BYTES);
		let (stop_tx, stopped) = watch::channel(false);
		let (launched, launch) = oneshot::channel();
		let (ended_tx, ended) = oneshot::channel();
		let runtime = tokio::runtime::Handle::current();
		let thread = std::thread::Builder::new()
			.name(format!("acp-{scope}"))
			.stack_size(super::ACP_THREAD_STACK_BYTES)
			.spawn(move || {
				serve_on_this_thread(runtime, command, load_config, launched, stopped, outgoing, incoming);
				let _ = ended_tx.send(());
			});
		if let Err(error) = thread {
			release(&scope);
			return Err(error).context("spawn the agent thread");
		}
		let mut agent = Self {
			stop_tx,
			ended: Some(ended),
		};
		match launch.await {
			Ok(Ok(Launch::Serving)) => Ok(Some((agent, to_agent, from_agent))),
			Ok(Ok(Launch::Declined(reason))) => {
				crate::log_debug!("ACP agent {} starts as a process: {}", scope, reason);
				Ok(None)
			}
			Ok(Err(error)) => Err(error),
			// A panic drops `launched` before the thread frees the scope: wait for that.
			Err(_) => {
				agent.ended().await;
				Err(anyhow::anyhow!("the agent thread ended before it started serving"))
			}
		}
	}

	/// Stop the agent at its next await. Its thread then frees its sessions.
	pub(crate) fn stop(&self) {
		// An error means the thread has already ended.
		let _ = self.stop_tx.send(true);
	}

	/// Wait until the agent's thread has ended and freed its sessions.
	pub(crate) async fn ended(&mut self) {
		if let Some(ended) = self.ended.as_mut() {
			// An error means the thread dropped the sender: it has ended either way.
			let _ = ended.await;
			self.ended = None;
		}
	}

	/// Stop the agent and wait, within [`STOP_GRACE`], until its thread has ended.
	pub(crate) async fn stopped(&mut self) {
		self.stop();
		if tokio::time::timeout(STOP_GRACE, self.ended()).await.is_err() {
			crate::log_error!(
				"ACP agent still runs {:.0}s after it was stopped",
				STOP_GRACE.as_secs_f64()
			);
		}
	}
}

impl Drop for Agent {
	fn drop(&mut self) {
		self.stop();
	}
}

/// The whole life of a hosted agent, on the thread that owns it. Session futures are
/// `!Send`, so they run on a `LocalSet` here, as they do in an `octomind acp` process.
fn serve_on_this_thread(
	runtime: tokio::runtime::Handle,
	command: AcpCommand,
	load_config: impl FnOnce() -> Result<Config>,
	launched: oneshot::Sender<Result<Launch>>,
	mut stopped: watch::Receiver<bool>,
	outgoing: DuplexStream,
	incoming: DuplexStream,
) {
	let scope = command.scope.clone();
	AGENT_SCOPE.set(Some(scope.clone()));
	// Freeing a session may spawn, which needs the runtime this thread only borrows.
	let _runtime = runtime.enter();
	let local = tokio::task::LocalSet::new();
	let serving: RefCell<Option<Rc<OctomindAgent>>> = RefCell::new(None);
	// The thread's log, from the moment the configuration names its level.
	let mut _log = None;
	// A panic is caught only where panics unwind (debug and test builds). Release
	// builds abort on panic, and the abort ends the host with the agent.
	//
	// `Some` comes back when the agent never served: what to tell the driver, once
	// the scope is free again.
	let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
		let config = match load_config() {
			Ok(config) => config,
			Err(error) => return Some((launched, Err(error.context("load the agent's configuration")))),
		};
		// The sandbox confines a process from its start; this process is already running.
		if config.sandbox {
			return Some((launched, Ok(Launch::Declined("its configuration turns the sandbox on"))));
		}
		_log = crate::logging::tracing_setup::open_hosted_log(config.log_level.as_str())
			.map(tracing::dispatcher::set_default);
		runtime.block_on(local.run_until(async {
			tokio::select! {
				biased;
				_ = stopped.wait_for(|stop| *stop) => None,
				refused = host(command, config, launched, outgoing, incoming, &serving) => refused,
			}
		}))
	}));
	// The agent's tasks go before its sessions do: none of them may run on freed state.
	drop(local);
	if let Some(agent) = serving.take() {
		agent.cancel_sessions();
	}
	release(&scope);
	match refused {
		Ok(Some((launched, launch))) => {
			let _ = launched.send(launch);
		}
		Ok(None) => {}
		Err(_) => crate::log_error!("ACP agent {} panicked", scope),
	}
}

/// Resolve the role, then serve the driver until it closes the pipe. The role's dependency
/// scripts run and its MCP servers start with its first session, so `initialize` is answered
/// at once. Returns
/// `Some` when the agent declines before serving so the caller sends the outcome
/// only after releasing `scope`.
async fn host(
	command: AcpCommand,
	config: Config,
	launched: oneshot::Sender<Result<Launch>>,
	outgoing: DuplexStream,
	incoming: DuplexStream,
	serving: &RefCell<Option<Rc<OctomindAgent>>>,
) -> Option<(oneshot::Sender<Result<Launch>>, Result<Launch>)> {
	let AcpCommand { args, scope, workdir } = command;
	let (config, role, deps, startup_error) = match super::resolve_role(&args, &config).await {
		Ok((resolved, role, deps)) => {
			// One connection per server name serves the whole process, so a role that
			// starts one of its servers differently needs a process of its own.
			let servers = resolved.get_merged_config_for_role(&role).mcp.servers;
			if servers.iter().any(crate::mcp::client::runs_with_other_launch) {
				return Some((
					launched,
					Ok(Launch::Declined(
						"one of its MCP servers already runs here with other settings",
					)),
				));
			}
			let _ = launched.send(Ok(Launch::Serving));
			// The role's servers start with the first session. Each is told who starts
			// it and where: without both recorded for the scope it would be told the
			// host's role and directory.
			crate::session::context::set_session_role(&scope, &role);
			crate::session::context::set_session_workdir(&scope, workdir);
			(resolved, role, deps, None)
		}
		Err(error) => {
			let _ = launched.send(Ok(Launch::Serving));
			let (base_config, tag, startup_error) = super::failed_start(&args, &config, &error);
			(base_config, tag, Default::default(), startup_error)
		}
	};
	let agent = Rc::new(OctomindAgent::new(
		config,
		role,
		super::AcpRunOptions::from_args(&args, deps, startup_error),
	));
	*serving.borrow_mut() = Some(Rc::clone(&agent));
	if let Err(error) = super::agent::serve(agent, outgoing, incoming).await {
		crate::log_error!("ACP agent {}: {:#}", scope, error);
	}
	None
}

#[cfg(test)]
#[path = "hosted_tests.rs"]
mod tests;
