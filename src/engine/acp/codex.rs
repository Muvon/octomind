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

//! Codex, through the `codex-acp` adapter.

use std::path::PathBuf;

use agent_client_protocol::v1::schema::{Meta, ToolCallContent, ToolKind};
use agent_client_protocol::Error;
use serde_json::{json, Value};
use tokio::process::Command;

use super::{Call, Dialect, SignIn};
use crate::engine::tools::SERVER_NAME;
use crate::engine::{FailureKind, Launch};

const SESSION_NOT_FOUND: i32 = -32002;
const QUOTA_EXCEEDED: i32 = -32003;

/// Where a key comes from. Without one, Codex uses the account the person signed in
/// with.
const KEY_VARIABLES: [&str; 2] = ["CODEX_API_KEY", "OPENAI_API_KEY"];

/// How the adapter calls a sign-in with a key.
const API_KEY: &str = "api-key";

/// Codex ends a tool call after 300 seconds, and some of ours take longer.
const TOOL_TIMEOUT_SECS: u32 = 900;

pub(in crate::engine) struct Codex;

fn has_key() -> bool {
	KEY_VARIABLES
		.iter()
		.any(|variable| std::env::var_os(variable).is_some_and(|key| !key.is_empty()))
}

/// Exists while Codex holds a key that came from the environment. A key the person
/// stored with `codex login` is theirs and stays.
fn key_mark() -> anyhow::Result<PathBuf> {
	Ok(crate::directories::get_engines_dir()?.join("codex-has-our-key"))
}

impl Dialect for Codex {
	fn prepare(&self, command: &mut Command, _launch: &Launch) -> anyhow::Result<Option<tempfile::TempPath>> {
		let config = json!({ "mcp_servers": { SERVER_NAME: { "tool_timeout_sec": TOOL_TIMEOUT_SECS } } });
		command.env("CODEX_CONFIG", config.to_string());
		// There is no browser here to sign in with.
		command.env("NO_BROWSER", "1");
		if has_key() {
			std::fs::write(key_mark()?, "")?;
		}
		Ok(None)
	}

	fn takes_system_prompt(&self) -> bool {
		true
	}

	/// The variable alone does nothing: the adapter wants to be told to use it, and
	/// then stores the key in the person's login file. Told at every start, so a changed
	/// key counts.
	fn sign_in(&self) -> SignIn {
		if has_key() {
			return SignIn::WithKey(API_KEY);
		}
		match key_mark() {
			Ok(mark) if mark.exists() => SignIn::WithoutKey {
				status: "authentication/status",
				key_type: API_KEY,
				mark,
			},
			_ => SignIn::Stored,
		}
	}

	fn full_access_mode(&self) -> Option<&'static str> {
		Some("agent-full-access")
	}

	fn effort_option(&self) -> &'static str {
		"reasoning_effort"
	}

	/// Codex describes what a step does, not which tool it is.
	fn describe(&self, call: &Call) -> (String, Option<String>, Value) {
		let latest = &call.latest;
		let input = latest.raw_input.clone().unwrap_or_else(|| json!({}));
		if call.meta.get("is_mcp_tool_call").is_some_and(|is_mcp| *is_mcp == true) {
			let name = |entry: &str| input[entry].as_str().map(str::to_string);
			return (
				name("tool").unwrap_or_else(|| latest.title.clone()),
				name("server"),
				input["arguments"].clone(),
			);
		}
		let path = latest.locations.first().map(|location| location.path.clone());
		match latest.kind {
			// The input holds the command wrapped in a shell, the title as it was written.
			ToolKind::Execute => ("shell".to_string(), None, json!({ "command": latest.title })),
			ToolKind::Read => ("view".to_string(), None, json!({ "path": path })),
			ToolKind::Edit => {
				let changes: Vec<Value> = latest
					.content
					.iter()
					.filter_map(|content| match content {
						ToolCallContent::Diff(diff) => {
							Some(json!({ "path": diff.path, "old_text": diff.old_text, "new_text": diff.new_text }))
						}
						_ => None,
					})
					.collect();
				let params = match changes.as_slice() {
					[change] => change.clone(),
					_ => json!({ "path": path, "changes": changes }),
				};
				("edit".to_string(), None, params)
			}
			_ if input["agentPath"].is_string() => ("agent".to_string(), None, json!({ "description": latest.title })),
			_ => (latest.name.clone().unwrap_or_else(|| latest.title.clone()), None, input),
		}
	}

	fn output_meta(&self) -> Option<&'static str> {
		Some("terminal_output_delta")
	}

	fn raw_output(&self, call: &Call) -> Option<String> {
		let output = call.latest.raw_output.as_ref()?;
		if let Some(message) = output["error"]["message"].as_str() {
			return Some(message.to_string());
		}
		let parts = output["result"]["content"].as_array()?;
		let texts: Vec<&str> = parts.iter().filter_map(|part| part["text"].as_str()).collect();
		Some(texts.join("\n"))
	}

	fn exit_code(&self, call: &Call) -> Option<i64> {
		let from_terminal = call
			.meta
			.get("terminal_exit")
			.and_then(|exit| exit["exit_code"].as_i64());
		from_terminal.or_else(|| call.latest.raw_output.as_ref()?["exit_code"].as_i64())
	}

	fn failure_kind(&self, error: &Error, _continuing: bool) -> Option<FailureKind> {
		match i32::from(error.code) {
			SESSION_NOT_FOUND => Some(FailureKind::SessionLost),
			QUOTA_EXCEEDED => Some(FailureKind::Limit),
			_ => None,
		}
	}

	fn output_includes_thought(&self) -> bool {
		true
	}

	/// A late answer to a question starts a turn that belongs to no prompt.
	fn turn_running(&self, meta: &Meta) -> Option<bool> {
		let status = meta.get("codex")?["threadStatus"]["type"].as_str()?;
		Some(status == "active")
	}

	fn unnamed_text_is_remark(&self) -> bool {
		true
	}
}
