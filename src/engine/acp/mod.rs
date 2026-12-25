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

//! The programs that speak the Agent Client Protocol, with octomind as the client.
//!
//! The `agent-client-protocol` crate carries the messages, matches answers to
//! requests and keeps their order. This file is what all programs share; each one's
//! peculiarities are its [`Dialect`], in a file of its own.

pub(super) mod antigravity;
pub(super) mod codex;
pub(super) mod opencode;
#[cfg(unix)]
pub(super) mod pi;

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agent_client_protocol::schema::ProtocolVersion;
use agent_client_protocol::v1::schema::{
	AuthenticateRequest, CancelNotification, ClientCapabilities, ContentBlock, CreateElicitationRequest,
	CreateElicitationResponse, ElicitationAcceptAction, ElicitationAction, ElicitationCapabilities,
	ElicitationContentValue, ElicitationFormCapabilities, ElicitationUrlCapabilities, EnvVariable, Implementation,
	InitializeRequest, LoadSessionRequest, LogoutRequest, McpServer, McpServerStdio, Meta, NewSessionRequest,
	RequestPermissionOutcome, RequestPermissionRequest, RequestPermissionResponse, ResumeSessionRequest,
	SelectedPermissionOutcome, SessionConfigKind, SessionConfigOption, SessionConfigSelectOptions, SessionId,
	SessionNotification, SessionUpdate, SetSessionConfigOptionRequest, SetSessionModeRequest, SystemPrompt,
	TextContent, ToolCall, ToolCallContent, ToolCallStatus, ToolCallUpdate,
};
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::{Agent, ByteStreams, Client, Error, UntypedMessage};
use rmcp::model::{ElicitRequestParams, ElicitResult, ElicitationAction as Decision};
use serde_json::{json, Value};
use tokio::process::{ChildStdin, ChildStdout, Command};
use tokio::sync::{mpsc, oneshot};
use tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

use super::tools::SERVER_NAME;
use super::translate::LongOutput;
use super::{
	Background, Ended, Event, EventSender, Failure, FailureKind, Launch, Outcome, Prompt, Question, Request, Step,
	StepStatus, Tokens, START_TIMEOUT,
};

const AUTH_REQUIRED: i32 = -32000;

/// The setting every program offers its models under.
const MODEL_OPTION: &str = "model";

/// The prefix the programs put in front of the words of a failed request.
const INTERNAL_ERROR_PREFIX: &str = "Internal error: ";

/// What one program does in its own way.
pub(super) trait Dialect: Sync {
	/// Environment and files the program starts with. The returned file lives as long
	/// as the program.
	fn prepare(&self, command: &mut Command, launch: &Launch) -> anyhow::Result<Option<tempfile::TempPath>>;

	/// Takes our instructions with the request that opens the conversation; the others
	/// get them through [`Self::prepare`].
	fn takes_system_prompt(&self) -> bool {
		false
	}

	/// What the request that opens or continues a conversation carries for this program
	/// alone, in `_meta`.
	fn session_meta(&self, _launch: &Launch) -> Option<Meta> {
		None
	}

	/// What has to be done about the sign-in before a conversation opens.
	fn sign_in(&self) -> SignIn {
		SignIn::Stored
	}

	/// What the program says about itself in front of its first answer. The answer to the
	/// request that opens the conversation holds it in `_meta`. It is no part of the
	/// conversation and is not shown.
	fn startup_text(&self, _meta: &Meta) -> Option<String> {
		None
	}

	/// Goes on with a conversation without sending all of it again.
	fn can_resume(&self) -> bool {
		true
	}

	/// The mode that lets it work without asking, unless it starts in that mode.
	fn full_access_mode(&self) -> Option<&'static str> {
		None
	}

	/// The setting it offers its reasoning effort under.
	fn effort_option(&self) -> &'static str;

	/// Name, MCP server and arguments of a step.
	fn describe(&self, call: &Call) -> (String, Option<String>, Value);

	/// The `_meta` entry that carries the new part of a command's output, if any does.
	fn output_meta(&self) -> Option<&'static str> {
		None
	}

	/// The result of a step whose content holds no text.
	fn raw_output(&self, _call: &Call) -> Option<String> {
		None
	}

	fn exit_code(&self, _call: &Call) -> Option<i64> {
		None
	}

	/// The step was stopped, though the program counts it as completed.
	fn was_stopped(&self, _call: &Call) -> bool {
		false
	}

	/// The kind of a failure that ACP itself has no code for. `continuing`: the request
	/// was to go on with an older conversation.
	fn failure_kind(&self, error: &Error, continuing: bool) -> Option<FailureKind>;

	/// The failure a part of the answer tells of, for a program that ends such a turn
	/// without an error.
	fn failure_in_text(&self, _text: &str) -> Option<Failure> {
		None
	}

	/// Its count of output tokens includes the thought.
	fn output_includes_thought(&self) -> bool {
		false
	}

	/// Whether the update says that a turn runs or that none does.
	fn turn_running(&self, _meta: &Meta) -> Option<bool> {
		None
	}

	/// How long a program is silent when a turn of its own is over, if no message says
	/// when such a turn begins and ends.
	fn own_turn_silence(&self) -> Option<Duration> {
		None
	}

	/// The program ends its turn without waiting for this step.
	fn outlives_turn(&self, _call: &Call) -> bool {
		false
	}

	/// A message without an id is the adapter's own remark, not the model's answer.
	fn unnamed_text_is_remark(&self) -> bool {
		false
	}
}

pub(super) enum SignIn {
	/// Nothing: the program looks for the person's sign-in itself.
	Stored,
	/// Sign in by this method, with a key from the environment.
	WithKey(&'static str),
	/// The key we signed in with earlier is gone from the environment, but the program
	/// has stored it. Sign out, unless the person has signed in another way since: the
	/// answer to `status` has the `type` of the sign-in. Then `mark`, the file that
	/// remembers our key, goes.
	WithoutKey {
		status: &'static str,
		key_type: &'static str,
		mark: PathBuf,
	},
}

/// A tool call as far as the program has told it. Clients see it as a [`Step`].
pub(super) struct Call {
	/// The title it was opened with; some programs put the tool's name there, and the
	/// command in later ones.
	pub opened_as: String,
	/// The call as last told.
	pub latest: ToolCall,
	/// Everything that came in `_meta`, the newest value of each entry.
	pub meta: Meta,
	/// Output that came in parts.
	streamed: LongOutput,
	turn: u64,
}

impl Call {
	fn text(&self) -> Option<String> {
		let texts: Vec<&str> = self
			.latest
			.content
			.iter()
			.filter_map(|content| match content {
				ToolCallContent::Content(content) => match &content.content {
					ContentBlock::Text(text) => Some(text.text.as_str()),
					_ => None,
				},
				_ => None,
			})
			.collect();
		(!texts.is_empty()).then(|| texts.join("\n"))
	}
}

pub(super) async fn converse(
	name: &'static str,
	dialect: &'static dyn Dialect,
	launch: &Launch,
	stdin: ChildStdin,
	stdout: ChildStdout,
	requests: &mut mpsc::UnboundedReceiver<Request>,
	events: &EventSender,
) -> Result<(), Ended> {
	let state = Arc::new(Mutex::new(ConversationState::new(dialect, events.clone())));
	let connection = Client
		.v1()
		.name("octomind")
		.on_receive_notification(
			{
				let state = Arc::clone(&state);
				async move |notification: SessionNotification, cx: ConnectionTo<Agent>| {
					let silence = {
						let mut state = state.lock().unwrap();
						state.update(notification.update);
						state.awaited_silence()
					};
					if let Some((silence, heard)) = silence {
						let state = Arc::clone(&state);
						cx.spawn(async move {
							tokio::time::sleep(silence).await;
							state.lock().unwrap().silent_since(heard);
							Ok(())
						})?;
					}
					Ok(())
				}
			},
			agent_client_protocol::on_receive_notification!(),
		)
		.on_receive_request(
			{
				let events = events.clone();
				async move |request: CreateElicitationRequest, responder, cx: ConnectionTo<Agent>| {
					let answered = ask_form(&request, &events);
					let withdrawn = responder.cancellation();
					cx.spawn(async move {
						let result = tokio::select! {
							result = answer_to(answered) => result,
							() = withdrawn.cancelled() => ElicitResult::new(Decision::Cancel),
						};
						responder.respond(elicitation_response(result))
					})
				}
			},
			agent_client_protocol::on_receive_request!(),
		)
		.on_receive_request(
			{
				let events = events.clone();
				async move |request: RequestPermissionRequest, responder, cx: ConnectionTo<Agent>| {
					let answered = ask_permission(&request, &events);
					let withdrawn = responder.cancellation();
					cx.spawn(async move {
						let result = tokio::select! {
							result = answer_to(answered) => result,
							() = withdrawn.cancelled() => ElicitResult::new(Decision::Cancel),
						};
						responder.respond(RequestPermissionResponse::new(permission_outcome(result)))
					})
				}
			},
			agent_client_protocol::on_receive_request!(),
		)
		.connect_with(ByteStreams::new(stdin.compat_write(), stdout.compat()), async |cx| {
			let program = ProgramConnection {
				name,
				dialect,
				cx: &cx,
				state: &state,
			};
			Ok(tokio::select! {
				ended = program.run(launch, requests) => ended,
				() = cx.incoming_closed() => Err(Ended::Silent),
			})
		})
		.await;
	connection.unwrap_or_else(|error| {
		crate::log_error!("The connection to {} failed: {}", name, error);
		Err(Ended::Silent)
	})
}

struct ProgramConnection<'a> {
	name: &'static str,
	dialect: &'static dyn Dialect,
	cx: &'a ConnectionTo<Agent>,
	state: &'a Arc<Mutex<ConversationState>>,
}

impl ProgramConnection<'_> {
	async fn run(&self, launch: &Launch, requests: &mut mpsc::UnboundedReceiver<Request>) -> Result<(), Ended> {
		let session = tokio::time::timeout(START_TIMEOUT, self.open(launch))
			.await
			.map_err(|_| Failure::failed(format!("{} did not start in time", self.name)))??;
		while let Some(request) = requests.recv().await {
			match request {
				Request::Prompt(prompt) => self.prompt(&session, prompt)?,
				Request::Stop => {
					if let Err(error) = self.cx.send_notification(CancelNotification::new(session.clone())) {
						crate::log_debug!("{} could not be told to stop: {}", self.name, error);
					}
				}
				Request::SetModel(model, reply) => {
					let set = self.set_option(&session, MODEL_OPTION, &model).await;
					// The asker may have given up waiting.
					let _ = reply.send(set.map(|()| model).map_err(|failure| failure.words));
				}
				Request::SetEffort(effort, reply) => {
					let set = self.set_option(&session, self.dialect.effort_option(), &effort).await;
					let _ = reply.send(set.map_err(|failure| failure.words));
				}
			}
		}
		Ok(())
	}

	/// Sign in where a key allows it, open or continue the conversation, and set what
	/// has to be set anew on every start: full access, model and effort.
	async fn open(&self, launch: &Launch) -> Result<SessionId, Failure> {
		let elicitation = ElicitationCapabilities::new()
			.form(ElicitationFormCapabilities::new())
			.url(ElicitationUrlCapabilities::new());
		let initialize = InitializeRequest::new(ProtocolVersion::V1)
			.client_capabilities(ClientCapabilities::new().elicitation(elicitation))
			.client_info(Implementation::new("octomind", env!("CARGO_PKG_VERSION")));
		self.request(initialize).await?;
		match self.dialect.sign_in() {
			SignIn::Stored => {}
			SignIn::WithKey(method) => {
				self.request(AuthenticateRequest::new(method)).await?;
			}
			SignIn::WithoutKey { status, key_type, mark } => {
				let status =
					UntypedMessage::new(status, json!({})).map_err(|error| failure(self.dialect, &error, false))?;
				if self.request(status).await?["type"] == key_type {
					self.request(LogoutRequest::new()).await?;
				}
				if let Err(error) = std::fs::remove_file(&mark) {
					crate::log_error!("Cannot delete {}: {}", mark.display(), error);
				}
			}
		}

		let session = match &launch.conversation_id {
			Some(id) => self.continue_conversation(id, launch).await?,
			None => {
				let mut request = NewSessionRequest::new(&launch.cwd)
					.mcp_servers(vec![tool_server(launch)])
					.meta(self.dialect.session_meta(launch));
				if self.dialect.takes_system_prompt() {
					request = request.system_prompt(system_prompt(launch));
				}
				let opened = self.request(request).await?;
				let mut state = self.state.lock().unwrap();
				state.learn_options(opened.config_options.unwrap_or_default());
				state.startup_text = opened.meta.and_then(|meta| self.dialect.startup_text(&meta));
				opened.session_id
			}
		};
		self.state.lock().unwrap().session = Some(session.to_string());

		if let Some(mode) = self.dialect.full_access_mode() {
			self.request(SetSessionModeRequest::new(session.clone(), mode)).await?;
		}
		if let Some(model) = &launch.model {
			self.set_option(&session, MODEL_OPTION, model).await?;
		}
		if let Some(effort) = &launch.effort {
			self.set_option(&session, self.dialect.effort_option(), effort).await?;
		}
		Ok(session)
	}

	async fn continue_conversation(&self, id: &str, launch: &Launch) -> Result<SessionId, Failure> {
		let session = SessionId::new(id);
		let continued = if self.dialect.can_resume() {
			let mut request = ResumeSessionRequest::new(session.clone(), &launch.cwd)
				.mcp_servers(vec![tool_server(launch)])
				.meta(self.dialect.session_meta(launch));
			if self.dialect.takes_system_prompt() {
				request = request.system_prompt(system_prompt(launch));
			}
			let sent = self.cx.send_request(request).block_task().await;
			sent.map(|resumed| resumed.config_options)
		} else {
			// The whole conversation comes again before the answer; the person has it.
			self.state.lock().unwrap().replaying = true;
			let request = LoadSessionRequest::new(session.clone(), &launch.cwd).mcp_servers(vec![tool_server(launch)]);
			let sent = self.cx.send_request(request).block_task().await;
			self.state.lock().unwrap().replaying = false;
			sent.map(|loaded| loaded.config_options)
		};
		let options = continued.map_err(|error| failure(self.dialect, &error, true))?;
		let mut state = self.state.lock().unwrap();
		state.learn_options(options.unwrap_or_default());
		state.on_record = true;
		Ok(session)
	}

	/// Send the prompt and leave: its answer ends the turn, and a stop must get through
	/// before that.
	fn prompt(&self, session: &SessionId, prompt: Prompt) -> Result<(), Failure> {
		let mut content = vec![json!({ "type": "text", "text": prompt.text })];
		content.extend(
			prompt
				.images
				.into_iter()
				.map(|image| json!({ "type": "image", "mimeType": image.media_type, "data": image.data })),
		);
		self.state.lock().unwrap().open_prompt();
		let state = Arc::clone(self.state);
		// Untyped, because the crate's answer leaves out the token counts.
		UntypedMessage::new("session/prompt", json!({ "sessionId": session, "prompt": content }))
			.and_then(|message| {
				self.cx
					.prepare_request(message)
					.on_receiving_result(async move |answer| {
						state.lock().unwrap().answered(answer);
						Ok(())
					})
			})
			.map_err(|error| failure(self.dialect, &error, false))
	}

	async fn set_option(&self, session: &SessionId, option: &str, value: &str) -> Result<(), Failure> {
		self.state
			.lock()
			.unwrap()
			.check_option(option, value)
			.map_err(|words| Failure::failed(format!("{} {words}", self.name)))?;
		let request = SetSessionConfigOptionRequest::new(session.clone(), option.to_string(), value);
		let set = self.request(request).await?;
		self.state.lock().unwrap().learn_options(set.config_options);
		Ok(())
	}

	async fn request<R>(&self, request: R) -> Result<R::Response, Failure>
	where
		R: agent_client_protocol::JsonRpcRequest,
		R::Response: Send + 'static,
	{
		self.cx
			.send_request(request)
			.block_task()
			.await
			.map_err(|error| failure(self.dialect, &error, false))
	}
}

fn tool_server(launch: &Launch) -> McpServer {
	let env = launch
		.tools
		.env
		.iter()
		.map(|(name, value)| EnvVariable::new(name.clone(), value.clone()))
		.collect();
	McpServer::Stdio(
		McpServerStdio::new(SERVER_NAME, &launch.tools.command)
			.args(launch.tools.args.clone())
			.env(env),
	)
}

/// Added to the program's own prompt, which is what this type does by default.
fn system_prompt(launch: &Launch) -> SystemPrompt {
	SystemPrompt::new(vec![ContentBlock::Text(TextContent::new(launch.instructions.clone()))])
}

fn failure(dialect: &dyn Dialect, error: &Error, continuing: bool) -> Failure {
	let kind = if i32::from(error.code) == AUTH_REQUIRED {
		FailureKind::SignIn
	} else {
		dialect.failure_kind(error, continuing).unwrap_or(FailureKind::Failed)
	};
	let message = error
		.message
		.strip_prefix(INTERNAL_ERROR_PREFIX)
		.unwrap_or(&error.message);
	let words = match error.data.as_ref().and_then(Value::as_str) {
		Some(detail) => format!("{message}: {detail}"),
		None => message.to_string(),
	};
	Failure { kind, words }
}

/// What the program has told about the conversation, and what of it was passed on.
struct ConversationState {
	dialect: &'static dyn Dialect,
	events: EventSender,
	session: Option<String>,
	/// The program holds the conversation, and we said so.
	on_record: bool,
	replaying: bool,
	/// Still to come, and not to be shown.
	startup_text: Option<String>,
	prompted: bool,
	/// The open turn is one the program started itself.
	own_turn: bool,
	/// Counts turns, so steps left over from an earlier one are told apart.
	turn: u64,
	/// Counts the updates, which shows whether the program was silent for a while.
	heard: u64,
	/// Counts the steps, which part one unnamed message from the next.
	steps: u64,
	/// Steps that have not ended.
	calls: HashMap<String, Call>,
	/// Remarks of the adapter. They repeat the words of a failure, so they wait until
	/// it is known that there is none.
	remarks: Vec<String>,
	/// Message and text that tell of a failure, held back because a model may write the
	/// same words: they are a failure only when the turn ends with them.
	possible_failure: Option<(String, String)>,
	/// Current value and choices of each setting.
	options: HashMap<String, (String, Vec<String>)>,
}

impl ConversationState {
	fn new(dialect: &'static dyn Dialect, events: EventSender) -> Self {
		Self {
			dialect,
			events,
			session: None,
			on_record: false,
			replaying: false,
			startup_text: None,
			prompted: false,
			own_turn: false,
			turn: 0,
			heard: 0,
			steps: 0,
			calls: HashMap::new(),
			remarks: Vec::new(),
			possible_failure: None,
			options: HashMap::new(),
		}
	}

	fn update(&mut self, update: SessionUpdate) {
		if self.replaying {
			return;
		}
		self.heard += 1;
		match update {
			SessionUpdate::AgentMessageChunk(chunk) => {
				let ContentBlock::Text(text) = chunk.content else {
					return;
				};
				if self.startup_text.as_ref() == Some(&text.text) {
					self.startup_text = None;
					return;
				}
				match chunk.message_id {
					Some(id) => self.text(id.to_string(), text.text),
					None if self.dialect.unnamed_text_is_remark() => self.remarks.push(text.text),
					None => self.text(format!("after-step-{}", self.steps), text.text),
				}
			}
			SessionUpdate::AgentThoughtChunk(chunk) => {
				if let ContentBlock::Text(text) = chunk.content {
					self.model_goes_on();
					if self.turn_is_open() {
						self.events.send(Event::Thought(text.text));
					}
				}
			}
			SessionUpdate::ToolCall(call) => {
				self.model_goes_on();
				self.steps += 1;
				let id = call.tool_call_id.to_string();
				let mut call = Call {
					opened_as: call.title.clone(),
					meta: Meta::new(),
					streamed: LongOutput::default(),
					turn: self.turn,
					latest: call,
				};
				if let Some(meta) = call.latest.meta.take() {
					self.learn_meta(&mut call, meta);
				}
				self.step(id, call);
			}
			SessionUpdate::ToolCallUpdate(ToolCallUpdate {
				tool_call_id,
				fields,
				meta,
				..
			}) => {
				let id = tool_call_id.to_string();
				let Some(mut call) = self.calls.remove(&id) else {
					crate::log_debug!("An update came for a step that is not open: {}", id);
					return;
				};
				call.latest.update(fields);
				if let Some(meta) = meta {
					self.learn_meta(&mut call, meta);
				}
				self.step(id, call);
			}
			SessionUpdate::ConfigOptionUpdate(update) => self.learn_options(update.config_options),
			SessionUpdate::SessionInfoUpdate(update) => {
				match update.meta.and_then(|meta| self.dialect.turn_running(&meta)) {
					Some(true) if !self.turn_is_open() => self.open_own_turn(),
					Some(false) if self.own_turn => self.end(false, Outcome::Done, Tokens::default()),
					_ => {}
				}
			}
			_ => {}
		}
	}

	fn text(&mut self, message: String, delta: String) {
		self.model_goes_on();
		if !self.turn_is_open() {
			// Nothing would end a turn that this opened.
			crate::log_debug!("Text came outside of a turn: {}", delta);
		} else if self.dialect.failure_in_text(&delta).is_some() {
			self.possible_failure = Some((message, delta));
		} else {
			self.events.send(Event::Text { message, delta });
		}
	}

	fn turn_is_open(&self) -> bool {
		self.prompted || self.own_turn
	}

	/// The model says or does something. So what it wrote before was no failure, and
	/// without an open turn this begins one if the program does not announce its own.
	fn model_goes_on(&mut self) {
		self.put_on_record();
		self.release_possible_failure();
		if !self.turn_is_open() && self.dialect.own_turn_silence().is_some() {
			self.open_own_turn();
		}
	}

	fn release_possible_failure(&mut self) {
		if let Some((message, delta)) = self.possible_failure.take() {
			self.events.send(Event::Text { message, delta });
		}
	}

	/// How a turn went that the program ended without an error.
	fn outcome(&mut self) -> Outcome {
		self.possible_failure
			.take()
			.and_then(|(_, text)| self.dialect.failure_in_text(&text))
			.map_or(Outcome::Done, Outcome::Failed)
	}

	fn open_own_turn(&mut self) {
		self.own_turn = true;
		self.turn += 1;
		self.events.send(Event::TurnStarted { reason: String::new() });
	}

	/// The silence that ends the program's own turn, and the update it is counted from.
	fn awaited_silence(&self) -> Option<(Duration, u64)> {
		let silence = self.dialect.own_turn_silence().filter(|_| self.own_turn)?;
		Some((silence, self.heard))
	}

	fn silent_since(&mut self, heard: u64) {
		let works = self
			.calls
			.values()
			.any(|call| call.turn == self.turn && !self.dialect.outlives_turn(call));
		if self.own_turn && !self.prompted && self.heard == heard && !works {
			let outcome = self.outcome();
			self.end(false, outcome, Tokens::default());
		}
	}

	fn learn_meta(&self, call: &mut Call, meta: Meta) {
		if let Some(part) = self
			.dialect
			.output_meta()
			.and_then(|entry| meta.get(entry))
			.and_then(|output| output["data"].as_str())
		{
			call.streamed.push(part);
		}
		call.meta.extend(meta);
	}

	/// Tell the step as it stands now, unless it is a rest of an earlier turn.
	fn step(&mut self, id: String, call: Call) {
		let ended = matches!(call.latest.status, ToolCallStatus::Completed | ToolCallStatus::Failed);
		let of_this_turn = call.turn == self.turn && self.turn_is_open();
		if of_this_turn {
			self.put_on_record();
			self.events.send(Event::Step(self.as_step(&id, &call)));
		}
		if !ended {
			self.calls.insert(id, call);
		} else if !of_this_turn {
			self.tell_background();
		}
	}

	fn as_step(&self, id: &str, call: &Call) -> Step {
		let exit_code = self.dialect.exit_code(call).filter(|code| *code != 0);
		let status = match call.latest.status {
			ToolCallStatus::Pending => StepStatus::Pending,
			ToolCallStatus::Completed if exit_code.is_none() && !self.dialect.was_stopped(call) => StepStatus::Done,
			ToolCallStatus::Completed | ToolCallStatus::Failed => StepStatus::Failed,
			_ => StepStatus::Running,
		};
		let mut output = call
			.text()
			.or_else(|| (!call.streamed.is_empty()).then(|| call.streamed.to_string()))
			.or_else(|| self.dialect.raw_output(call))
			.unwrap_or_default();
		if let Some(code) = exit_code.filter(|_| status == StepStatus::Failed) {
			output = format!("{}\nExit code {code}", output.trim_end());
		}
		let (name, server, params) = self.dialect.describe(call);
		Step {
			id: id.to_string(),
			name,
			server,
			params,
			status,
			output,
		}
	}

	fn put_on_record(&mut self) {
		if let Some(session) = self.session.clone().filter(|_| !self.on_record) {
			self.on_record = true;
			self.events.send(Event::Conversation(session));
		}
	}

	fn open_prompt(&mut self) {
		self.prompted = true;
		self.turn += 1;
	}

	/// The answer to our prompt: the turn is over.
	fn answered(&mut self, answer: Result<Value, Error>) {
		let (outcome, tokens) = match answer {
			Ok(answer) => {
				self.put_on_record();
				let outcome = if answer["stopReason"] == "cancelled" {
					Outcome::Stopped
				} else {
					self.outcome()
				};
				(outcome, self.tokens(&answer["usage"]))
			}
			Err(error) => (Outcome::Failed(failure(self.dialect, &error, false)), Tokens::default()),
		};
		self.end(true, outcome, tokens);
	}

	fn end(&mut self, prompted: bool, outcome: Outcome, tokens: Tokens) {
		self.release_possible_failure();
		let remarks = std::mem::take(&mut self.remarks);
		if !matches!(outcome, Outcome::Failed(_)) {
			for (index, remark) in remarks.into_iter().enumerate() {
				self.events.send(Event::Text {
					message: format!("remark-{index}"),
					delta: remark,
				});
			}
		}
		if prompted {
			self.prompted = false;
		}
		// The answer to a prompt also ends a turn the program had begun before it.
		self.own_turn = false;
		// Programs forget to close the calls of an MCP server's tools. Any other open call is
		// work that goes on.
		self.calls.retain(|_, call| self.dialect.describe(call).1.is_none());
		if outcome == Outcome::Done {
			for (id, call) in self.calls.iter().filter(|(_, call)| call.turn == self.turn) {
				let mut step = self.as_step(id, call);
				step.status = StepStatus::OutlivesTurn;
				self.events.send(Event::Step(step));
			}
		}
		self.tell_background();
		self.events.send(Event::TurnEnded {
			prompted,
			outcome,
			tokens,
		});
	}

	/// Between turns, every call that is still open goes on in the background.
	fn tell_background(&self) {
		self.events.send(Event::Background(Background {
			running: !self.calls.is_empty(),
			will_start_turn: false,
		}));
	}

	fn tokens(&self, usage: &Value) -> Tokens {
		let count = |name: &str| usage[name].as_u64().unwrap_or_default();
		let reasoning = count("thoughtTokens");
		let output = count("outputTokens");
		Tokens {
			input: count("inputTokens"),
			output: if self.dialect.output_includes_thought() {
				output.saturating_sub(reasoning)
			} else {
				output
			},
			cache_read: count("cachedReadTokens"),
			cache_write: count("cachedWriteTokens"),
			reasoning,
		}
	}

	/// Every list is complete: a setting that is missing does not fit the model.
	fn learn_options(&mut self, options: Vec<SessionConfigOption>) {
		let before = self.options.remove(MODEL_OPTION).map(|(model, _)| model);
		self.options.clear();
		for option in options {
			let SessionConfigKind::Select(select) = option.kind else {
				continue;
			};
			let choices = match select.options {
				SessionConfigSelectOptions::Ungrouped(options) => options,
				SessionConfigSelectOptions::Grouped(groups) => {
					groups.into_iter().flat_map(|group| group.options).collect()
				}
				_ => Vec::new(),
			};
			let id = option.id.to_string();
			let current = select.current_value.to_string();
			let choices = choices.into_iter().map(|choice| choice.value.to_string()).collect();
			if id == MODEL_OPTION && before.as_ref() != Some(&current) {
				self.events.send(Event::Model(current.clone()));
			}
			self.options.insert(id, (current, choices));
		}
	}

	/// The programs refuse a wrong value too, but not in words that help.
	fn check_option(&self, option: &str, value: &str) -> Result<(), String> {
		match self.options.get(option) {
			Some((_, choices)) if choices.iter().any(|choice| choice == value) => Ok(()),
			Some(_) if option == MODEL_OPTION => Err(format!("has no model '{value}'")),
			Some((_, choices)) => Err(format!(
				"has no effort '{value}' for this model. It offers: {}",
				choices.join(", ")
			)),
			None if option == MODEL_OPTION => Err("offers no choice of models".to_string()),
			None => Err("offers no choice of effort for this model".to_string()),
		}
	}
}

/// Put a request on the screen; `None` when it does not fit a form.
fn ask(form: Value, step_id: Option<String>, events: &EventSender) -> Option<oneshot::Receiver<ElicitResult>> {
	let form: ElicitRequestParams = match serde_json::from_value(form) {
		Ok(form) => form,
		Err(error) => {
			crate::log_error!("An engine's question does not fit a form: {}", error);
			return None;
		}
	};
	let (answer, answered) = oneshot::channel();
	events.send(Event::Question(Question { step_id, form, answer }));
	Some(answered)
}

/// The protocols model the same forms, so the wire form is the bridge.
fn ask_form(request: &CreateElicitationRequest, events: &EventSender) -> Option<oneshot::Receiver<ElicitResult>> {
	let form = serde_json::to_value(request).expect("an elicitation request serializes");
	let step_id = form["toolCallId"].as_str().map(str::to_string);
	ask(form, step_id, events)
}

/// Full access is set at every start, so programs should not ask. One that does gets
/// the person's answer.
fn ask_permission(request: &RequestPermissionRequest, events: &EventSender) -> Option<oneshot::Receiver<ElicitResult>> {
	let choices: Vec<Value> = request
		.options
		.iter()
		.map(|option| json!({ "const": option.option_id, "title": option.name }))
		.collect();
	let title = request.tool_call.fields.title.as_deref().unwrap_or("Permission");
	let form = json!({
		"mode": "form",
		"message": title,
		"requestedSchema": {
			"type": "object",
			"properties": { PERMISSION_FIELD: { "type": "string", "title": title, "oneOf": choices } },
			"required": [PERMISSION_FIELD],
		},
	});
	ask(form, Some(request.tool_call.tool_call_id.to_string()), events)
}

const PERMISSION_FIELD: &str = "permission";

async fn answer_to(answered: Option<oneshot::Receiver<ElicitResult>>) -> ElicitResult {
	let cancelled = || ElicitResult::new(Decision::Cancel);
	match answered {
		Some(answered) => answered.await.unwrap_or_else(|_| cancelled()),
		None => cancelled(),
	}
}

fn permission_outcome(result: ElicitResult) -> RequestPermissionOutcome {
	match result
		.content
		.as_ref()
		.and_then(|content| content[PERMISSION_FIELD].as_str())
	{
		Some(option) => RequestPermissionOutcome::Selected(SelectedPermissionOutcome::new(option.to_string())),
		None => RequestPermissionOutcome::Cancelled,
	}
}

fn elicitation_response(result: ElicitResult) -> CreateElicitationResponse {
	let action = match result.action {
		Decision::Accept => {
			let content = result
				.content
				.map(serde_json::from_value::<BTreeMap<String, ElicitationContentValue>>);
			match content.transpose() {
				Ok(content) => ElicitationAction::Accept(ElicitationAcceptAction::new().content(content)),
				Err(error) => {
					crate::log_error!("The answer does not fit the engine's form: {}", error);
					ElicitationAction::Cancel
				}
			}
		}
		Decision::Decline => ElicitationAction::Decline,
		_ => ElicitationAction::Cancel,
	};
	CreateElicitationResponse::new(action)
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
