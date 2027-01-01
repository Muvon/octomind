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

// Materialise a compression decision against the session: drain the chosen
// range, insert the synthetic summary message (with inherited response_id for
// chain continuity), re-inject the most recent user turn, fold knowledge,
// update anchor + token bookkeeping. Pure side-effects on `ChatSession`.

use super::knowledge::{
	fold_analysis_findings, fold_critical_knowledge, format_compressed_entry_with_context,
	format_compressed_entry_with_pact,
};
use super::schema::{render_pact_summary, render_summary, CompressionSummary};
use crate::log_debug;
use crate::session::chat::file_context;
use crate::session::chat::session::ChatSession;
use anyhow::Result;

// Continuation-wrapper vocabulary lives in `crate::session` so the builder here
// and every reader of the live task (recall, resolve, verify-gate, recitation)
// agree on one spelling.
use crate::session::{CONTINUATION_FALLBACK_INTENT, CONTINUATION_TAG_OPEN};

const PREVIOUS_ASSISTANT_OPEN: &str = "<previous_assistant_response>";
const PREVIOUS_ASSISTANT_CLOSE: &str = "</previous_assistant_response>";

/// Ceiling on the total `<file_context>` payload injected into a compression
/// summary. The injection must always be small next to what compression
/// drains, or a single fold can grow the context instead of shrinking it.
const MAX_FILE_CONTEXT_TOKENS: usize = 8_000;
/// Per-entry span clamp so one file cannot eat the whole budget in a single
/// requested range.
const MAX_FILE_CONTEXT_ENTRY_LINES: usize = 400;

/// Recall grace window: a `recall` tool result stays pinned live across
/// compression for this many further model steps (assistant messages). A
/// recall is the strongest relevance signal there is — the model explicitly
/// asked for that block for the CURRENT step; folding it away forces a paid
/// re-recall or a guess (arXiv 2608.00902: compaction decisions made before
/// the query is known are the ones that hurt). After the window the pin
/// expires — the archive copy stays addressable as usual.
const RECALL_GRACE_STEPS: usize = 3;
/// Ceiling on re-injected recall payloads, mirroring MAX_FILE_CONTEXT_TOKENS:
/// the injection must always be small next to what compression drains.
const MAX_RECALL_CONTEXT_TOKENS: usize = 8_000;

/// `Message::name` carried by every compression summary inserted into the
/// conversation — this module's conversation summaries and the task summaries
/// from `mcp/core/plan/compression.rs` alike. Structural, so detection never
/// depends on the rendered body text (which gets prefixed with the
/// earlier-requests and plan sections).
pub(crate) const COMPRESSION_MESSAGE_NAME: &str = "plan_compression";

/// Heading prepended to multi-turn compression summaries when earlier user
/// requests are carried forward ahead of `<conversation_summary ...>`.
pub(super) const EARLIER_REQUESTS_HEADER: &str =
	"## EARLIER USER REQUESTS (history — already superseded, NOT the active task)\n";

pub(super) const EARLIER_REQUESTS_BYTES: &str = "<!-- earlier-requests-bytes: ";

pub(super) const PLAN_SUFFIX: (&str, &str) = ("\n\nCurrent plan we are working on:\n<plan>\n", "\n</plan>");
pub(super) const BACKGROUND_SUFFIX: (&str, &str) = (
	"\n\nActive background automation (already running — do NOT schedule or start it again; manage by the IDs shown):\n<background>\n",
	"\n</background>",
);
pub(super) const RECALL_SUFFIX: (&str, &str) = (
	"\n\nRecently recalled archive content (you retrieved this within the last few steps — it is still current for the active task; do NOT call recall again for it):\n<recalled_context>\n",
	"\n</recalled_context>",
);

/// Frame the numbered requests without escaping or altering their text.
pub(super) fn prepend_live_requests(user_tasks: &str, base_entry: &str) -> String {
	let bytes = user_tasks.len() + "\n\n".len();
	format!("{EARLIER_REQUESTS_HEADER}{EARLIER_REQUESTS_BYTES}{bytes} -->\n{user_tasks}\n\n{base_entry}")
}

/// True if `content` is a synthetic continuation wrapper inserted by a
/// prior compression cycle (not a real user ask). Mirrors the
/// skill-message detection pattern used elsewhere in the session.
pub(super) fn is_continuation_message(content: &str) -> bool {
	content.trim_start().starts_with(CONTINUATION_TAG_OPEN)
}

/// Recover the `<task>…</task>` intent from a prior continuation wrapper.
///
/// A barren re-compaction (autonomous tool loop, no fresh user message in the
/// drain range) leaves the active task living ONLY inside the previous cycle's
/// continuation wrapper. Since that wrapper is excluded from `all_user_msgs`,
/// without this the intent decays to the anchor/instructions. Extracting it
/// here lets the active task propagate across compactions.
///
/// Returns None when `content` isn't a continuation wrapper, has no `<task>`,
/// or carries only the synthetic fallback placeholder (no real intent).
pub(super) fn extract_continuation_task(content: &str) -> Option<String> {
	crate::session::continuation_task(content).map(str::to_string)
}

/// Recover the exact assistant response paired with the user request from a
/// prior continuation envelope, allowing the pair to survive repeated folds.
pub(super) fn extract_previous_assistant_response(content: &str) -> Option<String> {
	let trimmed = content.trim_start();
	if !trimmed.starts_with(CONTINUATION_TAG_OPEN) {
		return None;
	}
	let start = trimmed.find(&format!("\n{PREVIOUS_ASSISTANT_OPEN}"))? + 1 + PREVIOUS_ASSISTANT_OPEN.len();
	let end = trimmed[start..].find(PREVIOUS_ASSISTANT_CLOSE)? + start;
	let response = &trimmed[start..end];
	(!response.is_empty()).then(|| response.to_string())
}

/// Select the validated active frontier that the model should resume after
/// PACT compression. The exact user request remains separately preserved in
/// the wrapper for task identity, constraints, and completion verification.
/// A pending/tentative/unknown `next_action` is source-attributed and has
/// survived PACT validation; an established/failed/superseded action is not a
/// live frontier. When no pending `next_action` exists, a pending `open_loop`
/// — an unresolved thread such as a proposal awaiting user approval — is the
/// frontier; without that fallback a completed request is replayed verbatim
/// as <task> and the model re-executes finished work. Newest unit wins across
/// both kinds. Legacy compression keeps its existing request-as-task path.
fn select_continuation_action(summary: &CompressionSummary, pact_enabled: bool) -> Option<String> {
	if !pact_enabled {
		return None;
	}

	summary
		.folded_units
		.iter()
		.rev()
		.find(|unit| {
			matches!(unit.kind.as_str(), "next_action" | "open_loop")
				&& matches!(unit.status.as_str(), "pending" | "tentative" | "unknown")
				&& !unit.text.trim().is_empty()
		})
		.map(|unit| unit.text.trim().to_string())
}

/// Build the continuation wrapper for the trailing user turn after a
/// compressed summary. `request` is the exact most recent real user message;
/// `action` is the validated frontier the work has already advanced to.
/// Keeping them separate prevents a contextual acknowledgement such as
/// "Should work now" from being replayed as a fresh instruction after the
/// summary correctly recorded that the monitor is already running.
///
/// Shape:
/// ```text
/// <continuation>
/// The conversation summary above is the concise record of prior work;
/// its archive is the lossless record. Resume from where the previous
/// turn left off; prefer `recall` on the cited block, else read the archive, rather than guessing an omitted exact
/// detail.
///
/// {plan continuation note, only when a plan is active}
/// <previous_assistant_response>{exact preceding assistant response}</previous_assistant_response>
/// <request>{exact user request}</request>
/// <task>{validated resumption action}</task>
/// </continuation>
/// ```
///
/// `plan_active` adds an explicit "continue the active plan" line — without
/// it, a post-compression model re-entering its plan-first protocol calls
/// plan(start), gets steered to reset, and wipes completed-task history.
fn build_continuation_content(
	previous_assistant_response: Option<&str>,
	request: Option<&str>,
	action: Option<&str>,
	plan_active: bool,
) -> String {
	let task_body = action.or(request).unwrap_or(CONTINUATION_FALLBACK_INTENT);
	let previous_assistant_block = previous_assistant_response
		.map(|response| format!("{PREVIOUS_ASSISTANT_OPEN}{}{PREVIOUS_ASSISTANT_CLOSE}\n", response))
		.unwrap_or_default();
	// When no validated frontier advanced past the request, `task_body` is the
	// request verbatim, so a separate `<request>` block would embed the entire
	// request a SECOND time. A request can be tens of thousands of tokens (a
	// single "edit every block below" ask), and duplicating it made the fold's
	// own output outweigh the drained range — the measured "Compression
	// INCREASED context" failure that then loops the hard-ceiling retry until it
	// hits the window. Emit `<request>` only when it differs from `<task>`; the
	// anti-replay separation exists exactly for that case.
	let request_block = request
		.filter(|request| *request != task_body)
		.map(|request| format!("<request>{request}</request>\n"))
		.unwrap_or_default();
	let continuation_note = match (action, request) {
		(Some(action), Some(request)) if action != request => {
			"<previous_assistant_response> and <request> preserve the exact turn boundary. <request> is the user's request this work serves: the summary records what is already done for it, so do not redo that, and finish what it still needs. <task> is where the work stood when the summary was written: resume there."
		}
		(Some(_), None) => "<task> is where the work stood when the summary was written: resume there.",
		_ => {
			"<previous_assistant_response> preserves the exact turn boundary. <task> is the user's request this work serves: the summary records what is already done for it, so do not redo that, and finish what it still needs."
		}
	};
	let plan_note = if plan_active {
		"An execution plan is already active (shown in the summary above) — continue its current task; never call plan(start) or plan(reset) to re-create it.\n\n"
	} else {
		""
	};
	// Deterministically preserve awareness of detached jobs that are still
	// running: the launch message may have just been folded away, but their
	// result will still arrive as a message (the watch registry survives
	// compaction). This is read straight from the registry, not left to the
	// summarizer. Empty outside a live session (e.g. in unit tests).
	let jobs_block = {
		let pending = crate::session::background_jobs::pending_labels();
		if pending.is_empty() {
			String::new()
		} else {
			let list = pending
				.iter()
				.map(|job| format!("- {job}"))
				.collect::<Vec<_>>()
				.join("\n");
			format!(
				"<background_jobs_running>\n\
				As of this point these detached shell jobs were still running. Their output comes back to you as a message the moment each finishes — do NOT relaunch them, launch variants of them, poll them, or wait on them by hand. While they run, keep working on anything that does not need their results (read or review related code, write or update tests, prepare the next edit); only when nothing like that is left, reply with a short status and no tool call: each result arrives as your next user message. If that completion message never arrives (for example because this session was resumed in a fresh process), the job is gone: re-run the command whose result you still need.\n\
				{list}\n\
				</background_jobs_running>\n\n"
			)
		}
	};
	// Same contract for backgrounded tap-runs: the agent's reply arrives as
	// a message, so the model must not relaunch or poll one that is still working.
	let tap_runs_block = {
		let pending = crate::session::tap_runs::pending_labels();
		if pending.is_empty() {
			String::new()
		} else {
			let list = pending
				.iter()
				.map(|run| format!("- {run}"))
				.collect::<Vec<_>>()
				.join("\n");
			format!(
				"<tap_runs_running>\n\
				As of this point these backgrounded tap-runs were still working. Each reply is delivered to you as a message the moment that agent finishes — do NOT relaunch them, poll them, or wait on them by hand. To continue a dialog with one after its reply arrives, pass its id as `session` on a later `tap(action=\"run\")` call; while it still works, `run` is rejected (use `send`; a workflow accepts no prompt).\n\
				{list}\n\
				</tap_runs_running>\n\n"
			)
		}
	};
	format!(
		"<continuation>\n\
		The conversation summary above is the concise record of prior work on this task, and its archive points to the lossless transcript. Resume from where the previous turn left off; do not restart or re-discover what is already established. If an exact detail required for the next action is absent, prefer the `recall` tool on the cited block; otherwise read the archive before acting; never guess. {continuation_note}\n\n\
		{}{}{}{}{}<task>\n{}\n</task>\n\
		</continuation>",
		plan_note,
		jobs_block,
		tap_runs_block,
		previous_assistant_block,
		request_block,
		task_body
	)
}

/// Render the session's live background automation state (scheduled entries
/// and running monitors) for embedding into the compressed summary. Without
/// this, compression drains the tool exchanges that created them and the
/// post-compression model re-schedules/re-starts duplicates. Returns None
/// when nothing is scheduled and no monitor is running.
fn render_background_state() -> Option<String> {
	let mut sections = Vec::new();
	if let Some(schedules) = crate::mcp::orchestration::schedule::core::render_pending_entries() {
		sections.push(schedules);
	}
	if let Some(session_id) = crate::session::context::current_session_id() {
		if let Some(monitors) = crate::mcp::orchestration::monitor::render_running_monitors(&session_id) {
			sections.push(monitors);
		}
	}
	if sections.is_empty() {
		None
	} else {
		Some(sections.join("\n\n"))
	}
}

/// Rebuild the two rolling content-cache boundaries after every compression
/// mutation and reinjection has finished.
///
/// The first marker stays on the unchanged pre-compression anchor so the
/// provider can reuse the longest stable prefix. The second marker is placed
/// on the final message in the newly compacted state. If the structural anchor
/// is the system message (which uses its own cache slot), the generated summary
/// becomes the first *content* marker so both content slots remain useful.
fn align_compression_cache_markers(
	messages: &mut [crate::session::Message],
	anchor_idx: usize,
	summary_idx: usize,
	supports_caching: bool,
) {
	for message in messages.iter_mut().filter(|message| message.role != "system") {
		message.cached = false;
		message.cache_ttl = None;
	}

	if !supports_caching || messages.is_empty() {
		return;
	}

	let first_idx = match messages.get(anchor_idx) {
		Some(anchor) if anchor.role != "system" => anchor_idx,
		Some(_) if summary_idx < messages.len() => summary_idx,
		_ => return,
	};

	if let Some(first) = messages.get_mut(first_idx) {
		first.cached = true;
		// Only the unchanged preamble boundary gets the long TTL. A generated
		// summary is new content and follows the normal rolling-cache lifetime.
		if first_idx == anchor_idx {
			first.cache_ttl = Some("1h".to_string());
		}
	}

	let final_idx = messages.len() - 1;
	if final_idx != first_idx {
		if let Some(last) = messages.get_mut(final_idx) {
			last.cached = true;
			last.cache_ttl = None;
		}
	}
}

/// Apply compression: drain all messages, insert summary, re-inject recent user messages.
/// Pulls structured file contexts and critical knowledge directly from the
/// typed summary — no markdown re-parsing.
///
/// `fold_point` is the transcript length the fold was prepared from. A
/// background fold that outlives its turn lands after the user's next request;
/// that request sits past the fold point and stays after the summary verbatim.
#[allow(clippy::too_many_arguments)]
pub(super) async fn apply_compression(
	session: &mut ChatSession,
	start_idx: usize,
	end_idx: usize,
	fold_point: usize,
	summary: &CompressionSummary,
	tokens_before: u64,
	current_context_tokens: u64,
	user_tasks_msgs: Vec<String>,
	last_user_message: Option<crate::session::Message>,
	previous_assistant_response: Option<String>,
	preserved_skills: Vec<crate::session::Message>,
	recalled_context: Vec<String>,
	config: &crate::config::Config,
	pact: Option<&super::attention::PactContext>,
	pact_validation: Option<&super::attention::ValidationReport>,
	force: bool,
	tail_carries_user_request: bool,
) -> Result<()> {
	let continuation_request = last_user_message
		.as_ref()
		.map(|message| message.content.clone())
		.filter(|request| !request.trim().is_empty());
	let continuation_action = select_continuation_action(summary, pact.is_some());

	// PACT commit checks run before ANY live session mutation. Governance is
	// recomputed from the still-live transcript as of the fold point, then the
	// full drain is archived and every stable packet ID is dereferenced back to
	// byte-identical messages.
	// Optional compression aborts on either failure; a forced hard-ceiling
	// compression may proceed without recall only when storage itself is the
	// failing component, because retaining the oversized context can deadlock the
	// session. Governance failure is never bypassed.
	if config.compression.attention.governance.enabled && config.compression.attention.governance.verify_hash {
		if let Some(pact) = pact {
			pact.verify_governance(session, fold_point)?;
		}
	}

	// The fold's goal was resolved from the request at the fold point, not from
	// one that arrived past it while a background fold ran.
	let fold_task_sig =
		crate::session::latest_real_user_task_content(session.session.messages.get(..fold_point).ok_or_else(|| {
			anyhow::anyhow!(
				"fold point {} is past the live transcript ({} messages)",
				fold_point,
				session.session.messages.len()
			)
		})?)
		.map(crate::session::anchor::task_sig);

	let compression_id = crate::mcp::core::plan::compression::get_compression_id(&session.session.info.name)?;
	let (archive_bundle, archive_fallback_reason) = if let Some(pact) = pact {
		let archive_result = {
			let drained = &session.session.messages[start_idx + 1..=end_idx];
			super::archive::archive_messages_with_index(
				&session.session.info.name,
				&compression_id,
				drained,
				&pact.packets,
			)
			.and_then(|bundle| {
				pact.verify_archive(&bundle, drained)?;
				Ok(bundle)
			})
		};
		match archive_result {
			Ok(bundle) => (Some(bundle), None),
			Err(error) if force => {
				let reason = error.to_string();
				crate::log_error!(
					"PACT archive verification failed under forced compression: {} — exact recall is unavailable for this cycle",
					error
				);
				(None, Some(reason))
			}
			Err(error) => {
				return Err(anyhow::anyhow!(
					"PACT archive verification failed before drain; compression aborted: {error}"
				));
			}
		}
	} else {
		(None, None)
	};
	let legacy_archive_path = if pact.is_none() {
		let drained = &session.session.messages[start_idx + 1..=end_idx];
		super::archive::archive_messages(&session.session.info.name, &compression_id, drained)
	} else {
		None
	};

	let pact_live = pact.is_some() && config.compression.attention.enabled;
	// Legacy knowledge fields have no source IDs. Once PACT is live, committing
	// them into runtime stores would create an unvalidated authority channel that
	// can outlive the attributed folded units. Existing pre-PACT stores remain
	// available as unverified attention context, but only validated folds may add
	// new model-authored durable state.
	if !pact_live {
		fold_critical_knowledge(session, config, &summary.critical_knowledge);
	}

	// Accumulate findings in CODE, not by asking the model. Measured over 19
	// compactions of one session the model rewrote `analysis_findings` from
	// scratch every cycle despite the carry-forward instruction — one cycle
	// dropped all 9 prior findings and kept 0, deleting the root cause the
	// agent had already established, which it then re-derived 37 times. The
	// model's list is treated as "what I learned this cycle"; the union is
	// authoritative and is what gets rendered.
	let finding_focus = format!(
		"{}\n{}\n{}",
		summary.original_request, summary.current_task, summary.next_steps
	);
	let accumulated_findings = if pact_live {
		Vec::new()
	} else {
		fold_analysis_findings(session, config, &summary.analysis_findings, &finding_focus).await
	};
	let summary = &CompressionSummary {
		analysis_findings: accumulated_findings,
		..summary.clone()
	};

	// Render the typed summary to the markdown body that gets inserted into
	// the session as the compressed turn. Sections appear only when they
	// carry signal so the body stays terse on early or sparse compressions.
	let summary_body = if pact_live {
		render_pact_summary(summary)
	} else if let Some(pact) = pact {
		// Governance-only PACT normalized both fields to the pinned task, which
		// the pinned band already covers — rendering them repeats the request
		// twice more.
		let pinned_task = pact.pinned.task.text.as_str();
		let mut body = summary.clone();
		if body.original_request == pinned_task {
			body.original_request.clear();
		}
		if body.current_task == pinned_task {
			body.current_task.clear();
		}
		render_summary(&body)
	} else {
		render_summary(summary)
	};

	// File context: structured array → tuple form expected by the legacy
	// renderer. Validate line ranges (start <= end, both > 0); drop invalid
	// entries silently rather than failing compression.
	//
	// HARD CAP: the fold model requests arbitrary ranges — a real session
	// asked for lines 1:9875 of a bench log and the render inlined ~318k
	// tokens into the summary, so compression ADDED more than it drained
	// (reported as "0 tokens saved") and wedged the context above the model
	// ceiling. Clamp every entry's span and stop admitting entries once the
	// total budget is spent; whole entries are dropped and logged, never
	// silently truncated mid-render.
	let mut fc_budget = MAX_FILE_CONTEXT_TOKENS;
	let mut file_contexts: Vec<(String, usize, usize)> = Vec::new();
	for fc in &summary.file_context {
		if fc.start_line == 0 || fc.start_line > fc.end_line {
			continue;
		}
		let end_line = fc
			.end_line
			.min(fc.start_line.saturating_add(MAX_FILE_CONTEXT_ENTRY_LINES - 1));
		let ranges = pact.filter(|_| pact_live).map_or_else(
			|| vec![(fc.start_line, end_line)],
			|pact| pact.unretained_ranges(&fc.filepath, fc.start_line, end_line),
		);
		for (start, end) in ranges {
			let entry = (fc.filepath.clone(), start, end);
			let cost = crate::session::estimate_tokens(&file_context::generate_file_context_content(
				std::slice::from_ref(&entry),
			));
			if cost > fc_budget {
				crate::log_debug!(
					"Compression: dropped file context {} ({}:{}) — {} tokens over remaining budget {}",
					entry.0,
					entry.1,
					entry.2,
					cost,
					fc_budget
				);
				continue;
			}
			fc_budget -= cost;
			file_contexts.push(entry);
		}
	}

	let file_context_content = if !file_contexts.is_empty() {
		crate::log_debug!(
			"Compression: AI requested {} file context(s) for continuation",
			file_contexts.len()
		);
		for (filepath, start, end) in &file_contexts {
			crate::log_debug!("  - {} (lines {}-{})", filepath, start, end);
		}
		file_context::generate_file_context_content(&file_contexts)
	} else {
		String::new()
	};

	let base_entry = if let Some(pact) = pact {
		// The request the post-fold user turn holds verbatim: the newest real
		// request in the preserved tail, else the one the wrapper will embed. A
		// background fold can land after a newer request arrived, so the tail is
		// read, not assumed to hold `continuation_request`.
		let carried_request = if tail_carries_user_request {
			session.session.messages[end_idx + 1..]
				.iter()
				.rev()
				.find(|message| crate::session::is_real_user_task_message(message))
				.map(|message| message.content.as_str())
		} else {
			continuation_request.as_deref()
		};
		format_compressed_entry_with_pact(
			&summary_body,
			&file_context_content,
			compression_id.clone(),
			archive_bundle.as_ref(),
			pact,
			carried_request,
		)
	} else {
		format_compressed_entry_with_context(
			&summary_body,
			&file_context_content,
			compression_id.clone(),
			legacy_archive_path.as_deref(),
		)
	};

	// Prepend the earlier-requests section (last 4 user requests, excluding the
	// appended one). These are raw user messages — not AI-rephrased — so intent
	// is never lost. The heading says "earlier" explicitly: an ambiguous "USER
	// TASKS" list reads as a to-do list, and a post-compaction model will pick
	// the first entry and redo finished work.
	let compressed_entry = if user_tasks_msgs.is_empty() {
		base_entry
	} else {
		let user_tasks = user_tasks_msgs
			.iter()
			.enumerate()
			.map(|(i, msg)| format!("{}. {}", i + 1, msg))
			.collect::<Vec<_>>()
			.join("\n");
		if pact.is_some_and(|pact| pact.live_enabled()) {
			prepend_live_requests(&user_tasks, &base_entry)
		} else {
			format!("{EARLIER_REQUESTS_HEADER}{user_tasks}\n\n{base_entry}")
		}
	};

	// Append the current active plan (if any) to the summary so the model doesn't have
	// to spend an extra `plan(list)` turn right after compression just to recover state.
	// Absence of a plan → no section injected.
	let plan_display = crate::mcp::core::plan::core::get_current_plan_display().await;
	let plan_active = plan_display.is_ok();
	let compressed_entry = match plan_display {
		Ok(plan_display) => {
			let (open, close) = PLAN_SUFFIX;
			format!("{compressed_entry}{open}{}{close}", plan_display.trim())
		}
		Err(_) => compressed_entry,
	};

	// Append live background state (scheduled entries, running monitors) so the
	// post-compression model knows they already exist and doesn't re-create
	// duplicates. Absence of state → no section injected.
	let compressed_entry = match render_background_state() {
		Some(state) => {
			let (open, close) = BACKGROUND_SUFFIX;
			format!("{compressed_entry}{open}{state}{close}")
		}
		None => compressed_entry,
	};

	// Recall grace window: archive blocks the model explicitly retrieved within
	// the last few steps are still load-bearing for the current step — folding
	// them away forces a paid re-recall or a guess. Re-injected verbatim,
	// budget-capped in collect_recent_recall_context. Absence → no section.
	let compressed_entry = if recalled_context.is_empty() {
		compressed_entry
	} else {
		crate::log_debug!(
			"Compression: pinned {} recently recalled block(s) through the fold",
			recalled_context.len()
		);
		let (open, close) = RECALL_SUFFIX;
		format!("{compressed_entry}{open}{}{close}", recalled_context.join("\n---\n"))
	};

	// A continuation carries the same request; dating it at compaction makes
	// every active plan appear superseded by a user request that never happened.
	let request_timestamp = crate::session::latest_task_timestamp(&session.session.messages);

	// COMPRESS-ALL: Drain everything from start_idx+1 to end_idx
	let (messages_removed, _) = session.remove_messages_in_range(start_idx, end_idx)?;

	// Provider response ids chain server-side history (OpenAI/xAI
	// `previous_response_id`, OctoHub `previous_completion_id`): with one present
	// the next request sends only the delta and the server replays everything it
	// stored under that id — including the turns just folded. Any id surviving
	// compaction resurrects the uncompressed transcript (measured on gpt-5.6:
	// 508k tokens billed per call against a 145k local view). Strip every id so
	// the next request rebases onto the compacted transcript; the response it
	// returns restarts the chain from there.
	for message in session.session.messages.iter_mut().filter(|m| m.role == "assistant") {
		message.id = None;
	}

	// Insert the post-compression state first. Cache markers are aligned only
	// after every reinjection has finished, so the second boundary really is the
	// end of the current state.
	let supports_caching = crate::session::model_supports_caching(&session.session.info.model);

	let now = std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.unwrap_or_default()
		.as_secs();

	// Insert preserved active skills FIRST, between the anchor and the summary.
	// Skills carry no cache markers — the two-marker budget is reserved for the
	// stable boundary + final compacted state. Order is
	// preserved relative to each other, matching the user's expectation that
	// active skills sit at the top of the recovered context:
	//   [system, anchor(marker#1), skill1, skill2, …, summary, user(marker#2), …]
	let skill_count = preserved_skills.len();
	for (i, mut skill_msg) in preserved_skills.into_iter().enumerate() {
		// Defensive: clear cache markers so we never blow the 2-marker budget.
		skill_msg.cached = false;
		skill_msg.cache_ttl = None;
		session.session.messages.insert(start_idx + 1 + i, skill_msg);
	}
	if skill_count > 0 {
		log_debug!(
			"Compression: preserved {} active skill message(s) across compression",
			skill_count
		);
	}

	// Summary marker placement is finalized after all reinjections below.
	let summary_msg = crate::session::Message {
		role: "assistant".to_string(),
		content: compressed_entry.clone(),
		timestamp: now,
		cached: false,
		name: Some(COMPRESSION_MESSAGE_NAME.to_string()),
		..Default::default()
	};
	session
		.session
		.messages
		.insert(start_idx + 1 + skill_count, summary_msg);

	// Re-injected continuation message. This is a synthetic
	// <continuation> wrapper, never
	// the raw user message verbatim. The wrapper:
	//   - signals to the model that this is an in-progress task (the
	//     summary above captures completed work), preventing "fresh
	//     start" hallucinations after compression;
	//   - preserves the most recent real user request inside <request> for
	//     runtime task identity, while <task> carries the validated active
	//     frontier so the model does not replay an already-handled follow-up;
	//   - is tagged so the next compression cycle's user-msg filter skips
	//     it (see `is_continuation_message`), keeping USER TASKS sourced
	//     only from real user asks and preventing cross-cycle decay.
	//
	// `last_user_message = None` is only possible on a session with no
	// real user message anywhere (pathological bootstrap-only state); the
	// wrapper falls back to pointing at the summary itself.
	if tail_carries_user_request {
		log_debug!("Preserved exact previous-assistant/new-user bridge after compressed summary");
	} else {
		let continuation_msg = crate::session::Message {
			role: "user".to_string(),
			content: build_continuation_content(
				previous_assistant_response.as_deref(),
				continuation_request.as_deref(),
				continuation_action.as_deref(),
				plan_active,
			),
			timestamp: request_timestamp.unwrap_or(now),
			cached: false,
			..Default::default()
		};
		session
			.session
			.messages
			.insert(start_idx + 2 + skill_count, continuation_msg);
		log_debug!(
			"Inserted continuation wrapper after compressed summary (USER TASKS: {}, intent_source: {})",
			user_tasks_msgs.len(),
			if continuation_action.is_some() {
				"validated_frontier"
			} else if continuation_request.is_some() {
				"last_user_message"
			} else {
				"summary_fallback"
			}
		);
	}

	// A provisional value is enough for the human-readable anchor note. The
	// controller/telemetry/statistics use an exact recount after every
	// reinjection below.
	let provisional_tokens_saved =
		tokens_before.saturating_sub(crate::session::estimate_tokens(&compressed_entry) as u64);

	// Extend the session anchor so conversation compaction contributes to
	// cross-compaction continuity. Heuristic update: record a marker entry
	// with the metrics; subsequent task compactions (which embed the anchor
	// in their compressed-knowledge messages) surface it in context.
	{
		let now_unix = std::time::SystemTime::now()
			.duration_since(std::time::UNIX_EPOCH)
			.unwrap_or_default()
			.as_secs();
		// Reciting one pending step as the goal makes it read as the whole
		// remaining job. Keep the task as the goal and the frontier only as a
		// next step; PACT pins current_task to the request.
		let intent_seed = {
			let current = summary.current_task.trim();
			let resolved = if current.is_empty() {
				resolve_task_intent(&last_user_message, &summary.original_request, &session.session.messages)
			} else {
				current.to_string()
			};
			if !resolved.is_empty() {
				Some(resolved)
			} else if session.session.info.anchor.intent.is_empty() {
				Some("Free-form conversation session".to_string())
			} else {
				None // keep existing intent
			}
		};
		// Sign it with the request it was resolved from, so recitation retires the
		// goal once the user asks for something else. Unsigned intents recite
		// forever: this path fired on the late turns of long sequences, and the
		// agent answered "the re-anchored goal is complete … out of scope" to a
		// brand-new instruction, with zero tool calls.
		session.session.info.anchor.extend(
			crate::session::anchor::AnchorUpdate {
				intent: intent_seed,
				intent_task_sig: fold_task_sig,
				next_steps: continuation_action.into_iter().collect(),
				changes_made: vec![format!(
					"Conversation compaction: {} messages folded, {} tokens saved",
					messages_removed, provisional_tokens_saved
				)],
				..Default::default()
			},
			now_unix,
		);
	}

	// (dedup state is cleared inside `remove_messages_in_range` — see core.rs.)

	// CRITICAL FIX: Reset token tracking for fresh start after compression
	// This prevents token drift and ensures accurate cache/pricing calculations
	// Mirrors the behavior in context_truncation.rs::perform_smart_full_summarization()
	session.session.info.current_non_cached_tokens = 0;
	session.session.info.current_total_tokens = 0;

	// Reset cache checkpoint time
	session.session.info.last_cache_checkpoint_time = std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.unwrap_or_default()
		.as_secs();

	let summary_idx = start_idx + 1 + skill_count;
	align_compression_cache_markers(&mut session.session.messages, start_idx, summary_idx, supports_caching);

	// Exact post-state accounting must happen after every mutation: summary,
	// preserved skills, exact user bridge or continuation wrapper, and final
	// cache-marker placement. The previous subtraction model
	// only priced the generated summary and therefore understated the surviving
	// context, corrupting both the next trigger and hard-ceiling safety.
	let post_compression_tokens = session.get_full_context_tokens(config).await as u64;
	let tokens_saved = current_context_tokens.saturating_sub(post_compression_tokens);
	// saturating_sub reports a net-negative fold as "0 saved" — say what
	// actually happened so a growing context is never mistaken for a no-op.
	if post_compression_tokens > current_context_tokens {
		crate::log_error!(
			"Compression INCREASED context ({} -> {} tokens) — injected summary outweighed the drained range",
			current_context_tokens,
			post_compression_tokens
		);
	}
	session.session.info.context_tokens_after_last_compression = post_compression_tokens as usize;

	let metrics =
		crate::mcp::core::plan::compression::CompressionMetrics::new(messages_removed, tokens_saved, tokens_before);
	crate::session::chat::cost_tracker::CostTracker::display_compression_result("Conversation", &metrics);
	session.session.info.compression_stats.add_compression(
		crate::session::CompressionKind::Conversation,
		messages_removed,
		tokens_saved,
	);

	if config.compression.attention.telemetry {
		if let (Some(pact), Some(report)) = (pact, pact_validation) {
			let telemetry_result = if let Some(bundle) = archive_bundle.as_ref() {
				pact.write_telemetry(bundle, report, summary, post_compression_tokens)
			} else {
				pact.write_degraded_telemetry(
					&session.session.info.name,
					&compression_id,
					report,
					summary,
					post_compression_tokens,
					archive_fallback_reason.as_deref(),
				)
			};
			if let Err(error) = telemetry_result {
				crate::log_error!("PACT telemetry write failed: {}", error);
			}
		}
	}

	session.session.info.api_calls_at_last_compression = session.session.info.total_api_calls;
	session.session.info.output_tokens_at_last_compression = session.session.info.output_tokens;
	log_debug!(
		"Adaptive compression checkpoint: post_tokens={}, saved={}, next autonomous runway={:.0} calls",
		post_compression_tokens,
		tokens_saved,
		super::decision::autonomous_runway(session.session.info.consecutive_compressions.saturating_add(1))
	);

	// Persist the final post-compression state only after skill reinjection and
	// cache alignment. The loader clears everything before this
	// marker and rebuilds from this exact snapshot.
	let _ = crate::session::logger::log_compression_point(
		&session.session.info.name,
		"conversation",
		messages_removed,
		tokens_saved,
		&session.session.messages,
	);

	Ok(())
}

/// Collect the bodies of `recall` tool results inside the drain range that are
/// still within the grace window, newest first by admission, returned in
/// chronological order. Deduped on content (the model re-recalls the same
/// block); whole entries are dropped when over the token budget, never
/// truncated — walking newest→oldest makes the freshest recalls win the
/// budget. Age is counted in assistant messages over the WHOLE transcript so
/// the preserved live tail ages drained recalls honestly.
pub(super) fn collect_recent_recall_context(
	messages: &[crate::session::Message],
	range_start: usize,
	range_end: usize,
) -> Vec<String> {
	if range_start > range_end || range_end >= messages.len() {
		return Vec::new();
	}

	let mut steps_after = messages[range_end + 1..]
		.iter()
		.filter(|message| message.role == "assistant")
		.count();
	let mut budget = MAX_RECALL_CONTEXT_TOKENS;
	let mut collected: Vec<String> = Vec::new();

	for message in messages[range_start..=range_end].iter().rev() {
		if message.role == "assistant" {
			steps_after += 1;
			if steps_after > RECALL_GRACE_STEPS {
				break; // everything earlier is older still
			}
			continue;
		}
		if message.role != "tool" || message.name.as_deref() != Some(crate::mcp::core::recall::RECALL_TOOL_NAME) {
			continue;
		}
		let body = message.content.trim();
		if body.is_empty() || collected.iter().any(|entry| entry == body) {
			continue;
		}
		let cost = crate::session::estimate_tokens(body);
		if cost > budget {
			crate::log_debug!(
				"Compression: dropped recalled block from grace window — {} tokens over remaining budget {}",
				cost,
				budget
			);
			continue;
		}
		budget -= cost;
		collected.push(body.to_string());
	}

	collected.reverse();
	collected
}

/// Collect active skill messages from a compression drain range so they can be
/// re-inserted after the summary. Skill messages are user-role entries whose
/// content is wrapped in `<skill name="...">…</skill>` tags.
///
/// Only skills in `active_skill_names` are preserved — a skill the user
/// explicitly forgot (or that was never registered as active) is dropped.
///
/// Duplicate skill names (same skill injected multiple times) are deduped
/// keeping the LAST occurrence in the range, preserving the freshest content.
/// Relative order of distinct skills is preserved (by last-seen position).
pub(super) fn collect_preserved_skills(
	messages: &[crate::session::Message],
	range_start: usize,
	range_end: usize,
	active_skill_names: &[String],
) -> Vec<crate::session::Message> {
	if range_start > range_end || range_end >= messages.len() {
		return Vec::new();
	}

	let active_tap_skills = crate::session::context::current_session_id()
		.map(|sid| crate::session::context::active_tap_skills(&sid))
		.unwrap_or_default();
	let namespace = crate::session::context::current_session_domain();

	// Walk the range once, recording the last index per skill name.
	// Using a Vec<(name, idx)> to preserve insertion order of first-seen names
	// while still letting us update the idx to the latest occurrence.
	let mut order: Vec<String> = Vec::new();
	let mut last_idx: std::collections::HashMap<String, usize> = std::collections::HashMap::new();

	for (offset, msg) in messages[range_start..=range_end].iter().enumerate() {
		if msg.role != "user" {
			continue;
		}
		if !crate::mcp::runtime::skill::is_skill_message(&msg.content) {
			continue;
		}
		let name = match crate::mcp::runtime::skill::extract_skill_name(&msg.content) {
			Some(n) => n.to_string(),
			None => continue,
		};
		if !active_skill_names.iter().any(|n| n == &name) {
			continue;
		}
		let owner = active_tap_skills
			.iter()
			.find(|(skill, _)| skill == &name)
			.map(|(_, ns)| ns.as_str());
		// Another namespace's skill is active as its explicit `<namespace>/<name>` reference
		// and survives the fold; a bare name under a foreign owner is cross-namespace
		// state a role change has left behind.
		let explicit =
			crate::mcp::runtime::skill::qualified_skill_reference(&name).is_some_and(|(ns, _)| Some(ns) == owner);
		if crate::mcp::runtime::skill::message_tap_namespace(&msg.content) != owner
			|| owner.is_some_and(|owner| Some(owner) != namespace.as_deref() && !explicit)
		{
			continue;
		}
		let idx = range_start + offset;
		if last_idx.insert(name.clone(), idx).is_none() {
			order.push(name);
		}
	}

	// An exact copy kept outside the drain is already in context. Re-inserting
	// the drained one adds a copy per fold, and the kept prefix it lands in is
	// never drained again.
	let kept = |content: &str| {
		messages[..range_start]
			.iter()
			.chain(&messages[range_end + 1..])
			.any(|m| m.role == "user" && m.content == content)
	};
	order
		.into_iter()
		.filter_map(|name| last_idx.get(&name).map(|&i| &messages[i]))
		.filter(|m| !kept(m.content.as_str()))
		.cloned()
		.collect()
}

/// Resolve the current task intent, preferring ground truth (the actual
/// most recent user message) over the AI-generated `original_request`
/// field, which can drift stale across compressions when the model fails
/// to detect a user pivot.
///
/// Priority: `last_user_message` > `original_request` > latest real user
/// task in surviving messages.
pub(super) fn resolve_task_intent(
	last_user_message: &Option<crate::session::Message>,
	original_request: &str,
	messages: &[crate::session::Message],
) -> String {
	let from_last = last_user_message
		.as_ref()
		.map(|m| m.content.trim().to_string())
		.filter(|s| !s.is_empty());
	from_last
		.or_else(|| {
			let orig = original_request.trim();
			if !orig.is_empty() {
				Some(orig.to_string())
			} else {
				None
			}
		})
		.unwrap_or_else(|| {
			crate::session::latest_real_user_task_content(messages)
				.unwrap_or_default()
				.to_string()
		})
}

#[cfg(test)]
#[path = "apply_tests.rs"]
mod apply_tests;
