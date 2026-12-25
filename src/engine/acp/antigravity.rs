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

//! Google Antigravity, which speaks ACP itself.

use std::time::Duration;

use agent_client_protocol::v1::schema::Meta;
use agent_client_protocol::Error;
use serde_json::{json, Value};
use tokio::process::Command;

use super::{Call, Dialect, SignIn};
use crate::engine::tools::SERVER_NAME;
use crate::engine::{Failure, FailureKind, Launch};

const SESSION_NOT_FOUND: i32 = -32002;

/// Where a key comes from. Without one, Antigravity uses the account the person signed
/// in with.
const KEY_VARIABLE: &str = "GEMINI_API_KEY";

/// The tool that calls the tools of MCP servers which the model has to look up first.
const MCP_CALLER: &str = "call_mcp_tool";

/// What it adds to the arguments of every MCP tool, and takes out again before the call.
const ADDED_ARGUMENT: &str = "toolSummary";

/// How the text begins that stands in for an error.
const FAILURE_MARK: &str = "⚠ agent executor error:";

pub(in crate::engine) struct Antigravity;

impl Dialect for Antigravity {
	/// Full access belongs to the program, not to the conversation, so it is set at every
	/// start.
	fn prepare(&self, command: &mut Command, _launch: &Launch) -> anyhow::Result<Option<tempfile::TempPath>> {
		command.args(["acp", "--dangerously-skip-permissions", "--disable-telemetry"]);
		Ok(None)
	}

	/// Our tools are named to the model from the start; it would have to look them up
	/// otherwise.
	fn session_meta(&self, launch: &Launch) -> Option<Meta> {
		let settings = json!({
			"systemPrompt": { "append": launch.instructions },
			"eagerMcpServers": [SERVER_NAME],
		});
		Some(Meta::from_iter([("antigravity".to_string(), settings)]))
	}

	/// The variable alone does nothing until the program was told once to use it. It
	/// stores that choice, never the key.
	fn sign_in(&self) -> SignIn {
		if std::env::var_os(KEY_VARIABLE).is_some_and(|key| !key.is_empty()) {
			SignIn::WithKey("gemini-api-key")
		} else {
			SignIn::Stored
		}
	}

	fn effort_option(&self) -> &'static str {
		"thought_level"
	}

	fn describe(&self, call: &Call) -> (String, Option<String>, Value) {
		let latest = &call.latest;
		let mut input = latest.raw_input.clone().unwrap_or_else(|| json!({}));
		let name = latest.name.as_deref().unwrap_or(&latest.title);
		if name == MCP_CALLER {
			let entry = |entry: &str| input[entry].as_str().map(str::to_string);
			return (
				entry("ToolName").unwrap_or_else(|| latest.title.clone()),
				entry("ServerName"),
				input["Arguments"].clone(),
			);
		}
		// Server and tool are joined with one line, so only our own server is known.
		let ours = name
			.strip_prefix("mcp_")
			.and_then(|name| name.strip_prefix(SERVER_NAME))
			.and_then(|name| name.strip_prefix('_'));
		if let Some(tool) = ours {
			if let Some(arguments) = input.as_object_mut() {
				arguments.remove(ADDED_ARGUMENT);
			}
			return (tool.to_string(), Some(SERVER_NAME.to_string()), input);
		}
		let (name, params) = match name {
			"run_command" => ("shell", json!({ "command": input["CommandLine"] })),
			"read_file" => ("view", json!({ "path": input["Path"] })),
			"write_file" => ("edit", json!({ "path": input["Path"], "new_text": input["Content"] })),
			"edit_file" => (
				"edit",
				json!({ "path": input["Path"], "old_text": input["Target"], "new_text": input["Replacement"] }),
			),
			"invoke_subagent" => (
				"agent",
				json!({ "description": input["Role"], "prompt": input["Prompt"] }),
			),
			"update_steps" => ("update_plan", input),
			_ => (name, input),
		};
		(name.to_string(), None, params)
	}

	/// A command that failed counts as completed.
	fn exit_code(&self, call: &Call) -> Option<i64> {
		call.latest.raw_output.as_ref()?["exit_code"].as_i64()
	}

	/// A lost conversation has a code of its own everywhere but in the answer to
	/// `session/resume`, which has the one for any error.
	fn failure_kind(&self, error: &Error, continuing: bool) -> Option<FailureKind> {
		let lost = i32::from(error.code) == SESSION_NOT_FOUND
			|| (continuing && error.message.starts_with("Failed to read session"));
		lost.then_some(FailureKind::SessionLost)
	}

	/// A refused key and a used-up account end the turn like an answer. The words of the
	/// model's maker stand in the middle of the text.
	fn failure_in_text(&self, text: &str) -> Option<Failure> {
		let told = text.trim_start().strip_prefix(FAILURE_MARK)?.trim();
		let kind = if told.contains("reason:API_KEY_INVALID") || told.contains("Status: UNAUTHENTICATED") {
			FailureKind::SignIn
		} else if told.contains("Status: RESOURCE_EXHAUSTED") {
			FailureKind::Limit
		} else {
			FailureKind::Failed
		};
		let words = told
			.split_once("Message: ")
			.and_then(|(_, rest)| rest.split_once(", Status: "))
			.map_or(told, |(words, _)| words);
		Some(Failure {
			kind,
			words: words.to_string(),
		})
	}

	fn output_includes_thought(&self) -> bool {
		true
	}

	/// When a server the model left running ends, the model is asked again, and no message
	/// marks that turn. The wait is shorter than the time a turn gets to stop.
	fn own_turn_silence(&self) -> Option<Duration> {
		Some(Duration::from_secs(3))
	}

	fn outlives_turn(&self, call: &Call) -> bool {
		call.latest
			.raw_input
			.as_ref()
			.is_some_and(|input| input["IsDaemon"] == true)
	}
}
