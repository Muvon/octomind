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

//! Sessions an outside engine answers, beside the ones octomind answers itself
//! ([`ChatSession`]).
//!
//! The engine keeps the conversation in its own files. What octomind keeps is a small
//! record beside its session logs, which says which engine it is and under what id it
//! knows the conversation. So a session survives a restart of the server, and its
//! program may be ended and started again between two messages.
//!
//! [`ChatSession`]: crate::session::chat::session::ChatSession

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tokio::sync::{oneshot, watch, Mutex};
use tokio::task::JoinSet;
use tokio::time::Instant;

use super::server::{
	bind_stream, get_or_create_session_lock, load_attachments, media_root, pin_role_config, refuse_bind, role_config,
	send_message, turn_stream, BackgroundTurnGuard, ConnCtx, ServerState, TurnGuard, WsSender,
};
use super::stream::{SessionStream, StreamSink};
use crate::config::Config;
use crate::engine::tools::ToolServer;
use crate::engine::translate::Translator;
use crate::engine::{
	Background, Engine, Event, Failure, FailureKind, Image, Launch, Outcome, Programs, Prompt, Question, Request,
	Running, Tokens, Watcher, OCTOMIND,
};
use crate::protocol::{
	AckPayload, Attachment, CommandInfo, CommandMessage, CostPayload, InjectedPayload, ServerMessage, SessionMessage,
	UserMessage,
};
use crate::session::cancellation::{cancelled, SessionCancellation};
use crate::session::chat::session::commands::CommandOutput;
use crate::session::chat::{EFFORT_COMMAND, MODEL_COMMAND};
use crate::{log_debug, log_error, log_info};

/// How long an engine gets to end a turn it was told to stop. Then its program is
/// ended, and the next message continues the conversation in a new one.
const STOP_TIMEOUT: Duration = Duration::from_secs(5);

/// How often a client hears that a long turn is still alive, whatever the engine says.
const SIGN_OF_LIFE_INTERVAL: Duration = Duration::from_secs(60);

/// Memory set aside for one running engine. Measured after a turn: Pi takes 120 MB,
/// Claude Code 145, Antigravity 270, Codex 250 to 300, OpenCode 420 to 620. The
/// largest one counts, because any of them may be the next.
const ENGINE_MEMORY_KIB: u64 = 640 * 1024;

/// The part of the machine's memory engines may fill, as a divisor. The other half is
/// for what they run: builds, tests, the person's servers.
const ENGINE_MEMORY_SHARE: u64 = 2;

/// Running engines allowed where the machine does not tell its memory.
const DEFAULT_RUNNING_ENGINES: usize = 4;

/// Clients of older apps put it in front of any model they pick.
const HUB_MODEL_PREFIX: &str = "octohub:";

/// The engine sessions this server has loaded, and the programs that run for them.
#[derive(Clone, Default)]
pub(super) struct EngineSessions {
	/// Whoever drives a session takes it out for that time and holds the session's lock.
	sessions: Arc<Mutex<HashMap<String, EngineSession>>>,
	pub(super) programs: Programs,
}

impl EngineSessions {
	pub async fn is_loaded(&self, session_id: &str) -> bool {
		self.sessions.lock().await.contains_key(session_id)
	}

	async fn take(&self, session_id: &str) -> Option<EngineSession> {
		self.sessions.lock().await.remove(session_id)
	}

	async fn put_back(&self, session_id: &str, session: EngineSession) {
		self.sessions.lock().await.insert(session_id.to_string(), session);
	}

	/// Unload a session and end its program. False when it was not loaded.
	pub async fn close(&self, session_id: &str) -> bool {
		match self.take(session_id).await {
			Some(mut session) => {
				session.end_program().await;
				true
			}
			None => false,
		}
	}

	/// Whoever held the session's lock may have kept its watcher from reading.
	pub async fn wake(&self, session_id: &str) {
		if let Some(live) = self
			.sessions
			.lock()
			.await
			.get(session_id)
			.and_then(|session| session.live.as_ref())
		{
			live.program.wake_watcher();
		}
	}

	/// End programs that idle, the longest idle first, until one more fits. A program in
	/// a turn, with work in the background or with a question to the person stays, also
	/// beyond the limit.
	async fn make_room(&self, limit: usize) {
		while self.programs.count() >= limit {
			let idlest = self
				.sessions
				.lock()
				.await
				.values_mut()
				.filter_map(|session| session.is_idle().then_some(session))
				.min_by_key(|session| session.idle_since)
				.and_then(|session| session.live.take());
			let Some(live) = idlest else { return };
			log_info!("Ending the longest idle engine to make room for another");
			live.program.close().await;
		}
	}
}

fn running_limit(memory_kib: Option<u64>) -> usize {
	match memory_kib {
		Some(total) => usize::try_from(total / ENGINE_MEMORY_SHARE / ENGINE_MEMORY_KIB)
			.expect("a count of engines fits")
			.max(1),
		None => DEFAULT_RUNNING_ENGINES,
	}
}

/// What outlives the program and the server.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
	engine: String,
	role: String,
	/// Fixed for good: some engines find a conversation only from its own directory.
	cwd: PathBuf,
	/// The engine's own id of the conversation, once it has one.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	conversation_id: Option<String>,
	/// What the person chose; the engine decides where they did not.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	model: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	effort: Option<String>,
	/// Used by all turns so far.
	#[serde(default)]
	tokens: Tokens,
}

impl Record {
	fn path(session_id: &str) -> Result<PathBuf> {
		Ok(crate::session::get_sessions_dir()?.join(format!("{session_id}.engine.json")))
	}

	fn read(session_id: &str) -> Result<Option<Self>> {
		let path = Self::path(session_id)?;
		match std::fs::read(&path) {
			Ok(content) => serde_json::from_slice(&content)
				.map(Some)
				.with_context(|| format!("{} is not a valid engine record", path.display())),
			Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
			Err(error) => Err(error).with_context(|| format!("failed to read {}", path.display())),
		}
	}

	fn write(&self, session_id: &str) -> Result<()> {
		crate::utils::atomic_file::replace(&Self::path(session_id)?, &serde_json::to_vec_pretty(self)?)
	}
}

/// Whether an outside engine answers this session.
pub(super) fn is_engine_session(session_id: &str) -> bool {
	Record::path(session_id).is_ok_and(|path| path.exists())
}

/// The engine a bind asks for, `None` for octomind itself. An error creates nothing.
pub(super) fn engine_for_bind(
	msg: &SessionMessage,
	session_id: &str,
) -> std::result::Result<Option<&'static Engine>, Failure> {
	let asked = msg.engine.as_deref().unwrap_or(OCTOMIND);
	let record = Record::read(session_id).map_err(|error| Failure::failed(format!("{error:#}")))?;
	if let Some(record) = &record {
		if record.engine != asked {
			return Err(Failure::failed(format!(
				"Session '{session_id}' belongs to the engine '{}' and cannot continue on '{asked}'",
				record.engine
			)));
		}
	}
	if asked == OCTOMIND {
		return Ok(None);
	}
	let engine = find_engine(asked)?;
	if !engine.is_installed() {
		return Err(engine.unavailable());
	}
	if record.is_none() {
		let log = crate::session::get_sessions_dir()
			.map_err(|error| Failure::failed(format!("{error:#}")))?
			.join(format!("{session_id}.jsonl.zst"));
		if log.exists() {
			return Err(Failure::failed(format!(
				"Session '{session_id}' belongs to the engine '{OCTOMIND}' and cannot continue on '{asked}'"
			)));
		}
	}
	Ok(Some(engine))
}

fn find_engine(id: &str) -> std::result::Result<&'static Engine, Failure> {
	Engine::by_id(id).ok_or_else(|| Failure {
		kind: FailureKind::Unavailable,
		words: format!("This version of octomind has no engine '{id}'"),
	})
}

/// What a client may send as a `command` in such a session.
pub(super) fn commands() -> Vec<CommandInfo> {
	[
		(MODEL_COMMAND, "[model]", "View or change the engine's model"),
		(
			EFFORT_COMMAND,
			"[level]",
			"View or change the engine's reasoning effort",
		),
	]
	.into_iter()
	.map(|(name, hint, description)| CommandInfo {
		name: name.trim_start_matches('/').to_string(),
		description: description.to_string(),
		hint: Some(hint.to_string()),
	})
	.collect()
}

/// A loaded engine session.
struct EngineSession {
	session_id: String,
	engine: &'static Engine,
	record: Record,
	/// Merged for the session's role, as it was when the session was loaded.
	config: Config,
	/// `None` until the first message, and again whenever the program was ended.
	live: Option<Live>,
	/// The model the engine says it uses.
	model: Option<String>,
	/// The model clients were told about last.
	told_model: Option<String>,
	idle_since: Instant,
}

/// The engine's program and what belongs to this run of it.
struct Live {
	program: Running,
	translator: Translator,
	background: Background,
	/// Questions the person has not answered. They may outlast the turn.
	questions: JoinSet<()>,
	/// It did not react to a stop.
	stuck: bool,
	_tools: ToolServer,
}

impl Live {
	fn has_open_question(&mut self) -> bool {
		// The answered ones stay in the set until they are taken out.
		while self.questions.try_join_next().is_some() {}
		!self.questions.is_empty()
	}

	/// Ask the person without holding up the engine, which may go on or take the
	/// question back.
	fn ask(&mut self, engine: &'static str, session_id: &str, question: Question) {
		let session_id = session_id.to_string();
		self.questions.spawn(async move {
			let Question {
				step_id,
				form,
				mut answer,
			} = question;
			let result = tokio::select! {
				result = crate::mcp::elicitation::ask(engine, Some(&session_id), step_id.as_deref(), form) => result,
				() = answer.closed() => return,
			};
			match result {
				// Refused when the program ended meanwhile.
				Ok(result) => drop(answer.send(result)),
				Err(error) => log_error!("A question of {} could not be asked: {}", engine, error),
			}
		});
	}
}

/// Where the frames of a turn go, and whose turn it is.
struct Turn {
	stream: Arc<SessionStream>,
	/// Set while a client waits for this turn.
	request_id: Option<String>,
	/// Answers a message of the person; otherwise the engine started it itself.
	prompted: bool,
}

/// Bind to a session of an outside engine, creating it when the id is new. Starts no
/// program: that waits for the first message.
pub(super) async fn bind(
	engine: &'static Engine,
	msg: &SessionMessage,
	cwd: Option<PathBuf>,
	session_id: &str,
	ack: AckPayload,
	ws_sender: &WsSender,
	ctx: &ConnCtx,
) -> Result<()> {
	let server = &ctx.server;
	let mut is_new = false;
	let session = match server.engine_sessions.take(session_id).await {
		Some(session) => Ok(session),
		None => match Record::read(session_id)? {
			Some(record) => {
				if cwd.is_some_and(|cwd| cwd != record.cwd) {
					log_info!("Session {} stays in {}", session_id, record.cwd.display());
				}
				load(server, engine, session_id, record).await
			}
			None => {
				is_new = true;
				let record = Record {
					engine: engine.id.to_string(),
					role: msg.role.clone().unwrap_or_else(|| server.role.clone()),
					cwd: cwd.unwrap_or_else(crate::mcp::get_thread_original_working_directory),
					conversation_id: None,
					model: None,
					effort: None,
					tokens: Tokens::default(),
				};
				match load(server, engine, session_id, record).await {
					Ok(session) => session.record.write(session_id).map(|()| session),
					Err(error) => Err(error),
				}
			}
		},
	};
	let session = match session {
		Ok(session) => session,
		Err(error) => {
			let code = FailureKind::Failed.code();
			let error = ServerMessage::coded_error(format!("{error:#}"), msg.request_id.clone(), code);
			return refuse_bind(ws_sender, ack, &error).await;
		}
	};
	let greeting = if is_new {
		format!("Session created: {session_id}")
	} else {
		format!("Session resumed: {session_id}")
	};
	log_info!("{} ({})", greeting, engine.name);
	let greeting = ServerMessage::status(greeting, Some(session_id.to_string()));
	let bound = bind_stream(msg, session_id, ack, &greeting, &session.config, ws_sender, ctx);
	server.engine_sessions.put_back(session_id, session).await;
	bound
}

/// Set the session up for its role and directory, as every session is.
async fn load(
	server: &ServerState,
	engine: &'static Engine,
	session_id: &str,
	mut record: Record,
) -> Result<EngineSession> {
	let (_, role) = pin_role_config(session_id, &record.role, server, false)
		.await
		.with_context(|| format!("Failed to resolve role '{}'", record.role))?;
	record.role = role;
	let config = role_config(
		&server.config,
		&server.role_configs,
		&session_id.to_string(),
		&record.role,
	)
	.await;
	crate::session::context::with_session_id(session_id.to_string(), async {
		crate::mcp::set_session_working_directory(record.cwd.clone());
		crate::session::context::init_session_services(
			&record.role,
			crate::session::context::SessionMode {
				readonly: false,
				copy: false,
			},
		);
		crate::config::set_thread_config(&config);
	})
	.await;
	Ok(EngineSession {
		session_id: session_id.to_string(),
		engine,
		record,
		config,
		live: None,
		model: None,
		told_model: None,
		idle_since: Instant::now(),
	})
}

/// The session out of memory, or from its record after a restart. Never creates one.
async fn take_or_load(server: &ServerState, session_id: &str) -> std::result::Result<EngineSession, Failure> {
	if let Some(session) = server.engine_sessions.take(session_id).await {
		return Ok(session);
	}
	let loaded = async {
		let record = Record::read(session_id)?.context("the session has no engine record")?;
		let engine = match find_engine(&record.engine) {
			Ok(engine) => engine,
			Err(failure) => return Ok(Err(failure)),
		};
		let mut reservation = server.reserve_session(session_id)?;
		crate::mcp::process::set_notification_sender(
			Some(session_id.to_string()),
			StreamSink {
				stream: server.streams.open(session_id),
				pending_work: false,
			},
		);
		match load(server, engine, session_id, record).await {
			Ok(session) => {
				reservation.committed = true;
				log_info!("Engine session loaded from disk: {}", session_id);
				Ok(Ok(session))
			}
			Err(error) => {
				server.role_configs.lock().await.remove(session_id);
				server.streams.close(session_id);
				crate::session::context::cleanup_session(&session_id.to_string());
				Err(error)
			}
		}
	}
	.await;
	loaded.unwrap_or_else(|error: anyhow::Error| Err(Failure::failed(format!("{error:#}"))))
}

/// Handle a "message": one turn of the engine. Runs in the session's scope with the
/// session's lock held.
pub(super) async fn handle_message(msg: UserMessage, ws_sender: &WsSender, server: &ServerState) -> Result<()> {
	let session_id = msg.session_id;
	let mut session = match take_or_load(server, &session_id).await {
		Ok(session) => session,
		Err(failure) => {
			let error = ServerMessage::coded_error(failure.words, msg.request_id, failure.kind.code());
			return send_message(ws_sender, &error).await;
		}
	};
	let images = match load_images(&msg.attachments, session.engine.name) {
		Ok(images) => images,
		Err(error) => {
			server.engine_sessions.put_back(&session_id, session).await;
			let error = ServerMessage::error_for_request(format!("Error: {error}"), msg.request_id);
			return send_message(ws_sender, &error).await;
		}
	};
	let stream = turn_stream(server, &session_id, ws_sender);
	// One for the whole message: a stop during the turns before it stops it too.
	let cancellation = SessionCancellation::new();
	// Turns the engine started before this message come first.
	let caught_up = session.catch_up(server, &stream, &cancellation).await;
	let _turn = TurnGuard::register(server, &session_id, &cancellation);
	let turn = Turn {
		stream,
		request_id: msg.request_id,
		prompted: true,
	};
	let prompt = Prompt {
		text: msg.content,
		images,
	};
	let answered = match caught_up {
		Ok(()) => {
			session
				.answer(prompt, &turn, server, cancellation.operation_receiver())
				.await
		}
		Err(error) => Err(error),
	};
	server.engine_sessions.put_back(&session_id, session).await;
	answered
}

fn load_images(attachments: &[Attachment], engine: &str) -> Result<Vec<Image>> {
	let loaded = load_attachments(attachments, &media_root())?;
	anyhow::ensure!(loaded.videos.is_empty(), "{engine} takes no videos");
	Ok(loaded
		.images
		.into_iter()
		.map(|image| match image.data {
			crate::session::image::ImageData::Base64(data) => Image {
				media_type: image.media_type,
				data,
			},
			crate::session::image::ImageData::Url(_) => unreachable!("an attachment is read from a file"),
		})
		.collect())
}

/// Handle a "command": the engine's model and effort. Everything else octomind's
/// commands do belongs to its own model loop.
pub(super) async fn handle_command(msg: CommandMessage, ws_sender: &WsSender, server: &ServerState) -> Result<()> {
	let session_id = msg.session_id;
	let mut session = match take_or_load(server, &session_id).await {
		Ok(session) => session,
		Err(failure) => {
			let error = ServerMessage::coded_error(failure.words, msg.request_id, failure.kind.code());
			return send_message(ws_sender, &error).await;
		}
	};
	let stream = turn_stream(server, &session_id, ws_sender);
	let cancellation = SessionCancellation::new();
	let caught_up = session.catch_up(server, &stream, &cancellation).await;
	let _turn = TurnGuard::register(server, &session_id, &cancellation);

	let command = msg.command.trim();
	let argument = msg.args.join(" ");
	let argument = argument.trim();
	let was_running = session.live.is_some();
	let answer = match command {
		"model" => {
			let model = argument.strip_prefix(HUB_MODEL_PREFIX).unwrap_or(argument);
			session
				.model_command(model, server, &mut cancellation.operation_receiver())
				.await
		}
		"effort" => {
			session
				.effort_command(argument, server, &mut cancellation.operation_receiver())
				.await
		}
		_ => Err(Failure {
			kind: FailureKind::Failed,
			words: format!(
				"/{command} does not work with {}. Use {MODEL_COMMAND} or {EFFORT_COMMAND}, or send it as a message.",
				session.engine.name
			),
		}),
	};
	if answer.is_err() && !was_running {
		// It was started without the person's earlier choice, to set the refused one.
		session.end_program().await;
	}
	server.engine_sessions.put_back(&session_id, session).await;
	caught_up?;
	stream.emit(&match answer {
		Ok(output) => ServerMessage::command_status(
			format!(
				"Command '{}' executed successfully",
				format!("/{command} {argument}").trim_end()
			),
			Some(session_id),
			output.to_json(),
		),
		Err(failure) => ServerMessage::coded_error(failure.words, msg.request_id, failure.kind.code()),
	})
}

impl EngineSession {
	fn is_idle(&mut self) -> bool {
		self.live
			.as_mut()
			.is_some_and(|live| !live.background.running && !live.program.has_events() && !live.has_open_question())
	}

	async fn end_program(&mut self) {
		if let Some(live) = self.live.take() {
			live.program.close().await;
		}
	}

	/// Start the engine's program and the session's tools for it. `model` and `effort`
	/// are the ones to start with.
	async fn start(&mut self, server: &ServerState, model: Option<String>, effort: Option<String>) -> Result<()> {
		let limit = running_limit(crate::session::chat::session::total_memory_kib().await);
		server.engine_sessions.make_room(limit).await;
		crate::mcp::initialize_mcp_for_role(&self.record.role, &self.config).await?;
		let (_, _, _, instructions) = self.config.get_role_config(&self.record.role);
		let instructions = crate::session::helper_functions::process_placeholders_async_with_role(
			instructions,
			&self.record.cwd,
			Some(&self.record.role),
		)
		.await;
		let tools = ToolServer::start(self.session_id.clone(), self.config.clone())
			.await
			.context("The session's tools could not be served")?;
		let program = self.engine.start(
			Launch {
				cwd: self.record.cwd.clone(),
				instructions,
				tools: tools.pipe.clone(),
				conversation_id: self.record.conversation_id.clone(),
				model,
				effort,
			},
			&server.engine_sessions.programs,
		);
		tokio::spawn(watch_program(
			server.clone(),
			self.session_id.clone(),
			program.watcher(),
		));
		self.live = Some(Live {
			program,
			translator: Translator::new(self.session_id.clone(), self.engine.id, tools.server_by_tool.clone()),
			background: Background::default(),
			questions: JoinSet::new(),
			stuck: false,
			_tools: tools,
		});
		Ok(())
	}

	fn could_not_start(&self, error: &anyhow::Error) -> Failure {
		Failure::failed(format!("{} could not be started: {error:#}", self.engine.name))
	}

	async fn model_command(
		&mut self,
		model: &str,
		server: &ServerState,
		stop: &mut watch::Receiver<bool>,
	) -> std::result::Result<CommandOutput, Failure> {
		let old_model = self.model.clone().or_else(|| self.record.model.clone());
		let new_model = if model.is_empty() {
			old_model.clone().unwrap_or_default()
		} else {
			// Started without the old choice: it may be the reason for the change.
			self.start_for_setting(server, None, stop).await?;
			let model = model.to_string();
			let used = self.set(|reply| Request::SetModel(model.clone(), reply), stop).await?;
			if let Some(effort) = self.record.effort.clone() {
				if let Err(failure) = self.set(|reply| Request::SetEffort(effort, reply), stop).await {
					// Stopped, or the program died: nobody knows whether the new model has this
					// effort, and a program may refuse to start with one it lacks. The change did
					// not finish, so both choices stay as they were.
					if self.live.is_none() {
						return Err(failure);
					}
					// Efforts belong to a model. One the new model lacks is no choice any more.
					self.record.effort = None;
				}
			}
			self.record.model = Some(model);
			self.save();
			self.model = Some(used.clone());
			used
		};
		if !new_model.is_empty() {
			self.told_model = Some(new_model.clone());
		}
		Ok(CommandOutput::Model {
			changed: !model.is_empty() && old_model.as_ref() != Some(&new_model),
			old_model,
			new_model,
			saved: None,
			save_error: None,
		})
	}

	async fn effort_command(
		&mut self,
		effort: &str,
		server: &ServerState,
		stop: &mut watch::Receiver<bool>,
	) -> std::result::Result<CommandOutput, Failure> {
		let old_effort = self.record.effort.clone();
		if !effort.is_empty() {
			self.start_for_setting(server, self.record.model.clone(), stop).await?;
			let effort = effort.to_string();
			self.set(|reply| Request::SetEffort(effort.clone(), reply), stop)
				.await?;
			self.record.effort = Some(effort);
			self.save();
		}
		let new_effort = self.record.effort.clone().unwrap_or_default();
		Ok(CommandOutput::Effort {
			changed: !effort.is_empty() && old_effort.as_ref() != Some(&new_effort),
			old_effort,
			new_effort,
			saved: None,
			save_error: None,
		})
	}

	/// Only the engine knows its models and efforts, so it has to run to take one.
	async fn start_for_setting(
		&mut self,
		server: &ServerState,
		model: Option<String>,
		stop: &mut watch::Receiver<bool>,
	) -> std::result::Result<(), Failure> {
		if self.live.is_some() {
			return Ok(());
		}
		let started = tokio::select! {
			started = self.start(server, model, None) => started,
			() = cancelled(stop) => return Err(stopped_command()),
		};
		started.map_err(|error| self.could_not_start(&error))
	}

	async fn set<T>(
		&mut self,
		request: impl FnOnce(oneshot::Sender<std::result::Result<T, String>>) -> Request,
		stop: &mut watch::Receiver<bool>,
	) -> std::result::Result<T, Failure> {
		let live = self.live.as_mut().expect("the engine was started for the setting");
		let (reply, answer) = oneshot::channel();
		live.program.send(request(reply));
		let answer = tokio::select! {
			answer = answer => answer,
			() = cancelled(stop) => {
				self.end_program().await;
				return Err(stopped_command());
			}
		};
		match answer {
			Ok(answer) => answer.map_err(Failure::failed),
			// The program ended before it could answer; its last event says why.
			Err(_) => {
				let mut why = None;
				while let Some(event) = live.program.next().await {
					if let Event::Closed(failure) = event {
						why = failure;
					}
				}
				self.end_program().await;
				Err(why.unwrap_or_else(stopped_command))
			}
		}
	}

	fn save(&self) {
		if let Err(error) = self.record.write(&self.session_id) {
			log_error!("Engine session {} could not be saved: {:#}", self.session_id, error);
		}
	}

	/// Run the turn that answers the person's message, up to its `cost`.
	async fn answer(
		&mut self,
		prompt: Prompt,
		turn: &Turn,
		server: &ServerState,
		mut stop: watch::Receiver<bool>,
	) -> Result<()> {
		if *stop.borrow() {
			return self.end_turn(turn, Outcome::Stopped, Tokens::default()).await;
		}
		let mut alive = tokio::time::interval_at(Instant::now() + SIGN_OF_LIFE_INTERVAL, SIGN_OF_LIFE_INTERVAL);
		if self.live.is_none() {
			let session_id = self.session_id.clone();
			let (model, effort) = (self.record.model.clone(), self.record.effort.clone());
			let started = {
				let start = self.start(server, model, effort);
				tokio::pin!(start);
				loop {
					tokio::select! {
						started = &mut start => break Some(started),
						() = cancelled(&mut stop) => break None,
						// A service the role needs may wait for the person to sign in.
						_ = alive.tick() => turn.stream.emit(&sign_of_life(&session_id))?,
					}
				}
			};
			match started {
				Some(Ok(())) => {}
				Some(Err(error)) => {
					let failure = self.could_not_start(&error);
					return self.end_turn(turn, Outcome::Failed(failure), Tokens::default()).await;
				}
				None => return self.end_turn(turn, Outcome::Stopped, Tokens::default()).await,
			}
		}
		let live = self.live.as_mut().expect("the program was started");
		live.program.send(Request::Prompt(prompt));
		let (outcome, tokens) = self.follow(turn, None, stop, alive).await?;
		self.end_turn(turn, outcome, tokens).await
	}

	/// Pass on what the engine does until its turn ends. The program is gone afterwards
	/// when it ended by itself or did not stop in time.
	async fn follow(
		&mut self,
		turn: &Turn,
		mut first: Option<Event>,
		mut stop: watch::Receiver<bool>,
		mut alive: tokio::time::Interval,
	) -> Result<(Outcome, Tokens)> {
		let mut stop_by: Option<Instant> = None;
		loop {
			let live = self.live.as_mut().expect("a turn runs in a program");
			let due = live.translator.due();
			let event = tokio::select! {
				event = next_event(&mut live.program, &mut first) => event,
				() = tokio::time::sleep_until(due.unwrap_or_else(Instant::now)), if due.is_some() => {
					emit_all(&turn.stream, live.translator.flush_due())?;
					continue;
				}
				() = cancelled(&mut stop), if stop_by.is_none() => {
					live.questions.abort_all();
					live.program.send(Request::Stop);
					stop_by = Some(Instant::now() + STOP_TIMEOUT);
					continue;
				}
				() = tokio::time::sleep_until(stop_by.unwrap_or_else(Instant::now)), if stop_by.is_some() => {
					log_info!("{} did not stop in time and is ended", self.engine.name);
					live.stuck = true;
					emit_all(&turn.stream, live.translator.finish())?;
					return Ok((Outcome::Stopped, Tokens::default()));
				}
				_ = alive.tick() => {
					turn.stream.emit(&sign_of_life(&self.session_id))?;
					continue;
				}
			};
			match event {
				Some(Event::Text { message, delta }) => {
					let frames = live.translator.text(message, &delta);
					emit_all(&turn.stream, frames)?;
				}
				Some(Event::Thought(delta)) => live.translator.thought(&delta),
				Some(Event::Step(step)) => {
					let frames = live.translator.step(step);
					emit_all(&turn.stream, frames)?;
				}
				Some(Event::Question(question)) => {
					emit_all(&turn.stream, live.translator.flush())?;
					live.ask(self.engine.name, &self.session_id, question);
				}
				Some(Event::TurnEnded {
					prompted,
					outcome,
					tokens,
				}) => {
					if prompted != turn.prompted {
						// A turn of its own ran into ours, or ours ended before it.
						self.record.tokens += tokens;
						continue;
					}
					emit_all(&turn.stream, live.translator.finish())?;
					let outcome = if stop_by.is_some() { Outcome::Stopped } else { outcome };
					return Ok((outcome, tokens));
				}
				Some(Event::Closed(failure)) => {
					emit_all(&turn.stream, live.translator.finish())?;
					self.end_program().await;
					let outcome = match failure.filter(|_| stop_by.is_none()) {
						Some(failure) => Outcome::Failed(failure),
						None => Outcome::Stopped,
					};
					return Ok((outcome, Tokens::default()));
				}
				None => anyhow::bail!("{} ended without saying so", self.engine.name),
				Some(event) => self.note(event),
			}
		}
	}

	/// Keep what an event says about the conversation rather than the turn.
	fn note(&mut self, event: Event) {
		match event {
			Event::Conversation(id) => {
				if self.record.conversation_id.as_ref() != Some(&id) {
					self.record.conversation_id = Some(id);
					self.save();
				}
			}
			Event::Model(model) => self.model = Some(model),
			Event::Background(background) => {
				if let Some(live) = &mut self.live {
					live.background = background;
				}
			}
			_ => log_debug!("{} said something that belongs to no turn", self.engine.name),
		}
	}

	/// Close the turn: an error first when it failed, then exactly one `cost`.
	async fn end_turn(&mut self, turn: &Turn, outcome: Outcome, tokens: Tokens) -> Result<()> {
		self.record.tokens += tokens;
		self.idle_since = Instant::now();
		self.save();
		let mut signed_out = false;
		if let Outcome::Failed(failure) = &outcome {
			log_info!(
				"{} failed a turn ({}): {}",
				self.engine.name,
				failure.kind.code(),
				failure.words
			);
			signed_out = failure.kind == FailureKind::SignIn;
			turn.stream.emit(&ServerMessage::coded_error(
				failure.words.clone(),
				turn.request_id.clone(),
				failure.kind.code(),
			))?;
		}
		// A new sign-in is read at the start, so the next message needs a new program. Taken
		// out first: the cost must not promise a turn of a program that ends.
		let to_end = self.live.take_if(|live| signed_out || live.stuck);
		turn.stream.emit(&ServerMessage::Cost(
			self.cost(turn.request_id.clone(), outcome == Outcome::Stopped),
		))?;
		// Only now, because a status that carries data also closes a turn.
		self.tell_model(turn)?;
		if let Some(live) = to_end {
			live.program.close().await;
		}
		Ok(())
	}

	fn cost(&self, request_id: Option<String>, stopped: bool) -> CostPayload {
		let tokens = self.record.tokens;
		CostPayload {
			session_tokens: tokens.input + tokens.output + tokens.cache_read + tokens.cache_write + tokens.reasoning,
			// The person pays the engine's maker, not us.
			session_cost: 0.0,
			input_tokens: tokens.input,
			output_tokens: tokens.output,
			cache_read_tokens: tokens.cache_read,
			cache_write_tokens: tokens.cache_write,
			reasoning_tokens: tokens.reasoning,
			aux_input_tokens: 0,
			aux_output_tokens: 0,
			aux_cost: 0.0,
			unpriced: false,
			supervisor_accounting: Default::default(),
			session_id: self.session_id.clone(),
			pending_work: self.live.as_ref().is_some_and(|live| live.background.will_start_turn),
			cancelled: stopped,
			end_reason: None,
			request_id,
		}
	}

	/// The engine may answer with another model than the person chose, or with one they
	/// never chose. They see which one it is.
	fn tell_model(&mut self, turn: &Turn) -> Result<()> {
		let Some(model) = self.model.clone().filter(|_| self.model != self.told_model) else {
			return Ok(());
		};
		let output = CommandOutput::Model {
			old_model: self.told_model.replace(model.clone()),
			new_model: model.clone(),
			changed: true,
			saved: None,
			save_error: None,
		};
		turn.stream.emit(&ServerMessage::command_status(
			format!("{} uses the model {model}", self.engine.name),
			Some(self.session_id.clone()),
			output.to_json(),
		))
	}

	/// Read what the engine did while nobody listened, and run the turns it started.
	async fn catch_up(
		&mut self,
		server: &ServerState,
		stream: &Arc<SessionStream>,
		cancellation: &SessionCancellation,
	) -> Result<()> {
		while let Some(event) = self.live.as_mut().and_then(|live| live.program.try_next()) {
			match event {
				Event::TurnStarted { reason } => {
					self.own_turn(server, stream, cancellation, reason, None).await?;
				}
				Event::Text { .. } | Event::Thought(_) | Event::Step(_) | Event::Question(_) => {
					self.own_turn(server, stream, cancellation, String::new(), Some(event))
						.await?;
				}
				// Clients were told to wait for the turn that would follow.
				Event::Closed(_) if self.live.as_ref().is_some_and(|live| live.background.will_start_turn) => {
					let reason = format!("{} ended before its background work did.", self.engine.name);
					self.own_turn(server, stream, cancellation, reason, Some(event)).await?;
				}
				Event::Closed(failure) => {
					if let Some(failure) = failure {
						log_info!("{} ended between turns: {}", self.engine.name, failure.words);
					}
					self.end_program().await;
				}
				// The rest of a turn that was given up.
				Event::TurnEnded { tokens, .. } => self.record.tokens += tokens,
				event => self.note(event),
			}
		}
		Ok(())
	}

	/// A turn the engine started itself. An `injected` frame opens it for the clients,
	/// and its `cost` names no request.
	async fn own_turn(
		&mut self,
		server: &ServerState,
		stream: &Arc<SessionStream>,
		cancellation: &SessionCancellation,
		reason: String,
		first: Option<Event>,
	) -> Result<()> {
		let _turn = TurnGuard::register(server, &self.session_id, cancellation);
		let turn = Turn {
			stream: Arc::clone(stream),
			request_id: None,
			prompted: false,
		};
		turn.stream.emit(&ServerMessage::Injected(InjectedPayload {
			source_kind: "background_job".to_string(),
			source_label: "background work".to_string(),
			content: match reason.as_str() {
				"" => format!("{} goes on by itself.", self.engine.name),
				_ => reason,
			},
			session_id: self.session_id.clone(),
		}))?;
		let alive = tokio::time::interval_at(Instant::now() + SIGN_OF_LIFE_INTERVAL, SIGN_OF_LIFE_INTERVAL);
		let (outcome, tokens) = self
			.follow(&turn, first, cancellation.operation_receiver(), alive)
			.await?;
		self.end_turn(&turn, outcome, tokens).await
	}
}

fn stopped_command() -> Failure {
	Failure::failed("The command was stopped".to_string())
}

fn sign_of_life(session_id: &str) -> ServerMessage {
	ServerMessage::status("Still working".to_string(), Some(session_id.to_string()))
}

fn emit_all(stream: &SessionStream, frames: Vec<ServerMessage>) -> Result<()> {
	frames.iter().try_for_each(|frame| stream.emit(frame))
}

async fn next_event(program: &mut Running, first: &mut Option<Event>) -> Option<Event> {
	match first.take() {
		Some(event) => Some(event),
		None => program.next().await,
	}
}

/// Follow what the engine does between the person's messages, for as long as its
/// program runs. Works with no client connected.
async fn watch_program(server: ServerState, session_id: String, watcher: Watcher) {
	loop {
		tokio::select! {
			() = watcher.arrived.notified() => {}
			() = watcher.ended.cancelled() => return,
		}
		let lock = get_or_create_session_lock(&session_id, &server.session_locks).await;
		// Whoever holds it reads the events, and wakes this task when done.
		let Some(_guard) = BackgroundTurnGuard::try_lock(&server, &session_id, &lock) else {
			continue;
		};
		let Some(mut session) = server.engine_sessions.take(&session_id).await else {
			return;
		};
		let stream = server.streams.open(&session_id);
		let cancellation = SessionCancellation::new();
		let caught_up = crate::session::context::with_session_id(
			session_id.clone(),
			session.catch_up(&server, &stream, &cancellation),
		)
		.await;
		if let Err(error) = caught_up {
			log_error!("Engine session {}: {:#}", session_id, error);
		}
		server.engine_sessions.put_back(&session_id, session).await;
	}
}

#[cfg(test)]
#[path = "engine_session_tests.rs"]
mod tests;
