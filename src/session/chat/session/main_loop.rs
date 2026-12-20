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

// Main session loop - orchestrates all session operations

use super::api_executor::execute_api_call_and_process_response;
use super::api_prep::prepare_for_api_call;
use super::core::{ChatSession, ReloadOutcome};
use super::error_utils::{handle_api_error, handle_followup_api_error};
use super::layer_processor::run_pipe_if_enabled;
use super::prompt_setup::setup_system_prompt_and_cache;
use super::setup::setup_and_initialize_session;
use crate::config::Config;
use crate::log_debug;
use crate::session::cache_keepalive::{KeepaliveHandle, WaitKind};
use crate::session::cancellation::SessionCancellation;
use crate::session::output::{JsonlSink, OutputMode, OutputSink, SilentSink};
use anyhow::Result;
use colored::*;

const BACKGROUND_JOB_RECONCILE: std::time::Duration = std::time::Duration::from_secs(600);

/// Reason sent with `session.end` when the session ends normally.
pub(super) const SESSION_END_EXIT: &str = "exit";

/// RAII bundle of per-session listeners that must outlive the session loop.
///
/// Dropping this ends session-owned work before process-wide MCP shutdown,
/// so background task pollers cannot reconnect servers that are being stopped.
pub(super) struct SessionRuntimeGuards {
	session_id: crate::session::context::SessionId,
	_inject: crate::session::inject_listener::InjectListenerGuard,
	_webhooks: Vec<crate::session::webhook_listener::WebhookListenerGuard>,
}

impl Drop for SessionRuntimeGuards {
	fn drop(&mut self) {
		crate::session::context::cleanup_session(&self.session_id);
	}
}

// Only the interactive loop restarts a session in place, so only it shuts the listeners down early.
#[cfg(feature = "tui")]
impl SessionRuntimeGuards {
	pub(super) async fn shutdown(&mut self) -> Result<()> {
		self._inject.shutdown().await?;
		for hook in &mut self._webhooks {
			hook.shutdown().await?;
		}
		Ok(())
	}
}

/// Boot the per-session runtime services shared by interactive and
/// non-interactive paths: session-scoped service registry,
/// inject-listener socket, and webhook listeners.
///
/// Returns RAII guards the caller MUST hold for the session's lifetime —
/// dropping them stops the listeners.
pub(super) async fn init_session_runtime(
	args: &super::params::GenericSessionArgs,
	config: &Config,
	chat_session: &ChatSession,
	role: &str,
) -> Result<SessionRuntimeGuards> {
	crate::session::context::init_session_services(
		role,
		crate::session::context::SessionMode {
			// The session's own flag: a resumed read-only session stays read-only.
			readonly: chat_session.session.info.readonly,
			copy: false,
		},
	);
	crate::plugins::lifecycle::connect(
		&chat_session.session.info.name,
		role,
		&crate::mcp::get_thread_working_directory(),
		config,
	)
	.await;
	let inject = crate::session::inject_listener::start_inject_listener(&chat_session.session.info.name);
	let webhooks = start_webhook_guards(args, config, &chat_session.session.info.name).await?;
	Ok(SessionRuntimeGuards {
		session_id: chat_session.session.info.name.clone(),
		_inject: inject,
		_webhooks: webhooks,
	})
}

/// Why `session.start` is sent: a session loaded from disk resumes.
pub(super) fn session_start_source(chat_session: &ChatSession) -> &'static str {
	if chat_session.was_resumed {
		"resume"
	} else {
		"startup"
	}
}

/// Stop any in-flight cache-keepalive task, bill its pings and record the
/// wait. `answered` is true when the wait ended with new input; false when the
/// session exits first, a cut-short wait that still feeds future budgets.
/// Returns `true` when at least one ping was billed — callers that persist
/// post-fold (session save) check this to skip a no-op write.
pub(super) async fn drain_keepalive_into_session(
	keepalive: &mut Option<KeepaliveHandle>,
	chat_session: &mut ChatSession,
	answered: bool,
) -> bool {
	let Some(handle) = keepalive.take() else {
		return false;
	};
	handle.finish(chat_session, answered).await > 0
}

// Helper function to print command output in CLI context
pub(super) async fn print_command_output(
	output: &mut super::commands::CommandOutput,
	session: &mut ChatSession,
	config: &Config,
) {
	if config.output_mode() == OutputMode::Jsonl {
		println!("{}", output.to_json());
	} else {
		output.display_cli(session, config).await;
	}
}

/// Start webhook listeners for all activated hooks.
/// Returns RAII guards that stop the listeners on drop.
async fn start_webhook_guards(
	args: &super::params::GenericSessionArgs,
	config: &Config,
	session_name: &str,
) -> Result<Vec<crate::session::webhook_listener::WebhookListenerGuard>> {
	let mut guards = Vec::with_capacity(args.hooks.len());
	for hook_name in &args.hooks {
		let hook_config = config
			.get_hook_by_name(hook_name)
			.ok_or_else(|| anyhow::anyhow!("Hook '{}' not found in config. Define it in [[hooks]].", hook_name))?;
		let (addr, script_path) = crate::session::webhook_listener::validate_hook(hook_config)?;
		guards.push(
			crate::session::webhook_listener::start_webhook_listener(session_name, hook_config, addr, script_path)
				.await?,
		);
	}
	Ok(guards)
}

/// The three session facts telemetry needs that live on the args/config rather
/// than on the session itself.
pub(super) fn telemetry_context(args: &super::params::GenericSessionArgs, config: &Config) -> (bool, bool, u32) {
	(
		args.resume.is_some() || args.resume_recent,
		config.sandbox,
		config.mcp.servers.len() as u32,
	)
}

/// One row per ended session — which agent and model, how long, how many
/// turns and tools, what it cost and how it ended. `failure` is the error that
/// ended the run; main records the failed command in an `error` row of its own.
pub(super) fn record_session_telemetry(
	chat_session: &ChatSession,
	kind: &str,
	resumed: bool,
	sandbox: bool,
	mcp_servers: u32,
	failure: Option<&anyhow::Error>,
) {
	crate::telemetry::record_session(crate::telemetry::SessionEnd {
		kind,
		failure,
		spending_stop: chat_session.spending_stop.is_some(),
		resumed,
		sandbox,
		mcp_servers,
		info: &chat_session.session.info,
		scope: crate::telemetry::SessionScope::Process { since: None },
	});
}

// Run a single non-interactive session with provided input
pub async fn run_interactive_session_with_input(
	args: &super::params::GenericSessionArgs,
	config: &Config,
	initial_input: &str,
) -> Result<()> {
	// Setup and initialize session using helper function

	let (chat_session, config_for_role, role, first_message_processed, spinner) =
		setup_and_initialize_session(args, config, false).await?;

	// Set task-local session ID so all session-scoped state (skills, plans, schedules, etc.)
	// uses the real session name — must happen after setup determines the actual name.
	let session_id = chat_session.session.info.name.clone();

	crate::session::titles::record_session_meta(&session_id, &role, &chat_session.session.info.model).await;

	let (resumed, sandbox, mcp_servers) = telemetry_context(args, config);

	// Now that the session ID is known, set the process & terminal title so
	// `ps`/htop and the terminal tab show which run/role/session this is.
	let display_title = crate::session::titles::get_session_meta(&session_id)
		.and_then(|m| m.title)
		.map(|t| format!(" — {}", t))
		.unwrap_or_default();
	let title = format!("octomind-run {role} [{session_id}{display_title}]");
	crate::proctitle::set_process_title(&title);
	crate::proctitle::set_terminal_title(&title);

	crate::session::context::with_session_id(session_id, async move {
		// Nobody can answer here: a broken guardrails file must not leave the run unguarded.
		crate::session::guardrails::require_valid_file(&crate::mcp::get_thread_working_directory())?;
		// MCP init — progress display handled internally when stderr is a terminal
		crate::mcp::initialize_mcp_for_role(&role, &config_for_role).await?;
		let _runtime_guards = init_session_runtime(args, config, &chat_session, &role).await?;
		let daemon = args.daemon;
		let telemetry_kind = if daemon { "daemon" } else { "piped" };
		let mut chat_session = chat_session;

		// Setup system prompt and cache using helper function (non-interactive mode)
		setup_system_prompt_and_cache(&mut chat_session, &config_for_role, &role, false).await?;
		let source = session_start_source(&chat_session);
		crate::plugins::lifecycle::session_started(&mut chat_session, &config_for_role, source).await?;

		crate::mcp::runtime::skill_auto::load_env_skills(&mut chat_session, &config_for_role).await;
		// Non-interactive paths have no spinner — env-capability progress events
		// would have nothing to drive, so pass None.
		crate::mcp::runtime::capability::load_env_capabilities(&config_for_role, None).await;

		// Clear spinner from setup
		if let Some(sp) = spinner {
			sp.finish_and_clear();
			print!("\x1B[2K\r");
			std::io::Write::flush(&mut std::io::stdout()).ok();
		}

		// Set up cancellation handling for non-interactive mode (simplified)
		let mut cancellation = SessionCancellation::new();

		// Simplified tokio-based Ctrl+C handler for non-interactive mode
		let _signal_handler = cancellation.start_signal_handler();

		// Set the thread-local config for logging macros
		let mut current_config = config_for_role.clone();
		crate::config::set_thread_config(&current_config);
		crate::config::set_thread_role(&role);
		// Use initial_input as the input for this session (convert to owned String for mutability)
		// Use initial_input as the input for this session (convert to owned String for mutability)
		let mut input = initial_input.to_string();
		// Get current directory - use thread-local if set (ACP/WebSocket), otherwise process cwd
		let current_dir = crate::mcp::get_thread_working_directory();
		let mut operation_rx = cancellation.new_operation();

		// Idle-time prompt cache keepalive. Spawned after each successful AI
		// turn (initial or inbox-driven), cancelled+folded before the next turn
		// or on session exit. Read-only on session.messages.
		let mut keepalive: Option<KeepaliveHandle> = None;

		// Skip initial message processing when daemon starts with no input.
		if !input.is_empty() {
			refresh_and_render_reload(&mut chat_session, &mut current_config);
			// Check if this is a command (same logic as interactive session)
			if input.starts_with('/') {
				// Handle special /done command separately
				if input.trim_start().starts_with("/done") {
					// Extract any trailing instructions after "/done"
					let done_instructions = input
						.trim()
						.strip_prefix("/done")
						.map(|s| s.trim())
						.filter(|s| !s.is_empty())
						.map(|s| s.to_owned());

					// Force-compress the conversation.
					match super::commands::handle_done(&mut chat_session, &current_config, operation_rx.clone()).await {
						// Status notices go to stderr: stdout carries the run's data
						// (`--format jsonl` events, plain answers) and must stay parseable.
						Ok(outcome) => {
							use crate::session::chat::session::commands::DoneOutcome;
							match outcome {
								DoneOutcome::Compressed => {
									eprintln!("{}", "✅ Conversation compressed.".bright_green());
								}
								DoneOutcome::NothingToCompress => {
									eprintln!("{}", "ℹ️  Nothing to compress.".bright_cyan());
								}
								DoneOutcome::Failed(e) => {
									eprintln!("{}: {}", "❌ Compression failed".bright_red(), e);
								}
							}
						}
						Err(e) => {
							eprintln!("{}: {}", "❌ /done command failed".bright_red(), e);
						}
					}

					// If trailing instructions were provided, treat them as user input
					// so the model picks up the shifted focus immediately after compression.
					if let Some(instructions) = done_instructions {
						input = instructions;
						// Fall through to normal user-input processing below.
					} else {
						if let Err(e) = chat_session.save() {
							crate::log_debug!("session save failed: {}", e);
						}
						crate::plugins::lifecycle::session_ended(&mut chat_session, SESSION_END_EXIT).await;
						record_session_telemetry(&chat_session, telemetry_kind, resumed, sandbox, mcp_servers, None);
						return Ok(());
					}
				}

				// Try to process as command
				let command_result = chat_session
					.process_command(&input, &mut current_config, &role, operation_rx.clone())
					.await?;

				match command_result {
					crate::session::chat::session::commands::CommandResult::TreatAsUserInput => {
						// This input should be treated as user input, fall through to normal processing
					}
					crate::session::chat::session::commands::CommandResult::Exit
					| crate::session::chat::session::commands::CommandResult::SwitchSession(_) => {
						// Check if it's a session switch command
						if input.starts_with(crate::session::chat::commands::NEW_COMMAND) {
							eprintln!(
								"{}",
								"Note: /new is not supported in run mode. Start a new session with 'octomind run'."
									.yellow()
							)
						}
						// Save session after command execution
						if let Err(e) = chat_session.save() {
							crate::log_debug!("session save failed: {}", e);
						}
						crate::plugins::lifecycle::session_ended(&mut chat_session, SESSION_END_EXIT).await;
						record_session_telemetry(&chat_session, telemetry_kind, resumed, sandbox, mcp_servers, None);
						return Ok(());
					}
					crate::session::chat::session::commands::CommandResult::Handled => {
						// Command was handled successfully
						// Save session after command execution
						if let Err(e) = chat_session.save() {
							crate::log_debug!("session save failed: {}", e);
						}
						crate::plugins::lifecycle::session_ended(&mut chat_session, SESSION_END_EXIT).await;
						record_session_telemetry(&chat_session, telemetry_kind, resumed, sandbox, mcp_servers, None);
						return Ok(());
					}
					crate::session::chat::session::commands::CommandResult::HandledWithOutput(mut json_output) => {
						// Command was handled with output
						// Print it for CLI run command using existing display functions
						print_command_output(&mut json_output, &mut chat_session, &current_config).await;
						// Save session after command execution
						if let Err(e) = chat_session.save() {
							crate::log_debug!("session save failed: {}", e);
						}
						crate::plugins::lifecycle::session_ended(&mut chat_session, SESSION_END_EXIT).await;
						record_session_telemetry(&chat_session, telemetry_kind, resumed, sandbox, mcp_servers, None);
						return Ok(());
					}
				}
			}

			// Run skill activation on user input
			let advice = crate::mcp::runtime::skill_auto::run_activation(
				&input,
				&current_dir,
				&mut chat_session,
				&current_config,
			)
			.await;

			// Pipe pre-processing if a matching [[pipe]] is configured.
			let processed_input = run_pipe_if_enabled(&input, &role, first_message_processed).await?;
			let processed_input = chat_session.submit_prompt(processed_input, &input).await?;

			// Inject @file mentions as rendered file content - same as interactive.
			input = crate::utils::file_renderer::expand_at_file_refs(&processed_input);

			// Idle compaction folds before the index below is captured.
			crate::session::chat::conversation_compression::compact_if_cache_expired(
				&mut chat_session,
				&current_config,
				crate::utils::time::now_secs(),
				operation_rx.clone(),
			)
			.await?;

			// Add user message - same as interactive.
			let user_message_index = chat_session.session.messages.len();
			chat_session.add_user_message(&input)?;
			chat_session.skill_advice = advice;

			// Prepare for API call using helper function
			prepare_for_api_call(&mut chat_session, &current_config, operation_rx.clone()).await?;

			// Execute API call and process response using helper function (non-interactive mode)
			let user_message_index_for_error = user_message_index;
			let operation_rx_clone = operation_rx.clone();
			let model_for_error = chat_session.model.clone();
			// Capture message count BEFORE API call to detect follow-up failures (post-tool-execution).
			// On follow-up failure the history already contains valid assistant(tool_calls) +
			// tool_results — truncating would discard completed tool work.
			let messages_before_api = chat_session.session.messages.len();
			chat_session.start_request_spending_tracking();
			let api_result = if current_config.runtime_output_mode.as_deref() == Some("jsonl") {
				// For JSONL mode, set up a notification channel so MCP server notifications
				// are forwarded as structured JSON lines alongside the regular output.
				let (notif_tx, mut notif_rx) = tokio::sync::mpsc::unbounded_channel::<crate::protocol::ServerMessage>();
				crate::mcp::process::set_notification_sender(None, notif_tx);

				// Drain notifications to stdout in a background task
				let drain_handle = tokio::spawn(async move {
					while let Some(msg) = notif_rx.recv().await {
						if let Ok(json) = serde_json::to_string(&msg) {
							println!("{}", json);
						}
					}
				});

				let result = execute_api_call_and_process_response(
					&mut chat_session,
					&current_config,
					&role,
					operation_rx_clone,
					OutputMode::Jsonl,
					JsonlSink,
				)
				.await;

				// Stop forwarding notifications and wait for drain to finish
				crate::mcp::process::clear_notification_sender(None);
				let _ = drain_handle.await;

				result
			} else {
				// Non-interactive run mode: set up notification sender so warnings print to stderr
				let (notif_tx, mut notif_rx) = tokio::sync::mpsc::unbounded_channel::<crate::protocol::ServerMessage>();
				crate::mcp::process::set_notification_sender(None, notif_tx);

				let notif_drain = tokio::spawn(async move {
					while let Some(msg) = notif_rx.recv().await {
						if let crate::protocol::ServerMessage::McpNotification(n) = msg {
							if !crate::logging::tracing_setup::is_structured_output_mode() {
								use colored::Colorize;
								eprintln!(
									"{}",
									format!(
										"⚠ [{}] {}",
										n.server,
										n.params.get("message").and_then(|m| m.as_str()).unwrap_or(&n.method)
									)
									.yellow()
								);
							}
						} else if let crate::protocol::ServerMessage::Retry(r) = msg {
							if !crate::logging::tracing_setup::is_structured_output_mode() {
								use colored::Colorize;
								eprintln!("{}", format!("↻ {}", r.message).dimmed());
							}
						}
					}
				});

				let result = execute_api_call_and_process_response(
					&mut chat_session,
					&current_config,
					&role,
					operation_rx_clone,
					OutputMode::NonInteractive,
					SilentSink,
				)
				.await;

				crate::mcp::process::clear_notification_sender(None);
				let _ = notif_drain.await;

				result
			};
			match api_result {
				Ok(_) => {
					// JSONL output is now streamed via callback - no need for batch output
					// Start a keepalive ping task while the daemon waits for the next
					// inbox message or schedule fire. Cancelled+folded at the top of
					// the inbox-drain loop or on exit.
					if chat_session.spending_stop.is_none() {
						keepalive = KeepaliveHandle::spawn(&chat_session, &current_config, WaitKind::Reply);
					}
				}
				Err(e) => {
					let output_mode = if current_config.runtime_output_mode.as_deref() == Some("jsonl") {
						OutputMode::Jsonl
					} else {
						OutputMode::NonInteractive
					};

					// Distinguish follow-up failure (after tools executed) from initial-call failure.
					// handle_api_error truncates the user message — correct only for the initial call.
					// For follow-ups the history already contains valid assistant(tool_calls) +
					// tool_results; truncating would discard that completed work and corrupt the
					// persisted session log on the next reload.
					let messages_after_api = chat_session.session.messages.len();
					if messages_after_api > messages_before_api {
						handle_followup_api_error(&model_for_error, &e, output_mode).await;
					} else {
						handle_api_error(
							&mut chat_session,
							user_message_index_for_error,
							&model_for_error,
							&e,
							output_mode,
						)
						.await;
					}

					// Non-interactive (non-daemon) runs must surface API failures (wrong API
					// key, 401, model not found, etc.) as a non-zero exit so shell scripts,
					// CI, and external wrappers can detect them. Daemon mode stays
					// resilient — it logs and keeps listening so transient errors don't
					// kill the long-running process.
					if !daemon {
						// No turn end reached the plugins: the session end tells them the turn is over.
						crate::plugins::lifecycle::session_ended(
							&mut chat_session,
							crate::plugins::lifecycle::REASON_ERROR,
						)
						.await;
						emit_cost_frame(&mut chat_session, &current_config);
						record_session_telemetry(&chat_session, "piped", resumed, sandbox, mcp_servers, Some(&e));
						return Err(e);
					}
				}
			}
		} // end if !input.is_empty()

		// Keep the session alive while an asynchronous producer can still inject work.
		// Schedules, monitors, and background agents all push to the inbox — drain it here.
		// Status snapshots are compared across reconcile windows so a stalled job
		// can be distinguished from one that is still making progress.
		let mut reported_job_statuses: std::collections::HashMap<String, String> = std::collections::HashMap::new();
		// Jobs the model has had a status check for. One still pending when the model
		// ends its turn is checked at once: ending the turn is also how the model
		// finishes, and a job it no longer needs would otherwise hold the run open for
		// a whole reconcile window before the model could stop it.
		let mut checked_jobs: std::collections::HashSet<String> = std::collections::HashSet::new();
		'inbox_wait: while daemon || chat_session.spending_stop.is_none() {
			refresh_and_render_reload(&mut chat_session, &mut current_config);
			// Flush any due schedule entries into the inbox first.
			crate::mcp::orchestration::flush_due_to_inbox(&current_config);
			// Idle-mode entries fire here too — non-interactive is "idle" between turns
			// as long as nothing is in flight.
			crate::mcp::orchestration::flush_idle_to_inbox(&current_config);

			// Process everything currently in the inbox. Each drain takes the batch the
			// model can answer in one turn, so results that piled up while it worked cost
			// one call between them, not one turn each.
			loop {
				let batch = crate::session::inbox::drain_inbox_batch();
				if batch.is_empty() {
					break;
				}
				refresh_and_render_reload(&mut chat_session, &mut current_config);
				for inbox_msg in &batch {
					log_debug!("Non-interactive: processing inbox message from {:?}", inbox_msg.source);

					// Tell structured consumers (JSONL) what's about to drive the AI, so a
					// scheduled / agent / skill turn is distinguishable from a user turn.
					// Plain non-interactive mode stays silent — adding a header line would
					// corrupt downstream parsers that just want raw AI text.
					if current_config.runtime_output_mode.as_deref() == Some("jsonl") {
						let injected = crate::protocol::ServerMessage::Injected(crate::protocol::InjectedPayload {
							source_kind: inbox_msg.source.display_kind().to_string(),
							source_label: inbox_msg.source.display_label(),
							content: inbox_msg.content.clone(),
							session_id: chat_session.session.info.name.clone(),
						});
						if let Ok(json) = serde_json::to_string(&injected) {
							println!("{}", json);
						}
					}
				}

				// Stop any in-flight keepalive from the previous turn and fold
				// its cost before we add the new user message — keeps the
				// session log's cost ordering correct.
				drain_keepalive_into_session(&mut keepalive, &mut chat_session, true).await;

				crate::session::chat::conversation_compression::compact_before_inbox_batch(
					&mut chat_session,
					&current_config,
					&batch,
					operation_rx.clone(),
				)
				.await?;
				chat_session
					.add_inbox_batch(batch, &current_config, operation_rx.clone())
					.await?;
				chat_session.start_request_spending_tracking();
				prepare_for_api_call(&mut chat_session, &current_config, operation_rx.clone()).await?;

				let is_jsonl = current_config.runtime_output_mode.as_deref() == Some("jsonl");
				let output_mode = if is_jsonl {
					OutputMode::Jsonl
				} else {
					OutputMode::NonInteractive
				};

				// Set up notification forwarding for this inbox message,
				// matching the pattern used for the initial message processing.
				let (notif_tx, mut notif_rx) = tokio::sync::mpsc::unbounded_channel::<crate::protocol::ServerMessage>();
				crate::mcp::process::set_notification_sender(None, notif_tx);

				let drain_handle = tokio::spawn(async move {
					while let Some(msg) = notif_rx.recv().await {
						if is_jsonl {
							if let Ok(json) = serde_json::to_string(&msg) {
								println!("{}", json);
							}
						} else if let crate::protocol::ServerMessage::McpNotification(n) = msg {
							if !crate::logging::tracing_setup::is_structured_output_mode() {
								use colored::Colorize;
								eprintln!(
									"{}",
									format!(
										"⚠ [{}] {}",
										n.server,
										n.params.get("message").and_then(|m| m.as_str()).unwrap_or(&n.method)
									)
									.yellow()
								);
							}
						} else if let crate::protocol::ServerMessage::Retry(r) = msg {
							if !crate::logging::tracing_setup::is_structured_output_mode() {
								use colored::Colorize;
								eprintln!("{}", format!("↻ {}", r.message).dimmed());
							}
						}
					}
				});

				let api_result = if is_jsonl {
					execute_api_call_and_process_response(
						&mut chat_session,
						&current_config,
						&role,
						operation_rx.clone(),
						output_mode,
						JsonlSink,
					)
					.await
				} else {
					execute_api_call_and_process_response(
						&mut chat_session,
						&current_config,
						&role,
						operation_rx.clone(),
						output_mode,
						SilentSink,
					)
					.await
				};

				crate::mcp::process::clear_notification_sender(None);
				let _ = drain_handle.await;

				match api_result {
					Ok(_) => {
						if !daemon && chat_session.spending_stop.is_some() {
							break 'inbox_wait;
						}
						if chat_session.spending_stop.is_none() {
							// Spawn a fresh keepalive against the post-turn snapshot.
							keepalive = KeepaliveHandle::spawn(&chat_session, &current_config, WaitKind::Reply);
						}
					}
					Err(e) => {
						log_debug!("Error processing inbox message: {}", e);
						// Non-daemon non-interactive runs exit non-zero on failure;
						// daemons keep listening so a single bad turn doesn't kill
						// the long-running process.
						if !daemon {
							crate::plugins::lifecycle::session_ended(
								&mut chat_session,
								crate::plugins::lifecycle::REASON_ERROR,
							)
							.await;
							emit_cost_frame(&mut chat_session, &current_config);
							record_session_telemetry(&chat_session, "piped", resumed, sandbox, mcp_servers, Some(&e));
							return Err(e);
						}
					}
				}

				// Refresh operation receiver in case cancellation was triggered
				operation_rx = cancellation.new_operation();
			}

			// Check if there's anything left to wait for.
			let has_schedules = crate::mcp::orchestration::has_pending_schedules();
			let has_monitors = crate::mcp::orchestration::has_deadline_monitors();
			// A detached shell job (a build, a test suite) is still running: its
			// completion arrives as an inbox message that wakes the model with the
			// output, so the run must not end here or it would orphan the job and
			// drop the result the turn is waiting for.
			let has_background_jobs = crate::session::background_jobs::has_pending();
			// A backgrounded tap-run is the same contract: its reply is injected into
			// the inbox when the agent finishes, so exiting here would orphan the
			// subprocess and drop the reply the turn is waiting for.
			let has_tap_runs = crate::session::tap_runs::has_running_jobs();

			if !daemon && !has_schedules && !has_monitors && !has_background_jobs && !has_tap_runs {
				// Checked after every job check: a result is queued before its job stops
				// being pending, so one that landed since the last drain is answered here
				// rather than left for a run that ends.
				if crate::session::inbox::has_inbox_messages() {
					continue;
				}
				break;
			}

			// Wait for the next event: either a schedule timer fires or an inbox message arrives.
			let inbox_notify = crate::session::inbox::get_inbox_notify();
			// The completion push is the fast path, but it is only a notification: the
			// resource itself is the authority. A caller working to a deadline of its
			// own (a CI step, a benchmark case) would otherwise be killed mid-wait
			// with nothing to show, so re-read the authority periodically and
			// hand the model what it says. The job is left pending — this unblocks the
			// turn without stealing the real completion path.
			tokio::select! {
				_ = crate::mcp::orchestration::next_schedule_sleep() => {}
				_ = async {
					if let Some(notify) = inbox_notify {
						notify.notified().await;
					} else {
						std::future::pending::<()>().await;
					}
				} => {}
				_ = tokio::time::sleep(reconcile_delay(&checked_jobs)), if has_background_jobs => {
					reconcile_pending_background_jobs(&mut reported_job_statuses, &mut checked_jobs).await;
				}
			}
		}

		// Drain any in-flight keepalive so its cost lands in the persisted log.
		drain_keepalive_into_session(&mut keepalive, &mut chat_session, false).await;

		if !daemon {
			crate::plugins::lifecycle::session_ended(&mut chat_session, SESSION_END_EXIT).await;
		}

		// A detached child finishes one-shot folds for the next resume. Daemons
		// retain their job and collect it at the next round boundary.
		if !daemon {
			if let Err(error) = crate::session::chat::conversation_compression::detach_fold_before_exit(
				&mut chat_session,
				&current_config,
				crate::session::chat::conversation_compression::detached::spawn_compact_process,
			)
			.await
			{
				crate::log_error!("Detaching the background fold before exit failed: {:#}", error);
			}
		}

		// The verify-gate and the exit-time fold above run after the turn's last cost
		// frame; a harness billing from the last frame would otherwise miss their spend.
		if !daemon {
			emit_cost_frame(&mut chat_session, &current_config);
		}

		// Save session before exit
		if let Err(e) = chat_session.save() {
			crate::log_debug!("session save failed: {}", e);
		}

		record_session_telemetry(&chat_session, telemetry_kind, resumed, sandbox, mcp_servers, None);
		if let Some(stop) = chat_session.spending_stop {
			return Err(stop.into());
		}
		Ok(())
	})
	.await
}

pub(super) fn refresh_and_render_reload(chat_session: &mut ChatSession, config: &mut Config) {
	let outcome = chat_session.refresh_config(config);
	let retained = matches!(outcome, ReloadOutcome::Retained { .. });
	let Some(text) = outcome.notice_text() else {
		return;
	};
	if config.runtime_output_mode.as_deref() == Some("jsonl") {
		JsonlSink.emit(crate::protocol::ServerMessage::status(
			text,
			Some(chat_session.session.info.name.clone()),
		));
	} else {
		let text = if retained { text.bright_yellow() } else { text.dimmed() };
		crate::eprintln!("{} {}", "·".bright_black(), text);
	}
}

/// Emit the session's running usage as one JSONL cost frame. A harness bills from
/// the last frame, so it goes out when a one-shot run exits on a provider error
/// (the failed turn's usage is real spend: ~20 min of fold calls per crashed bench
/// turn were recorded as zero before) and when a run ends normally, after the
/// verify-gate and the exit-time fold whose spend follows the turn's own frame.
fn emit_cost_frame(chat_session: &mut ChatSession, config: &Config) {
	if config.runtime_output_mode.as_deref() != Some("jsonl") {
		return;
	}
	let session_id = chat_session.session.info.name.clone();
	let payload = crate::session::chat::response::session_cost_payload(chat_session, session_id);
	if let Ok(json) = serde_json::to_string(&crate::protocol::ServerMessage::Cost(payload)) {
		println!("{}", json);
	}
}

/// Re-read every still-pending resource job from its resource — the authority
/// for live status — and hand the model what is new.
///
/// A completion push can be lost (server restart, a resource that is never
/// updated) and the model is told to end its turn and wait for one, so without
/// this the turn hears nothing until the job ends, which a caller with a
/// shorter deadline never reaches. The job stays registered: this reports
/// status, it does not complete the job, so the real completion path still
/// delivers the output. The model hears a first status, then only a changed
/// one — never the same again for the clock's sake, so a job quietly at work
/// costs no model turn however long it runs. An MCP task is its poller's: the
/// poller delivers the outcome and ends the tracking itself, so a task is
/// never reported from here.
pub(crate) async fn reconcile_pending_background_jobs(
	reported_statuses: &mut std::collections::HashMap<String, String>,
	checked_jobs: &mut std::collections::HashSet<String>,
) {
	use crate::mcp::client::ResourceObservation;

	let Some(session_id) = crate::session::context::current_session_id() else {
		return;
	};
	let pending_jobs = crate::session::background_jobs::pending_resources_for_session(&session_id);
	reported_statuses.retain(|uri, _| pending_jobs.iter().any(|job| job.uri == *uri));
	checked_jobs.retain(|uri| pending_jobs.iter().any(|job| job.uri == *uri));
	for job in pending_jobs {
		// A delivery already in flight will produce the real completion message.
		if job.task || job.delivering {
			continue;
		}
		checked_jobs.insert(job.uri.clone());
		// One bounded read over a live connection to the job's server, reopened
		// if it closed since. A failed read is a failed observation, not an
		// outcome — the job stays pending and the outage budget decides. A job
		// its server no longer knows, or one nobody could observe for the whole
		// budget, ends here with one result saying its outcome is unknown.
		let status = match crate::mcp::client::observe_resource(&session_id, &job.registration, &job.uri).await {
			ResourceObservation::Gone => continue,
			ResourceObservation::Lost(loss) => {
				crate::mcp::client::lose_tracking(&session_id, &job.uri, job.registration, &loss);
				continue;
			}
			ResourceObservation::Seen(text) if !text.trim().is_empty() => JobStatusRead::Snapshot(text),
			ResourceObservation::Seen(_) => JobStatusRead::Unavailable("the resource reports no status".to_string()),
			ResourceObservation::Unavailable(error) => JobStatusRead::Unavailable(error),
		};
		// Elapsed time alone is not progress: the same status is reported once,
		// however many windows it persists.
		if reported_statuses
			.get(&job.uri)
			.is_some_and(|previous| previous == status.text())
		{
			continue;
		}
		reported_statuses.insert(job.uri.clone(), status.text().to_string());
		let elapsed = job.started_at.elapsed().unwrap_or_default().as_secs();
		crate::session::inbox::push_inbox_message_for_session(
			&session_id,
			crate::session::inbox::InboxMessage {
				source: crate::session::inbox::InboxSource::BackgroundJobStatus { id: job.uri.clone() },
				content: background_job_status_message(&job.uri, elapsed, &status),
			},
		);
		log_debug!(
			"background job {} had no completion signal; delivered its status",
			job.uri
		);
	}
}

/// Zero while a pending resource job has never had a status check, so the turn
/// that left it running gets one at once; a full reconcile window otherwise.
/// An MCP task never hurries it: its first check waits out a window anyway.
fn reconcile_delay(checked_jobs: &std::collections::HashSet<String>) -> std::time::Duration {
	let Some(session_id) = crate::session::context::current_session_id() else {
		return BACKGROUND_JOB_RECONCILE;
	};
	let unchecked = crate::session::background_jobs::pending_resources_for_session(&session_id)
		.iter()
		.any(|job| !job.delivering && !job.task && !checked_jobs.contains(&job.uri));
	if unchecked {
		std::time::Duration::ZERO
	} else {
		BACKGROUND_JOB_RECONCILE
	}
}

/// What a background job's resource returned at a reconcile pass. Only a
/// snapshot is evidence about the job; an unavailable read is not compared.
enum JobStatusRead {
	Snapshot(String),
	Unavailable(String),
}

impl JobStatusRead {
	/// What the model is told, and what a repeat is compared against: the same
	/// snapshot, or the same way of being unavailable, is no news.
	fn text(&self) -> &str {
		match self {
			JobStatusRead::Snapshot(snapshot) | JobStatusRead::Unavailable(snapshot) => snapshot,
		}
	}
}

fn background_job_status_message(uri: &str, elapsed_secs: u64, status: &JobStatusRead) -> String {
	format!(
		"<background_job resource=\"{uri}\" state=\"status_check\" elapsed_secs=\"{elapsed_secs}\">\n\
		 No completion signal arrived yet; this is the job's current status, not its exit.\n\
		 The run cannot finish while this job is pending: if you no longer need its result, stop it \
		 using the method the tool provided when it started.\n\
		 {}\n\
		 </background_job>",
		status.text()
	)
}

#[cfg(test)]
#[path = "main_loop_tests.rs"]
mod tests;
