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

//! Outside coding programs that can answer a session in place of octomind's own
//! model loop: Claude Code, Codex, Antigravity, OpenCode and Pi.
//!
//! A driver starts one program per conversation, speaks its protocol and reports
//! what happens as [`Event`]s. Nothing in the events names a program, so the rest
//! of octomind (`translate`, the WebSocket server) treats all of them alike. What
//! differs between programs stays in their drivers.

mod acp;
mod claude;
mod process;
pub mod tools;
pub(crate) mod translate;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rmcp::model::{ElicitRequestParams, ElicitResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{mpsc, oneshot, Notify};
use tokio::task::JoinHandle;
use tokio_util::sync::{CancellationToken, DropGuard};
use tokio_util::task::TaskTracker;

use crate::protocol::{
	ENGINE_FAILED_ERROR, ENGINE_LIMIT_ERROR, ENGINE_SESSION_LOST_ERROR, ENGINE_SIGN_IN_ERROR, ENGINE_UNAVAILABLE_ERROR,
};

/// The id clients use for octomind's own model loop, which needs no driver.
pub const OCTOMIND: &str = "octomind";

/// One outside program a session can run on.
pub struct Engine {
	/// What clients call it, on the wire and in the session's record.
	pub id: &'static str,
	/// What people call it.
	pub name: &'static str,
	/// The program to start, then what it needs to find on `PATH` itself.
	programs: &'static [&'static str],
	driver: Driver,
}

enum Driver {
	Claude,
	Acp(&'static dyn acp::Dialect),
}

static ENGINES: &[Engine] = &[
	Engine {
		id: "claude",
		name: "Claude Code",
		programs: &["claude"],
		driver: Driver::Claude,
	},
	Engine {
		id: "codex",
		name: "Codex",
		programs: &["codex-acp"],
		driver: Driver::Acp(&acp::codex::Codex),
	},
	Engine {
		id: "antigravity",
		name: "Antigravity",
		programs: &["agy"],
		driver: Driver::Acp(&acp::antigravity::Antigravity),
	},
	Engine {
		id: "opencode",
		name: "OpenCode",
		programs: &["opencode"],
		driver: Driver::Acp(&acp::opencode::OpenCode),
	},
	// Its launcher is a shell script.
	#[cfg(unix)]
	Engine {
		id: "pi",
		name: "Pi",
		programs: &["pi-acp", "pi"],
		driver: Driver::Acp(&acp::pi::Pi),
	},
];

impl Engine {
	pub fn by_id(id: &str) -> Option<&'static Engine> {
		ENGINES.iter().find(|engine| engine.id == id)
	}

	pub fn is_installed(&self) -> bool {
		self.programs.iter().all(|program| which::which(program).is_ok())
	}

	/// Start the program for one conversation. What goes wrong on the way is
	/// reported like any later failure, as [`Event::Closed`].
	pub(crate) fn start(&'static self, launch: Launch, programs: &Programs) -> Running {
		let (requests, mut asked) = mpsc::unbounded_channel();
		let (sender, events) = mpsc::unbounded_channel();
		let arrived = Arc::new(Notify::new());
		let event_sender = EventSender {
			sender,
			arrived: Arc::clone(&arrived),
		};
		let closing = programs.shutdown.child_token();
		let task = programs.running.spawn({
			let closing = closing.clone();
			async move {
				let ended = self.run(&launch, &mut asked, &event_sender, &closing).await;
				event_sender.send(Event::Closed(ended.err()));
			}
		});
		Running {
			requests,
			events,
			arrived,
			ended: closing.clone(),
			closing: closing.drop_guard(),
			task,
		}
	}

	async fn run(
		&self,
		launch: &Launch,
		requests: &mut mpsc::UnboundedReceiver<Request>,
		events: &EventSender,
		closing: &CancellationToken,
	) -> Result<(), Failure> {
		let path = which::which(self.programs[0]).map_err(|_| self.unavailable())?;
		let mut command = tokio::process::Command::new(path);
		command.current_dir(&launch.cwd);
		// Files the program reads while it runs; removed with this value.
		let _files = match &self.driver {
			Driver::Claude => claude::prepare(&mut command, launch),
			Driver::Acp(dialect) => dialect.prepare(&mut command, launch).map(Vec::from_iter),
		}
		.map_err(|error| Failure::failed(format!("{} could not be started: {error:#}", self.name)))?;
		let (program, stdin, stdout) = process::Program::spawn(self.name, command)
			.map_err(|error| Failure::failed(format!("{} could not be started: {error}", self.name)))?;
		// Ending the conversation drops the program's stdin, which asks it to exit.
		let ended = tokio::select! {
			ended = async {
				match &self.driver {
					Driver::Claude => claude::converse(self.name, launch, stdin, stdout, requests, events).await,
					Driver::Acp(dialect) => acp::converse(self.name, *dialect, launch, stdin, stdout, requests, events).await,
				}
			} => ended,
			() = closing.cancelled() => Ok(()),
		};
		let last_words = program.end().await;
		ended.map_err(|failure| match (failure, last_words) {
			(Ended::Failed(failure), _) => failure,
			(Ended::Silent, Some(words)) => Failure::failed(format!("{} stopped: {words}", self.name)),
			(Ended::Silent, None) => Failure::failed(format!("{} stopped without giving a reason", self.name)),
		})
	}

	pub(crate) fn unavailable(&self) -> Failure {
		Failure {
			kind: FailureKind::Unavailable,
			words: format!("{} is not installed on this machine", self.name),
		}
	}
}

/// The server's capabilities that depend on the machine: one per engine it can run.
pub(crate) fn capabilities() -> impl Iterator<Item = String> {
	ENGINES
		.iter()
		.filter(|engine| engine.is_installed())
		.map(|engine| format!("engine_{}_v1", engine.id))
}

/// Everything a program needs to open or continue its conversation.
pub(crate) struct Launch {
	pub cwd: PathBuf,
	/// Added to the program's own instructions, never in place of them.
	pub instructions: String,
	pub tools: tools::PipeCommand,
	/// The program's own id of the conversation to continue; `None` opens a new one.
	pub conversation_id: Option<String>,
	/// `None` leaves the choice to the program.
	pub model: Option<String>,
	pub effort: Option<String>,
}

pub(crate) struct Prompt {
	pub text: String,
	pub images: Vec<Image>,
}

pub(crate) struct Image {
	pub media_type: String,
	/// Base64.
	pub data: String,
}

pub(crate) enum Request {
	Prompt(Prompt),
	Stop,
	/// Answered with the model that is used from now on, which may have a longer name.
	SetModel(String, oneshot::Sender<Result<String, String>>),
	SetEffort(String, oneshot::Sender<Result<(), String>>),
}

#[derive(Debug)]
pub(crate) enum Event {
	/// The program holds the conversation under this id, so it can be continued.
	Conversation(String),
	/// The model that answers from now on.
	Model(String),
	/// The program starts a turn nobody asked for, for example because background
	/// work ended.
	TurnStarted {
		reason: String,
	},
	/// A part of the answer. `message` changes when a new message starts.
	Text {
		message: String,
		delta: String,
	},
	Thought(String),
	/// The whole step as it stands now, sent again on every change.
	Step(Step),
	Question(Question),
	/// Work the program goes on with after its turn.
	Background(Background),
	TurnEnded {
		/// Whether the turn answered a [`Request::Prompt`].
		prompted: bool,
		outcome: Outcome,
		tokens: Tokens,
	},
	/// The program is gone. With a failure unless it was asked to go. The last event.
	Closed(Option<Failure>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Step {
	pub id: String,
	pub name: String,
	/// The MCP server the tool comes from; `None` for the program's own tools.
	pub server: Option<String>,
	pub params: Value,
	pub status: StepStatus,
	pub output: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StepStatus {
	/// Its arguments are not all known yet.
	Pending,
	Running,
	/// The turn is over, and the step goes on.
	OutlivesTurn,
	Done,
	Failed,
}

/// Dropping `answer` declines. The driver drops its end when the program takes the
/// question back.
#[derive(Debug)]
pub(crate) struct Question {
	pub step_id: Option<String>,
	pub form: ElicitRequestParams,
	pub answer: oneshot::Sender<ElicitResult>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Background {
	pub running: bool,
	/// The program will start a turn of its own when the work ends.
	pub will_start_turn: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
	Done,
	Stopped,
	Failed(Failure),
}

/// What a turn used, counted the way octomind counts: `input` without what came from
/// or went to the cache, `output` without `reasoning`. All zero when the program does
/// not say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Tokens {
	pub input: u64,
	pub output: u64,
	pub cache_read: u64,
	pub cache_write: u64,
	pub reasoning: u64,
}

impl std::ops::AddAssign for Tokens {
	fn add_assign(&mut self, other: Self) {
		self.input += other.input;
		self.output += other.output;
		self.cache_read += other.cache_read;
		self.cache_write += other.cache_write;
		self.reasoning += other.reasoning;
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
	/// Not installed here.
	Unavailable,
	/// The person has to sign in or add a key.
	SignIn,
	/// The person's own account ran out.
	Limit,
	/// The program no longer has this conversation.
	SessionLost,
	/// Anything else, in the program's own words.
	Failed,
}

impl FailureKind {
	/// The `code` of the error frame.
	pub fn code(self) -> &'static str {
		match self {
			Self::Unavailable => ENGINE_UNAVAILABLE_ERROR,
			Self::SignIn => ENGINE_SIGN_IN_ERROR,
			Self::Limit => ENGINE_LIMIT_ERROR,
			Self::SessionLost => ENGINE_SESSION_LOST_ERROR,
			Self::Failed => ENGINE_FAILED_ERROR,
		}
	}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure {
	pub kind: FailureKind,
	pub words: String,
}

impl Failure {
	pub fn failed(words: String) -> Self {
		Self {
			kind: FailureKind::Failed,
			words,
		}
	}
}

/// Why a driver stopped talking to its program without being asked to.
enum Ended {
	Failed(Failure),
	/// The program closed its output; what it last wrote to stderr says why.
	Silent,
}

impl From<Failure> for Ended {
	fn from(failure: Failure) -> Self {
		Self::Failed(failure)
	}
}

/// A driver's end of the event channel.
#[derive(Clone)]
struct EventSender {
	sender: mpsc::UnboundedSender<Event>,
	arrived: Arc<Notify>,
}

impl EventSender {
	fn send(&self, event: Event) {
		// A refused send means the conversation was closed: nobody is left to tell.
		if self.sender.send(event).is_ok() {
			self.arrived.notify_one();
		}
	}
}

/// A program that was started for a conversation. Dropping it ends the program.
pub(crate) struct Running {
	requests: mpsc::UnboundedSender<Request>,
	events: mpsc::UnboundedReceiver<Event>,
	arrived: Arc<Notify>,
	ended: CancellationToken,
	closing: DropGuard,
	task: JoinHandle<()>,
}

/// Tells a task that does not hold the program when to look at it.
pub(crate) struct Watcher {
	/// Fires when events wait to be read.
	pub arrived: Arc<Notify>,
	/// Cancelled once nobody uses the program any more.
	pub ended: CancellationToken,
}

impl Running {
	pub fn watcher(&self) -> Watcher {
		Watcher {
			arrived: Arc::clone(&self.arrived),
			ended: self.ended.clone(),
		}
	}

	/// Make the watcher look again.
	pub fn wake_watcher(&self) {
		self.arrived.notify_one();
	}

	pub fn has_events(&self) -> bool {
		!self.events.is_empty()
	}

	/// The next event; `None` after [`Event::Closed`].
	pub async fn next(&mut self) -> Option<Event> {
		self.events.recv().await
	}

	pub fn try_next(&mut self) -> Option<Event> {
		self.events.try_recv().ok()
	}

	/// Hand a request to the program. One that cannot be delivered is answered by
	/// the [`Event::Closed`] that is waiting to be read.
	pub fn send(&self, request: Request) {
		if self.requests.send(request).is_err() {
			crate::log_debug!("The engine ended before a request reached it");
		}
	}

	/// End the program and wait until it is gone.
	pub async fn close(self) {
		drop(self.closing);
		if let Err(error) = self.task.await {
			crate::log_error!("Engine task failed: {}", error);
		}
	}
}

/// Longest wait for a program to get ready for its first prompt. Some look for updates
/// or download parts of themselves first.
const START_TIMEOUT: Duration = Duration::from_secs(120);

/// Longest wait for the programs to end when octomind stops.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

/// The programs running for all conversations.
#[derive(Clone, Default)]
pub(crate) struct Programs {
	running: TaskTracker,
	shutdown: CancellationToken,
}

impl Programs {
	/// Programs that take up memory now, those still ending included.
	pub fn count(&self) -> usize {
		self.running.len()
	}

	pub async fn shut_down(&self) {
		self.shutdown.cancel();
		self.running.close();
		if tokio::time::timeout(SHUTDOWN_TIMEOUT, self.running.wait())
			.await
			.is_err()
		{
			crate::log_error!("{} engines did not end in time", self.running.len());
		}
	}
}

/// Our instructions as a file, for the programs that take a path. Gone with the
/// returned value.
fn instructions_file(launch: &Launch) -> anyhow::Result<tempfile::TempPath> {
	let mut file = tempfile::Builder::new()
		.suffix(".md")
		.tempfile_in(crate::directories::get_engines_dir()?)?;
	std::io::Write::write_all(&mut file, launch.instructions.as_bytes())?;
	Ok(file.into_temp_path())
}

/// `mcp__<server>__<tool>`, the way Claude Code and Pi name MCP tools.
fn split_mcp_name(name: &str) -> Option<(&str, &str)> {
	name.strip_prefix("mcp__")?.split_once("__")
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
