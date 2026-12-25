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

//! An engine's events as the frames clients know from octomind's own turns.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use serde_json::Value;
use tokio::time::Instant;

use super::tools::SERVER_NAME;
use super::{Step, StepStatus};
use crate::protocol::{AssistantPayload, ServerMessage, ThinkingPayload, ToolResultPayload, ToolUsePayload};

/// Text is joined, because every frame takes a place in the buffer a reload is served
/// from, and programs report single words.
const TEXT_INTERVAL: Duration = Duration::from_millis(500);
const THOUGHT_INTERVAL: Duration = Duration::from_secs(1);

/// Text that is not held back any longer, however short the wait.
const TEXT_MAX_BYTES: usize = 16 * 1024;

/// A thought is shown while it lasts and never stored, so its end is enough.
const THOUGHT_MAX_BYTES: usize = 2 * 1024;

/// Longest single text in a step. A few whole files would otherwise fill the buffer a
/// reload is served from.
const STEP_MAX_BYTES: usize = 64 * 1024;

/// What stays at each end of a text that is longer than that.
const STEP_END_BYTES: usize = 31 * 1024;

pub(crate) struct Translator {
	session_id: String,
	/// What the steps of the engine's own tools carry as their server.
	engine: &'static str,
	/// The MCP server each of the session's tools comes from.
	server_by_tool: HashMap<String, String>,
	text: Joined,
	/// The message the last text belonged to; `None` once something else was sent.
	message: Option<String>,
	thought: Joined,
	/// Steps shown as running, oldest first.
	open: Vec<Step>,
	/// Ids of the steps that have their result.
	closed: HashSet<String>,
}

/// Text that waits until its next frame may go out.
#[derive(Default)]
struct Joined {
	content: String,
	/// Since when it has something the last frame did not show.
	waiting: Option<Instant>,
	sent: Option<Instant>,
}

impl Joined {
	fn due(&self, interval: Duration) -> Option<Instant> {
		let waiting = self.waiting?;
		Some(self.sent.map_or(waiting, |sent| waiting.max(sent + interval)))
	}

	fn push(&mut self, more: &str) {
		self.content.push_str(more);
		self.waiting.get_or_insert_with(Instant::now);
	}

	fn mark_sent(&mut self) {
		self.waiting = None;
		self.sent = Some(Instant::now());
	}
}

impl Translator {
	pub fn new(session_id: String, engine: &'static str, server_by_tool: HashMap<String, String>) -> Self {
		Self {
			session_id,
			engine,
			server_by_tool,
			text: Joined::default(),
			message: None,
			thought: Joined::default(),
			open: Vec::new(),
			closed: HashSet::new(),
		}
	}

	pub fn text(&mut self, message: String, delta: &str) -> Vec<ServerMessage> {
		let mut frames = self.end_thought();
		// Clients join the texts that follow each other.
		if self.message.as_ref().is_some_and(|last| *last != message) {
			self.text.push("\n\n");
		}
		self.message = Some(message);
		self.text.push(delta);
		if self.text.content.len() >= TEXT_MAX_BYTES {
			frames.extend(self.take_text());
		}
		frames
	}

	pub fn thought(&mut self, delta: &str) {
		self.thought.push(delta);
		let thought = &mut self.thought.content;
		if thought.len() > THOUGHT_MAX_BYTES {
			let start = thought.ceil_char_boundary(thought.len() - THOUGHT_MAX_BYTES);
			thought.drain(..start);
		}
	}

	/// When [`Self::flush_due`] has something to send.
	pub fn due(&self) -> Option<Instant> {
		let text = self.text.due(TEXT_INTERVAL);
		let thought = self.thought.due(THOUGHT_INTERVAL);
		text.into_iter().chain(thought).min()
	}

	pub fn flush_due(&mut self) -> Vec<ServerMessage> {
		let now = Instant::now();
		let mut frames = Vec::new();
		if self.thought.due(THOUGHT_INTERVAL).is_some_and(|due| due <= now) {
			frames.extend(self.show_thought());
		}
		if self.text.due(TEXT_INTERVAL).is_some_and(|due| due <= now) {
			frames.extend(self.take_text());
		}
		frames
	}

	/// Everything that waits, in the order it came.
	pub fn flush(&mut self) -> Vec<ServerMessage> {
		let mut frames = self.end_thought();
		frames.extend(self.take_text());
		frames
	}

	pub fn step(&mut self, mut step: Step) -> Vec<ServerMessage> {
		if step.status == StepStatus::Pending || self.closed.contains(&step.id) {
			return Vec::new();
		}
		let mut frames = self.flush();
		self.message = None;
		match self.open.iter_mut().find(|open| open.id == step.id) {
			Some(open) => *open = step.clone(),
			None => {
				frames.push(ServerMessage::ToolUse(ToolUsePayload {
					tool: step.name.clone(),
					tool_id: step.id.clone(),
					server: self.server_of(&step),
					params: shorten(step.params.clone()),
					session_id: self.session_id.clone(),
				}));
				self.open.push(step.clone());
			}
		}
		if step.status != StepStatus::Running {
			// Its later output reaches the engine only, so for the person it ends here.
			if step.status == StepStatus::OutlivesTurn {
				step.output = with_note(&step.output, "Still running when the turn ended.");
			}
			self.open.retain(|open| open.id != step.id);
			frames.push(self.result(step));
		}
		frames
	}

	/// The turn is over: send what waits and close the steps that got no result.
	pub fn finish(&mut self) -> Vec<ServerMessage> {
		let mut frames = self.flush();
		for mut step in std::mem::take(&mut self.open) {
			step.status = StepStatus::Failed;
			step.output = with_note(&step.output, "Not finished when the turn ended.");
			frames.push(self.result(step));
		}
		self.closed.clear();
		self.message = None;
		frames
	}

	fn result(&mut self, step: Step) -> ServerMessage {
		self.closed.insert(step.id.clone());
		ServerMessage::ToolResult(ToolResultPayload {
			server: self.server_of(&step),
			tool: step.name,
			tool_id: step.id,
			content: shorten_text(step.output),
			success: step.status != StepStatus::Failed,
			session_id: self.session_id.clone(),
		})
	}

	/// Our tools keep the server they come from, not the one they are served through.
	fn server_of(&self, step: &Step) -> String {
		match step.server.as_deref() {
			Some(SERVER_NAME) => self
				.server_by_tool
				.get(&step.name)
				.cloned()
				.unwrap_or_else(|| SERVER_NAME.to_string()),
			Some(server) => server.to_string(),
			None => self.engine.to_string(),
		}
	}

	fn take_text(&mut self) -> Option<ServerMessage> {
		self.text.waiting?;
		self.text.mark_sent();
		Some(ServerMessage::Assistant(AssistantPayload {
			content: std::mem::take(&mut self.text.content),
			session_id: self.session_id.clone(),
			step: None,
		}))
	}

	fn show_thought(&mut self) -> Option<ServerMessage> {
		self.thought.waiting?;
		self.thought.mark_sent();
		Some(ServerMessage::Thinking(ThinkingPayload {
			content: self.thought.content.clone(),
			session_id: self.session_id.clone(),
		}))
	}

	/// The next thought starts anew.
	fn end_thought(&mut self) -> Vec<ServerMessage> {
		let frames = self.show_thought().into_iter().collect();
		self.thought.content.clear();
		frames
	}
}

fn shorten(value: Value) -> Value {
	match value {
		Value::String(text) => Value::String(shorten_text(text)),
		Value::Array(values) => values.into_iter().map(shorten).collect(),
		Value::Object(fields) => fields.into_iter().map(|(name, value)| (name, shorten(value))).collect(),
		value => value,
	}
}

fn shorten_text(text: String) -> String {
	if text.len() <= STEP_MAX_BYTES {
		return text;
	}
	let mut shortened = LongOutput::default();
	shortened.push(&text);
	shortened.to_string()
}

fn with_note(output: &str, note: &str) -> String {
	format!("{output}\n{note}").trim_start().to_string()
}

/// Output that may grow without end. It keeps its beginning and its end, where a command
/// says what it does and how it went, and never shows more than [`STEP_MAX_BYTES`].
#[derive(Default)]
pub(super) struct LongOutput {
	head: String,
	tail: String,
	left_out: usize,
}

impl LongOutput {
	pub fn push(&mut self, mut more: &str) {
		if self.tail.is_empty() {
			let fits = more.floor_char_boundary(STEP_END_BYTES - self.head.len());
			self.head.push_str(&more[..fits]);
			more = &more[fits..];
		}
		self.tail.push_str(more);
		// Not at every push, because each cut moves the whole end.
		if self.tail.len() > STEP_MAX_BYTES {
			let cut = self.end_of_tail();
			self.tail.drain(..cut);
			self.left_out += cut;
		}
	}

	pub fn is_empty(&self) -> bool {
		self.head.is_empty()
	}

	/// Where the part of the tail begins that a cut leaves.
	fn end_of_tail(&self) -> usize {
		self.tail
			.ceil_char_boundary(self.tail.len().saturating_sub(STEP_END_BYTES))
	}
}

impl std::fmt::Display for LongOutput {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		if self.left_out == 0 && self.head.len() + self.tail.len() <= STEP_MAX_BYTES {
			return write!(f, "{}{}", self.head, self.tail);
		}
		let cut = self.end_of_tail();
		let left_out = self.left_out + cut;
		write!(f, "{}\n[{left_out} bytes left out]\n{}", self.head, &self.tail[cut..])
	}
}

#[cfg(test)]
#[path = "translate_tests.rs"]
mod tests;
