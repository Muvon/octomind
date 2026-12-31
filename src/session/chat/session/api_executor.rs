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

use super::super::response::{process_response, ResponseProcessingParams};
use super::super::CostTracker;
use super::core::{ChatSession, MAX_PLUGIN_CONTINUATIONS};
use super::error_utils::display_rate_limit_info;
use crate::config::Config;
use crate::plugins::ground_truth;
use crate::plugins::payload::ContextParts;
use crate::plugins::protocol::{event, BackgroundOutput, RequestPhase, TurnEnd, TurnKind};
use crate::session::chat_completion_with_validation;
use crate::session::ChatCompletionWithValidationParams;
use anyhow::Result;
use colored::*;
use tokio::sync::watch;

use crate::session::output::{OutputMode, OutputSink};

/// `TurnEnd::stopped` after octomind ended the turn on repeated tool rounds.
const LOOP_STOP: &str = "loop";

/// Activity row text while plugins judge a finished turn.
const PLUGIN_CHECK_PHASE: &str = "Checking the turn …";

/// `turn.end`: tell the plugins the agent stopped with no tool call left and
/// apply their answer. Returns true when a plugin kept the turn going: its text
/// is written as the next input and the caller runs the request again.
async fn end_turn_with_plugins(chat_session: &mut ChatSession, config: &Config) -> Result<bool> {
	let session_id = chat_session.session.info.name.clone();
	if !crate::plugins::subscribed(&session_id, event::TURN_END) {
		return Ok(false);
	}
	let parts = ContextParts::of(chat_session);
	// Without a size limit from a plugin the host sends only which files changed.
	let diff_chars = crate::plugins::options(&session_id)
		.iter()
		.filter_map(|(_, options)| options.diff_chars)
		.max();
	let paths: Vec<String> = chat_session.turn_mutated_paths.iter().cloned().collect();
	let max_identical_rounds = config.max_identical_rounds;
	let info = &chat_session.session.info;
	let payload = TurnEnd {
		turn: if chat_session.completion_gate_eligible {
			TurnKind::User
		} else {
			TurnKind::System
		},
		answers: if chat_session.turn_answers.is_empty() {
			vec![chat_session.last_response.clone()]
		} else {
			chat_session.turn_answers.clone()
		},
		pending_async: crate::session::has_pending_async_work(),
		changes: ground_truth::file_changes(&parts.workdir, &paths, diff_chars).await,
		tree_status: if diff_chars.is_some() {
			ground_truth::tree_status(&parts.workdir).await
		} else {
			Vec::new()
		},
		tree: ground_truth::tree_fingerprint(),
		requests: info.total_api_calls.saturating_sub(info.api_calls_at_turn_start) as u64,
		stopped: (max_identical_rounds > 0 && chat_session.repeat_guard.identical_rounds() >= max_identical_rounds)
			.then(|| LOOP_STOP.to_string()),
		background: crate::session::background_jobs::take_completed_for_session(&session_id)
			.into_iter()
			.map(|job| BackgroundOutput {
				call_id: job.call_id.unwrap_or_default(),
				label: job.label,
				output: job.body,
			})
			.collect(),
	};
	// A plugin can take a while to judge the turn (the supervisor reviews the
	// work); keep the activity row up so the session does not look stalled.
	let animation = crate::session::chat::get_animation_manager();
	animation.set_phase(PLUGIN_CHECK_PHASE).await;
	let outcome = crate::plugins::turn_end(&parts.context(&chat_session.session.messages, None), payload).await;
	animation.stop_current().await;
	crate::plugins::apply::apply(chat_session, outcome.effects).await?;
	// A note at the end of a turn must be written now: an inbox item at a turn
	// boundary would start a new turn.
	chat_session.deliver_plugin_notes()?;
	chat_session.plugin_verified = outcome.verified;
	let Some(text) = outcome.continue_with else {
		return Ok(false);
	};
	if chat_session.plugin_continuations >= MAX_PLUGIN_CONTINUATIONS {
		crate::log_debug!(
			"Plugin asked to continue the turn after {} continuations; ending it",
			MAX_PLUGIN_CONTINUATIONS
		);
		return Ok(false);
	}
	chat_session.add_system_managed_user_message(&text)?;
	chat_session.last_self_report = None;
	chat_session.plugin_continuations += 1;
	Ok(true)
}

// Helper function to execute API call and process response
pub async fn execute_api_call_and_process_response<S: OutputSink>(
	chat_session: &mut ChatSession,
	config: &Config,
	role: &str,
	operation_rx: watch::Receiver<bool>,
	mode: OutputMode,
	sink: S,
) -> Result<()> {
	run_request_round(
		chat_session,
		config,
		role,
		operation_rx,
		mode,
		sink,
		RequestPhase::TurnStart,
	)
	.await
}

/// End-of-turn bookkeeping shared by normal completion and continuation stops:
/// record deferred gate state, settle any in-flight background fold, and close
/// turn timing.
async fn finish_turn_round(chat_session: &mut ChatSession, config: &Config) {
	let pending_async = crate::session::has_pending_async_work();
	// A session-owned background job (or an unread inbox result) means the turn is a
	// wait, not a stop: the inbox monitor resumes the agent when the result lands,
	// and that later turn inherits this turn's eligibility.
	chat_session.gate_deferred = chat_session.completion_gate_eligible && pending_async;

	// A background fold still in flight at turn end: collect and apply it so
	// the session persists compacted — replace only, never auto-continue (no
	// agent call is made here; the summary was already paid for).
	match crate::session::chat::conversation_compression::settle_pending_fold(chat_session, config).await {
		Ok(true) => {
			if let Err(error) = chat_session.save() {
				crate::log_debug!("Session save after settled fold failed: {}", error);
			}
		}
		Ok(false) => {}
		Err(error) => crate::log_debug!("Settling background fold failed: {}", error),
	}

	chat_session.finish_turn_timing();
}

/// One model request and the end-of-turn work after it. A re-run of the turn
/// calls this again with `RequestPhase::Continuation`.
async fn run_request_round<S: OutputSink>(
	chat_session: &mut ChatSession,
	config: &Config,
	role: &str,
	operation_rx: watch::Receiver<bool>,
	mode: OutputMode,
	sink: S,
	phase: RequestPhase,
) -> Result<()> {
	let model = chat_session.model.clone();
	let config_clone = config.clone();

	// Calculate animation parameters
	let current_cost = chat_session.session.info.total_cost;
	let max_threshold = config.max_session_tokens_threshold;
	let current_context_tokens = chat_session.get_full_context_tokens(config).await as u64;

	// Clone operation_rx for response processing
	let operation_rx_for_response = operation_rx.clone();

	// Before the animation starts, so it cannot cover the y/N prompt. A plugin continuation of a
	// turn a spending limit already stopped (in a tool follow-up) makes no request and asks no
	// second time; the end-of-turn work still runs.
	let spending_stopped = (phase == RequestPhase::Continuation && chat_session.spending_stop.is_some())
		|| !chat_session.spending_allows_request(config, mode)?;
	if spending_stopped {
		if phase == RequestPhase::Continuation {
			finish_turn_round(chat_session, &config_clone).await;
		}
		return Ok(());
	}

	// Update animation state with current cost/context values
	use crate::session::chat::get_animation_manager;
	let animation_manager = get_animation_manager();
	let anim_state = animation_manager.get_state();
	anim_state.update_cost(current_cost);
	anim_state.update_context_tokens(current_context_tokens);
	anim_state.update_max_threshold(max_threshold);

	// CRITICAL: Connect session cancellation to animation for INSTANT Ctrl+C response
	animation_manager.set_cancel_receiver(operation_rx.clone());
	// A plugin continuation and a Ctrl+G follow-up retry arrive here after the row
	// was torn down; a turn's first request finds it already running.
	animation_manager.start_animation(&mode).await;

	chat_session.note_session_meter(config)?;
	chat_session.send_request_before(config, phase).await?;

	// Context blocks and notes plugins set for this request land here, before
	// the request is built.
	chat_session.deliver_plugin_context()?;
	chat_session.deliver_plugin_notes()?;

	// Supervisor: goal and execution-boundary recitation (see
	// `inject_before_request`); before the cache-marker advance below.
	crate::session::recite::inject_before_request(
		chat_session,
		config,
		crate::session::recite::RecitalRefresh::ByVolume,
	)?;

	crate::session::chat::conversation_compression::ensure_context_within_ceiling(chat_session, config).await?;
	// Compaction above is a paid request of this turn: check the turn's limit again.
	if chat_session.max_turn_cost.is_some() && !chat_session.spending_allows_request(config, mode)? {
		animation_manager.stop_current().await;
		if phase == RequestPhase::Continuation {
			finish_turn_round(chat_session, &config_clone).await;
		}
		return Ok(());
	}
	// A compaction that just ran may have folded the standing block away, and the request about to be sent must still
	// carry it. Idempotent: it appends nothing while the copy is still there.
	crate::session::recite::inject_standing_blocks(chat_session, config)?;

	// Advance Anthropic-style content cache markers after persistent pre-call
	// injections (plugin context and notes, inbox hints, steers, etc.). This
	// preserves the previous marker while moving the oldest marker to the latest
	// user/tool boundary for this new request.
	let cache_manager = crate::session::cache::CacheManager::new();
	let supports_caching = crate::session::model_supports_caching(&model);
	if let Err(e) =
		cache_manager.check_and_apply_auto_cache_threshold(&mut chat_session.session, config, supports_caching, role)
	{
		crate::log_debug!("pre-request cache marker advance failed: {}", e);
	}
	let full_summaries = chat_session.prepare_request_messages();
	let model_profile = chat_session.model_profile(&config_clone);
	// Optional advice must fit the finished projection, without triggering a fold.
	// Prompt hooks can also change tool access since the activation hook ran.
	if let Some(advice) = chat_session.skill_advice.take() {
		if crate::mcp::skill_granted(&config_clone) {
			let tools = crate::mcp::get_model_functions(&config_clone).await;
			let messages = &mut chat_session.last_sent_messages;
			messages.push(crate::session::Session::build_message(
				"user",
				&crate::session::ensure_system_managed(&advice),
			));
			let raw = chat_session
				.token_count_cache
				.estimate(messages, Some(&tools), &model_profile.model);
			let estimated = chat_session.calibrated(raw);
			let cap = config_clone.max_session_tokens_threshold;
			let exceeds_reserve = crate::session::model_max_input_tokens(&model_profile.model)
				.is_some_and(|window| raw.max(estimated) > window.saturating_sub(model_profile.max_tokens as usize));
			if (cap != 0 && estimated > cap) || exceeds_reserve {
				chat_session.last_sent_messages.pop();
			}
		}
	}
	let schema = chat_session.schema.clone();
	let validation_params = ChatCompletionWithValidationParams::from_profile(
		&chat_session.last_sent_messages,
		&model_profile,
		&config_clone,
	)
	.with_full_context_tokens(true)
	.with_token_count_cache(&chat_session.token_count_cache)
	.with_turn_cost_left(chat_session.turn_cost_left())
	.with_cancellation_token(operation_rx.clone());
	let validation_params = if let Some(schema) = schema {
		validation_params.with_schema(schema)
	} else {
		validation_params
	};
	let api_result = chat_completion_with_validation(validation_params).await;
	chat_session.restore_summaries_after_request(full_summaries);

	// DON'T stop animation here - process_response stops it before tool output.
	// After the tool header is printed, response.rs restarts the animation so it
	// runs during tool execution, giving the user progress feedback.

	// CRITICAL FIX: Check for cancellation after API call completion
	// This prevents the race condition where Ctrl+C is pressed after API completes
	// but before response processing begins
	if *operation_rx_for_response.borrow() {
		crate::log_debug!("Operation cancelled by user.");
		return Ok(()); // Return gracefully to main loop instead of force exit
	}

	// Process response
	match api_result {
		Ok(response) => {
			// CRITICAL FIX: Track exchange cost immediately after successful API call
			// This ensures all API calls (with or without tool calls) have their costs tracked
			if let Err(e) = CostTracker::track_exchange_cost(chat_session, &response.exchange, config) {
				if mode.is_terminal_mode() {
					println!("{}: Failed to track exchange cost: {}", "Warning".bright_yellow(), e);
				}
			}

			// Update animation cost BEFORE process_response stops it.
			// track_exchange_cost() just updated total_cost; push it now so the
			// animation (and next turn's start) shows the correct post-call value.
			anim_state.update_cost(chat_session.session.info.total_cost);
			crate::utils::terminal_output::set_usage(&chat_session.session.info, config);

			// Display rate limit information if available
			display_rate_limit_info(&response.exchange);

			// Process the response with tool calls
			// CRITICAL FIX: Use operation_cancelled instead of creating a new token
			// This ensures Ctrl+C cancellation works properly during tool execution
			let process_result = process_response(ResponseProcessingParams {
				content: response.content,
				exchange: response.exchange,
				tool_calls: response.tool_calls,
				thinking: response.thinking,
				finish_reason: response.finish_reason,
				response_id: response.response_id,
				chat_session: &mut *chat_session,
				config,
				role,
				operation_cancelled: operation_rx_for_response.clone(),
				sink: sink.clone(),
				mode,
			})
			.await;

			// Propagate response-processing errors (e.g. follow-up API call failures
			// after tool execution) so the main loop can offer a Ctrl+G retry.
			// Previously this was printed-and-swallowed, hiding the failure from
			// the retry mechanism.
			process_result?;
		}
		Err(e) => {
			// Stop animation on error before returning
			animation_manager.stop_current().await;
			if !chat_session.absorb_spending_stop(&e) {
				return Err(e);
			}
			if phase == RequestPhase::Continuation {
				finish_turn_round(chat_session, &config_clone).await;
			}
			return Ok(());
		}
	}

	// Plugins judge the turn once no tool call is left.
	if end_turn_with_plugins(chat_session, config).await? {
		return Box::pin(run_request_round(
			chat_session,
			config,
			role,
			operation_rx,
			mode,
			sink,
			RequestPhase::Continuation,
		))
		.await;
	}

	finish_turn_round(chat_session, &config_clone).await;

	Ok(())
}

#[cfg(test)]
#[path = "api_executor_tests.rs"]
mod e2e_tests;
