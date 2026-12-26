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

// Run command handler

use super::super::core::{ChatSession, SpendingStop};
use super::{CommandOutput, CommandResult};
use crate::config::Config;
use crate::session::chat::command_executor;
use anyhow::Result;

pub async fn handle_run(
	session: &mut ChatSession,
	config: &Config,
	role: &str,
	params: &[&str],
	operation_cancelled: tokio::sync::watch::Receiver<bool>,
) -> Result<CommandResult> {
	// Handle /run command for executing command layers
	if params.is_empty() {
		// Show available commands for this role
		let available_commands = command_executor::list_available_commands(config, role);

		return Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Run {
			command_executed: String::new(),
			data: serde_json::json!({
				"action": "list",
				"commands": available_commands,
				"message": if available_commands.is_empty() { "No commands configured" } else { "Available commands" }
			}),
		})));
	}

	let command_name = params[0];

	// Check if command exists
	if !command_executor::command_exists(config, role, command_name) {
		let available_commands = command_executor::list_available_commands(config, role);
		return Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Run {
			command_executed: command_name.to_string(),
			data: serde_json::json!({
				"action": "execute",
				"success": false,
				"error": format!("Command not found: {}", command_name),
				"available_commands": available_commands
			}),
		})));
	}

	// Get the input for the command layer
	// For now, we'll use the last user message or the whole session depending on the input_mode
	// We could also allow passing input as additional parameters
	let command_input = if params.len() > 1 {
		// Use the provided input after the command name
		params[1..].join(" ")
	} else {
		// Use the last user message or a default input
		session
			.session
			.messages
			.iter()
			.rfind(|m| crate::session::is_real_user_task_message(m))
			.map(|m| m.content.clone())
			.unwrap_or_else(|| "No recent user input found".to_string())
	};

	// The command layer makes model requests: check spending limits before it runs.
	let declined = match session.spending_allows_request(config, config.output_mode()) {
		Ok(true) => None,
		Ok(false) => Some(
			match session
				.spending_stop
				.expect("a declined spending check records its stop")
			{
				SpendingStop::Session => "Command execution cancelled due to spending threshold.",
				SpendingStop::Request => "Command execution cancelled due to request spending threshold.",
				SpendingStop::Run => "Command execution cancelled due to the run cost limit.",
			}
			.to_string(),
		),
		Err(e) => Some(format!("Error checking spending threshold: {e}")),
	};
	if let Some(error) = declined {
		return Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Run {
			command_executed: command_name.to_string(),
			data: serde_json::json!({
				"action": "execute",
				"success": false,
				"error": error
			}),
		})));
	}

	// Execute the command layer
	match command_executor::execute_command_layer(
		command_name,
		&command_input,
		session,
		config,
		role,
		operation_cancelled,
	)
	.await
	{
		Ok(result) => Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Run {
			command_executed: command_name.to_string(),
			data: serde_json::json!({
				"action": "execute",
				"success": true,
				"result": result
			}),
		}))),
		Err(e) => Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Run {
			command_executed: command_name.to_string(),
			data: serde_json::json!({
				"action": "execute",
				"success": false,
				"error": format!("Command execution failed: {}", e)
			}),
		}))),
	}
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
