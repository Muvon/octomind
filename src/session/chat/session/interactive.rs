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

// Interactive terminal session: the input box loop. Built only with the `tui` feature.

use super::super::commands::{MODEL_COMMAND, ROLE_COMMAND};
use super::super::CostTracker;
use super::api_executor::execute_api_call_and_process_response;
use super::api_prep::prepare_for_api_call;
use super::commands::{assistant_replies, CommandOutput, CommandResult};
use super::core::{ChatSession, SessionInitParams};
use super::error_utils::{handle_api_error, handle_followup_api_error};
use super::layer_processor::run_pipe_if_enabled;
use super::main_loop::{
	drain_keepalive_into_session, init_session_runtime, print_command_output, record_session_telemetry,
	refresh_and_render_reload, session_start_source, telemetry_context, SESSION_END_EXIT,
};
use super::prompt_setup::setup_system_prompt_and_cache;
use super::setup::setup_and_initialize_session;
use crate::config::Config;
use crate::session::cache_keepalive::{KeepaliveHandle, WaitKind};
use crate::session::cancellation::SessionCancellation;
use crate::session::chat::response::tool_execution::shape_background_deliveries;
use crate::session::chat::tui::{self, InputResult, NextInput, PendingClipboardItem, ReplyInput};
use crate::session::output::{OutputMode, SilentSink};
use crate::{log_debug, log_info};
use anyhow::Result;
use colored::*;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// Reason sent with `session.end` when the user switches to another session.
const SESSION_END_SWITCH: &str = "switch";

/// How many messages a resumed session shows from the end of its conversation.
const RESUME_CONTEXT_MESSAGES: usize = 3;

/// The last messages the user saw, oldest first, as (role, text). Runtime notes,
/// tool results, replies without text and compaction summaries were never shown
/// live, so they neither appear nor use up a place. A request that survives only
/// in a compaction wrapper is shown without the wrapper.
fn last_visible_messages(messages: &[crate::session::Message]) -> Vec<(&str, &str)> {
	let mut visible: Vec<_> = messages
		.iter()
		.rev()
		.filter_map(|message| {
			let text = match message.role.as_str() {
				"assistant" => {
					let shown = !crate::session::chat::conversation_compression::is_conversation_summary(message)
						&& !crate::session::output::visible_assistant_content(&message.content)
							.trim()
							.is_empty();
					shown.then_some(message.content.as_str())
				}
				"user" if crate::session::is_real_user_task_message(message) => Some(message.content.as_str()),
				"user" => crate::session::continuation_task(&message.content),
				_ => None,
			}?;
			Some((message.role.as_str(), text))
		})
		.take(RESUME_CONTEXT_MESSAGES)
		.collect();
	visible.reverse();
	visible
}

/// Ctrl+C rollback decision for an interrupted API call: `Some(idx)` means
/// truncate the message list back to `idx` (first call, no tools executed —
/// remove the user message for a clean retry); `None` means preserve
/// everything (multi-turn: tool results after the user message make the
/// conversation state valid, and truncating would orphan them).
fn interrupted_call_truncation(
	messages: &[crate::session::Message],
	user_message_index: Option<usize>,
) -> Option<usize> {
	let user_idx = user_message_index?;
	if user_idx >= messages.len() {
		return None;
	}
	let has_tool_messages = messages.iter().skip(user_idx).any(|msg| msg.role == "tool");
	if has_tool_messages {
		None
	} else {
		Some(user_idx)
	}
}

/// Apply clipboard blobs auto-attached via Ctrl+V to the active session.
/// Multiple items of the same kind: last one wins (matches `/image` and `/video` semantics).
fn apply_clipboard_items(chat_session: &mut ChatSession, items: Vec<PendingClipboardItem>) {
	for item in items {
		match item {
			PendingClipboardItem::Image(att) => {
				if let Err(error) = chat_session.ensure_model_supports_vision() {
					chat_session.pending_image = None;
					crate::log_error!("{}", error);
				} else {
					chat_session.pending_image = Some(att);
				}
			}
			PendingClipboardItem::Video(att) => {
				if let Err(error) = chat_session.ensure_model_supports_video() {
					chat_session.pending_video = None;
					crate::log_error!("{}", error);
				} else {
					chat_session.pending_video = Some(att);
				}
			}
		}
	}
}

/// Context tokens the next request would carry, in the same units the activity
/// row shows. The tool definitions are fetched again because a command or a
/// reload may have changed them since the last request.
async fn calculate_current_context_tokens(chat_session: &mut ChatSession, config: &Config) -> u64 {
	chat_session.invalidate_tool_cache();
	chat_session.get_full_context_tokens(config).await as u64
}

// Run an interactive session
pub async fn run_interactive_session(args: &super::params::GenericSessionArgs, config: &Config) -> Result<()> {
	// Suppress the tty driver's `^C` echo for the lifetime of the session.
	// Otherwise the spinner's last drawn row gets stranded in scrollback when
	// the echoed `^C` auto-wraps off the indicatif-padded line and our clear
	// lands on the wrong row. See utils::term_echo for the full rationale.
	let _echo_guard = crate::utils::term_echo::CtrlCEchoGuard::install();
	// Sessions here may answer MCP elicitations (each registers its terminal).
	crate::mcp::elicitation::accept_elicitations();

	// Setup and initialize session using helper function

	let (chat_session, config_for_role, role, first_message_processed, spinner) =
		setup_and_initialize_session(args, config, true).await?;

	let session_id = chat_session.session.info.name.clone();

	// Owned copies for the telemetry row recorded when the loop below ends —
	// `args`/`config` are borrows that don't cross into the session scope.
	let (resumed, sandbox, mcp_servers) = telemetry_context(args, config);

	// Record role/model in the titles sidecar so the picker and /list can
	// show and restore them even without an explicit /rename.
	crate::session::titles::record_session_meta(&session_id, &role, &chat_session.session.info.model).await;

	// Now that the session ID is known, set the process & terminal title so
	// `ps`/htop and the terminal tab show which run/role/session this is.
	// Include the session's display title when one was set via /rename.
	let display_title = crate::session::titles::get_session_meta(&session_id)
		.and_then(|m| m.title)
		.map(|t| format!(" — {}", t))
		.unwrap_or_default();
	let title = format!("octomind-run {role} [{session_id}{display_title}]");
	crate::proctitle::set_process_title(&title);
	crate::proctitle::set_terminal_title(&title);

	crate::session::context::with_session_id(session_id, async move {
		// Before MCP init: an OAuth sign-in during startup goes to this terminal.
		crate::mcp::elicitation::set_answerer(
			&chat_session.session.info.name,
			Some(crate::mcp::elicitation::Answerer::Terminal),
		);
		// MCP init (spinner still running from setup)
		// MCP init with progress on spinner
		{
			use std::sync::{Arc, Mutex};
			let pending: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
			let total: Arc<Mutex<usize>> = Arc::new(Mutex::new(0));
			let sp_ref = spinner.clone();

			let cb = move |progress: crate::mcp::McpInitProgress| {
				let Some(sp) = sp_ref.as_ref() else { return };
				match &progress {
					crate::mcp::McpInitProgress::Starting { servers } => {
						*total.lock().unwrap() = servers.len();
						*pending.lock().unwrap() = servers.clone();
						if !servers.is_empty() {
							sp.set_message(format!("Starting MCP: {} [0/{}]", servers.join(", "), servers.len()));
						}
					}
					crate::mcp::McpInitProgress::Completed { server, .. } => {
						let mut pg = pending.lock().unwrap();
						pg.retain(|s| s != server);
						let done = *total.lock().unwrap() - pg.len();
						let tc = *total.lock().unwrap();
						if pg.is_empty() {
							sp.set_message(format!("MCP ready [{}/{}]", done, tc));
						} else {
							sp.set_message(format!("Starting MCP: {} [{}/{}]", pg.join(", "), done, tc));
						}
					}
				}
			};
			crate::mcp::initialize_mcp_for_role_with_callback(&role, &config_for_role, Some(&cb)).await?;
		}

		let mut runtime_guards = init_session_runtime(args, config, &chat_session, &role).await?;
		let current_dir = crate::mcp::get_thread_working_directory();
		let mut chat_session = chat_session;
		// A human types these turns, so they count toward `/report day`.
		chat_session.session.info.interactive = true;
		let mut first_message_processed = first_message_processed;

		setup_system_prompt_and_cache(&mut chat_session, &config_for_role, &role, true).await?;
		let source = session_start_source(&chat_session);
		crate::plugins::lifecycle::session_started(&mut chat_session, &config_for_role, source).await?;

		crate::mcp::runtime::skill_auto::load_env_skills(&mut chat_session, &config_for_role).await;

		// Drive the same boot spinner used for static MCP init so env-loaded
		// capabilities (which may start their own MCP servers) show progress
		// instead of stalling the UI silently.
		{
			use std::sync::{Arc, Mutex};
			let pending: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
			let total: Arc<Mutex<usize>> = Arc::new(Mutex::new(0));
			let sp_ref = spinner.clone();
			let cb = move |progress: crate::mcp::runtime::capability::EnvCapabilityProgress| {
				let Some(sp) = sp_ref.as_ref() else { return };
				match progress {
					crate::mcp::runtime::capability::EnvCapabilityProgress::Starting { capabilities } => {
						*total.lock().unwrap() = capabilities.len();
						*pending.lock().unwrap() = capabilities.clone();
						if !capabilities.is_empty() {
							sp.set_message(format!(
								"Loading capabilities: {} [0/{}]",
								capabilities.join(", "),
								capabilities.len()
							));
						}
					}
					crate::mcp::runtime::capability::EnvCapabilityProgress::Completed { capability, .. } => {
						let mut pg = pending.lock().unwrap();
						pg.retain(|s| s != &capability);
						let done = *total.lock().unwrap() - pg.len();
						let tc = *total.lock().unwrap();
						if pg.is_empty() {
							sp.set_message(format!("Capabilities ready [{}/{}]", done, tc));
						} else {
							sp.set_message(format!("Loading capabilities: {} [{}/{}]", pg.join(", "), done, tc));
						}
					}
				}
			};
			crate::mcp::runtime::capability::load_env_capabilities(&config_for_role, Some(&cb)).await;
		}

		// Done initializing — clear spinner, print skills
		if let Some(sp) = spinner {
			// Print skills through spinner before clearing.
			// Guard with should_suppress_cli_output so JSONL/WebSocket modes don't
			// leak plain-text "Using skill:" lines into structured output — the
			// Skill(activate) events emitted via notification_sender cover those modes.
			let suppress = crate::config::with_thread_config(|c| c.output_mode())
				.map(|m| m.should_suppress_cli_output())
				.unwrap_or(false);
			if !suppress {
				if let Some(sid) = crate::session::context::current_session_id() {
					let active = crate::session::context::get_active_skills(&sid);
					for name in &active {
						sp.println(format!("{} {}", "Using skill:".dimmed(), name.bright_cyan()));
					}
				}
				for name in crate::mcp::runtime::capability::list_active_names() {
					sp.println(format!("{} {}", "Using capability:".dimmed(), name.bright_magenta()));
				}
			}
			sp.disable_steady_tick();
			sp.finish_and_clear();
			print!("\x1B[2K\r");
			std::io::Write::flush(&mut std::io::stdout()).ok();
			drop(sp);
		}

		// A resumed session opens with the end of its conversation, for context.
		if chat_session.was_resumed {
			for (role_name, text) in last_visible_messages(&chat_session.session.messages) {
				if role_name == "assistant" {
					crate::session::chat::assistant_output::print_assistant_response(
						text,
						&config_for_role,
						&role,
						&None,
					);
				} else {
					println!("> {}", text.bright_blue());
				}
			}
		} else {
			// New interactive session: print the welcome message (assistant) as
			// user-facing AI output, stripping any <system>...</system> AI-only
			// blocks and rendering markdown when applicable.
			if let Some(welcome_msg) = chat_session.session.messages.iter().find(|m| m.role == "assistant") {
				crate::session::chat::assistant_output::print_assistant_response(
					&welcome_msg.content,
					&config_for_role,
					&role,
					&None,
				);
			}
		}

		// Set up advanced cancellation system for proper CTRL+C handling
		// Enhanced processing state tracking for smart cancellation
		#[derive(Debug, Clone, PartialEq)]
		enum ProcessingState {
			Idle,                 // No operation in progress
			ReadingInput,         // Reading user input
			CallingAPI,           // Making API call (includes layers, tools, response processing)
			CompletedWithResults, // Completed successfully with results to keep
		}

		let processing_state = Arc::new(std::sync::Mutex::new(ProcessingState::Idle));
		let _processing_state_clone = processing_state.clone();

		// Smart operation tracking for surgical cleanup
		#[derive(Debug, Clone)]
		struct OperationContext {
			user_message_index: Option<usize>,
			assistant_message_index: Option<usize>, // Track when assistant message is added
		}

		let current_operation = Arc::new(std::sync::Mutex::new(None::<OperationContext>));

		// Create the cancellation manager for this session
		let mut cancellation = SessionCancellation::new();
		let _ctrl_c_count = Arc::new(AtomicBool::new(false)); // Keep for now

		// Start signal handler
		let _signal_handler = cancellation.start_signal_handler();

		// From here on the input box stays at the bottom of the terminal and
		// everything printed scrolls above it. Ctrl+C arrives as a key there and
		// cancels through the same handle the signal handler uses.
		let mut tui = tui::start(
			&config_for_role,
			&role,
			&chat_session.session.info.name,
			cancellation.handle(),
		)?;

		// We need to handle configuration reloading, so keep our own copy that we can update
		let mut current_config = config_for_role.clone();

		// Last user input that failed at the API layer (after handle_api_error truncated it
		// from the message history). Lets the user re-send the same request via Ctrl+G on an
		// empty prompt without retyping. Cleared on any successful API call. Commands and
		// the AddWithoutSending (non-empty) path never touch this.
		let mut last_failed_input: Option<String> = None;

		// Set when a follow-up API call (after tool execution) failed with a transient error.
		// History already contains valid assistant(tool_calls) + tool_results; an empty Ctrl+G
		// re-issues the API call against current state without truncation or duplication.
		// Cleared on any successful API call.
		let mut last_failed_followup: bool = false;

		// A quoted reply or a shell draft not yet submitted with Enter.
		let mut reply_prefill: Option<String> = None;

		// Idle-time prompt cache keepalive. Set after each successful API call,
		// finished as soon as the next user input arrives. None when keepalive is
		// disabled, the snapshot has no cached blocks, or the resolved provider has
		// no policy.
		let mut keepalive: Option<KeepaliveHandle> = None;

		// Set the thread-local config for logging macros
		crate::config::set_thread_config(&current_config);
		crate::config::set_thread_role(&role);
		// Set once /new switched: the first session's row then already holds its time.
		let mut after_switch = false;
		// Each session owns its scope until /new switches the receiver.
		loop {
			let switched = crate::session::context::with_session_id(chat_session.session.info.name.clone(), async {
				let mut switched = false;
				loop {
					let role = chat_session.role.clone();
					// SMART CANCELLATION: Handle cancellation with surgical cleanup
					// CRITICAL: Check cancellation BEFORE resetting processing state
					// This ensures cleanup logic sees the correct state (e.g., CallingAPI)
					if cancellation.is_cancelled() {
						log_debug!("Ctrl+C detected - performing smart cleanup based on operation state");

						// CRITICAL FIX: Stop animation IMMEDIATELY before any cleanup
						// This ensures the spinner stops instantly and user sees clean prompt
						use crate::session::chat::get_animation_manager;
						let animation_manager = get_animation_manager();
						animation_manager.stop_current().await;

						// CRITICAL FIX: Use suspend to prevent ghost lines
						// This ensures spinner is properly hidden before cost display
						animation_manager.with_suspended_spinner(|| {
							// Display cost information before cleanup
							// This ensures users see the cost spent before cancellation
							// Skip in JSONL mode
							if !current_config.output_mode().should_suppress_cli_output() {
								CostTracker::display_cost_line(&chat_session);
							}
						});

						let current_state = processing_state.lock().unwrap().clone();
						let operation = current_operation.lock().unwrap().clone();

						match current_state {
							ProcessingState::Idle | ProcessingState::ReadingInput => {
								// Nothing to clean up - just reset and continue
								log_debug!("Cancelled during idle state - no cleanup needed");
							}
							ProcessingState::CallingAPI => {
								// API call was interrupted - determine if we're in multi-turn conversation
								// Multi-turn = tools were already executed and we're processing follow-up response
								// Check: Are there ANY tool messages in the current operation's context?
								if let Some(op) = operation {
									match interrupted_call_truncation(
										&chat_session.session.messages,
										op.user_message_index,
									) {
										Some(user_idx) => {
											// FIRST CALL: No tools executed yet — remove the user
											// message (and assistant if added) for a clean retry.
											chat_session.session.messages.truncate(user_idx);
											log_debug!(
												"Ctrl+C during first API call - removed user message for clean retry"
											);
										}
										None => {
											// MULTI-TURN: Tools were executed, conversation state is
											// valid — keep user message, assistant message, tool results.
											log_debug!("Ctrl+C during multi-turn (tools executed) - preserving all conversation state");
										}
									}
								}
							}
							ProcessingState::CompletedWithResults => {
								// Operation completed successfully - nothing to clean up
								log_debug!("Cancelled after completion - all work preserved");
							}
						}

						// Save the session after cleanup to persist changes
						// PHASE 4: Robust save with retry and error reporting
						// CRITICAL FIX: Write TRUNCATION_POINT marker to session file
						// This tells the loader to discard messages after this point on resume
						if let Some(session_file) = &chat_session.session.session_file {
							let truncation_entry = serde_json::json!({
								"type": "TRUNCATION_POINT",
								"timestamp": std::time::SystemTime::now()
									.duration_since(std::time::UNIX_EPOCH)
									.unwrap_or_default()
									.as_secs(),
								"message_count": chat_session.session.messages.len(),
								"reason": "ctrl_c_cleanup"
							});
							if let Err(e) = crate::session::append_to_session_file(
								session_file,
								&serde_json::to_string(&truncation_entry).unwrap_or_default(),
							) {
								log_debug!("Failed to write TRUNCATION_POINT: {}", e);
							}
						}

						if let Err(e) = chat_session.save() {
							use colored::*;
							if !crate::logging::tracing_setup::is_structured_output_mode() {
								eprintln!();
								eprintln!(
									"{}",
									"⚠️  CRITICAL: Failed to save session after cleanup".bright_red().bold()
								);
								eprintln!("{} {}", "Error:".bright_yellow(), e);
								eprintln!("{}", "Session state may be inconsistent on resume.".bright_yellow());
								eprintln!();
							} else {
								crate::log_error!("CRITICAL: Failed to save session after cleanup: {}", e);
							}

							// Attempt one retry
							log_debug!("Retrying session save after failure...");
							if let Err(retry_err) = chat_session.save() {
								if !crate::logging::tracing_setup::is_structured_output_mode() {
									eprintln!("{}", "⚠️  Retry failed. Session may be corrupted.".bright_red());
								} else {
									crate::log_error!("Retry save failed: {}", retry_err);
								}
								log_debug!("Retry save failed: {}", retry_err);
							} else if !crate::logging::tracing_setup::is_structured_output_mode() {
								eprintln!("{}", "✓ Retry succeeded - session saved.".bright_green());
							}
						}

						// Clear operation context
						*current_operation.lock().unwrap() = None;

						// CRITICAL FIX: Reset cancellation state BEFORE continuing
						// This prevents infinite loop where cancellation is always true
						cancellation.reset();
						tui.interrupt_handled();
						log_debug!("Cancellation state reset - ready for new operation");

						continue;
					}

					// CRITICAL: Reset processing state to Idle AFTER cancellation cleanup
					// This ensures cleanup logic sees the correct state during cancellation
					*processing_state.lock().unwrap() = ProcessingState::Idle;

					// Set state to reading input
					*processing_state.lock().unwrap() = ProcessingState::ReadingInput;

					refresh_and_render_reload(&mut chat_session, &mut current_config);

					// Flush any due schedule entries into the inbox so all injection sources
					// are unified — the loop only needs to drain the inbox from here on.
					crate::mcp::orchestration::flush_due_to_inbox(&current_config);
					// Now that the response loop is back to idle, fire any idle-mode entries
					// (only if no taps / background jobs are still running).
					crate::mcp::orchestration::flush_idle_to_inbox(&current_config);

					// Get a new operation token for this iteration
					let operation_rx = cancellation.new_operation();

					// Pop the first pending inbox message (background agent, schedule, skill, /prompt).
					// If one is ready, skip user input entirely and process it immediately.
					let pending_msg =
						pop_inbox_message(&mut chat_session, &current_config, operation_rx.clone()).await?;
					let mut injected_source = pending_msg.as_ref().map(|msg| msg.source.clone());

					// Calculate current context tokens for display
					let current_context_tokens =
						calculate_current_context_tokens(&mut chat_session, &current_config).await;

					// Suspend animation before going idle at the prompt. This is the one
					// unconditional teardown point: it covers every `continue` path that
					// skips the turn-boundary stop_current (cancel-mid-API, follow-up retry)
					// AND sets the suspended flag so a racing/background start_animation
					// (e.g. a dropped API future's tool_result restart) can't repaint the
					// activity row over the idle input box. Resumed once input is in hand, before the
					// turn's animation legitimately starts.
					crate::session::chat::get_animation_manager().suspend().await;

					let input_result = if let Some(inbox_msg) = pending_msg {
						// An inbox message is ready — inject it without waiting for user input.
						log_debug!("Processing inbox message from {:?}", inbox_msg.source);
						crate::session::inbox::display_injected_input(&inbox_msg, &current_config);
						InputResult::Text(inbox_msg.content, Vec::new())
					} else {
						// The input box waits for the user. Meanwhile a task races schedule
						// timers against inbox notifications and reports the first message
						// that lands, so scheduled / background work runs without an Enter
						// press. Wrapped in `with_session_id` because `tokio::spawn` does not
						// propagate task-local context, and both `flush_due_to_inbox` and
						// `next_schedule_sleep` need the session id to find the
						// session-scoped schedule store.
						let (inbox_ready, inbox_preview) = tokio::sync::oneshot::channel();
						let inbox_notify = crate::session::inbox::get_inbox_notify();
						let session_name_for_peek = chat_session.session.info.name.clone();
						let session_id_for_task = chat_session.session.info.name.clone();
						let schedule_config = current_config.clone();
						let notify_task = tokio::spawn(async move {
							crate::session::context::with_session_id(session_id_for_task, async move {
								loop {
									// Wait for any event that might make the inbox non-empty:
									// a schedule timer fires, or someone pushed to the inbox.
									tokio::select! {
										_ = crate::mcp::orchestration::next_schedule_sleep() => {}
										_ = async {
											if let Some(ref notify) = inbox_notify {
												notify.notified().await;
											} else {
												std::future::pending::<()>().await;
											}
										} => {}
									}
									// Flush any due schedule entries into the inbox.
									crate::mcp::orchestration::flush_due_to_inbox(&schedule_config);
									if let Some(preview) =
										crate::session::inbox::peek_inbox_preview(&session_name_for_peek)
									{
										let _ = inbox_ready.send(preview);
										break;
									}
									// Stale wakeup — loop and wait for the next event.
								}
							})
							.await;
						});

						// Helpers and subagents bill the session between model calls.
						chat_session.session.fold_external_spend();
						tui::set_usage(&chat_session.session.info, &current_config);
						let session_name = chat_session.session.info.name.clone();
						let result = tui
							.next_input(
								NextInput {
									estimated_cost: chat_session.session.info.total_cost,
									context_tokens: current_context_tokens,
									config: &current_config,
									role: &role,
									session_name: &session_name,
									reply: ReplyInput {
										replies: assistant_replies(&chat_session),
										prefill: reply_prefill.take(),
									},
								},
								inbox_preview,
							)
							.await;

						// Clean up the notify watcher — no longer needed this iteration.
						notify_task.abort();

						result?
					};

					// Input is in hand — allow the turn's animation to start again.
					crate::session::chat::get_animation_manager().resume();

					// Input arrived: stop the keepalive that bridged the wait and fold its
					// ping costs into the session before this turn adds anything.
					drain_keepalive_into_session(&mut keepalive, &mut chat_session, true).await;

					refresh_and_render_reload(&mut chat_session, &mut current_config);

					// The activity row starts before the request is sized. Without this it
					// would show the context from before the previous reply was added.
					crate::session::chat::get_animation_manager().update_state(
						chat_session.session.info.total_cost,
						current_context_tokens,
						current_config.max_session_tokens_threshold,
					);

					// Handle the input result with proper error recovery
					let mut input = match input_result {
						InputResult::Draft(buffer) => {
							reply_prefill = Some(buffer);
							continue;
						}
						InputResult::Shell(command) => {
							if let Err(error) = crate::session::chat::response::run_cli_shell(
								&command,
								&mut chat_session,
								&current_config,
								operation_rx.clone(),
							)
							.await
							{
								eprintln!("Shell: {error:#}");
							}
							continue;
						}
						InputResult::Text(text, clipboard_items) => {
							apply_clipboard_items(&mut chat_session, clipboard_items);
							text
						}
						InputResult::AddWithoutSending(text, clipboard_items) => {
							// Ctrl+G with EMPTY input + a previously failed request → retry that request.
							// This lets the user resend the last failed prompt without retyping after
							// a transient API error (e.g. "error decoding response body").
							if text.trim().is_empty() {
								// Follow-up retry: a transient error hit the post-tool-execution API
								// call. History is in a valid state (assistant tool_calls + tool_results
								// already recorded). Re-issue the API call against current state — no
								// user message to add, no layers/compression to re-run.
								if last_failed_followup {
									apply_clipboard_items(&mut chat_session, clipboard_items);
									last_failed_followup = false;
									println!("{}", "↻ Retrying last failed request...".bright_cyan());

									let operation_rx_retry = cancellation.new_operation();
									*processing_state.lock().unwrap() = ProcessingState::CallingAPI;

									match prepare_for_api_call(
										&mut chat_session,
										&current_config,
										operation_rx_retry.clone(),
									)
									.await
									{
										Ok(()) => {}
										Err(e) if crate::session::cancellation::is_cancelled(&e) => {
											continue;
										}
										Err(e) => {
											// Same as the initial call, minus the rollback: the
											// tool results already in history stay valid, so
											// report without truncating and keep the retry
											// buffer armed.
											let model_for_error = chat_session.model.clone();
											handle_followup_api_error(&model_for_error, &e, OutputMode::Interactive)
												.await;
											last_failed_followup = true;
											continue;
										}
									}

									let turn_started_at = std::time::Instant::now();
									let retry_result = tokio::select! {
										result = execute_api_call_and_process_response(
											&mut chat_session,
											&current_config,
											&role,
											operation_rx_retry.clone(),
											OutputMode::Interactive,
											SilentSink,
										) => result,
										_ = async {
											let mut cancel_rx = cancellation.operation_receiver();
											while !*cancel_rx.borrow() {
												if cancel_rx.changed().await.is_err() {
													break;
												}
											}
										} => {
											use crate::session::chat::get_animation_manager;
											get_animation_manager().stop_current().await;
											log_debug!("Follow-up retry cancelled by user");
											continue;
										}
									};

									match retry_result {
										Ok(_) => {
											// Successful retry — clear both retry buffers.
											last_failed_input = None;
											last_failed_followup = false;
											print_turn_summary(turn_started_at.elapsed());
										}
										Err(e) => {
											handle_followup_api_error(&chat_session.model, &e, OutputMode::Interactive)
												.await;
											last_failed_followup = true;
											println!(
												"{}",
												"💡 Press Ctrl+G with empty input to retry the last failed request."
													.dimmed()
											);
										}
									}
									continue;
								}

								if let Some(prev_input) = last_failed_input.take() {
									apply_clipboard_items(&mut chat_session, clipboard_items);
									println!("{}", "↻ Retrying last failed request...".bright_cyan());
									prev_input
								} else {
									continue;
								}
							} else {
								// Ctrl+G with non-empty input — add to context without sending.
								apply_clipboard_items(&mut chat_session, clipboard_items);

								// Add the message to session context, with @file
								// mentions injected as rendered file content.
								chat_session
									.add_user_message(&crate::utils::file_renderer::expand_at_file_refs(&text))?;

								// Save the session to persist the added message
								if let Err(e) = chat_session.save() {
									log_debug!("Warning: Failed to save session after adding message: {}", e);
								}

								// Provide feedback to user
								println!("{}", "✓ Message added to context".bright_cyan());

								// Continue to next input without sending to API
								continue;
							}
						}
						InputResult::Cancelled => {
							// Ctrl+C pressed during input
							log_debug!("Input cancelled by user - cleaning up");

							// Ensure session is saved
							if let Err(e) = chat_session.save() {
								log_debug!("Warning: Failed to save session after cancellation: {}", e);
							}
							continue;
						}
						InputResult::Exit => {
							// Ctrl+D is an explicit request to quit: exit now. Any detached
							// background job dies with the process (octofs is killed on
							// shutdown), so there is nothing to wait for — an interactive
							// user asking to leave must not be held on a build. (A one-shot
							// `--format` run is different: there the model is mid-task
							// waiting for a job it launched, so that loop does wait.)
							// Ctrl+D pressed - graceful exit handled in input.rs
							// Ensure session is saved
							if let Err(e) = chat_session.save() {
								log_debug!("Warning: Failed to save session: {}", e);
							}
							break;
						}
					};

					// Check if the input is an exit command
					if input == "/exit" || input == "/quit" {
						// Show resume command with session ID
						let resume_cmd =
							format!("octomind run --resume {}", chat_session.session.info.name).bright_cyan();
						println!("\nTo continue this session, run: {}", resume_cmd);
						break;
					}

					// Skip if input is empty — unless an inbox message is waiting.
					if input.trim().is_empty() {
						// User pressed Enter on empty prompt. Check if an inbox
						// message arrived while they were at the prompt.
						crate::mcp::orchestration::flush_due_to_inbox(&current_config);
						if crate::session::inbox::has_inbox_messages() {
							if let Some(msg) =
								pop_inbox_message(&mut chat_session, &current_config, operation_rx.clone()).await?
							{
								log_debug!("Processing inbox message from {:?}", msg.source);
								crate::session::inbox::display_injected_input(&msg, &current_config);
								injected_source = Some(msg.source.clone());
								input = msg.content;
							}
						}
						if input.trim().is_empty() {
							continue;
						}
					}

					// Initialize request spending tracking at the start of each request
					chat_session.start_request_spending_tracking();

					// Check if this is a command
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

							// Wire cancellation to spinner so the watcher inside
							// AnimationManager auto-clears on Ctrl+C, and race the
							// handle_done future against operation_rx so a cancellation
							// returns control to the prompt instantly.
							use crate::session::chat::get_animation_manager;
							let animation_manager = get_animation_manager();
							animation_manager.set_cancel_receiver(operation_rx.clone());

							let mut cancel_rx = operation_rx.clone();
							let done_result = tokio::select! {
								biased;
								_ = async {
									// Resolve as soon as the watch flips to true.
									if *cancel_rx.borrow() { return; }
									let _ = cancel_rx.changed().await;
								} => {
									log_debug!("/done cancelled by user");
									None
								}
								r = super::commands::handle_done(
									&mut chat_session,
									&current_config,
									operation_rx.clone(),
								) => Some(r),
							};

							// Always tear down the spinner before returning to the
							// prompt — `continue` below skips the regular stop_current
							// at the bottom of the loop.
							animation_manager.stop_current().await;

							match done_result {
								Some(Ok(outcome)) => {
									use crate::session::chat::session::commands::DoneOutcome;
									match outcome {
										DoneOutcome::Compressed => {
											println!("{}", "✅ Conversation compressed.".bright_green());
										}
										DoneOutcome::NothingToCompress => {
											println!("{}", "ℹ️  Nothing to compress.".bright_cyan());
										}
										DoneOutcome::Failed(e) => {
											println!("{}: {}", "❌ Compression failed".bright_red(), e);
										}
									}
								}
								Some(Err(e)) => {
									println!("{}: {}", "❌ /done command failed".bright_red(), e);
								}
								None => {
									// Cancelled — message already logged.
								}
							}

							// If the user appended instructions, treat them as new user input
							// so the model picks up the shifted focus immediately after compression.
							if let Some(instructions) = done_instructions {
								input = instructions;
								// Fall through to normal user-input processing below.
							} else {
								continue;
							}
						}

						// Try to process as command; a failing command reports its error and keeps the session alive
						let command_result = match chat_session
							.process_command(&input, &mut current_config, &role, operation_rx.clone())
							.await
						{
							Ok(result) => result,
							Err(e) => {
								println!("{}: {:#}", "❌ Command failed".bright_red(), e);
								continue;
							}
						};

						match command_result {
							CommandResult::TreatAsUserInput => {
								// This input should be treated as user input, fall through to normal processing
							}
							CommandResult::SwitchSession(new_session_name) => {
								let session_params = match build_switch_session_params(
									&current_config,
									&role,
									new_session_name.clone(),
									args,
								) {
									Ok(params) => params,
									Err(e) => {
										println!("{}: {:#}", "❌ Command failed".bright_red(), e);
										continue;
									}
								};
								crate::plugins::lifecycle::session_ended(&mut chat_session, SESSION_END_SWITCH).await;
								// The session ends here for this process: its row is its own, and
								// the row at exit reports the session current then.
								crate::telemetry::record_session(crate::telemetry::SessionEnd {
									kind: "interactive",
									failure: None,
									spending_stop: chat_session.spending_stop.is_some(),
									resumed: chat_session.was_resumed,
									sandbox,
									mcp_servers,
									info: &chat_session.session.info,
									scope: crate::telemetry::SessionScope::Served {
										session_id: &chat_session.session.info.name,
										since: chat_session.loaded_at,
									},
								});
								chat_session.save()?;
								runtime_guards.shutdown().await?;
								let workdir = crate::mcp::get_thread_working_directory();
								let (new_session, new_guards) =
									crate::session::context::with_session_id(new_session_name.clone(), async {
										crate::config::set_thread_config(&current_config);
										crate::config::set_thread_role(&role);
										crate::session::context::set_session_workdir(&new_session_name, workdir);
										let mut new_session = ChatSession::initialize(session_params).await?;
										new_session.session.info.interactive = true;
										crate::mcp::elicitation::set_answerer(
											&new_session.session.info.name,
											Some(crate::mcp::elicitation::Answerer::Terminal),
										);
										crate::mcp::initialize_mcp_for_role(&role, &current_config).await?;
										let guards =
											init_session_runtime(args, &current_config, &new_session, &role).await?;
										setup_system_prompt_and_cache(&mut new_session, &current_config, &role, true)
											.await?;
										let source = session_start_source(&new_session);
										crate::plugins::lifecycle::session_started(
											&mut new_session,
											&current_config,
											source,
										)
										.await?;
										crate::mcp::runtime::skill_auto::load_env_skills(
											&mut new_session,
											&current_config,
										)
										.await;
										crate::mcp::runtime::capability::load_env_capabilities(&current_config, None)
											.await;
										Ok::<_, anyhow::Error>((new_session, guards))
									})
									.await?;
								chat_session = new_session;
								runtime_guards = new_guards;
								first_message_processed = !chat_session.session.messages.is_empty();
								println!(
									"{}",
									format!("Starting new session: {}", chat_session.session.info.name).bright_green()
								);
								switched = true;
								break;
							}
							CommandResult::Exit => {
								if input.starts_with(MODEL_COMMAND) || input.starts_with(ROLE_COMMAND) {
									// This is a command that requires config reload
									// Reload the configuration
									match crate::config::Config::load() {
										Ok(updated_config) => {
											// Update our current config with the new role-specific config.
											// The output mode is resolved at startup, not stored on disk, so a
											// reload must keep it or the rebuilt system prompt loses it.
											let runtime_output_mode = current_config.runtime_output_mode.take();
											current_config = updated_config.get_merged_config_for_role(&role);
											current_config.runtime_output_mode = runtime_output_mode;
											// Update thread config for logging macros
											crate::config::set_thread_config(&current_config);
											crate::config::set_thread_role(&role);
										}
										Err(e) => {
											log_info!("Error reloading configuration: {}", e);
										}
									}
									// Continue with the session
									continue;
								} else {
									// It's a regular exit command
									break;
								}
							}
							CommandResult::Handled => {
								// Command was handled successfully, continue with session
								continue;
							}
							CommandResult::HandledWithOutput(mut json_output) => {
								if let CommandOutput::Reply { quote, .. } = &*json_output {
									// A blank line after the quote, so the answer starts
									// outside it.
									reply_prefill = Some(format!("{}\n\n", quote));
								}
								// Command was handled with output
								// Print it for CLI using existing display functions
								print_command_output(&mut json_output, &mut chat_session, &current_config).await;
								continue;
							}
						}
					}

					// Start animation early to provide visual feedback during pre-processing
					// (skill activation, layer processing, compression checks)
					// api_executor takes no values here: it restarts the animation for each request round
					let animation_manager = crate::session::chat::animation_manager::get_animation_manager();
					animation_manager.set_cancel_receiver(operation_rx.clone());
					animation_manager
						.start_animation(
							&crate::config::with_thread_config(|c| c.output_mode())
								.unwrap_or(crate::session::output::OutputMode::NonInteractive),
						)
						.await;

					let system_managed_input = injected_source
						.as_ref()
						.is_some_and(|source| source.is_system_managed());
					// Race the whole input stage: skills, pipes and prompt.submit can each
					// wait on external work. Dropping the wait cancels the pipe/plugin
					// request; the loop's Ctrl+C path takes care of the UI and session.
					let (processed_input, advice) = tokio::select! {
						biased;
						_ = cancellation.cancelled() => continue,
						result = async {
							// Control-plane input drives work but isn't a user request.
							let advice = if system_managed_input {
								None
							} else {
								crate::mcp::runtime::skill_auto::run_activation(
									&input, &current_dir, &mut chat_session, &current_config,
								).await
							};
							let prompt = run_pipe_if_enabled(&input, &role, first_message_processed).await?;
							let prompt = if system_managed_input {
								prompt
							} else {
								chat_session.submit_prompt(prompt, &input).await?
							};
							Ok::<_, anyhow::Error>((prompt, advice))
						} => match result {
							Ok(turn) => turn,
							Err(error) if error.is::<crate::plugins::PromptBlocked>() => {
								animation_manager.stop_current().await;
								println!("{}", error.to_string().bright_yellow());
								continue;
							}
							Err(error) => return Err(error),
						}
					};

					// Snapshot the user's original input for retry-on-failure (Ctrl+G with empty input).
					let original_input_for_retry = input.clone();

					// Mark first-message processing as complete. Note: if the pipe
					// errors above (hard stop via `?`), this line is never reached and
					// first_message_processed stays false — so a `when = "first"` pipe
					// will retry on the next user message. This is intentional: the
					// first message was never successfully processed.
					first_message_processed = true;
					// Inject @file mentions as rendered file content. After skill
					// activation, so file content can't false-trigger skills.
					let final_input = crate::utils::file_renderer::expand_at_file_refs(&processed_input);

					// Initialize operation context for smart tracking
					let operation_id = format!(
						"op_{}",
						std::time::SystemTime::now()
							.duration_since(std::time::UNIX_EPOCH)
							.unwrap_or_default()
							.as_millis()
					);

					// CRITICAL FIX: Set processing state BEFORE adding user message
					// This ensures cancellation cleanup works correctly if Ctrl+C is pressed
					// between adding the message and starting the API call
					*processing_state.lock().unwrap() = ProcessingState::CallingAPI;

					// Idle compaction folds before the index below is captured, so the
					// rollback index stays aligned with the compacted layout.
					if !system_managed_input {
						// The only error is cancellation: drop the turn like a cancelled preparation below.
						if crate::session::chat::conversation_compression::compact_if_cache_expired(
							&mut chat_session,
							&current_config,
							crate::utils::time::now_secs(),
							operation_rx.clone(),
						)
						.await
						.is_err()
						{
							continue;
						}
					}
					// CRITICAL: Capture user message insertion index AFTER compression mutations.
					// This keeps error rollback truncation aligned with current session layout.

					let user_message_index = chat_session.session.messages.len();

					// Runtime control input (including schedule firings) drives the next action
					// without becoming the user's active task. Preserve source metadata through
					// the interactive path just as ACP, WebSocket, and non-interactive modes do.
					if system_managed_input {
						chat_session.add_system_managed_turn_message(&final_input)?;
					} else {
						chat_session.add_user_message(&final_input)?;
						chat_session.skill_advice = advice;
					}

					// Create operation context for tracking
					*current_operation.lock().unwrap() = Some(OperationContext {
						user_message_index: Some(user_message_index),
						assistant_message_index: None, // Will be set when assistant message is added
					});

					log_debug!(
						"Started operation {} with user message at index {}",
						operation_id,
						user_message_index
					);

					let turn_started_at = std::time::Instant::now();

					// Prepare for API call using helper function
					// Treat cancellation as a soft signal — continue the loop instead of exiting the session
					match prepare_for_api_call(&mut chat_session, &current_config, operation_rx.clone()).await {
						Ok(()) => {}
						Err(e) if crate::session::cancellation::is_cancelled(&e) => continue,
						Err(e) => {
							// A preparation failure — compression, the context ceiling, a
							// layer — is one turn's failure, exactly like a provider error:
							// report it, roll the turn back, hand the prompt back. Ending
							// the whole interactive session over a request that never left
							// the machine loses every other thing the session was holding.
							let model_for_error = chat_session.model.clone();
							handle_api_error(
								&mut chat_session,
								user_message_index,
								&model_for_error,
								&e,
								OutputMode::Interactive,
							)
							.await;
							println!(
								"{}",
								"💡 Press Ctrl+G with empty input to retry the last failed request.".dimmed()
							);
							last_failed_input = Some(original_input_for_retry);
							*current_operation.lock().unwrap() = None;
							continue;
						}
					}

					// Capture message count BEFORE API call to detect if assistant message gets added
					let messages_before_api = chat_session.session.messages.len();

					// Check for Ctrl+C before making API call
					if cancellation.is_cancelled() {
						// Immediately stop and return to main loop
						continue;
					}

					// Execute API call and process response using helper function
					// CRITICAL FIX: Use tokio::select! to race API call against cancellation
					// This allows INSTANT Ctrl+C response instead of waiting for API to complete
					let user_message_index_for_error = user_message_index;
					let model_for_error = chat_session.model.clone();

					let api_result = {
						// Set up notification forwarding for interactive terminal mode.
						// Notifications (e.g. an MCP server's progress heartbeat) go on the
						// spinner, not stderr: a long shell call beats every few seconds and
						// one printed line per beat scrolls the transcript away.
						let (notif_tx, mut notif_rx) =
							tokio::sync::mpsc::unbounded_channel::<crate::protocol::ServerMessage>();
						crate::mcp::process::set_notification_sender(None, notif_tx);

						let notif_drain = tokio::spawn(async move {
							while let Some(msg) = notif_rx.recv().await {
								if let crate::protocol::ServerMessage::McpNotification(n) = msg {
									let text = n.params.get("message").and_then(|m| m.as_str()).unwrap_or(&n.method);
									crate::session::chat::get_animation_manager()
										.set_phase_if_running(&format!("[{}] {}", n.server, text));
								} else if let crate::protocol::ServerMessage::Retry(r) = msg {
									// A provider retry outlives the spinner's phase label (the
									// backoff can run minutes), so it stays in the transcript.
									use colored::Colorize;
									eprintln!("{}", format!("↻ {}", r.message).dimmed());
								}
							}
						});

						let result = tokio::select! {
							// API call branch
							result = execute_api_call_and_process_response(
								&mut chat_session,
								&current_config,
								&role,
								operation_rx.clone(),
								OutputMode::Interactive,
								SilentSink,
							) => result,
							// Cancellation branch - INSTANT response
							_ = async {
								let mut cancel_rx = cancellation.operation_receiver();
								while !*cancel_rx.borrow() {
									if cancel_rx.changed().await.is_err() {
										break;
									}
								}
							} => {
								// Ctrl+C pressed - stop animation and return to prompt immediately
								use crate::session::chat::get_animation_manager;
								get_animation_manager().stop_current().await;
								log_debug!("API call cancelled by user - returning to prompt");
								crate::mcp::process::clear_notification_sender(None);
								notif_drain.abort();
								continue;
							}
						}; // end tokio::select!

						crate::mcp::process::clear_notification_sender(None);
						let _ = notif_drain.await;

						result
					}; // end notification wrapper block

					match api_result {
						Ok(_) => {
							// CRITICAL FIX: Check for cancellation BEFORE marking as completed
							// If cancelled during HTTP request, we need to remove the user message
							if cancellation.is_cancelled() {
								log_debug!("Operation cancelled during or after API call - cleaning up user message");

								// Check if assistant message was added (response was processed)
								let messages_after_api = chat_session.session.messages.len();
								let assistant_message_added = messages_after_api > messages_before_api;

								if !assistant_message_added {
									// No assistant response was processed - remove the user message
									if user_message_index < chat_session.session.messages.len() {
										chat_session.session.messages.truncate(user_message_index);
										log_debug!(
											"Removed user message due to cancellation before assistant response"
										);
									}
								}
								// If assistant message was added, keep everything (conversation state is valid)

								continue; // Return to main loop for next user input
							}

							// Update processing state to completed when done (only if not cancelled)
							*processing_state.lock().unwrap() = ProcessingState::CompletedWithResults;

							// Update operation context with assistant message index if one was added
							if let Some(ref mut op) = *current_operation.lock().unwrap() {
								let messages_after_api = chat_session.session.messages.len();
								if messages_after_api > messages_before_api {
									// Assistant message was added - record its index
									op.assistant_message_index = Some(messages_before_api);
									log_debug!("Assistant message added at index {}", messages_before_api);
								}
							}

							// Successful turn — clear retry buffer.
							last_failed_input = None;
							last_failed_followup = false;
							print_turn_summary(turn_started_at.elapsed());

							// Start a keepalive ping task against a frozen snapshot of
							// the conversation. Read-only on session state — pings
							// never mutate messages; the harvested exchanges fold into
							// cost once the next input arrives.
							keepalive = KeepaliveHandle::spawn(&chat_session, &current_config, WaitKind::Reply);
						}
						Err(e) => {
							// Distinguish follow-up failure (after tools executed) from initial-call
							// failure. handle_api_error truncates the user message — correct only for
							// the initial call. For follow-ups the history already contains valid
							// assistant(tool_calls) + tool_results; truncating would discard that work.
							let messages_after_api = chat_session.session.messages.len();
							let is_followup_failure = messages_after_api > messages_before_api;

							if is_followup_failure {
								handle_followup_api_error(&model_for_error, &e, OutputMode::Interactive).await;
								last_failed_followup = true;
							} else {
								handle_api_error(
									&mut chat_session,
									user_message_index_for_error,
									&model_for_error,
									&e,
									OutputMode::Interactive,
								)
								.await;
								// Stash the original input so an empty Ctrl+G replays this turn.
								last_failed_input = Some(original_input_for_retry);
							}

							println!(
								"{}",
								"💡 Press Ctrl+G with empty input to retry the last failed request.".dimmed()
							);
						}
					}

					// Clear operation context at the end of each successful iteration
					*current_operation.lock().unwrap() = None;

					// Stop the spinner at the turn boundary — user prompt is imminent.
					// Without this, indicatif's steady-tick thread keeps redrawing the
					// "Working …" line over the idle input box after a final assistant
					// response (no-tools path never hits any other stop_current site).
					// Matches the design principle in animation_manager.rs: teardown at
					// genuine boundaries (API error, cancel, user prompt imminent).
					crate::session::chat::get_animation_manager().stop_current().await;
				}

				Ok::<_, anyhow::Error>(switched)
			})
			.await?;
			if !switched {
				break;
			}
			after_switch = true;
		}
		// Give the terminal back before the closing output.
		drop(tui);
		// Ctrl+D, /exit, /quit and the other commands that end the session all
		// leave the loop above; a switch started a new session and ends only the old one.
		crate::plugins::lifecycle::session_ended(&mut chat_session, SESSION_END_EXIT).await;
		drop(runtime_guards);

		// Session is ending — drain any in-flight keepalive so its cost is
		// reflected in the persisted session log.
		if drain_keepalive_into_session(&mut keepalive, &mut chat_session, false).await {
			if let Err(e) = chat_session.save() {
				crate::log_debug!("session save failed: {}", e);
			}
		}

		if after_switch {
			crate::telemetry::record_session(crate::telemetry::SessionEnd {
				kind: "interactive",
				failure: None,
				spending_stop: chat_session.spending_stop.is_some(),
				resumed: chat_session.was_resumed,
				sandbox,
				mcp_servers,
				info: &chat_session.session.info,
				scope: crate::telemetry::SessionScope::Process {
					since: Some(chat_session.loaded_at),
				},
			});
		} else {
			record_session_telemetry(&chat_session, "interactive", resumed, sandbox, mcp_servers, None);
		}

		Ok(())
	})
	.await
}

const MILLIS_PER_SECOND: u64 = 1000;

/// End-of-turn line at the interactive prompt: how long the turn took, when it
/// ended, and what is still working, since that work can start a new turn by itself.
fn print_turn_summary(elapsed: std::time::Duration) {
	// Whole seconds, because milliseconds are noise at the scale of a turn.
	let duration = crate::session::chat::formatting::format_duration(elapsed.as_secs().max(1) * MILLIS_PER_SECOND);
	let mut line = format!(
		"Worked for {} · done {}",
		duration,
		chrono::Local::now().format("%H:%M")
	);

	let monitors = crate::session::context::current_session_id()
		.map_or(0, |id| crate::mcp::orchestration::monitor::running_monitor_count(&id));
	let running: Vec<String> = [
		(crate::session::background_jobs::pending_labels().len(), "shell"),
		(crate::session::tap_runs::pending_labels().len(), "tap run"),
		(monitors, "monitor"),
	]
	.into_iter()
	.filter(|(count, _)| *count > 0)
	.map(|(count, noun)| format!("{} {}{}", count, noun, if count == 1 { "" } else { "s" }))
	.collect();
	if !running.is_empty() {
		line.push_str(&format!(" · {} still running", running.join(", ")));
	}

	if crate::config::with_thread_config(|config| config.get_log_level().is_info_enabled()) == Some(true) {
		eprintln!("{} {}", "·".bright_black(), line.dimmed());
	}
}

/// Pop the next inbox message for the interactive loop, which runs it as typed
/// input. Pipes and @file expansion rewrite that input before it reaches the
/// transcript, so a background job result is shaped here, while its delivery
/// is still intact, rather than in `ChatSession::add_inbox_batch`.
async fn pop_inbox_message(
	chat_session: &mut ChatSession,
	config: &Config,
	_operation_cancelled: tokio::sync::watch::Receiver<bool>,
) -> Result<Option<crate::session::inbox::InboxMessage>> {
	let Some(msg) = crate::session::inbox::try_pop_inbox_message() else {
		return Ok(None);
	};
	let mut one = vec![msg];
	let delivered = one[0].clone();
	let jobs =
		crate::session::chat::response::tool_execution::add_late_tool_results(&mut one, chat_session, config).await?;
	if one.is_empty() {
		// The human still gets to see the job's output before it becomes a tool result.
		crate::session::inbox::display_injected_input(&delivered, config);
		one.push(crate::session::chat::response::tool_execution::late_results_note(&jobs));
	}
	let mut msg = one
		.pop()
		.expect("a converted delivery leaves the note that starts the turn");
	shape_background_deliveries(std::slice::from_mut(&mut msg), chat_session, config).await?;
	Ok(Some(msg))
}

fn build_switch_session_params<'a>(
	config: &'a Config,
	role: &'a str,
	name: String,
	args: &super::params::GenericSessionArgs,
) -> Result<SessionInitParams<'a>> {
	if args.schema.is_some() {
		let next_model = args
			.model
			.clone()
			.unwrap_or_else(|| config.get_model_profile_for_role(role).model);
		crate::session::ensure_structured_output_support(&next_model)?;
	}
	let mut params = SessionInitParams::new(config, role)
		.with_name(name)
		.with_readonly(args.readonly);
	if let Some(model) = &args.model {
		params = params.with_model(model.clone());
	}
	if let Some(retries) = args.max_retries {
		params = params.with_max_retries(retries);
	}
	if let Some(schema) = &args.schema {
		params = params.with_schema(schema.clone());
	}
	Ok(params)
}

#[cfg(test)]
#[path = "interactive_tests.rs"]
mod tests;
