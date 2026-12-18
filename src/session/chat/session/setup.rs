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

// Session setup and initialization utilities

use super::core::{ChatSession, SessionInitParams};
use super::params::GenericSessionArgs;
use crate::config::Config;
use crate::providers::ProviderFactory;
use anyhow::Result;
use colored::*;
use std::io::IsTerminal;
use std::time::Duration;

/// Display a random helpful tip for new sessions
fn display_random_tip() -> String {
	use std::time::{SystemTime, UNIX_EPOCH};

	let tips = [
		"octomind run developer starts the tap agent named developer; every tap agent runs by its name",
		"octomind run with no agent starts the default agent, which hands work to the agent that fits your request",
		"Use /role developer to switch to a tap agent, or /role <name> for a role from your config",
		"Use ↑/↓ arrows or Ctrl+R for command history search",
		"Press Ctrl+G to add a message to context without sending to AI",
		"After an API error, press Ctrl+G with empty input to retry the last failed request",
		"Press Ctrl+V to auto-attach a clipboard image (or copied video file) and keep typing",
		"Press Tab for command or file completion",
		"Type @ followed by a filename for fuzzy file search and insertion",
		"Start a line with space to skip saving it to history",
		"Press Ctrl+J for multi-line input",
		"Press Ctrl+E to accept a hint when available",
		"Use /context [filter] to view session messages",
		"Use /model <name> to switch AI model mid-session",
		"Use /effort <level> to set reasoning effort for this session",
		"Use /mcp list to see available MCP tools",
		"Use /skill to list skills and switch one on or off",
		"Use /workflow to list tap workflows, or /workflow <name> <input> to run one",
		"Use /run <command> to run a custom command from [[commands]] in your config",
		"Use /prompt <name> to insert a prompt template from [[prompts]] in your config",
		"Use /schedule to send yourself a message later or on repeat",
		"Use /reply to quote an earlier assistant reply and answer it point by point",
		"Use /copy to copy the last response, or /copy all for the whole conversation",
		"Use /done to compress the context and save lessons for later sessions",
		"Use /learning to manage the lessons kept between sessions",
		"Use /plan to see the current plan",
		"Use /status to see what is running now: agents, monitors and background jobs",
		"Use /info to see current session costs and token usage",
		"Use /usage to see your Octomind account usage, quotas and balance",
		"Use /new to start a fresh session and /list to see saved ones",
		"Use /share to publish this session to octomind.run and get a permanent link",
		"Use /analyze to open the current session in your browser without uploading anything",
		"Start with octomind run --resume to pick a recent session and continue it",
		"Add --sandbox to limit writes to the working directory",
	];

	// Generate deterministic but randomized tip based on session start time
	let now = SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.unwrap_or_default()
		.as_secs();
	let index = (now as usize) % tips.len();

	format!("💡 Tip: {}", tips[index])
}

// Helper function to setup session parameters and initialize chat session
pub async fn setup_and_initialize_session(
	args: &GenericSessionArgs,
	config: &Config,
	activate_interactive_tools: bool,
) -> Result<(ChatSession, Config, String, bool, Option<indicatif::ProgressBar>)> {
	use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};

	// Read session parameters directly off the args struct.
	let name = args.name.clone();
	let resume = args.resume.clone();
	let resume_recent = args.resume_recent;
	let model = args.model.clone();
	let max_tokens = args.max_tokens;
	let role = if args.role.is_empty() {
		"core".to_string()
	} else {
		args.role.clone()
	};
	let max_retries = args.max_retries;
	// Normalize unknown modes to "plain" — preserves prior validation behavior.
	let output_mode = if args.mode == "jsonl" || args.mode == "websocket" {
		args.mode.clone()
	} else {
		"plain".to_string()
	};
	// ACP/WebSocket/JSONL are structured transports even when somebody launches
	// them from a terminal. Never create a spinner there: it would corrupt the
	// wire stream.
	let is_interactive = output_mode == "plain" && std::io::stdin().is_terminal();

	// Validate role exists before doing anything — give a clean error instead of a panic
	if !config.has_role(&role) {
		let available: Vec<&str> = config.role_map.keys().map(|s| s.as_str()).collect();
		return Err(anyhow::anyhow!(
			"Role '{}' not found. Available roles: {}",
			role,
			available.join(", ")
		));
	}

	// Show loading spinner in interactive mode
	let spinner = if is_interactive {
		let sp = ProgressBar::new_spinner();
		sp.set_style(
			ProgressStyle::default_spinner()
				.template(" {spinner:.cyan} {msg:.cyan}")
				.unwrap()
				.tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧"),
		);
		sp.set_message("Starting session...");
		sp.enable_steady_tick(Duration::from_millis(80));
		Some(sp)
	} else {
		None
	};

	// Get current directory - use thread-local if set (ACP sessions), otherwise process cwd
	let current_dir = crate::mcp::get_thread_working_directory();

	// Get the merged configuration for the specified role. Interactive CLI
	// sessions always receive schedule + monitor as session-flow primitives.
	let mut config_for_role = if activate_interactive_tools {
		config.get_merged_config_for_interactive_role(&role)
	} else {
		config.get_merged_config_for_role(&role)
	};

	// Store resolved output_mode in config for later use (animation decisions, etc.)
	// Resolve "plain" → "interactive" when running in a terminal
	let resolved_output_mode = if output_mode == "plain" && std::io::stdin().is_terminal() {
		"interactive".to_string()
	} else {
		output_mode.clone()
	};
	config_for_role.runtime_output_mode = Some(resolved_output_mode);
	if config_for_role.max_session_tokens_threshold > 0 {
		if let Err(e) = crate::session::validate_session_token_threshold(&config_for_role, &role, &current_dir).await {
			return Err(anyhow::anyhow!(
				"Session initialization failed: {}\nTo fix this issue\n1. Increase max_session_tokens_threshold in your config\n2. Or disable compression by setting max_session_tokens_threshold = 0\n3. Or reduce the number of MCP servers to lower tool overhead",
				e
			));
		}
	}

	// Create or load session
	let mut session_params = SessionInitParams::new(&config_for_role, &role)
		.with_role_explicit(args.role_explicit)
		.with_readonly(args.readonly);

	if let Some(name) = name {
		session_params = session_params.with_name(name);
	}
	if let Some(resume) = resume {
		session_params = session_params.with_resume(resume);
	}
	if resume_recent {
		session_params = session_params.with_resume_recent(true);
	}
	if let Some(model) = model.clone() {
		session_params = session_params.with_model(model);
	}
	if let Some(reasoning_effort) = args.reasoning_effort {
		session_params = session_params.with_reasoning_effort(reasoning_effort);
	}
	if let Some(max_tokens) = max_tokens {
		session_params = session_params.with_max_tokens(max_tokens);
	}
	if let Some(max_retries) = max_retries {
		session_params = session_params.with_max_retries(max_retries);
	}
	if let Some(schema) = &args.schema {
		session_params = session_params.with_schema(schema.clone());
	}

	// Set output mode for CLI output suppression in JSONL mode
	let output_mode_for_check = output_mode.clone();
	let output_mode_clone = output_mode.clone();
	session_params = session_params.with_output_mode(output_mode_clone);

	// Suspend spinner while ChatSession::initialize prints messages, then resume
	if let Some(ref sp) = spinner {
		sp.set_message("Loading...");
	}

	let mut chat_session = if let Some(ref sp) = spinner {
		// `initialize` prints, so the bar must not draw over it. Hiding the target
		// stops future draws but does not erase the last frame — without the
		// explicit erase the "⠹ Loading..." row fossilizes into scrollback once
		// `initialize`'s output scrolls past it. stdout and stderr share the
		// cursor on a TTY, so erasing via stdout clears the stderr-drawn row.
		sp.set_draw_target(ProgressDrawTarget::hidden());
		print!("\x1B[2K\r");
		std::io::Write::flush(&mut std::io::stdout()).ok();
		let result = ChatSession::initialize(session_params).await;
		sp.set_draw_target(ProgressDrawTarget::stderr());
		result?
	} else {
		ChatSession::initialize(session_params).await?
	};

	// Logged the way `/effort` is, so resuming without the override keeps this level.
	if let Some(reasoning_effort) = args.reasoning_effort {
		crate::session::logger::log_session_command(
			&chat_session.session.info.name,
			&format!("/effort {}", reasoning_effort.as_str()),
		)?;
	}

	// Use the live restored role and do not carry a pre-resume TAP overlay
	// into the new activation lifetime, even when the role name is the same.
	let role = if chat_session.was_resumed || chat_session.role != role {
		let role = chat_session.role.clone();
		let output = config_for_role.runtime_output_mode.take();
		config_for_role = if activate_interactive_tools {
			config.get_merged_config_for_interactive_role(&role)
		} else {
			config.get_merged_config_for_role(&role)
		};
		config_for_role.runtime_output_mode = output;
		role
	} else {
		role
	};

	// Resume resolves the saved model before validating credentials or capabilities.
	let validation = validate_provider_credentials(&chat_session.model).and_then(|()| {
		if args.schema.is_some() {
			crate::session::ensure_structured_output_support(&chat_session.model)?;
		}
		Ok(())
	});
	if let Err(error) = validation {
		if let Some(sp) = spinner {
			sp.finish_and_clear();
		}
		return Err(error);
	}

	let suppress =
		crate::session::output::OutputMode::from_runtime_mode(&output_mode_for_check).should_suppress_cli_output();
	if is_interactive && !suppress {
		let cwd = crate::mcp::get_thread_working_directory();
		let extra = vec![
			format!("{}", display_random_tip().bright_yellow()),
			format!("{}", "? for shortcuts • /help for commands".bright_black()),
		];
		let print_banner = || {
			crate::branding::print_startup_banner(&chat_session.role, &chat_session.model, &cwd, &extra);
		};
		if let Some(ref sp) = spinner {
			sp.suspend(print_banner);
		} else {
			print_banner();
		}
		chat_session.initial_status_shown = true;
	} else if !chat_session.was_resumed && !suppress {
		println!("{}", display_random_tip().bright_yellow());
		println!("{}", "? for shortcuts • /help for commands".bright_black());
		chat_session.initial_status_shown = true;
	}

	// Track if the first message has been processed through layers

	let first_message_processed = !chat_session.session.messages.is_empty();

	Ok((chat_session, config_for_role, role, first_message_processed, spinner))
}

/// Check that the provider for the given model string has its credentials set.
/// Fails fast before a session starts or adopts a replacement model.
pub(crate) fn validate_provider_credentials(model: &str) -> Result<()> {
	let (provider, _) =
		ProviderFactory::parse_model(model).map_err(|e| anyhow::anyhow!("Invalid model '{}': {}", model, e))?;
	if provider.eq_ignore_ascii_case("cli") {
		return Ok(());
	}
	let provider_instance = ProviderFactory::create_provider(&provider)
		.map_err(|e| anyhow::anyhow!("Unknown provider '{}': {}", provider, e))?;
	provider_instance
		.get_api_key()
		.map(|_| ())
		.map_err(|e| anyhow::anyhow!("Provider '{}' credentials missing: {}", provider, e))
}
