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

//! OpenCode, which speaks ACP itself.

use agent_client_protocol::Error;
use serde_json::{json, Value};
use tokio::process::Command;

use super::{Call, Dialect};
use crate::engine::tools::SERVER_NAME;
use crate::engine::{FailureKind, Launch};

/// OpenCode ends a tool call after 60 seconds, and some of ours take minutes.
const TOOL_TIMEOUT_MS: u32 = 900_000;

/// What Codex reports for a command that was stopped.
const STOPPED: i64 = -1;

pub(in crate::engine) struct OpenCode;

impl Dialect for OpenCode {
	fn prepare(&self, command: &mut Command, launch: &Launch) -> anyhow::Result<Option<tempfile::TempPath>> {
		let instructions = super::super::instructions_file(launch)?;
		// Merged with the person's own settings, not written anywhere.
		let config = json!({
			"instructions": [&*instructions],
			"permission": "allow",
			"experimental": { "mcp_timeout": TOOL_TIMEOUT_MS },
		});
		command
			.arg("acp")
			.env("OPENCODE_CONFIG_CONTENT", config.to_string())
			// On its first start OpenCode 1 installs a package with npm's library and then checks
			// it for known security holes. For its own packages, with their thousands of versions,
			// that check blocks the whole program for minutes. Commands of the octo inherit the
			// setting: `npm install` leaves the check out, `npm audit` still makes it.
			.env("npm_config_audit", "false");
		Ok(Some(instructions))
	}

	fn effort_option(&self) -> &'static str {
		"effort"
	}

	/// The first title is the tool's name. Tools of an MCP server have the server's in
	/// front.
	fn describe(&self, step: &Call) -> (String, Option<String>, Value) {
		let input = step.call.raw_input.clone().unwrap_or_else(|| json!({}));
		let ours = step
			.opened_as
			.strip_prefix(SERVER_NAME)
			.and_then(|name| name.strip_prefix('_'));
		match ours {
			Some(tool) => (tool.to_string(), Some(SERVER_NAME.to_string()), input),
			None => (step.opened_as.clone(), None, input),
		}
	}

	/// A failed command counts as completed, and one that was stopped too: it has no
	/// exit code.
	fn exit_code(&self, step: &Call) -> Option<i64> {
		let code = step.call.raw_output.as_ref()?["metadata"].get("exit")?;
		Some(code.as_i64().unwrap_or(STOPPED))
	}

	/// OpenCode gives a refused key and a used-up account no code of their own, only
	/// the words of the model's maker.
	fn failure_kind(&self, error: &Error, continuing: bool) -> Option<FailureKind> {
		if continuing {
			return Some(FailureKind::SessionLost);
		}
		if error.data.as_ref()?["errorName"] != "APIError" {
			return None;
		}
		let words = error.message.to_lowercase();
		let says = |phrases: &[&str]| phrases.iter().any(|phrase| words.contains(phrase));
		if says(&["api key", "unauthorized", "authentication"]) {
			Some(FailureKind::SignIn)
		} else if says(&["quota", "rate limit", "usage limit", "credit balance"]) {
			Some(FailureKind::Limit)
		} else {
			None
		}
	}
}
