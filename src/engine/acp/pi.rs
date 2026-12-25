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

//! Pi, through the `pi-acp` adapter.
//!
//! The adapter passes neither tools nor instructions on. It can be told which program
//! to start as Pi, though, so it starts a launcher of ours that adds both. Launcher and
//! extension live in octomind's data directory, never among the person's Pi files.

use std::os::unix::fs::PermissionsExt;

use agent_client_protocol::v1::schema::Meta;
use agent_client_protocol::Error;
use serde_json::{json, Map, Value};
use tokio::process::Command;

use super::{Call, Dialect};
use crate::engine::tools::SERVER_NAME;
use crate::engine::{split_mcp_name, FailureKind, Launch};

const LAUNCHER: &str = include_str!("pi-launcher.sh");
const EXTENSION: &str = include_str!("pi-tools.ts");

const INVALID_PARAMS: i32 = -32602;

pub(in crate::engine) struct Pi;

impl Dialect for Pi {
	fn prepare(&self, command: &mut Command, launch: &Launch) -> anyhow::Result<Option<tempfile::TempPath>> {
		let dir = crate::directories::get_engines_dir()?;
		let launcher = dir.join("pi-launcher.sh");
		let extension = dir.join("pi-tools.ts");
		crate::utils::atomic_file::replace(&extension, EXTENSION.as_bytes())?;
		// Executable before it gets its name: another conversation may start it now.
		let file = tempfile::Builder::new()
			.permissions(std::fs::Permissions::from_mode(0o700))
			.tempfile_in(&dir)?;
		std::fs::write(&file, LAUNCHER)?;
		file.persist(&launcher)?;

		let env: Map<String, Value> = launch
			.tools
			.env
			.iter()
			.map(|(name, value)| (name.clone(), value.as_str().into()))
			.collect();
		let tools = json!({
			"name": SERVER_NAME,
			"command": launch.tools.command,
			"args": launch.tools.args,
			"env": env,
		});
		let instructions = super::super::instructions_file(launch)?;
		command
			.env("PI_ACP_PI_COMMAND", launcher)
			.env("OCTOMIND_PI_EXTENSION", extension)
			.env("OCTOMIND_PI_INSTRUCTIONS", &*instructions)
			.env("OCTOMIND_PI_TOOLS", tools.to_string())
			// Skips the look for a newer version.
			.env("PI_OFFLINE", "1");
		Ok(Some(instructions))
	}

	/// Version, files and skills, the way `pi` greets in a terminal.
	fn startup_text(&self, meta: &Meta) -> Option<String> {
		meta.get("piAcp")?["startupInfo"].as_str().map(str::to_string)
	}

	fn can_resume(&self) -> bool {
		false
	}

	fn effort_option(&self) -> &'static str {
		"thought_level"
	}

	/// The first title is the tool's name; that of a command becomes the command.
	fn describe(&self, call: &Call) -> (String, Option<String>, Value) {
		let input = call.latest.raw_input.clone();
		if let Some((server, tool)) = split_mcp_name(&call.opened_as) {
			return (
				tool.to_string(),
				Some(server.to_string()),
				input.unwrap_or_else(|| json!({})),
			);
		}
		let input = input.unwrap_or_else(|| {
			if call.latest.title == call.opened_as {
				json!({})
			} else {
				json!({ "command": call.latest.title })
			}
		});
		(call.opened_as.clone(), None, input)
	}

	fn output_meta(&self) -> Option<&'static str> {
		Some("terminal_output")
	}

	fn failure_kind(&self, error: &Error, continuing: bool) -> Option<FailureKind> {
		if continuing && i32::from(error.code) == INVALID_PARAMS {
			return Some(FailureKind::SessionLost);
		}
		// The words start with the status the model's maker answered with.
		error
			.message
			.starts_with("Internal error: 429:")
			.then_some(FailureKind::Limit)
	}
}
