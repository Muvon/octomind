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

// Session message operations

use super::core::{ChatSession, SpendingStop};
use crate::config::Config;
use crate::plugins::payload::{tool_infos, ContextParts};
use crate::plugins::protocol::{event, PromptSubmit, RequestBefore, RequestPhase, TurnKind};
use crate::session::chat::response::tool_execution::shape_background_deliveries;
use crate::session::inbox::InboxMessage;
use crate::session::ProviderExchange;
use crate::{log_debug, log_info};
use anyhow::Result;
use colored::Colorize;
use std::io::IsTerminal;

/// Names a plugin context block's message in the history:
/// `plugin_context:<plugin>:<block>`.
const PLUGIN_CONTEXT_PREFIX: &str = "plugin_context:";

/// How long a time note stays fresh. Relative schedules ("in 10 minutes") are
/// computed from it, so the model's clock is off by at most this much.
const TIME_NOTE_INTERVAL_SECS: i64 = 5 * 60;

/// How many meter lines a spending limit is cut into: the model hears about its
/// spend once per tenth of the tightest limit, never on every request.
const METER_LINES_PER_LIMIT: f64 = 10.0;

/// Without a limit the next meter line comes when the cost has doubled; this
/// cost earns the first one.
const METER_FIRST_LINE_USD: f64 = 0.25;

/// Cost growth since the last meter line that earns the next one.
fn meter_step(noted_cost: f64, session_limit: Option<f64>, request_limit: Option<f64>) -> f64 {
	match [session_limit, request_limit].into_iter().flatten().reduce(f64::min) {
		Some(tightest_limit) => tightest_limit / METER_LINES_PER_LIMIT,
		None => noted_cost.max(METER_FIRST_LINE_USD),
	}
}

/// The meter line: numbers only. The rules about them are in the system prompt
/// (`spending_section` in `src/session/prompt.rs`), where they are cached.
/// `[meter] cost $1.50 : $3.50 left of the $5.00 session limit : $0.70 left of the $1.00 turn limit : context 48K tokens : working time 12m05s`
/// Each limit is `(left, limit)` and absent when not set; context is absent
/// until the tool definitions are cached.
fn session_meter(
	info: &crate::session::SessionInfo,
	context_tokens: Option<usize>,
	session_limit: Option<(f64, f64)>,
	request_limit: Option<(f64, f64)>,
) -> String {
	let mut parts = vec![format!("cost ${:.2}", info.total_cost)];
	if let Some((left, limit)) = session_limit {
		parts.push(format!("${:.2} left of the ${:.2} session limit", left, limit));
	}
	if let Some((left, limit)) = request_limit {
		parts.push(format!("${:.2} left of the ${:.2} turn limit", left, limit));
	}
	if let Some(tokens) = context_tokens {
		parts.push(format!("context {} tokens", super::utils::format_number(tokens as u64)));
	}
	let working_secs = (info.total_api_time_ms + info.total_tool_time_ms) / 1000;
	parts.push(format!(
		"working time {}",
		crate::utils::time::format_duration_short(working_secs)
	));
	format!("[meter] {}", parts.join(" : "))
}

impl ChatSession {
	/// `request.before`: tell the plugins a model request is about to be made
	/// and apply their answer. Notes stay queued; the caller writes them at its
	/// own safe point with [`Self::deliver_plugin_notes`].
	pub async fn send_request_before(&mut self, config: &Config, phase: RequestPhase) -> Result<()> {
		let session_id = self.session.info.name.clone();
		if !crate::plugins::subscribed(&session_id, event::REQUEST_BEFORE) {
			return Ok(());
		}
		// The tool list changes rarely, so only the first request of a turn carries it.
		let tools = match phase {
			RequestPhase::TurnStart => Some(tool_infos(config).await),
			RequestPhase::FollowUp | RequestPhase::Continuation => None,
		};
		let payload = RequestBefore {
			phase,
			turn: if self.completion_gate_eligible {
				TurnKind::User
			} else {
				TurnKind::System
			},
			free_context_tokens: None,
			pending_async: crate::session::has_pending_async_work(),
		};
		let parts = ContextParts::of(self);
		let effects = crate::plugins::request_before(&parts.context(&self.session.messages, tools), payload).await;
		crate::plugins::apply::apply(self, effects).await
	}

	/// Add the plugins' context blocks to the history: each block whose text
	/// differs from its latest copy there, as a managed user message named
	/// `plugin_context:<plugin>:<block>`. The history only grows, so every model
	/// request extends the one before it and the provider's prompt cache stays
	/// valid. A block whose copy a compaction folded away is added again.
	pub fn deliver_plugin_context(&mut self) -> Result<()> {
		for block in crate::plugins::context_blocks(&self.session.info.name) {
			let name = format!("{PLUGIN_CONTEXT_PREFIX}{}:{}", block.plugin, block.name);
			let content = crate::session::ensure_system_managed(&block.text);
			let delivered = self
				.session
				.messages
				.iter()
				.rev()
				.find(|message| message.name.as_deref() == Some(name.as_str()))
				.is_some_and(|message| message.content == content);
			if !delivered {
				let mut message = crate::session::Session::build_message("user", &content);
				message.name = Some(name);
				self.push_persisted(message)?;
			}
		}
		Ok(())
	}

	/// `prompt.submit`: let plugins rewrite or stop a user prompt before it
	/// reaches the history. `raw_input` is what the user typed, `prompt` the same
	/// text after the built-in pipe. Notes the plugins answer with are written at
	/// once, so they land before the user message. A plugin that blocks the prompt
	/// makes this an error carrying its message, as a pipe that rejects input does.
	pub async fn submit_prompt(&mut self, prompt: String, raw_input: &str) -> Result<String> {
		let session_id = self.session.info.name.clone();
		if !crate::plugins::subscribed(&session_id, event::PROMPT_SUBMIT) {
			return Ok(prompt);
		}
		let anchor = &self.session.info.anchor;
		let payload = PromptSubmit {
			original: (prompt != raw_input).then(|| raw_input.to_string()),
			carried_summary: (!anchor.is_empty()).then(|| anchor.to_xml()),
			goal: (!anchor.intent.is_empty()).then(|| anchor.intent.clone()),
			prompt,
		};
		let parts = ContextParts::of(self);
		let outcome = crate::plugins::prompt_submit(&parts.context(&self.session.messages, None), payload).await;
		crate::plugins::apply::apply(self, outcome.effects).await?;
		self.deliver_plugin_notes()?;
		match outcome.block {
			Some(message) => Err(anyhow::Error::new(crate::plugins::PromptBlocked(message))),
			None => Ok(outcome.prompt),
		}
	}

	/// Compression summaries persist every folded unit; the provider receives
	/// the bounded projection. Swapped in right before a request and restored
	/// with [`Self::restore_summaries_after_request`] right after, so
	/// persistence, later folds and extraction always see the full state. The
	/// projection is a pure function of the stored text, so the cached prefix
	/// is byte-identical across requests. Records the result as
	/// `last_sent_messages`, the request as the provider receives it.
	pub fn prepare_request_messages(&mut self) -> Vec<(usize, String)> {
		let mut originals = Vec::new();
		for (index, message) in self.session.messages.iter_mut().enumerate() {
			if let Some(projection) = crate::session::chat::conversation_compression::summary_projection(message) {
				originals.push((index, std::mem::replace(&mut message.content, projection)));
			}
		}
		self.last_sent_messages = self.session.messages.clone();
		originals
	}

	pub fn restore_summaries_after_request(&mut self, originals: Vec<(usize, String)>) {
		for (index, content) in originals {
			self.session.messages[index].content = content;
		}
	}

	// Sync runtime state from ChatSession fields to session.info (for persistence)
	fn sync_runtime_state(&mut self) {
		self.session.info.role = self.role.clone();
		self.session.info.spending_threshold_checkpoint = self.spending_threshold_checkpoint;
	}

	// Save the session (syncs runtime state first)
	pub fn save(&mut self) -> Result<()> {
		self.session.fold_external_spend();
		self.sync_runtime_state();
		self.session.save()
	}

	// Check if spending threshold is exceeded and prompt user if needed
	pub fn check_spending_threshold(&mut self, config: &Config) -> Result<bool> {
		self.check_spending_threshold_for_mode(config, config.output_mode())
	}

	// Check if spending threshold is exceeded using an explicit execution OutputMode
	// so non-interactive runners (e.g. `octomind run` from a terminal) auto-decline
	// without removing terminal setup semantics (spinner / plugin interactivity).
	pub fn check_spending_threshold_for_mode(
		&mut self,
		config: &Config,
		mode: crate::session::output::OutputMode,
	) -> Result<bool> {
		// If threshold is 0 or negative, feature is disabled
		if config.max_session_spending_threshold <= 0.0 {
			return Ok(true); // Continue without checking
		}

		let current_cost = self.session.info.total_cost;
		let threshold = config.max_session_spending_threshold;
		let cost_since_checkpoint = current_cost - self.spending_threshold_checkpoint;

		// Check if we've exceeded the threshold since last checkpoint
		if cost_since_checkpoint >= threshold {
			let config_mode = config.output_mode();
			// In ACP/WebSocket mode stdout/stderr are reserved for protocol — auto-decline silently
			if crate::logging::tracing_setup::is_structured_output_mode()
				|| mode == crate::session::output::OutputMode::WebSocket
				|| config_mode == crate::session::output::OutputMode::WebSocket
			{
				self.spending_stop = Some(SpendingStop::Session);
				return Ok(false);
			}

			use colored::*;

			// The notice and the y/N prompt go to stderr: stdout carries the session's
			// data (`--format jsonl` events, plain answers) and must stay parseable.
			eprintln!();
			eprintln!("{}", "⚠️  SPENDING THRESHOLD REACHED ⚠️".bright_yellow().bold());
			eprintln!("{} ${:.5}", "Current session cost:".bright_cyan(), current_cost);
			eprintln!("{} ${:.5}", "Threshold:".bright_cyan(), threshold);
			eprintln!(
				"{} ${:.5}",
				"Cost since last checkpoint:".bright_cyan(),
				cost_since_checkpoint
			);
			eprintln!();
			eprintln!("{}", "Continuing may result in additional charges.".bright_yellow());

			// Auto-decline in non-interactive mode (run command, piped input, etc.)
			if !mode.is_interactive() || !config_mode.is_interactive() || !std::io::stdin().is_terminal() {
				eprintln!(
					"{}",
					"Spending threshold reached but automatically declining in non-interactive mode. Stopping execution.".bright_red()
				);
				self.spending_stop = Some(SpendingStop::Session);
				return Ok(false);
			}

			// Interactive mode - ask user for confirmation
			let question = format!("{}", "Do you want to continue? (y/N): ".bright_white().bold());
			let response = crate::utils::terminal_output::read_answer(&question)?
				.trim()
				.to_lowercase();

			if response == "y" || response == "yes" {
				// User confirmed, reset checkpoint to current cost
				self.spending_threshold_checkpoint = current_cost;
				eprintln!("{}", "✓ Continuing session. Threshold checkpoint reset.".bright_green());
				eprintln!();
				Ok(true)
			} else {
				eprintln!(
					"{}",
					"✗ Session cancelled by user due to spending threshold.".bright_red()
				);
				self.spending_stop = Some(SpendingStop::Session);
				Ok(false)
			}
		} else {
			Ok(true) // Under threshold, continue
		}
	}

	// Check if request spending threshold is exceeded and stop execution if needed
	pub fn check_request_spending_threshold(&mut self, config: &Config) -> Result<bool> {
		self.check_request_spending_threshold_for_mode(config, config.output_mode())
	}

	// Check if request spending threshold is exceeded using an explicit OutputMode
	pub fn check_request_spending_threshold_for_mode(
		&mut self,
		config: &Config,
		mode: crate::session::output::OutputMode,
	) -> Result<bool> {
		// If threshold is 0 or negative, feature is disabled
		if config.max_request_spending_threshold <= 0.0 {
			return Ok(true); // Continue without checking
		}

		let current_cost = self.session.info.total_cost;
		let threshold = config.max_request_spending_threshold;
		let cost_since_request_start = current_cost - self.request_spending_checkpoint;

		// Check if we've exceeded the threshold since request start
		if cost_since_request_start >= threshold {
			// In ACP/WebSocket mode stdout/stderr are reserved for protocol — suppress UI output.
			// Elsewhere the notice goes to stderr: stdout carries the session's data.
			if !crate::logging::tracing_setup::is_structured_output_mode()
				&& mode != crate::session::output::OutputMode::WebSocket
				&& config.output_mode() != crate::session::output::OutputMode::WebSocket
			{
				use colored::*;

				eprintln!();
				eprintln!("{}", "⚠️  REQUEST SPENDING THRESHOLD EXCEEDED ⚠️".bright_red().bold());
				eprintln!(
					"{} ${:.5}",
					"Current request cost:".bright_cyan(),
					cost_since_request_start
				);
				eprintln!("{} ${:.5}", "Threshold:".bright_cyan(), threshold);
				eprintln!("{} ${:.5}", "Total session cost:".bright_cyan(), current_cost);
				eprintln!();
				eprintln!("{}", "Request execution stopped to prevent overspending.".bright_red());
				eprintln!();
			}

			self.spending_stop = Some(SpendingStop::Request);
			return Ok(false); // Stop execution
		}

		Ok(true) // Under threshold, continue
	}

	// Initialize request spending checkpoint at the start of a new request
	pub fn start_request_spending_tracking(&mut self) {
		self.request_spending_checkpoint = self.session.info.total_cost;
		self.spending_stop = None;
	}

	// Write the initial SUMMARY entry the first time we touch the session file.
	// Called before the first message write so the file always starts with metadata.
	fn ensure_file_initialized(&mut self) -> Result<()> {
		if let Some(session_file) = &self.session.session_file {
			if !session_file.exists() {
				let summary_entry = crate::session::persistence::summary_log_entry(&self.session.info);
				let session_file = session_file.clone();
				crate::session::append_to_session_file(&session_file, &serde_json::to_string(&summary_entry)?)?;
			}
		}
		Ok(())
	}
	// Add a system message
	pub fn add_system_message(&mut self, content: &str) -> Result<()> {
		// Lazily create the session file with its initial SUMMARY on first write
		// Must happen BEFORE logger which also writes to the same file
		self.ensure_file_initialized()?;

		// ATOMIC ADD: persist FIRST, push only on success.
		let message = crate::session::Session::build_message("system", content);
		if let Some(session_file) = &self.session.session_file {
			let message_json = serde_json::to_string(&message)?;
			crate::session::append_to_session_file(session_file, &message_json)?;
		}
		self.session.messages.push(message);

		Ok(())
	}

	// Add a user message
	pub fn add_user_message(&mut self, content: &str) -> Result<()> {
		let images = self.take_pending_image().into_iter().collect();
		let videos = self.take_pending_video().into_iter().collect();
		self.add_user_message_with_attachments(content, images, videos)
	}

	/// Add a user message with attachments already loaded by a transport.
	/// This keeps multi-attachment WebSocket turns on the same atomic persistence
	/// path as interactive pending attachments.
	pub fn add_user_message_with_attachments(
		&mut self,
		content: &str,
		images: Vec<crate::session::image::ImageAttachment>,
		videos: Vec<crate::session::video::VideoAttachment>,
	) -> Result<()> {
		self.note_current_time()?;
		// Build the message in full WITHOUT pushing, attach image/video media,
		// persist it, and only THEN push to the in-memory Vec. This keeps memory
		// and disk strictly in sync — a persist failure leaves no orphan message.
		let mut message = crate::session::Session::build_message("user", content);

		if !images.is_empty() {
			message.images = Some(images);
			if !crate::logging::tracing_setup::is_structured_output_mode() {
				println!("{}", "📎 Image attached to message".bright_green());
			}
		}

		if !videos.is_empty() {
			message.videos = Some(videos);
			if !crate::logging::tracing_setup::is_structured_output_mode() {
				println!("{}", "🎬 Video attached to message".bright_green());
			}
		}

		// ATOMIC ADD: persist FIRST, push only on success.
		// Cache marker is applied AFTER push (it mutates the in-memory message and
		// may demote older markers / reset token counters — those mutations are
		// purely in-memory and do not need to be reflected in the persisted JSON
		// line, since cache state is derived per-request from the session struct).
		if let Some(session_file) = &self.session.session_file {
			// Close the previous request's cost/time window before the new one
			// opens, so `/report` can difference the two. Best-effort: a failed
			// checkpoint costs a report row's numbers, never the message.
			if let Err(error) = crate::session::logger::log_stats_checkpoint(session_file, &self.session.info) {
				log_debug!("Stats checkpoint before user message failed: {}", error);
			}
			let message_json = serde_json::to_string(&message)?;
			crate::session::append_to_session_file(session_file, &message_json)?;
		}
		self.session.messages.push(message);
		self.begin_turn_timing();
		// Leftovers of the built-in learning; a genuine turn starts them empty.
		self.recalled_refs.clear();
		self.used_memory_ids.clear();
		// A genuine user turn starts a new adaptive-compression phase. Preserve
		// the exact post-compression watermark, but reset autonomous runway
		// expansion so this request gets the normal short safety horizon. Keeping
		// this at the shared insertion boundary makes CLI, ACP, and WebSocket
		// behavior identical; system-managed user-role injections use a different
		// method and intentionally do not reset it.
		self.session.info.consecutive_compressions = 0;
		// The cooldown after a declined or failed fold is measured in session-wide
		// API calls, so it would otherwise hold straight across this turn boundary —
		// the one place a fold is free. A genuine turn clears it; system-managed
		// injections still do not, so a broken folder is not retried every round.
		self.fold_cooldown_until_call = 0;
		// Same boundary for a pending deferral: a fresh request is a natural
		// seam, so a deferral that held the previous turn does not carry into
		// this one.
		self.fold_deferral = None;
		self.plan_boundary_pending = false;
		self.session.info.note_turn_start();

		// This response is owned by a genuine user turn, so a `done` report may
		// be verified against the task that was just added.
		self.completion_gate_eligible = true;
		self.gate_deferred = false;
		self.reset_plugin_turn_state();
		// Gate findings shown in /info belong to the latest turn only; fold the
		// pending bank first so the previous turn's findings cannot resurface.
		self.session.fold_external_spend();
		if let Some(gate) = self
			.session
			.info
			.supervisor_accounting
			.kinds
			.get_mut(&crate::session::accounting::CallKind::Gate)
		{
			gate.reported_findings.clear();
		}
		// New genuine task: the turn-answer ledger starts fresh — the previous
		// turn's deliverable must not pad this turn's verification.
		self.turn_answers.clear();
		// Keep bounded analysis findings across real user turns. A new turn may be
		// a continuation ("continue", a correction, or an answer), so clearing
		// here loses load-bearing context before task resolution exists. The next
		// compaction ranks the bounded store against the live task and naturally
		// evicts stale focus.
		// Drop any subagent verdict that outlived its turn (a background run that
		// reported after the parent's last tool round). It vouches for the PREVIOUS
		// task's tree, so letting it reach this turn's first round fold could clear
		// a change it never saw.
		let _ = crate::acp::handback::take_handback();

		Ok(())
	}

	/// Tell the model the current time before a turn's message: on the first
	/// turn of this process, then whenever the last note is stale. A note of its
	/// own keeps the time out of the cached system prompt and the user's text.
	fn note_current_time(&mut self) -> Result<()> {
		let now = chrono::Local::now();
		let fresh = self
			.time_noted_at
			.is_some_and(|noted| (now - noted).num_seconds().abs() < TIME_NOTE_INTERVAL_SECS);
		if fresh {
			return Ok(());
		}
		self.add_system_managed_user_message(&format!("Current time: {}", now.format("%Y-%m-%d %H:%M %:z, %A")))?;
		self.time_noted_at = Some(now);
		Ok(())
	}

	/// Add a meter line before a model request when the session cost has grown
	/// by a step since the last line (`meter_step`): a long turn hears about its
	/// spend a few times, and no request pays for a line that says nothing new.
	/// The line is appended, so the provider's prompt cache stays valid.
	pub fn note_session_meter(&mut self, config: &Config) -> Result<()> {
		let cost = self.session.info.total_cost;
		let session_limit = Some(config.max_session_spending_threshold).filter(|limit| *limit > 0.0);
		let request_limit = Some(config.max_request_spending_threshold).filter(|limit| *limit > 0.0);
		if cost - self.meter_noted_cost < meter_step(self.meter_noted_cost, session_limit, request_limit) {
			return Ok(());
		}
		let session_spent = cost - self.spending_threshold_checkpoint;
		let request_spent = cost - self.request_spending_checkpoint;
		let session_limit = session_limit.map(|limit| ((limit - session_spent).max(0.0), limit));
		let request_limit = request_limit.map(|limit| ((limit - request_spent).max(0.0), limit));
		let context_tokens = self.raw_context_estimate().map(|raw| self.calibrated(raw));
		let meter = session_meter(&self.session.info, context_tokens, session_limit, request_limit);
		self.add_system_managed_user_message(&meter)?;
		self.meter_noted_cost = cost;
		Ok(())
	}

	// Add a system-managed user-role message. Provider APIs still see role=user,
	// but task/compression/learning logic must not treat it as a user request —
	// enforced here: unmarked content is wrapped so it always classifies as
	// system-managed (see `ensure_system_managed`).
	pub fn add_system_managed_user_message(&mut self, content: &str) -> Result<()> {
		let content = crate::session::ensure_system_managed(content);
		self.push_persisted(crate::session::Session::build_message("user", &content))
	}

	/// A message the user typed while this turn ran. It joins the turn as the
	/// user's own words, after the latest tool results, without starting a new
	/// turn: timing, the completion gate and plugin state stay with the one
	/// that is running.
	pub fn add_mid_turn_user_message(&mut self, typed: crate::utils::terminal_output::TypedMessage) -> Result<()> {
		let content = crate::utils::file_renderer::expand_at_file_refs(&typed.text);
		let mut message = crate::session::Session::build_message("user", &content);
		if !typed.images.is_empty() {
			match self.ensure_model_supports_vision() {
				Ok(()) => message.images = Some(typed.images),
				Err(error) => crate::log_error!("{}", error),
			}
		}
		if !typed.videos.is_empty() {
			match self.ensure_model_supports_video() {
				Ok(()) => message.videos = Some(typed.videos),
				Err(error) => crate::log_error!("{}", error),
			}
		}
		self.push_persisted(message)
	}

	/// Write a message to the session log, then add it to the history.
	fn push_persisted(&mut self, message: crate::session::Message) -> Result<()> {
		if let Some(session_file) = &self.session.session_file {
			let message_json = serde_json::to_string(&message)?;
			crate::session::append_to_session_file(session_file, &message_json)?;
		}
		self.session.messages.push(message);
		Ok(())
	}

	/// Add a system-managed message that starts a new externally-triggered AI
	/// response. Unlike supervisor/recall notes injected *inside* a user turn,
	/// this message does not own the latest human task and cannot complete it.
	pub fn add_system_managed_turn_message(&mut self, content: &str) -> Result<()> {
		self.note_current_time()?;
		self.add_system_managed_user_message(content)?;
		self.abandon_turn_timing();
		// A turn that ended with session-owned work in flight hands its open task
		// to the delivery that resumes it; every other control-plane turn owns none.
		self.completion_gate_eligible = std::mem::take(&mut self.gate_deferred);
		Ok(())
	}

	/// Append a drained inbox batch as ONE externally-triggered turn: the head
	/// carries the turn semantics, the rest ride along so the model answers
	/// everything that was ready in a single call instead of one turn each.
	/// Background job results are shaped first, like any tool result.
	pub async fn add_inbox_batch(
		&mut self,
		mut batch: Vec<InboxMessage>,
		config: &Config,
		_operation_cancelled: tokio::sync::watch::Receiver<bool>,
	) -> Result<()> {
		shape_background_deliveries(&mut batch, self, config).await?;
		// The typed results of async tool calls go in first, as the tool results they are.
		let late =
			crate::session::chat::response::tool_execution::add_late_tool_results(&mut batch, self, config).await?;
		// Their deliveries are spent: a turn of nothing else still needs a message to start it.
		if !late.is_empty() && batch.is_empty() {
			batch.push(crate::session::chat::response::tool_execution::late_results_note(&late));
		}
		// A plugin may refuse an item. It is dropped with the plugin's message
		// shown, and the next one takes its place at the head of the batch.
		let mut pending = batch.as_slice();
		while let Some((head, rest)) = pending.split_first() {
			if !crate::session::inbox::batch_starts_user_turn(pending) {
				self.add_system_managed_turn_message(&head.content)?;
			} else {
				// A user turn that arrives through the inbox (`octomind send`, a webhook)
				// selects skills like a typed one.
				crate::mcp::runtime::skill_auto::run_activation(
					&head.content,
					&crate::mcp::get_thread_working_directory(),
					self,
					config,
				)
				.await;
				match self.submit_prompt(head.content.clone(), &head.content).await {
					Ok(prompt) => self.add_user_message(&prompt)?,
					Err(error) => match error.downcast::<crate::plugins::PromptBlocked>() {
						Ok(blocked) => {
							crate::session::notice::supervisor_notice(&blocked.0);
							pending = rest;
							continue;
						}
						Err(error) => return Err(error),
					},
				}
			}
			for msg in rest {
				self.add_system_managed_user_message(&msg.content)?;
			}
			return Ok(());
		}
		Ok(())
	}

	/// Append inbox messages that arrived while a turn runs, inside that turn:
	/// they carry no turn semantics of their own. Background job results are
	/// shaped first, like any tool result.
	pub async fn add_mid_turn_inbox(
		&mut self,
		mut batch: Vec<InboxMessage>,
		config: &Config,
		_operation_cancelled: tokio::sync::watch::Receiver<bool>,
	) -> Result<()> {
		shape_background_deliveries(&mut batch, self, config).await?;
		crate::session::chat::response::tool_execution::add_late_tool_results(&mut batch, self, config).await?;
		for msg in &batch {
			self.add_system_managed_user_message(&msg.content)?;
		}
		Ok(())
	}

	/// Pair a user-initiated MCP call with its normal tool result without inventing provider usage.
	#[cfg(feature = "tui")]
	pub(crate) fn record_cli_tool_call(&mut self, call: &crate::mcp::McpToolCall) -> Result<()> {
		let mut message = crate::session::Session::build_message("assistant", "");
		message.tool_calls = Some(serde_json::json!([{
			"id": call.tool_id, "type": "function",
			"function": {"name": call.tool_name, "arguments": call.parameters.to_string()},
		}]));
		self.push_persisted(message)
	}

	// Add a tool message
	#[allow(clippy::too_many_arguments)]
	pub fn add_tool_message(
		&mut self,
		content: &str,
		tool_call_id: &str,
		tool_name: &str,
		_config: &Config,
		images: Vec<crate::session::image::ImageAttachment>,
		script_calls: Vec<crate::mcp::ScriptCall>,
		tool_result_status: Option<octolib::llm::ToolResultStatus>,
	) -> Result<()> {
		// Tool result content is persisted as a Message JSON below; no separate log entry.
		// Create the tool message
		let tool_message = crate::session::Message {
			role: "tool".to_string(),
			content: content.to_string(),
			timestamp: std::time::SystemTime::now()
				.duration_since(std::time::UNIX_EPOCH)
				.unwrap_or_default()
				.as_secs(),
			cached: false,
			tool_call_id: Some(tool_call_id.to_string()),
			name: Some(tool_name.to_string()),
			images: (!images.is_empty()).then_some(images),
			script_calls,
			tool_result_status,
			..Default::default()
		};

		// ATOMIC ADD: persist BEFORE pushing to in-memory Vec and updating token counters.
		// A partial failure (one tool_result persisted, next ENOSPC) must not leave a
		// pushed-but-unpersisted tool_message in memory — that would create orphaned
		// tool_use blocks for Anthropic on the next request.
		if let Some(session_file) = &self.session.session_file {
			let message_json = serde_json::to_string(&tool_message)?;
			crate::session::append_to_session_file(session_file, &message_json)?;
		}
		self.session.messages.push(tool_message);

		// Update token tracking for auto-cache threshold logic
		// Tool messages count as "input" for the next API call, so we track them as non-cached input tokens
		let tool_content_tokens = crate::session::estimate_tokens(content) as u64;
		// Image costs are model-dependent; the request token estimator accounts for attachments.
		let tool_overhead_tokens = 8; // Rough estimate for role + tool_call_id + name overhead

		// Update the session's current token tracking
		// This ensures tool message tokens are counted toward auto-cache thresholds
		// Tool messages are input tokens (they go to the API as input), not output tokens
		let tool_input_tokens = tool_content_tokens + tool_overhead_tokens;
		self.session.info.current_total_tokens += tool_input_tokens;
		self.session.info.current_non_cached_tokens += tool_input_tokens;

		Ok(())
	}

	// Add an assistant message
	pub fn add_assistant_message(
		&mut self,
		content: &str,
		exchange: Option<ProviderExchange>,
		config: &Config,
		role: &str,
	) -> Result<()> {
		// ATOMIC ADD: build, persist, then push. If persist fails, `?` propagates with
		// clean memory state — no orphaned assistant message and no token/cost
		// bookkeeping side-effects.
		let mut message = crate::session::Session::build_message("assistant", content);
		message.provider_items = exchange
			.as_ref()
			.and_then(|exchange| exchange.response.get("output_items").cloned());
		if let Some(session_file) = &self.session.session_file {
			let message_json = serde_json::to_string(&message)?;
			crate::session::append_to_session_file(session_file, &message_json)?;
		}
		// The prompt this reply answers is the transcript as it stands here.
		let prompt_estimate = self.raw_context_estimate();
		self.session.messages.push(message);
		self.last_response = crate::session::output::visible_assistant_content(content);
		// Turn-answer ledger: a final (no tool calls) joins the turn's deliverable.
		if !self.last_response.is_empty() {
			self.turn_answers.push(self.last_response.clone());
		}

		// Update token counts and estimated costs if we have usage data
		if let Some(ex) = &exchange {
			if ex.usage.is_none() {
				self.session.info.main_cost = None;
			}
			if let Some(usage) = &ex.usage {
				if let Some(estimate) = prompt_estimate {
					self.observe_prompt_tokens(
						estimate,
						usage.input_tokens + usage.cache_read_tokens + usage.cache_write_tokens,
					);
				}
				// Track API time if available
				if let Some(api_time_ms) = usage.request_time_ms {
					self.session.info.total_api_time_ms += api_time_ms;
				}

				// CACHE-AWARE COMPRESSION: Track API calls for amortized cost analysis
				// Each API call = potential cache write/read, critical for compression economics
				self.session.info.total_api_calls += 1;
				crate::session::cache_keepalive::record_cache_touch(self, ex);

				// Update session token counts using octolib data directly
				let cache_manager = crate::session::cache::CacheManager::new();
				cache_manager.update_token_tracking(
					&mut self.session,
					usage.input_tokens, // Non-cached input tokens from API
					usage.output_tokens,
					usage.cache_read_tokens,
					usage.cache_write_tokens,
					usage.reasoning_tokens,
				);

				// Check if we should automatically move the cache marker
				let cache_manager = crate::session::cache::CacheManager::new();
				let supports_caching = crate::session::model_supports_caching(&self.session.info.model);
				if let Ok(true) = cache_manager.check_and_apply_auto_cache_threshold(
					&mut self.session,
					config,
					supports_caching,
					role,
				) {
					log_info!("{}", "Auto-cache threshold reached - cache checkpoint applied.");
				}

				let raw_cost = ex
					.response
					.get("usage")
					.and_then(|value| value.get("cost"))
					.and_then(|value| value.as_f64());
				let (cost, cost_source) = match (usage.cost, raw_cost) {
					(Some(cost), _) => (Some(cost), "normalized"),
					(None, Some(cost)) => (Some(cost), "raw"),
					(None, None) => (None, "unreported"),
				};
				self.session.info.record_main_cost(cost);
				self.estimated_cost = self.session.info.total_cost;
				let cost_summary = cost
					.map(|value| format!("${value:.5} ({cost_source})"))
					.unwrap_or_else(|| cost_source.to_string());
				log_debug!(
					"Provider usage [message]: provider={}, input={}, output={}, cache_read={}, cache_write={}, reasoning={}, cost={}, session_total=${:.5}",
					ex.provider,
					usage.input_tokens,
					usage.output_tokens,
					usage.cache_read_tokens,
					usage.cache_write_tokens,
					usage.reasoning_tokens,
					cost_summary,
					self.session.info.total_cost
				);

				// Update session duration
				let current_time = std::time::SystemTime::now()
					.duration_since(std::time::UNIX_EPOCH)
					.unwrap_or_default()
					.as_secs();
				let start_time = self.session.info.created_at;
				self.session.info.duration_seconds = current_time - start_time;
			}
		}

		// (Persistence happened at the top of this function — atomic add.)

		Ok(())
	}
}

#[cfg(test)]
#[path = "messages_tests.rs"]
mod tests;
