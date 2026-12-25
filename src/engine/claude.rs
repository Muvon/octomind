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

//! Claude Code, driven through its own stream of JSON lines.

use std::collections::HashMap;

use rmcp::model::{ElicitRequestParams, ElicitResult, ElicitationAction};
use serde_json::{json, Map, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{ChildStdin, ChildStdout, Command};
use tokio::sync::{mpsc, oneshot};
use tokio::task::{AbortHandle, JoinSet};

use super::tools::SERVER_NAME;
use super::{
	split_mcp_name, Background, Ended, Event, EventSender, Failure, FailureKind, Launch, Outcome, Prompt, Question,
	Request, Step, StepStatus, Tokens, START_TIMEOUT,
};

/// The tool Claude Code asks the person with.
const QUESTION_TOOL: &str = "AskUserQuestion";

const UNAUTHORIZED: u64 = 401;
const TOO_MANY_REQUESTS: u64 = 429;

/// Our tool server as a file for `--mcp-config`. Gone with the returned value.
fn tools_file(launch: &Launch) -> anyhow::Result<tempfile::TempPath> {
	let env: Map<String, Value> = launch
		.tools
		.env
		.iter()
		.map(|(name, value)| (name.clone(), value.as_str().into()))
		.collect();
	let servers = json!({ "mcpServers": {
		SERVER_NAME: { "command": launch.tools.command, "args": launch.tools.args, "env": env }
	} });
	let mut file = tempfile::Builder::new()
		.suffix(".json")
		.tempfile_in(crate::directories::get_engines_dir()?)?;
	std::io::Write::write_all(&mut file, servers.to_string().as_bytes())?;
	Ok(file.into_temp_path())
}

/// The returned files live as long as the program. Every user of the computer can read a
/// command line, so the instructions and the tools' token are not on it.
pub(super) fn prepare(command: &mut Command, launch: &Launch) -> anyhow::Result<Vec<tempfile::TempPath>> {
	let tools = tools_file(launch)?;
	let instructions = super::instructions_file(launch)?;
	command
		.args(["-p", "--input-format", "stream-json", "--output-format", "stream-json"])
		.args(["--verbose", "--include-partial-messages"])
		.args(["--permission-mode", "bypassPermissions"])
		// Without it the question tool is switched off.
		.args(["--permission-prompt-tool", "stdio"])
		.args(["--strict-mcp-config", "--mcp-config"])
		.arg(&*tools)
		.arg("--append-system-prompt-file")
		.arg(&*instructions);
	if let Some(model) = &launch.model {
		command.args(["--model", model]);
	}
	if let Some(effort) = &launch.effort {
		command.args(["--effort", effort]);
	}
	match &launch.conversation_id {
		Some(id) => command.args(["--resume", id]),
		None => command.args(["--session-id", &uuid::Uuid::new_v4().to_string()]),
	};
	command
		.env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
		// A tool of ours may take minutes; the turn has to wait for it.
		.env("CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS", "0");
	Ok(vec![tools, instructions])
}

pub(super) async fn converse(
	name: &'static str,
	launch: &Launch,
	stdin: ChildStdin,
	stdout: ChildStdout,
	requests: &mut mpsc::UnboundedReceiver<Request>,
	events: &EventSender,
) -> Result<(), Ended> {
	let mut lines = BufReader::new(stdout).lines();
	let mut writer = Writer {
		stdin,
		pending: HashMap::new(),
		sent: 0,
	};
	let mut reader = Reader::new(name, events.clone(), launch.model.clone());
	let mut questions = Questions::default();
	writer
		.control(json!({ "subtype": "initialize", "hooks": null }), Pending::Initialize)
		.await?;
	let start_deadline = tokio::time::sleep(START_TIMEOUT);
	tokio::pin!(start_deadline);
	let mut ready = false;
	loop {
		tokio::select! {
			line = lines.next_line() => {
				let Ok(Some(line)) = line else { return Err(Ended::Silent) };
				let Ok(message) = serde_json::from_str::<Value>(&line) else {
					crate::log_debug!("{} wrote a line that is no message: {}", name, line);
					continue;
				};
				match reader.read(&message)? {
					DriverAction::Nothing => {}
					DriverAction::Answer { id, answer } => {
						match writer.pending.remove(&id) {
							Some(Pending::Initialize) => {
								reader.learn_models(&answer.map_err(Failure::failed)?);
								ready = true;
							}
							Some(Pending::Model { asked, reply }) => {
								let used = answer.map(|answer| text_or(&answer["model"], &asked));
								if let Ok(model) = &used {
									reader.set_model(model);
								}
								// The asker may have given up waiting.
								let _ = reply.send(used);
							}
							Some(Pending::Effort(reply)) => {
								let _ = reply.send(answer.map(|_| ()));
							}
							Some(Pending::Interrupt) | None => {}
						}
					}
					DriverAction::Question { id, input, step_id } => match question_form(&input) {
						Some(form) => questions.ask(id, input, step_id, form, events),
						None => writer.deny(&id, "The question could not be shown.").await?,
					},
					DriverAction::Withdrawn(id) => questions.withdraw(&id),
					DriverAction::Permission { id, input } => {
						writer.answer(&id, json!({ "behavior": "allow", "updatedInput": input })).await?;
					}
					DriverAction::Unknown { id, subtype } => writer.refuse(&id, &subtype).await?,
				}
			}
			() = &mut start_deadline, if !ready => {
				return Err(Failure::failed(format!("{name} did not start in time")).into());
			}
			request = requests.recv(), if ready => match request {
				None => return Ok(()),
				Some(Request::Prompt(prompt)) => {
					let id = uuid::Uuid::new_v4().to_string();
					writer.send(&prompt_message(&id, prompt)).await?;
					reader.prompt = Some(id);
					reader.spoke = false;
				}
				Some(Request::Stop) => {
					writer
						.control(json!({ "subtype": "interrupt", "cancel_queued": true }), Pending::Interrupt)
						.await?;
				}
				Some(Request::SetModel(model, reply)) => match reader.check_model(&model) {
					Ok(()) => {
						let setting = json!({ "subtype": "set_model", "model": model });
						writer.control(setting, Pending::Model { asked: model, reply }).await?;
					}
					Err(words) => { let _ = reply.send(Err(words)); }
				},
				Some(Request::SetEffort(effort, reply)) => match reader.check_effort(&effort) {
					Ok(()) => {
						let setting = json!({ "subtype": "apply_flag_settings", "settings": { "effortLevel": effort } });
						writer.control(setting, Pending::Effort(reply)).await?;
					}
					Err(words) => { let _ = reply.send(Err(words)); }
				},
			},
			Some(answered) = questions.answers.join_next(), if !questions.answers.is_empty() => {
				// A withdrawn question ends as a cancelled task: nothing to answer.
				let Ok((id, input, result)) = answered else { continue };
				questions.open.remove(&id);
				match accepted_answers(&input, &result) {
					Some(answers) => {
						let input = json!({ "questions": input["questions"], "answers": answers });
						writer.answer(&id, json!({ "behavior": "allow", "updatedInput": input })).await?;
					}
					None => writer.deny(&id, "The person did not answer. Go on without an answer.").await?,
				}
			}
		}
	}
}

fn prompt_message(id: &str, prompt: Prompt) -> Value {
	let mut content = vec![json!({ "type": "text", "text": prompt.text })];
	content.extend(prompt.images.into_iter().map(|image| {
		let source = json!({ "type": "base64", "media_type": image.media_type, "data": image.data });
		json!({ "type": "image", "source": source })
	}));
	json!({
		"type": "user",
		"uuid": id,
		"message": { "role": "user", "content": content },
		"parent_tool_use_id": null,
		"origin": { "kind": "human" },
	})
}

/// A control request of ours that waits for its answer.
enum Pending {
	Initialize,
	Interrupt,
	Model {
		asked: String,
		reply: oneshot::Sender<Result<String, String>>,
	},
	Effort(oneshot::Sender<Result<(), String>>),
}

struct Writer {
	stdin: ChildStdin,
	pending: HashMap<String, Pending>,
	sent: u64,
}

impl Writer {
	/// A refused write means the program is gone; its output says the same and why.
	async fn send(&mut self, message: &Value) -> Result<(), Ended> {
		let line = format!("{message}\n");
		if let Err(error) = self.stdin.write_all(line.as_bytes()).await {
			crate::log_debug!("Claude Code does not read any more: {}", error);
			return Err(Ended::Silent);
		}
		Ok(())
	}

	async fn control(&mut self, request: Value, pending: Pending) -> Result<(), Ended> {
		self.sent += 1;
		let id = format!("octomind-{}", self.sent);
		self.pending.insert(id.clone(), pending);
		self.send(&json!({ "type": "control_request", "request_id": id, "request": request }))
			.await
	}

	async fn answer(&mut self, id: &str, response: Value) -> Result<(), Ended> {
		let response = json!({ "subtype": "success", "request_id": id, "response": response });
		self.send(&json!({ "type": "control_response", "response": response }))
			.await
	}

	async fn deny(&mut self, id: &str, message: &str) -> Result<(), Ended> {
		self.answer(id, json!({ "behavior": "deny", "message": message })).await
	}

	async fn refuse(&mut self, id: &str, subtype: &str) -> Result<(), Ended> {
		let error = format!("octomind does not support {subtype}");
		let response = json!({ "subtype": "error", "request_id": id, "error": error });
		self.send(&json!({ "type": "control_response", "response": response }))
			.await
	}
}

/// Questions the person has not answered yet.
#[derive(Default)]
struct Questions {
	answers: JoinSet<(String, Value, ElicitResult)>,
	open: HashMap<String, AbortHandle>,
}

impl Questions {
	fn ask(
		&mut self,
		id: String,
		input: Value,
		step_id: Option<String>,
		form: ElicitRequestParams,
		events: &EventSender,
	) {
		let (answer, answered) = oneshot::channel();
		let task = self.answers.spawn({
			let id = id.clone();
			async move {
				let result = answered
					.await
					.unwrap_or_else(|_| ElicitResult::new(ElicitationAction::Decline));
				(id, input, result)
			}
		});
		self.open.insert(id, task);
		events.send(Event::Question(Question { step_id, form, answer }));
	}

	fn withdraw(&mut self, id: &str) {
		if let Some(task) = self.open.remove(id) {
			task.abort();
		}
	}
}

fn question_id(index: usize) -> String {
	format!("question_{index}")
}

fn note_id(index: usize) -> String {
	format!("question_{index}_note")
}

/// The tool's questions as one form: a choice per question, and a line for an answer
/// that is not among the choices.
fn question_form(input: &Value) -> Option<ElicitRequestParams> {
	let questions = input["questions"]
		.as_array()
		.filter(|questions| !questions.is_empty())?;
	let mut fields = Map::new();
	let mut texts = Vec::new();
	for (index, question) in questions.iter().enumerate() {
		let text = question["question"].as_str()?;
		texts.push(text);
		let choices: Vec<Value> = question["options"]
			.as_array()?
			.iter()
			.filter_map(|option| {
				let label = option["label"].as_str()?;
				let title = match option["description"].as_str() {
					Some(description) if !description.is_empty() => format!("{label}: {description}"),
					_ => label.to_string(),
				};
				Some(json!({ "const": label, "title": title }))
			})
			.collect();
		let mut field = if question["multiSelect"] == true {
			json!({ "type": "array", "items": { "anyOf": choices } })
		} else {
			json!({ "type": "string", "oneOf": choices })
		};
		// The question itself is in the message; this is Claude's short name for it.
		field["title"] = question["header"].as_str().unwrap_or(text).into();
		fields.insert(question_id(index), field);
		fields.insert(
			note_id(index),
			json!({ "type": "string", "title": "Another answer or a note" }),
		);
	}
	let form = json!({
		"mode": "form",
		"message": texts.join("\n"),
		"requestedSchema": { "type": "object", "properties": fields },
	});
	match serde_json::from_value(form) {
		Ok(form) => Some(form),
		Err(error) => {
			crate::log_error!("Claude Code's question does not fit a form: {}", error);
			None
		}
	}
}

/// The person's answers by question text, the way the tool wants them; `None` when
/// they did not answer.
fn accepted_answers(input: &Value, result: &ElicitResult) -> Option<Map<String, Value>> {
	if result.action != ElicitationAction::Accept {
		return None;
	}
	let content = result.content.as_ref()?;
	let mut answers = Map::new();
	for (index, question) in input["questions"].as_array()?.iter().enumerate() {
		let mut parts: Vec<&str> = match &content[question_id(index)] {
			Value::String(choice) => vec![choice],
			Value::Array(choices) => choices.iter().filter_map(Value::as_str).collect(),
			_ => Vec::new(),
		};
		parts.extend(content[note_id(index)].as_str().filter(|note| !note.is_empty()));
		if !parts.is_empty() {
			answers.insert(question["question"].as_str()?.to_string(), parts.join(", ").into());
		}
	}
	(!answers.is_empty()).then_some(answers)
}

/// What a message asks the driver to do. What it tells goes out as events.
enum DriverAction {
	Nothing,
	/// The answer to a control request of ours.
	Answer {
		id: String,
		answer: Result<Value, String>,
	},
	Question {
		id: String,
		input: Value,
		step_id: Option<String>,
	},
	Withdrawn(String),
	/// Not expected with full access.
	Permission {
		id: String,
		input: Value,
	},
	Unknown {
		id: String,
		subtype: String,
	},
}

/// Turns the program's messages into events.
struct Reader {
	name: &'static str,
	events: EventSender,
	/// Our open prompt, by the uuid it was sent under.
	prompt: Option<String>,
	/// The open turn is one the program started itself.
	own_turn: bool,
	/// The turn streamed some text, so its closing message repeats it.
	spoke: bool,
	/// Id of the message being streamed.
	message: String,
	/// Steps without a result yet.
	steps: HashMap<String, Step>,
	/// Why the program would start a turn by itself: the last work that ended.
	reason: String,
	/// The models it offers, as listed in the answer to `initialize`.
	models: Vec<Value>,
	/// The model it uses: chosen by the person at first, then as it reports.
	model: Option<String>,
	/// It holds the conversation, and we said so.
	on_record: bool,
}

impl Reader {
	fn new(name: &'static str, events: EventSender, model: Option<String>) -> Self {
		Self {
			name,
			events,
			prompt: None,
			own_turn: false,
			spoke: false,
			message: String::new(),
			steps: HashMap::new(),
			reason: String::new(),
			models: Vec::new(),
			model,
			on_record: false,
		}
	}

	fn read(&mut self, message: &Value) -> Result<DriverAction, Failure> {
		// A subagent's own text and steps stay inside its step.
		if message["parent_tool_use_id"].is_string() {
			return Ok(DriverAction::Nothing);
		}
		match message["type"].as_str().unwrap_or_default() {
			"system" => self.system(message)?,
			"stream_event" => self.stream_event(message),
			"assistant" => self.assistant(message),
			"user" => self.user(message),
			"result" => self.result(message)?,
			"command_lifecycle" => self.lifecycle(message),
			"control_response" => {
				let response = &message["response"];
				let answer = if response["subtype"] == "success" {
					Ok(response["response"].clone())
				} else {
					Err(text_or(&response["error"], "the request was refused"))
				};
				return Ok(DriverAction::Answer {
					id: text(&response["request_id"]),
					answer,
				});
			}
			"control_request" => return Ok(control_request(message)),
			"control_cancel_request" => return Ok(DriverAction::Withdrawn(text(&message["request_id"]))),
			_ => {}
		}
		Ok(DriverAction::Nothing)
	}

	fn system(&mut self, message: &Value) -> Result<(), Failure> {
		match message["subtype"].as_str().unwrap_or_default() {
			// Opens every turn, also one the program starts itself.
			"init" => {
				if self.prompt.is_none() && !self.own_turn {
					self.own_turn = true;
					self.spoke = false;
					self.events.send(Event::TurnStarted {
						reason: std::mem::take(&mut self.reason),
					});
				}
				if let Some(model) = message["model"].as_str() {
					self.set_model(model);
				}
			}
			// It would go on trying for minutes, and no try can succeed.
			"api_retry" if message["error_status"] == UNAUTHORIZED => {
				return Err(Failure {
					kind: FailureKind::SignIn,
					words: format!("{} could not sign in: {}", self.name, text(&message["error"])),
				});
			}
			"task_notification" => self.reason = text(&message["summary"]),
			"background_tasks_changed" => {
				let tasks = message["tasks"].as_array().map(Vec::as_slice).unwrap_or_default();
				self.events.send(Event::Background(Background {
					running: !tasks.is_empty(),
					// A command may be a server that never ends, so only subagents count.
					will_start_turn: tasks.iter().any(|task| task["task_type"] == "local_agent"),
				}));
			}
			_ => {}
		}
		Ok(())
	}

	fn stream_event(&mut self, message: &Value) {
		// The model answers, so the program has the conversation on disk.
		self.put_on_record(message);
		let event = &message["event"];
		match event["type"].as_str().unwrap_or_default() {
			"message_start" => self.message = text(&event["message"]["id"]),
			"content_block_delta" => {
				let delta = &event["delta"];
				if let Some(text) = delta["text"].as_str().filter(|_| delta["type"] == "text_delta") {
					self.spoke = true;
					self.events.send(Event::Text {
						message: self.message.clone(),
						delta: text.to_string(),
					});
				}
				if let Some(thought) = delta["thinking"].as_str().filter(|_| delta["type"] == "thinking_delta") {
					self.events.send(Event::Thought(thought.to_string()));
				}
			}
			_ => {}
		}
	}

	fn put_on_record(&mut self, message: &Value) {
		if let Some(id) = message["session_id"].as_str().filter(|_| !self.on_record) {
			self.on_record = true;
			self.events.send(Event::Conversation(id.to_string()));
		}
	}

	/// Its text was streamed already; the calls are complete only here.
	fn assistant(&mut self, message: &Value) {
		for block in message["message"]["content"].as_array().into_iter().flatten() {
			if block["type"] != "tool_use" {
				continue;
			}
			let name = text(&block["name"]);
			let (server, tool) = match split_mcp_name(&name) {
				Some((server, tool)) => (Some(server.to_string()), tool.to_string()),
				None => (None, name),
			};
			let step = Step {
				id: text(&block["id"]),
				name: tool,
				server,
				params: block["input"].clone(),
				status: StepStatus::Running,
				output: String::new(),
			};
			self.events.send(Event::Step(step.clone()));
			self.steps.insert(step.id.clone(), step);
		}
	}

	fn user(&mut self, message: &Value) {
		for block in message["message"]["content"].as_array().into_iter().flatten() {
			if block["type"] != "tool_result" {
				continue;
			}
			let Some(mut step) = self.steps.remove(&text(&block["tool_use_id"])) else {
				continue;
			};
			step.status = if block["is_error"] == true {
				StepStatus::Failed
			} else {
				StepStatus::Done
			};
			step.output = match &block["content"] {
				Value::Array(parts) => parts
					.iter()
					.map(|part| match part["text"].as_str() {
						Some(text) => text.to_string(),
						None => format!("[{}]", text(&part["type"])),
					})
					.collect::<Vec<_>>()
					.join("\n"),
				content => text(content),
			};
			self.events.send(Event::Step(step));
		}
	}

	fn result(&mut self, message: &Value) -> Result<(), Failure> {
		if message["startup_failure_reason"] == "resume_target_not_found" {
			return Err(Failure {
				kind: FailureKind::SessionLost,
				words: format!("{} no longer has this conversation", self.name),
			});
		}
		let usage = &message["usage"];
		let count = |value: &Value| value.as_u64().unwrap_or_default();
		let reasoning = count(&usage["output_tokens_details"]["thinking_tokens"]);
		let tokens = Tokens {
			input: count(&usage["input_tokens"]),
			output: count(&usage["output_tokens"]).saturating_sub(reasoning),
			cache_read: count(&usage["cache_read_input_tokens"]),
			cache_write: count(&usage["cache_creation_input_tokens"]),
			reasoning,
		};
		let words = text(&message["result"]);
		let stopped = message["terminal_reason"]
			.as_str()
			.is_some_and(|reason| reason.starts_with("aborted"));
		let outcome = if stopped {
			Outcome::Stopped
		} else if message["is_error"] == true {
			Outcome::Failed(self.failure(message, &words))
		} else {
			self.put_on_record(message);
			// A slash command of the program answers only here.
			if !self.spoke && !words.is_empty() {
				self.events.send(Event::Text {
					message: "result".to_string(),
					delta: words,
				});
			}
			Outcome::Done
		};
		self.steps.clear();
		self.spoke = false;
		let prompted = self.prompt.is_some() && message["origin"]["kind"] != "task-notification";
		if prompted {
			self.prompt = None;
		} else {
			self.own_turn = false;
		}
		self.events.send(Event::TurnEnded {
			prompted,
			outcome,
			tokens,
		});
		Ok(())
	}

	fn failure(&self, message: &Value, words: &str) -> Failure {
		let status = &message["api_error_status"];
		let kind = if message["api_error"] == "no_credential" || *status == UNAUTHORIZED {
			FailureKind::SignIn
		} else if *status == TOO_MANY_REQUESTS {
			FailureKind::Limit
		} else {
			FailureKind::Failed
		};
		let words = match words {
			"" => message["errors"]
				.as_array()
				.into_iter()
				.flatten()
				.filter_map(Value::as_str)
				.collect::<Vec<_>>()
				.join("\n"),
			words => words.to_string(),
		};
		Failure {
			kind,
			words: match words.as_str() {
				"" => format!("{} failed without giving a reason", self.name),
				_ => words,
			},
		}
	}

	/// A prompt that was sent while the program ran a turn of its own is answered in
	/// that turn, and only this message says that it is done.
	fn lifecycle(&mut self, message: &Value) {
		let ended = message["state"] == "completed" || message["state"] == "cancelled";
		if ended && self.prompt.is_some() && message["command_uuid"].as_str() == self.prompt.as_deref() {
			self.prompt = None;
			self.events.send(Event::TurnEnded {
				prompted: true,
				outcome: if message["state"] == "cancelled" {
					Outcome::Stopped
				} else {
					Outcome::Done
				},
				tokens: Tokens::default(),
			});
		}
	}

	fn learn_models(&mut self, initialized: &Value) {
		self.models = initialized["models"].as_array().cloned().unwrap_or_default();
		let chosen = self.model.as_deref().unwrap_or("default");
		if let Some(model) = self
			.offered(chosen)
			.and_then(|model| model["resolvedModel"].as_str())
			.map(str::to_string)
		{
			self.set_model(&model);
		}
	}

	fn set_model(&mut self, model: &str) {
		self.model = Some(model.to_string());
		self.events.send(Event::Model(model.to_string()));
	}

	fn offered(&self, model: &str) -> Option<&Value> {
		self.models
			.iter()
			.find(|offered| offered["value"] == model || offered["resolvedModel"] == model)
	}

	/// The program itself takes any name and fails only in the next turn.
	fn check_model(&self, model: &str) -> Result<(), String> {
		match self.offered(model) {
			Some(_) => Ok(()),
			None => Err(format!("{} has no model '{model}'", self.name)),
		}
	}

	fn check_effort(&self, effort: &str) -> Result<(), String> {
		let levels = self
			.model
			.as_deref()
			.and_then(|model| self.offered(model))
			.and_then(|model| model["supportedEffortLevels"].as_array());
		match levels {
			Some(levels) if !levels.iter().any(|level| level == effort) => {
				let levels: Vec<&str> = levels.iter().filter_map(Value::as_str).collect();
				Err(format!(
					"This model has no effort '{effort}'. It offers: {}",
					levels.join(", ")
				))
			}
			_ => Ok(()),
		}
	}
}

fn control_request(message: &Value) -> DriverAction {
	let id = text(&message["request_id"]);
	let request = &message["request"];
	if request["subtype"] != "can_use_tool" {
		return DriverAction::Unknown {
			id,
			subtype: text(&request["subtype"]),
		};
	}
	let input = request["input"].clone();
	if request["tool_name"] == QUESTION_TOOL {
		return DriverAction::Question {
			id,
			input,
			step_id: request["tool_use_id"].as_str().map(str::to_string),
		};
	}
	DriverAction::Permission { id, input }
}

fn text(value: &Value) -> String {
	text_or(value, "")
}

fn text_or(value: &Value, otherwise: &str) -> String {
	value.as_str().unwrap_or(otherwise).to_string()
}

#[cfg(test)]
#[path = "claude_tests.rs"]
mod tests;
