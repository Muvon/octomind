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

//! Conversation compression - AI-driven automatic compression for normal conversations
//!
//! This module provides automatic compression of older conversation exchanges while preserving
//! recent context. It reuses the plan compression logic but applies it to regular conversations.
//!
//! Key features:
//! - AI decides when compression is beneficial (self-reflection)
//! - Preserves the active task and exact latest turn boundary for continuity
//! - Reuses existing plan compression infrastructure
//! - Preserves the exact previous-assistant/new-user bridge on fresh user turns

mod ai;
mod apply;
pub(crate) mod archive;
mod attention;
mod decision;
pub(super) mod detached;
mod knowledge;
mod prompt;
mod range;
mod schema;

/// The bounded view of a compression summary for a provider request. `None`
/// when the message is not a summary, or its folded units already fit: the
/// persisted message keeps every unit, only the request sees the projection.
pub(crate) fn summary_projection(message: &crate::session::Message) -> Option<String> {
	if message.name.as_deref() != Some(apply::COMPRESSION_MESSAGE_NAME) {
		return None;
	}
	attention::live::project(&message.content)
}

// Submodule entrypoints used by this orchestrator file:
// - `ai::prepare_decision` + `ai::run_decision_call` run the LLM round-trip (they build the
//   prompt internally via `prompt::build_compression_prompt`).
// - `apply::{apply_compression, collect_preserved_skills}` materialises the
//   chosen drain range against the session.
// - `decision::{fold_decision, compression_depth, ...}` is the amortization
//   math and the adaptive depth controller driving the should-we-compress gate.
// - `range::{find_compression_range, calculate_range_tokens}` decides which
//   indices to drain and what they cost in tokens.
pub(crate) use apply::COMPRESSION_MESSAGE_NAME;
use apply::{apply_compression, collect_preserved_skills, collect_recent_recall_context};
use decision::{
	adaptive_fire_line, at_turn_boundary, autonomous_runway, cache_known_expired, ceiling_reached, compression_depth,
	context_ceiling, expected_remaining_calls, fold_decision, idle_fold_pays, measured_growth_rate, FoldEconomics,
	MAX_COMPRESSION_RATIO, MIN_COMPRESSION_RATIO,
};
pub(crate) use detached::detach_fold_before_exit;
pub(crate) use range::is_conversation_summary;
use range::{calculate_range_tokens, find_compression_range_preserving_turn};
// The model's deferral crosses module boundaries: recorded on the session,
// judged by `decision`. `DeferReason` itself is named only from test code —
// production reaches it through `FoldDeferral` — so that re-export is
// test-only, or it reads as an unused import in a normal build.
pub(crate) use decision::FoldDeferral;
#[cfg(test)]
pub(crate) use schema::DeferReason;

use crate::config::Config;
use crate::session::chat::get_animation_manager;
use crate::session::chat::session::ChatSession;
use crate::{log_debug, log_info};
use anyhow::Result;

/// True when the next request will not reuse the cached prefix, so a cache
/// keepalive would pay to keep warm an entry nothing reads again. The
/// provider's cache is keyed by the exact prefix: anything the next
/// compression check rewrites — a fold applied, old tool results trimmed —
/// orphans the whole entry, never just its tail.
///
/// Mirrors that check side-effect free, in its order: a background fold in
/// flight lands first; the ceiling margin forces a fold past every gate;
/// below the fire line only a pending plan advance can start an early fold; at it, oversized tool results are
/// trimmed before any gate; then a fold cooldown or a standing deferral holds
/// the fold, and the amortization decides. `next_is_user_turn`: the next
/// request opens a genuine user turn, which resets the runway, the cooldown
/// and any deferral and makes the fold free (`add_user_message`).
pub fn replaces_prefix_on_next_request(session: &ChatSession, config: &Config, next_is_user_turn: bool) -> bool {
	if session.fold_job.is_some() {
		return true;
	}
	if config.compression.threshold == 0 {
		return false;
	}
	let Some(raw) = session.raw_context_estimate() else {
		return false;
	};
	let current_tokens = session.calibrated(raw);
	let mut info = session.session.info.clone();
	if next_is_user_turn {
		info.consecutive_compressions = 0;
		info.note_turn_start();
	}
	let ceiling = context_ceiling(session, config);
	if ceiling_reached(&info, current_tokens, ceiling) {
		return true;
	}
	let growth = measured_growth_rate(&info, current_tokens);
	let runway = autonomous_runway(info.consecutive_compressions);
	let fire_line = adaptive_fire_line(
		config.compression.threshold,
		ceiling,
		info.context_tokens_after_last_compression,
		growth,
		info.consecutive_compressions,
	);
	if current_tokens < fire_line {
		if next_is_user_turn || !config.compression.plan || !session.plan_boundary_pending {
			return false;
		}
	} else if has_oversized_tool_results(session, config.mcp_response_tokens_threshold) {
		return true;
	}
	if !next_is_user_turn {
		if info.total_api_calls < session.fold_cooldown_until_call {
			return false;
		}
		let current_step = crate::mcp::core::plan::active_step_index();
		let agent_blocked = session.last_self_report == Some(crate::session::self_report::SelfReport::Blocked);
		if session
			.fold_deferral
			.is_some_and(|deferral| deferral.stands_against(current_step, agent_blocked))
		{
			return false;
		}
	}
	fold_ratio(session, &info, config, current_tokens, fire_line, growth, runway).is_some()
}

/// Check if we should ask AI about compression
/// Returns (should_compress, target_ratio) tuple
///
/// ADAPTIVE CONTROLLER: one configured fire line, one physical ceiling; depth
/// is computed per cycle from measured session dynamics (see
/// `decision::compression_depth`) instead of a configured ratio ladder.
///
/// CACHE-AWARE: Uses amortized cost analysis to determine if compression is profitable
/// considering cache invalidation costs vs. future savings over estimated remaining turns
pub async fn should_check_compression(session: &mut ChatSession, config: &Config) -> (bool, f64) {
	let plan_advance = std::mem::take(&mut session.plan_boundary_pending) && config.compression.plan;
	// UNIFIED TOKEN CALCULATION - Use the single source of truth
	// This ensures consistency with display and all other systems
	let mut current_tokens = session.get_full_context_tokens(config).await;

	if config.compression.threshold == 0 {
		log_debug!("Compression disabled (compression.threshold = 0)");
		return (false, MIN_COMPRESSION_RATIO);
	}

	// HARD CEILING: unconditional last line of defense, entered one runway
	// margin early. A cooldown may delay a soft fold, but it must never permit
	// an over-window API request. If the fold cannot get below this bound, the
	// caller reports a hard error instead of looping compression or sending an
	// invalid request.
	let ceiling = context_ceiling(session, config);
	let growth = measured_growth_rate(&session.session.info, current_tokens);
	if ceiling_reached(&session.session.info, current_tokens, ceiling) {
		log_debug!(
			"Context ceiling margin reached ({} + {:.0}x{} >= {}) - FORCE triggering deepest compression ({:.0}x)",
			current_tokens,
			growth,
			decision::MIN_RUNWAY_TURNS,
			ceiling,
			MAX_COMPRESSION_RATIO
		);
		return (true, MAX_COMPRESSION_RATIO);
	}

	// ADAPTIVE FIRE LINE: per-turn ladder toward the ceiling. Each in-turn fold
	// adds a quarter of the room still left under the ceiling, so a single long
	// turn earns growing room; a genuine user turn resets it. The runway still
	// paces the amortization gate and fold depth.
	let runway = autonomous_runway(session.session.info.consecutive_compressions);
	let fire_line = adaptive_fire_line(
		config.compression.threshold,
		ceiling,
		session.session.info.context_tokens_after_last_compression,
		growth,
		session.session.info.consecutive_compressions,
	);

	let below_line = current_tokens < fire_line;
	if below_line && !plan_advance {
		log_debug!(
			"Below compression fire line (current: {}, fire line: {}, ceiling: {})",
			current_tokens,
			fire_line,
			ceiling
		);
		return (false, MIN_COMPRESSION_RATIO);
	}

	// FREE TIER FIRST: before pricing a paid fold, cut oversized tool bodies to
	// the response cap — the same rule ingest applies, full body spilled to disk
	// and still readable. Deterministic and free; when it alone drops the context
	// back under the line there is no summarize call and no cache invalidation.
	// An early plan check may price a fold, not trim the prefix below the normal line.
	let trimmed = if below_line {
		0
	} else {
		trim_oversized_tool_results(session, config.mcp_response_tokens_threshold)
	};
	if trimmed > 0 {
		let after = session.get_full_context_tokens(config).await;
		log_info!(
			"Cut {} oversized tool result(s) to the {}-token cap before folding: {} -> {} tokens",
			trimmed,
			config.mcp_response_tokens_threshold,
			current_tokens,
			after
		);
		current_tokens = after;
		if current_tokens < fire_line {
			return (false, MIN_COMPRESSION_RATIO);
		}
	}

	log_debug!(
		"Adaptive compression eligible: plan advance={}, current={}, fire_line={}, ceiling={}, post={}, growth={:.0}, runway={:.0}",
		plan_advance,
		current_tokens,
		fire_line,
		ceiling,
		session.session.info.context_tokens_after_last_compression,
		growth,
		runway
	);

	if below_line {
		crate::session::notice::supervisor_notice("plan advanced; checking whether early compaction would save cost");
	}
	match fold_ratio(
		session,
		&session.session.info,
		config,
		current_tokens,
		fire_line,
		growth,
		runway,
	) {
		Some(ratio) => (true, ratio),
		None => (false, MIN_COMPRESSION_RATIO),
	}
}

/// The fold behind the fire line as pure math over the drain range: the
/// adaptive depth from measured dynamics, then the amortization gate, which is
/// free at a genuine turn boundary. `Some(ratio)` when the fold goes ahead.
/// `info` is the state the decision is taken under — the live one, or the
/// predicted next turn's (see [`replaces_prefix_on_next_request`]).
fn fold_ratio(
	session: &ChatSession,
	info: &crate::session::SessionInfo,
	config: &Config,
	current_tokens: usize,
	fire_line: usize,
	growth: f64,
	runway: f64,
) -> Option<f64> {
	let (adjusted_ratio, compressible) = fold_depth(session, current_tokens, fire_line, growth, runway)?;

	// The fold behind the fire line: free at a genuine turn boundary, otherwise
	// amortized over the calls this session's own pace predicts.
	let target_after = current_tokens as f64 - compressible + compressible / adjusted_ratio;
	let summary_tokens = expected_summary_tokens(compressible, config);
	let econ = FoldEconomics::resolve(session, config);
	let fold = fold_decision(
		info,
		current_tokens as f64,
		target_after,
		compressible,
		summary_tokens,
		runway,
		econ,
	);
	log_debug!(
		"Fold decision: {} (boundary={}, expected_calls={:.0}, runway={:.0}, current={}, target_after={:.0}, ratio={:.1}x, econ={:?})",
		if fold { "COMPRESS" } else { "WAIT" },
		at_turn_boundary(info),
		expected_remaining_calls(info),
		runway,
		current_tokens,
		target_after,
		adjusted_ratio,
		econ
	);
	fold.then_some(adjusted_ratio)
}

/// Expected folder output: observed summaries run near the deepest ratio of
/// the drained range (4-10k tokens for 80-180k folds), NOT the configured
/// output cap — costing the fold at the cap overstated it ~3-5x and pinned
/// the mid-turn decision at "wait".
fn expected_summary_tokens(compressible: f64, config: &Config) -> f64 {
	let summary_cap = config.get_compression_model_profile().max_tokens;
	if summary_cap > 0 {
		(compressible / MAX_COMPRESSION_RATIO).min(summary_cap as f64)
	} else {
		compressible / MAX_COMPRESSION_RATIO
	}
}

/// ADAPTIVE DEPTH: pick the post-compression target from measured dynamics.
/// Pure math over the drain range — no API cost, so it runs before the cost
/// gate and its derived ratio feeds the pricing analysis. Returns the ratio
/// and the compressible tokens it applies to.
fn fold_depth(
	session: &ChatSession,
	current_tokens: usize,
	fire_line: usize,
	growth: f64,
	runway: f64,
) -> Option<(f64, f64)> {
	let (start_idx, end_idx) = match find_compression_range_preserving_turn(&session.session.messages, false, true) {
		Ok(range) => range,
		Err(e) => {
			log_debug!("Failed to find compression range: {}", e);
			return None;
		}
	};

	if start_idx >= end_idx {
		log_debug!(
			"Invalid compression range ({} >= {}), skipping compression",
			start_idx,
			end_idx
		);
		return None;
	}

	// Count only start_idx+1..=end_idx — the anchor at start_idx is kept
	let compressible_tokens = match calculate_range_tokens(session, start_idx + 1, end_idx) {
		Ok(tokens) => tokens,
		Err(e) => {
			log_debug!("Failed to calculate range tokens: {}", e);
			return None;
		}
	};

	let Some(adjusted_ratio) = compression_depth(current_tokens, compressible_tokens, fire_line, growth, runway) else {
		// Even the deepest fold cannot land usefully below the fire line. This is
		// local math (no paid call), so leave the exact compression watermark intact.
		log_debug!(
			"No feasible compression depth (current={}, compressible={}, fire_line={}). Skipping.",
			current_tokens,
			compressible_tokens,
			fire_line
		);
		return None;
	};

	Some((adjusted_ratio, compressible_tokens as f64))
}

/// The fold the next user message would trigger, decided under the state a new
/// user turn starts from (see [`replaces_prefix_on_next_request`]): the runway
/// and cooldown reset and the turn counters restart. `target_after` is the
/// context the fold leaves, derived with the same depth controller as a normal
/// fold. `None` when compression is off or no depth is feasible.
struct UserTurnFold {
	info: crate::session::SessionInfo,
	history_tokens: f64,
	compressible_tokens: f64,
	ratio: f64,
	target_after: f64,
}

fn user_turn_fold(session: &ChatSession, config: &Config) -> Option<UserTurnFold> {
	if config.compression.threshold == 0 {
		return None;
	}
	let current_tokens = session.calibrated(session.raw_context_estimate()?);
	let mut info = session.session.info.clone();
	info.consecutive_compressions = 0;
	info.note_turn_start();
	let growth = measured_growth_rate(&info, current_tokens);
	let runway = autonomous_runway(info.consecutive_compressions);
	let fire_line = adaptive_fire_line(
		config.compression.threshold,
		context_ceiling(session, config),
		info.context_tokens_after_last_compression,
		growth,
		info.consecutive_compressions,
	);
	let (ratio, compressible) = fold_depth(session, current_tokens, fire_line, growth, runway)?;
	let history_tokens = current_tokens as f64;
	Some(UserTurnFold {
		info,
		history_tokens,
		compressible_tokens: compressible,
		ratio,
		target_after: history_tokens - compressible + compressible / ratio,
	})
}

/// Idle compaction: called right before a user message is appended. When the
/// session model's prompt cache is known gone (see [`cache_known_expired`])
/// and the cost math says a fold now saves money, compact inline with the
/// [`CompressionTrigger::Idle`] trigger. `now` is unix seconds. Returns true
/// when a compaction was applied.
///
/// The fold runs on the compression model, so it does not warm the session
/// model's cache: the next main request writes it and records the touch. Until
/// then the old touch is cleared, because no cache holds the compacted
/// transcript; a second check before that request has nothing to fold for.
/// A failed compaction only costs the saving, so it is logged and the message
/// goes through uncompacted. Cancellation is the exception: it is returned as
/// an error so the caller stops the turn instead of appending the message.
pub async fn compact_if_cache_expired(
	session: &mut ChatSession,
	config: &Config,
	now: u64,
	operation_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<bool> {
	if !config.compression.idle
		|| session.fold_job.is_some()
		|| !crate::session::model_supports_caching(&session.model)
		|| !cache_known_expired(&session.session.info, &session.model, now)
	{
		return Ok(false);
	}
	let Some(fold) = user_turn_fold(session, config) else {
		return Ok(false);
	};
	let Some(econ) = FoldEconomics::priced(session, config) else {
		return Ok(false);
	};
	let summary_tokens = expected_summary_tokens(fold.compressible_tokens, config);
	if !idle_fold_pays(
		&fold.info,
		fold.history_tokens,
		fold.target_after,
		fold.compressible_tokens,
		summary_tokens,
		econ,
	) {
		return Ok(false);
	}
	log_info!(
		"Prompt cache of {} is gone — compacting {:.0} tokens to about {:.0} before the new message",
		session.model,
		fold.history_tokens,
		fold.target_after
	);
	match check_and_compress_conversation(session, config, operation_rx, CompressionTrigger::Idle).await {
		Ok(applied) => {
			if applied {
				session.session.info.last_cache_touch = None;
			}
			Ok(applied)
		}
		Err(error) if crate::session::cancellation::is_cancelled(&error) => Err(error),
		Err(error) => {
			log_debug!("Idle compaction skipped: {:#}", error);
			Ok(false)
		}
	}
}

/// Idle compaction that `ChatSession::add_inbox_batch` starts with: only a batch that
/// becomes a real user message follows a user-visible gap worth folding for.
pub(crate) async fn compact_before_inbox_batch(
	session: &mut ChatSession,
	config: &Config,
	batch: &[crate::session::inbox::InboxMessage],
	operation_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<bool> {
	if !crate::session::inbox::batch_starts_user_turn(batch) {
		return Ok(false);
	}
	compact_if_cache_expired(session, config, crate::utils::time::now_secs(), operation_rx).await
}

/// Cut every stored tool result back to the configured response cap; returns
/// how many were cut. Deterministic and free — the same rule the ingest path
/// applies, enforced on what is actually about to be SENT.
///
/// A tool result that entered the context oversized (a session written before
/// the ingest cap bound it, or any path that bypassed it) is otherwise
/// unreachable: it lands in the live exchange, which the preserving fold never
/// drains, so every later turn re-sends it and the session can do nothing but
/// fail at the ceiling forever. The full body goes to a spill file first, so it
/// stays available to read — it just stops riding in every request.
fn trim_oversized_tool_results(session: &mut ChatSession, cap: usize) -> usize {
	if cap == 0 {
		return 0;
	}
	let mut trimmed = 0;
	for message in &mut session.session.messages {
		if message.role != "tool" {
			continue;
		}
		let tool = message.name.as_deref().unwrap_or_default();
		let (cut, was_truncated) =
			crate::utils::truncation::truncate_mcp_response_global(&message.content, cap, tool, &[]);
		if was_truncated {
			message.content = cut;
			trimmed += 1;
		}
	}
	if trimmed > 0 {
		// The model no longer holds these results as servers returned them.
		crate::session::context::bump_context_epoch();
	}
	trimmed
}

/// Whether [`trim_oversized_tool_results`] would cut anything, without cutting.
fn has_oversized_tool_results(session: &ChatSession, cap: usize) -> bool {
	cap > 0
		&& session.session.messages.iter().any(|message| {
			message.role == "tool"
				&& crate::utils::truncation::truncate_mcp_response_global(
					&message.content,
					cap,
					message.name.as_deref().unwrap_or_default(),
					&[],
				)
				.1
		})
}

/// Refuse an API call only when the fully materialized context remains above
/// its usable bound after compression AND after every stored tool result has
/// been cut to its cap. This is the escape hatch for an infeasible fold (for
/// example, an enormous protected current turn): retrying compression would
/// destroy fresh summaries, while sending the request would violate the model
/// window.
pub async fn ensure_context_within_ceiling(session: &mut ChatSession, config: &Config) -> Result<()> {
	let ceiling = context_ceiling(session, config);
	let mut current_tokens = session.get_full_context_tokens(config).await;
	if current_tokens > ceiling {
		let trimmed = trim_oversized_tool_results(session, config.mcp_response_tokens_threshold);
		if trimmed > 0 {
			let after = session.get_full_context_tokens(config).await;
			log_info!(
				"Cut {} oversized tool result(s) to the {}-token response cap: {} -> {} tokens",
				trimmed,
				config.mcp_response_tokens_threshold,
				current_tokens,
				after
			);
			current_tokens = after;
		}
	}
	if current_tokens > ceiling {
		let reason = if config.compression.threshold == 0 {
			"compression is disabled (compression.threshold = 0)".to_string()
		} else {
			match find_compression_range_preserving_turn(&session.session.messages, true, true) {
				Ok((start, end)) if start < end => {
					let compressible = calculate_range_tokens(session, start + 1, end)?;
					format!(
						"eligible history remains (range {}..={}, {} tokens, {} tokens outside range); applied folds={}, pending fold={}; see compression failure diagnostics",
						start + 1,
						end,
						compressible,
						current_tokens.saturating_sub(compressible as usize),
						session.session.info.compression_stats.conversation_compressions,
						session.fold_job.is_some()
					)
				}
				Ok(_) => {
					"no eligible compression range while preserving the current exchange and task boundary".to_string()
				}
				Err(error) => format!("compression range selection failed: {error:#}"),
			}
		};
		return Err(anyhow::anyhow!(
			"context remains above the usable ceiling after compression ({} > {} tokens); {}; threshold={}; shorten the current request or increase the configured/model context limit",
			current_tokens,
			ceiling,
			reason,
			config.compression.threshold
		));
	}
	Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionTrigger {
	/// Normal automatic compression — respects thresholds/cooldowns, preserves all active skills.
	Automatic,
	/// `/done` command — bypasses thresholds and starts the next task without injected skills.
	Done,
	/// A user message arrived after the prompt cache expired — folds inline,
	/// bypassing the token thresholds, and keeps active skills like `Automatic`.
	Idle,
}

fn preserves_active_skills(trigger: CompressionTrigger) -> bool {
	matches!(trigger, CompressionTrigger::Automatic | CompressionTrigger::Idle)
}

/// Main entry point: check if compression needed and perform if AI decides YES
/// Returns true if compression was performed, false otherwise
/// True when a USER-role message is one of OUR synthetic injections — a skill
/// block, a continuation wrapper, or a `<pay-attention>`/`<recall>`
/// control-plane note (steers, goal recitation, recalled lessons) — rather than a
/// genuine user request. These must NEVER be summarized or captured as USER TASKS:
/// e.g. a steered loop would otherwise turn "<pay-attention> your results were
/// truncated…" into the recorded task and bury the real ask (the bug that ate the
/// work). Centralized + unit-tested so the filter can't silently drift again.
pub(super) fn is_synthetic_user_message(content: &str) -> bool {
	crate::session::is_system_managed_user_content(content)
}

/// A background fold in flight: the paid decision+summary call runs in a
/// spawned task while the agent keeps working. Everything the apply step needs
/// was captured at spawn time; the fingerprint pins the exact drained range so
/// the summary is only ever applied to the messages it was computed from
/// (mid-turn mutations only append, but this makes the invariant checked, not
/// assumed).
pub struct FoldJob {
	handle: tokio::task::JoinHandle<Result<(schema::CompressionSummary, Option<crate::providers::TokenUsage>)>>,
	ctx: FoldContext,
	prepared: ai::PreparedDecision,
	/// The fold request's cancellation channel, owned by the job. The
	/// per-operation receiver is the wrong token here: octolib treats a dropped
	/// sender as a cancel, and every turn boundary (a new user request, the
	/// next inbox round of a piped run) swaps the operation channel and drops
	/// the old sender — which killed every fold that spanned a boundary
	/// ("Background fold cancelled before compression could be applied").
	/// Dropping the job is now the only thing that cancels its request.
	cancel: tokio::sync::watch::Sender<bool>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct FoldContext {
	start_idx: usize,
	end_idx: usize,
	fingerprint: u64,
	/// Transcript length when the fold was prepared: the end of what its pins
	/// describe. Messages past it arrived while the fold ran and stay after the
	/// summary verbatim.
	fold_point: usize,
	tokens_before: u64,
	current_context_tokens: u64,
	user_tasks_msgs: Vec<String>,
	last_user_message: Option<crate::session::Message>,
	previous_assistant_response: Option<String>,
	preserved_skills: Vec<crate::session::Message>,
	recalled_context: Vec<String>,
	pact: Option<attention::PactContext>,
	preserve_recent_user_bridge: bool,
	#[serde(skip, default = "std::time::Instant::now")]
	started: std::time::Instant,
	#[serde(default)]
	detached: bool,
	/// Plan step open when the call was prepared — the subject of any deferral
	/// the model returns (see `FoldDeferral::step`).
	step: Option<usize>,
	/// The veto was not offered on this call: `/done`, the ceiling margin, an
	/// overruled deferral, or nothing for the runtime to check a claim against.
	no_veto: bool,
}

/// Content identity of the drained range. Excludes mutable presentation state
/// (cache markers) — only what the summary was computed from.
fn fold_fingerprint(messages: &[crate::session::Message], start_idx: usize, end_idx: usize) -> u64 {
	use std::hash::{Hash, Hasher};
	let mut hasher = std::collections::hash_map::DefaultHasher::new();
	(end_idx - start_idx).hash(&mut hasher);
	for message in &messages[start_idx + 1..=end_idx] {
		message.role.hash(&mut hasher);
		message.name.hash(&mut hasher);
		message.tool_call_id.hash(&mut hasher);
		message.content.hash(&mut hasher);
	}
	hasher.finish()
}

/// Re-verify the governance a background fold was pinned under against the live
/// transcript as of its fold point (see `PactContext::verify_governance`). A
/// failure means the transcript the fold was prepared from changed under it —
/// stale like a changed drained range. `apply_compression` repeats the check as
/// the commit-time assertion.
fn verify_fold_governance(session: &ChatSession, config: &Config, ctx: &FoldContext) -> Result<()> {
	match ctx.pact.as_ref() {
		Some(pact)
			if config.compression.attention.governance.enabled
				&& config.compression.attention.governance.verify_hash =>
		{
			pact.verify_governance(session, ctx.fold_point)
		}
		_ => Ok(()),
	}
}

/// A background attempt that produced nothing to apply: hold unforced attempts
/// for one runway of calls. Retrying on the very next round turned a slow or
/// broken folder into a session-long crawl (every call paid the failing fold
/// again, ~10 minutes each on a 300s request timeout with one retry).
fn note_fold_failure(session: &mut ChatSession) {
	let runway = autonomous_runway(session.session.info.consecutive_compressions) as usize;
	session.fold_cooldown_until_call = session.session.info.total_api_calls + runway;
	log_info!(
		"Background fold produced nothing to apply — next unforced attempt after {} calls",
		runway
	);
}

/// Join a finished (or force-awaited) background fold and apply it. Returns
/// true when the fold was applied. A failed call or a fingerprint mismatch
/// discards the job and starts the failure cooldown (usage still recorded
/// where known). `force` is the ceiling-margin wait: the summary exists and
/// the window is nearly full, so the decision model's veto no longer applies.
/// `force_done` preserves `/done`'s task-boundary bookkeeping when that command
/// collects a fold which was originally started in the background.
async fn collect_fold_job(
	session: &mut ChatSession,
	config: &Config,
	job: FoldJob,
	force: bool,
	force_done: bool,
) -> Result<bool> {
	let FoldJob {
		handle,
		ctx,
		cancel: _cancel,
		prepared: _,
	} = job;
	let joined = handle.await;
	apply_fold_outcome(session, config, ctx, joined, force, force_done).await
}

/// Everything after the fold task has been joined: discard on task failure,
/// cancellation or a transcript that changed underneath the summary (failure
/// cooldown in every case), otherwise apply through `finish_fold`.
async fn apply_fold_outcome(
	session: &mut ChatSession,
	config: &Config,
	ctx: FoldContext,
	joined: std::result::Result<
		Result<(schema::CompressionSummary, Option<crate::providers::TokenUsage>)>,
		tokio::task::JoinError,
	>,
	force: bool,
	force_done: bool,
) -> Result<bool> {
	let outcome = match joined {
		Ok(outcome) => outcome,
		Err(join_error) => {
			crate::log_error!("Background fold task failed to join: {}", join_error);
			note_fold_failure(session);
			return Ok(false);
		}
	};
	let (summary, usage) = match outcome {
		Ok(result) => result,
		Err(error) => {
			if !ctx.detached {
				ai::record_decision_usage(session, ai::unparsed_usage(&error));
			}
			if crate::session::cancellation::is_cancelled(&error) {
				crate::log_error!("Background fold cancelled before compression could be applied");
			} else {
				crate::log_error!("Background fold call failed, continuing session: {:#}", error);
			}
			note_fold_failure(session);
			return Ok(false);
		}
	};
	if ctx.fold_point > session.session.messages.len()
		|| fold_fingerprint(&session.session.messages, ctx.start_idx, ctx.end_idx) != ctx.fingerprint
	{
		if !ctx.detached {
			ai::record_decision_usage(session, usage.as_ref());
		}
		crate::log_error!(
			"Background fold discarded: the transcript it was prepared from changed while the summary was being written"
		);
		note_fold_failure(session);
		return Ok(false);
	}
	// A request that arrived past the fold point is not such a change: it stays
	// after the summary verbatim, as when a fold lands at turn end and the user
	// replies.
	if let Err(error) = verify_fold_governance(session, config, &ctx) {
		if !ctx.detached {
			ai::record_decision_usage(session, usage.as_ref());
		}
		crate::log_error!("Background fold discarded: {:#}", error);
		note_fold_failure(session);
		return Ok(false);
	}
	finish_fold(session, config, ctx, summary, usage, force, force_done).await
}

/// Tell the plugins a fold is about to drop messages. `forced` is true when
/// the user asked for it (`/done`).
pub(crate) async fn send_compact_before(session: &mut ChatSession, forced: bool) -> Result<()> {
	let session_id = session.session.info.name.clone();
	if !crate::plugins::subscribed(&session_id, crate::plugins::protocol::event::COMPACT_BEFORE) {
		return Ok(());
	}
	let parts = crate::plugins::payload::ContextParts::of(session);
	let effects = crate::plugins::compact_before(
		&parts.context(&session.session.messages, None),
		crate::plugins::protocol::CompactBefore { forced },
	)
	.await;
	crate::plugins::apply::apply(session, effects).await
}

/// Tell the plugins a fold was applied, with the summary it left in the
/// anchor. Every plugin then gets the full message list with its next event.
async fn send_compact_after(session: &ChatSession) {
	let session_id = &session.session.info.name;
	if !crate::plugins::active(session_id) {
		return;
	}
	if crate::plugins::subscribed(session_id, crate::plugins::protocol::event::COMPACT_AFTER) {
		let anchor = &session.session.info.anchor;
		let payload = crate::plugins::protocol::CompactAfter {
			carried_summary: (!anchor.is_empty()).then(|| anchor.to_xml()),
			goal: (!anchor.intent.is_empty()).then(|| anchor.intent.clone()),
		};
		let parts = crate::plugins::payload::ContextParts::of(session);
		crate::plugins::compact_after(&parts.context(&session.session.messages, None), payload).await;
	}
	crate::plugins::mark_history_reset(session_id);
}

/// Everything after the decision call: usage/metrics accounting, the veto and
/// PACT validation, the drain itself, and the runway bookkeeping. Shared by
/// the inline (forced) path and background collection.
async fn finish_fold(
	session: &mut ChatSession,
	config: &Config,
	mut ctx: FoldContext,
	mut summary: schema::CompressionSummary,
	usage: Option<crate::providers::TokenUsage>,
	force: bool,
	force_done: bool,
) -> Result<bool> {
	// The detached child already journaled its spend, including folds never resumed.
	if !ctx.detached {
		ai::record_decision_usage(session, usage.as_ref());
	}
	if let Some(pact) = ctx.pact.as_mut() {
		pact.revalidate_frontier(
			&session.session.messages[ctx.start_idx + 1..=ctx.end_idx],
			&session.session.messages[ctx.end_idx + 1..],
		);
		pact.record_metrics(attention::PactMetrics {
			controller_and_model_latency_ms: if ctx.detached {
				usage.as_ref().and_then(|usage| usage.request_time_ms).unwrap_or(0)
			} else {
				ctx.started.elapsed().as_millis() as u64
			},
			compression_api_time_ms: usage.as_ref().and_then(|u| u.request_time_ms).unwrap_or(0),
			compression_input_tokens: usage.as_ref().map(|u| u.input_tokens).unwrap_or(0),
			compression_output_tokens: usage.as_ref().map(|u| u.output_tokens).unwrap_or(0),
			compression_cost: usage.as_ref().and_then(|u| u.cost).unwrap_or(0.0),
		});
	}
	let no_veto = force || ctx.no_veto;
	let should_compress = ai::evaluate_decision(&summary, no_veto, ctx.pact.is_some());

	// A paid decline is not a fold: it frees nothing, so it must not climb the
	// fire-line ladder (that donated window headroom to a non-event and pushed
	// the next fold toward the forced ceiling path).
	if !should_compress {
		// A genuine veto is the one fold outcome a cooldown cannot fix: the call
		// was paid for and returned nothing to apply, and asking again mid-step
		// gets the same answer. Record WHY it declined, paired with the step the
		// call was about; the next eligible round honours it only while the
		// runtime can corroborate it and overrules it otherwise. The deferral
		// is the hold — no cooldown on top, or an overruled claim would still
		// wait out a runway before folding.
		if !summary.should_compress && !no_veto {
			session.fold_deferral = Some(decision::FoldDeferral {
				reason: summary.defer_reason,
				step: ctx.step,
			});
			crate::log_error!(
				"Compression not applied: decision model deferred the fold (reason={})",
				summary.defer_reason.as_token()
			);
			return Ok(false);
		}
		// A non-substantive summary is rejected with or without a veto, so
		// there is nothing to record: hold for one runway and retry.
		crate::log_error!(
			"Compression not applied: decision model returned no substantive summary (no_veto={})",
			no_veto
		);
		note_fold_failure(session);
		return Ok(false);
	}

	let pact_validation = if let Some(pact) = ctx.pact.as_ref() {
		pact.restore_block_ids(&mut summary);
		pact.normalize_summary(&mut summary);
		if config.compression.attention.enabled && config.compression.attention.validator {
			pact.repair_summary(&mut summary);
			match pact.validate_summary(&summary) {
				Ok(report) => Some(report),
				Err(error) if force => {
					let fallback_reason = error.to_string();
					crate::log_error!(
						"PACT validation failed under forced compression: {} — using deterministic pins/frontier and dropping invalid folds",
						error
					);
					pact.sanitize_for_forced_compression(&mut summary);
					let post_fallback = pact.validate_summary(&summary).ok();
					Some(attention::ValidationReport {
						attribution_valid: false,
						fallback_reason: Some(fallback_reason),
						valid_units: post_fallback.as_ref().map(|report| report.valid_units).unwrap_or(0),
						referenced_blocks: post_fallback
							.as_ref()
							.map(|report| report.referenced_blocks)
							.unwrap_or(0),
						governance_hash: pact.pinned.governance_hash.clone(),
					})
				}
				Err(error) => {
					crate::log_error!(
						"Compression rejected before drain: PACT attribution/continuity validation failed: {}",
						error
					);
					note_fold_failure(session);
					return Ok(false);
				}
			}
		} else {
			Some(attention::ValidationReport {
				attribution_valid: !config.compression.attention.enabled,
				fallback_reason: config
					.compression
					.attention
					.enabled
					.then(|| "attribution validator disabled by configuration".to_string()),
				valid_units: summary.folded_units.len(),
				referenced_blocks: 0,
				governance_hash: pact.pinned.governance_hash.clone(),
			})
		}
	} else {
		None
	};

	log_info!("AI decided to compress older conversation exchanges");
	// `/done` told the plugins before it started; only a fold nobody asked for
	// is announced here, after its summary passed validation.
	if !force_done {
		send_compact_before(session, false).await?;
	}

	let preserve_bridge = ctx.preserve_recent_user_bridge
		&& session.session.messages[ctx.end_idx + 1..]
			.iter()
			.any(crate::session::is_real_user_task_message);
	apply_compression(
		session,
		ctx.start_idx,
		ctx.end_idx,
		ctx.fold_point,
		&summary,
		ctx.tokens_before,
		ctx.current_context_tokens,
		ctx.user_tasks_msgs,
		ctx.last_user_message,
		ctx.previous_assistant_response,
		ctx.preserved_skills,
		ctx.recalled_context,
		config,
		ctx.pact.as_ref(),
		pact_validation.as_ref(),
		force,
		preserve_bridge,
	)
	.await?;

	send_compact_after(session).await;

	if force_done {
		session.session.info.consecutive_compressions = 0;
		log_debug!("/done compression: autonomous runway reset for new task phase");
	} else {
		session.session.info.consecutive_compressions += 1;
		log_debug!(
			"Adaptive runway: consecutive_compressions={} (next runway {:.0} calls)",
			session.session.info.consecutive_compressions,
			autonomous_runway(session.session.info.consecutive_compressions)
		);
	}

	// The fold landed, so neither a pending early check nor a deferral carries over.
	session.plan_boundary_pending = false;
	session.fold_deferral = None;

	Ok(true)
}

/// Turn end with a background fold parked: apply it when it has finished so
/// the persisted state is the compacted one — replace, never auto-continue
/// (no agent call happens here; the summary was already paid for). A fold
/// still running stays parked and is collected at the next round: waiting
/// here charged every turn end the full fold latency (up to 20 minutes
/// measured) for a summary the next turn's boundary check would produce
/// again anyway.
pub async fn settle_pending_fold(session: &mut ChatSession, config: &Config) -> Result<bool> {
	let finished = session.fold_job.as_ref().is_some_and(|job| job.handle.is_finished());
	if !finished {
		return Ok(false);
	}
	let job = session.fold_job.take().expect("checked above");
	log_debug!("Turn finished with a completed background fold — applying before save");
	collect_fold_job(session, config, job, false, false)
		.await
		.inspect_err(|error| {
			crate::log_error!("Settled conversation compression failed: {:#}", error);
		})
}

/// Inside the ceiling margin (see `decision::ceiling_reached`): folds are
/// forced and inline here, and a failed one is a hard error for the request —
/// the next rounds would cross the window, and retrying the same failing fold
/// every round is the crawl this replaces.
pub async fn within_ceiling_margin(session: &mut ChatSession, config: &Config) -> bool {
	let current = session.get_full_context_tokens(config).await;
	ceiling_reached(&session.session.info, current, context_ceiling(session, config))
}

pub async fn check_and_compress_conversation(
	session: &mut ChatSession,
	config: &Config,
	operation_rx: tokio::sync::watch::Receiver<bool>,
	trigger: CompressionTrigger,
) -> Result<bool> {
	// Callers can recover through deterministic trimming, but structured output
	// suppresses their info/debug logs. Report the cause before they discard it.
	check_and_compress_conversation_inner(session, config, operation_rx, trigger)
		.await
		.inspect_err(|error| {
			crate::log_error!("Conversation compression failed: {:#}", error);
		})
}

async fn check_and_compress_conversation_inner(
	session: &mut ChatSession,
	config: &Config,
	operation_rx: tokio::sync::watch::Receiver<bool>,
	trigger: CompressionTrigger,
) -> Result<bool> {
	let force_done = matches!(trigger, CompressionTrigger::Done);
	let idle = matches!(trigger, CompressionTrigger::Idle);
	// A forced task boundary or work already in flight supersedes an early check.
	if force_done || session.fold_job.is_some() {
		session.plan_boundary_pending = false;
	}

	// A background fold in flight: collect it when finished (or when a forced
	// trigger cannot wait), otherwise leave it running and skip fresh checks —
	// one fold at a time.
	if session.fold_job.is_some() {
		let finished = session.fold_job.as_ref().is_some_and(|job| job.handle.is_finished());
		// Never run detached NEAR the window: within a few calls of the
		// ceiling, block on the in-flight fold rather than risk the next round
		// overshooting the model window. `ensure_context_within_ceiling` stays
		// the hard error behind this.
		let must_wait = force_done || within_ceiling_margin(session, config).await;
		if finished || must_wait {
			let job = session.fold_job.take().expect("checked above");
			if collect_fold_job(session, config, job, must_wait, force_done).await? {
				return Ok(true);
			}
		// Declined or discarded: fall through — a forced trigger still folds.
		} else {
			return Ok(false);
		}
	}

	// Idle bypasses the fire line like `/done`: `compact_if_cache_expired`
	// already ran the cost math, so only the fold depth is needed here.
	let (should_check, computed_ratio) = if idle {
		user_turn_fold(session, config).map_or((false, MIN_COMPRESSION_RATIO), |fold| (true, fold.ratio))
	} else {
		should_check_compression(session, config).await
	};

	if !force_done && !should_check {
		return Ok(false);
	}

	// Inside the ceiling margin, force compression — inline, deepest ratio,
	// and the AI cannot refuse. The ceiling is the user's explicit safety
	// limit or the model's physical window, whichever is lower.
	let force_ceiling = within_ceiling_margin(session, config).await;
	let force = force_done || force_ceiling;

	// The decision model's veto is a claim the runtime checks, never an order it
	// obeys. A recorded deferral is honoured only while the SAME plan step it
	// was about is still open and the agent does not report itself blocked;
	// anything else (stuck, transcript_minimal, no reason given, a step that
	// has since advanced) is a premise the runtime refutes, and the fold
	// proceeds without a veto. Force skips the judgment: `/done` and the
	// ceiling margin fold now, inline.
	let current_step = crate::mcp::core::plan::active_step_index();
	let agent_blocked = session.last_self_report == Some(crate::session::self_report::SelfReport::Blocked);
	let overruled = match session.fold_deferral {
		Some(deferral) if !force && !idle && deferral.stands_against(current_step, agent_blocked) => {
			// Corroborated: hold without paying for a fold call. The deferral
			// stays recorded — the next eligible round re-judges it against
			// fresh state, and a genuine user turn clears it.
			log_debug!(
				"Fold deferral honoured (reason={}) — no fold this round",
				deferral.reason.as_token()
			);
			return Ok(false);
		}
		Some(deferral) => {
			// Judged and overruled (or superseded by force): consume it so the
			// same refuted premise is not re-litigated on the next round.
			crate::log_info!(
				"Fold deferral overruled (reason={}) — folding without a veto",
				deferral.reason.as_token()
			);
			session.fold_deferral = None;
			true
		}
		None => false,
	};
	// The veto is offered only when the runtime could check the answer. Asking
	// with nothing to check against buys a paid decline the next round must
	// overrule anyway — the shape that used to hold a session unfolded until
	// the ceiling.
	let no_veto = force || overruled || idle || !decision::veto_checkable(current_step, agent_blocked);

	if !force && !idle && session.session.info.total_api_calls < session.fold_cooldown_until_call {
		log_debug!(
			"Fold cooldown after a failed background attempt: {} calls remaining",
			session.fold_cooldown_until_call - session.session.info.total_api_calls
		);
		return Ok(false);
	}

	// /done uses the gentlest fixed ratio: it's a task boundary, so there are no
	// session dynamics to project onto the next task. The hard-ceiling force must
	// NOT fall into that branch: should_check_compression already computed the
	// DEEPEST ratio for the ceiling case, and substituting the gentlest one would
	// under-compress a session that is over the safety limit, looping gentle
	// forced compressions. Regular automatic compressions use the computed depth.
	let target_ratio = if force_done {
		MIN_COMPRESSION_RATIO
	} else {
		computed_ratio
	};

	// Check for cancellation before starting compression (which involves an API call)
	if *operation_rx.borrow() {
		return Err(anyhow::Error::new(crate::session::cancellation::Cancelled));
	}

	// Show animation immediately to avoid perceived lag during decision/summary call
	let animation_manager = get_animation_manager();
	let current_cost = session.session.info.total_cost;
	let max_threshold = config.max_session_tokens_threshold;

	// UNIFIED TOKEN CALCULATION - Use the single source of truth
	let current_context_tokens = session.get_full_context_tokens(config).await as u64;
	animation_manager
		.start_with_params(current_cost, current_context_tokens, max_threshold)
		.await;

	// Surface the phase on the spinner — compression can take several seconds
	// (decision model + summary call). RAII guard guarantees clear_phase
	// runs on every exit path (success, `return`, or `?` propagation).
	animation_manager.set_phase("Compressing conversation…").await;
	struct PhaseGuard<'a>(&'a crate::session::chat::animation_manager::AnimationManager);
	impl Drop for PhaseGuard<'_> {
		fn drop(&mut self) {
			self.0.clear_phase();
		}
	}
	let _phase_guard = PhaseGuard(animation_manager);

	log_debug!("Compression check triggered - asking AI for decision and summary in one call");

	// OPTIMIZATION: Do semantic chunking BEFORE AI call (local, no API cost)
	// This allows us to send context chunks to AI in the same call as decision
	let preserve_recent_user_bridge = !force_done;
	let (start_idx, end_idx) =
		find_compression_range_preserving_turn(&session.session.messages, force, preserve_recent_user_bridge)?;

	// end_idx is already safe from find_compression_range

	if start_idx >= end_idx {
		if force_ceiling && !force_done {
			return Err(anyhow::anyhow!(
				"forced compression has no eligible history while preserving the current exchange and task boundary (range {}..={})",
				start_idx,
				end_idx
			));
		}
		log_info!("Compression skipped: no eligible history (range invalid)");
		return Ok(false);
	}

	// SKILL PRESERVATION: skill injections land as user-role messages with
	// content wrapped in <skill name="..."> tags (see add_user_message in
	// skill_auto::load_env_skills and skill::execute_use → inbox). If they
	// fall inside the drain range they get wiped by compression, and the AI
	// loses the domain guidance that was active. Extract them here so
	// apply_compression can re-insert them between the anchor and the summary.
	//
	// Automatic long-running compression keeps active skills because the same
	// task is continuing. `/done` is a task boundary: preserve no injected
	// skills (including env-loaded ones); normal activation can inject whatever
	// the next task actually needs.
	let skill_names_to_preserve: Vec<String> = if preserves_active_skills(trigger) {
		crate::session::context::current_session_id()
			.map(|sid| crate::session::context::get_active_skills(&sid))
			.unwrap_or_default()
	} else {
		Vec::new()
	};
	let preserved_skills = collect_preserved_skills(
		&session.session.messages,
		start_idx + 1,
		end_idx,
		&skill_names_to_preserve,
	);

	// Recall grace window rides the same task-continuity gate as skills: an
	// automatic fold continues the task, so freshly recalled blocks stay live;
	// `/done` is a task boundary and pins nothing.
	let recalled_context = if preserves_active_skills(trigger) {
		collect_recent_recall_context(&session.session.messages, start_idx + 1, end_idx)
	} else {
		Vec::new()
	};

	// COMPRESS-ALL: Extract user messages BEFORE compression.
	//
	// Two paths feed user intent into the post-compression session:
	//   1. USER TASKS section inside the summary text — older real user
	//      messages, full text, never
	//      truncated. The summary becomes input to the next compression
	//      cycle's AI, so untruncated text is what makes intent durable
	//      across multiple compressions.
	//   2. The current turn is either kept structurally as the exact previous
	//      assistant/new-user pair, or carried across a later autonomous fold in
	//      a continuation envelope containing both exact bodies.
	//
	// Filters excluded from `all_user_msgs`:
	//   - skill messages (`<skill name="…">…</skill>`) — preserved
	//     verbatim via `preserved_skills`, never user intent.
	//   - synthetic continuation messages from prior compression cycles
	//     (`apply::is_continuation_message`) — they're conversation
	//     plumbing, not real user asks. Including them would let the
	//     "Please continue."-style degradation chain reappear.
	let user_msg_filter = |m: &&crate::session::Message| -> bool { crate::session::is_real_user_task_message(m) };

	let all_user_msgs: Vec<&crate::session::Message> = session.session.messages[start_idx + 1..=end_idx]
		.iter()
		.filter(user_msg_filter)
		.collect();

	// FALLBACK: the drained range has no fresh real user message (e.g. a long
	// autonomous tool loop, or a barren re-compaction after the last user ask
	// was already folded into a continuation wrapper). Recover intent in order:
	//   1. The most recent prior <continuation> wrapper's <task> — this is where
	//      the active ask lives after it's been compacted once. Without this the
	//      task DECAYS to the anchor and the model snaps back to the original
	//      request across repeated compactions.
	//   2. The most recent real user message in the surviving prefix
	//      [..=start_idx] (covers a single-turn loop where the anchor IS the
	//      user message).
	let latest_real_user_idx = session
		.session
		.messages
		.iter()
		.rposition(crate::session::is_real_user_task_message);
	let last_user_message: Option<crate::session::Message> = latest_real_user_idx
		.and_then(|idx| session.session.messages.get(idx).cloned())
		.or_else(|| {
			session.session.messages[start_idx + 1..=end_idx]
				.iter()
				.rev()
				.find(|m| m.role == "user" && apply::is_continuation_message(&m.content))
				.and_then(|m| apply::extract_continuation_task(&m.content))
				.map(|task| crate::session::Message {
					role: "user".to_string(),
					content: task,
					..Default::default()
				})
				.or_else(|| {
					session.session.messages[..=start_idx]
						.iter()
						.rev()
						.find(user_msg_filter)
						.cloned()
				})
		});
	let previous_assistant_response = latest_real_user_idx
		.and_then(|user_idx| {
			session.session.messages[..user_idx]
				.iter()
				.rev()
				.find(|message| message.role == "assistant")
				.map(|message| message.content.clone())
		})
		.or_else(|| {
			session.session.messages[start_idx + 1..=end_idx]
				.iter()
				.rev()
				.find(|message| message.role == "user" && apply::is_continuation_message(&message.content))
				.and_then(|message| apply::extract_previous_assistant_response(&message.content))
		});

	// USER TASKS: drained real user requests, untruncated. Exclude the latest
	// only when it was drained and will be carried by the continuation envelope;
	// a structurally preserved latest request is outside this list already.
	let user_tasks_msgs: Vec<String> = {
		let latest_user_is_drained = latest_real_user_idx.is_some_and(|idx| idx <= end_idx);
		let exclude_last = if latest_user_is_drained && !all_user_msgs.is_empty() {
			&all_user_msgs[..all_user_msgs.len() - 1]
		} else {
			&all_user_msgs[..]
		};
		// A drained copy of the latest request (a retry re-sent it) is not an
		// earlier request: listing it as "already superseded" both repeats the
		// live task verbatim and tells the model it is not the active one.
		let latest = latest_real_user_idx.map(|idx| session.session.messages[idx].content.trim());
		let earlier: Vec<&str> = exclude_last
			.iter()
			.map(|m| m.content.trim())
			.filter(|content| Some(*content) != latest)
			.collect();
		earlier[earlier.len().saturating_sub(4)..]
			.iter()
			.map(|content| content.to_string())
			.collect()
	};

	// Calculate tokens before compression (all messages that will be removed)
	let tokens_before = calculate_range_tokens(session, start_idx + 1, end_idx)?;

	// Skill messages are preserved verbatim (see preserved_skills above) —
	// exclude them from the AI summarizer input so we don't burn tokens
	// paraphrasing instructions we'll re-inject word-for-word.
	//
	// Continuation wrappers from prior compression cycles are also excluded:
	// they're synthetic plumbing, not real user content. The real intent
	// they wrap is already captured in the prior summary's USER TASKS (which
	// IS in the drained range as an assistant message), so dropping the
	// wrapper avoids confusing the summarizer with meta-instructions and
	// prevents recursive "continuation of continuation" phrasing in the
	// new summary text.
	let messages_to_compress: Vec<crate::session::Message> = session.session.messages[start_idx + 1..=end_idx]
		.iter()
		.filter(|m| !(m.role == "user" && is_synthetic_user_message(&m.content)))
		.cloned()
		.collect();

	// PACT is built from the exact drain slice, including system-managed runtime
	// events. Those events must remain visible as low-authority triggers without
	// ever being mistaken for the genuine user task. Skills/instructions are
	// excluded structurally by the packet builder and preserved through their
	// existing dedicated paths.
	let pact_started = std::time::Instant::now();
	let mut pact = if config.compression.attention.enabled || config.compression.attention.governance.enabled {
		Some(
			attention::build(
				session,
				start_idx + 1,
				end_idx,
				target_ratio,
				config.compression.attention.enabled,
				force_done,
			)
			.await?,
		)
	} else {
		None
	};
	if let Some(pact) = pact.as_mut() {
		let session_id = session.session.info.name.clone();
		pact.prune_dead_tool_packets(&session_id).await;
	}

	// `analysis_findings` is runtime state, while the rendered summary is what
	// survives on disk. Rebuild the store deterministically on resume before the
	// prior summary is stripped from the compressor prompt. Normal live sessions
	// retain the store across user follow-ups, so this branch is resume-only in
	// practice.
	if session.analysis_findings.is_empty() {
		let restored = knowledge::latest_analysis_findings(&session.session.messages);
		if !restored.is_empty() {
			crate::log_debug!(
				"Compression: restored {} analysis findings from latest summary",
				restored.len()
			);
			session.analysis_findings = restored;
		}
	}

	let ctx = FoldContext {
		start_idx,
		end_idx,
		fingerprint: fold_fingerprint(&session.session.messages, start_idx, end_idx),
		fold_point: session.session.messages.len(),
		tokens_before,
		current_context_tokens,
		user_tasks_msgs,
		last_user_message,
		previous_assistant_response,
		preserved_skills,
		recalled_context,
		pact,
		preserve_recent_user_bridge,
		started: pact_started,
		detached: false,
		step: current_step,
		no_veto,
	};

	let prepared = ai::prepare_decision(
		session,
		config,
		&messages_to_compress,
		ctx.pact.as_ref(),
		no_veto,
		target_ratio,
	)?;

	// Unforced folds run in the background: the paid decision+summary call is
	// the slow part (minutes on big transcripts), and nothing about it needs
	// the live session once the prompt is built. The agent keeps working; the
	// summary is applied at the next round boundary. Forced folds (ceiling,
	// /done) cannot proceed without the result and stay inline.
	if !force && !idle {
		let config_for_task = config.clone();
		let task_prepared = prepared.clone();
		let (cancel, task_rx) = tokio::sync::watch::channel(false);
		let handle = tokio::spawn(async move {
			ai::run_decision_call(
				&config_for_task,
				task_prepared.system_content,
				task_prepared.user_content,
				task_prepared.schema,
				task_rx,
			)
			.await
		});
		session.fold_job = Some(FoldJob {
			handle,
			ctx,
			prepared,
			cancel,
		});
		crate::session::notice::supervisor_notice("compaction started in background");
		log_debug!("Compression decision spawned in background");
		return Ok(false);
	}

	let (summary, usage) = ai::run_decision_call(
		config,
		prepared.system_content,
		prepared.user_content,
		prepared.schema,
		operation_rx,
	)
	.await
	.inspect_err(|error| ai::record_decision_usage(session, ai::unparsed_usage(error)))?;
	finish_fold(session, config, ctx, summary, usage, force, force_done).await
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "gate_tests.rs"]
mod gate_tests;

#[cfg(test)]
#[path = "compression_e2e_tests.rs"]
mod compression_e2e_tests;
