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

//! Session inbox — unified queue for all injected user messages.
//!
//! Every source that needs to inject a message into the session loop
//! (scheduled timers, completed background agents, skill activations, …)
//! pushes an [`InboxMessage`] here.  The session loop drains the inbox at
//! the right moment — either immediately when idle, or after the current
//! API round-trip finishes.
//!
//! This replaces three separate ad-hoc mechanisms:
//!   - `ChatSession.pending_prompt`  (single-slot, schedule + job injection)
//!   - `ChatSession.job_rx`          (mpsc channel for background agents)
//!   - `PENDING_SKILL_INJECTIONS`    (static map in context.rs)

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, RwLock, Weak};

use tokio::sync::Notify;

use crate::session::context::SessionId;

// ---------------------------------------------------------------------------
// Public types
// ---------------------------------------------------------------------------

/// Where the injected message came from.  Used for logging / debugging only.
#[derive(Debug, Clone)]
pub enum InboxSource {
	/// A `schedule` tool entry that fired at its configured time.
	Schedule { id: String },
	/// A rate-limited batch from a long-running `monitor` script.
	Monitor { id: String, description: String },
	/// A detached octofs shell job (a build, a test suite) that finished; its
	/// output is delivered so the model can act on the result.
	BackgroundJob { id: String },
	/// A status snapshot octomind read on its own while a job runs. It is not the
	/// job's result, so it is never shaped like one; shown as the job otherwise.
	BackgroundJobStatus { id: String },
	/// A background tap-run launched via the `tap` core tool.
	TapRun { id: String, role: String },
	/// A `skill(use)` activation that needs its content injected.
	Skill { name: String },
	/// A skill validator failure that needs to be fed back to the AI.
	SkillValidator { name: String },
	/// An external injection via `octomind send` CLI command.
	Inject,
	/// A webhook hook that received an HTTP request.
	Webhook { hook: String },
	/// A guardrail post-result hook script that exited non-zero.
	GuardrailHook { script: String },
	/// A `[[validator]]` script that flagged the end-of-turn state.
	GuardValidator { name: String },
}

/// A message waiting to be injected into the session as a user turn.
#[derive(Debug, Clone)]
pub struct InboxMessage {
	pub source: InboxSource,
	pub content: String,
}

impl InboxSource {
	/// Short human-readable label for CLI rendering of an injected message.
	/// Pairs with an icon in `display_injected_input` to mimic the regular
	/// user prompt so the user can see what triggered the AI's response.
	pub fn display_label(&self) -> String {
		match self {
			InboxSource::Schedule { id } => format!("schedule {id}"),
			InboxSource::Monitor { id, description } => {
				format!("monitor {id} ({description})")
			}
			InboxSource::BackgroundJob { id } | InboxSource::BackgroundJobStatus { id } => format!("job {id}"),
			InboxSource::TapRun { id, role } => format!("tap-run {id} ({role})"),
			InboxSource::Skill { name } => format!("skill {name}"),
			InboxSource::SkillValidator { name } => format!("skill-validator {name}"),
			InboxSource::Inject => "inject".to_string(),
			InboxSource::Webhook { hook } => format!("webhook {hook}"),
			InboxSource::GuardrailHook { script } => format!("guardrail-hook {script}"),
			InboxSource::GuardValidator { name } => format!("validator {name}"),
		}
	}

	/// Machine-readable source kind used by structured protocols (WebSocket, ACP).
	/// snake_case so it round-trips cleanly through JSON without quoting surprises.
	pub fn display_kind(&self) -> &'static str {
		match self {
			InboxSource::Schedule { .. } => "schedule",
			InboxSource::Monitor { .. } => "monitor",
			InboxSource::BackgroundJob { .. } | InboxSource::BackgroundJobStatus { .. } => "background_job",
			InboxSource::TapRun { .. } => "tap_run",
			InboxSource::Skill { .. } => "skill",
			InboxSource::SkillValidator { .. } => "skill_validator",
			InboxSource::Inject => "inject",
			InboxSource::Webhook { .. } => "webhook",
			InboxSource::GuardrailHook { .. } => "guardrail_hook",
			InboxSource::GuardValidator { .. } => "guardrail_validator",
		}
	}

	/// Icon shown next to an injected message in the CLI.
	pub fn display_icon(&self) -> &'static str {
		match self {
			InboxSource::Schedule { .. } => "⏰",
			InboxSource::Monitor { .. } => "📡",
			InboxSource::BackgroundJob { .. } | InboxSource::BackgroundJobStatus { .. } => "🏗️",
			InboxSource::TapRun { .. } => "🚰",
			InboxSource::Skill { .. } => "🧩",
			InboxSource::SkillValidator { .. } => "⚠️",
			InboxSource::Inject => "💬",
			InboxSource::Webhook { .. } => "🪝",
			InboxSource::GuardrailHook { .. } => "🛡️",
			InboxSource::GuardValidator { .. } => "🛡️",
		}
	}

	pub fn is_system_managed(&self) -> bool {
		matches!(
			self,
			InboxSource::Schedule { .. }
				| InboxSource::Monitor { .. }
				| InboxSource::BackgroundJob { .. }
				| InboxSource::BackgroundJobStatus { .. }
				| InboxSource::TapRun { .. }
				| InboxSource::Skill { .. }
				| InboxSource::SkillValidator { .. }
				| InboxSource::GuardrailHook { .. }
				| InboxSource::GuardValidator { .. }
		)
	}
}

/// Whether appending the batch adds a real user message: its head carries the
/// turn, and only a head that is not system-managed becomes a user message.
pub fn batch_starts_user_turn(batch: &[InboxMessage]) -> bool {
	batch.first().is_some_and(|head| !head.source.is_system_managed())
}

/// Project runtime-owned envelopes for the terminal only. The model and
/// structured clients still receive the original message.
fn injection_display(msg: &InboxMessage) -> (String, &str) {
	let mut label = msg.source.display_label();
	let content = msg.content.as_str();
	let (prefix, close) = match &msg.source {
		InboxSource::BackgroundJob { .. } | InboxSource::BackgroundJobStatus { .. } => {
			if let Some((open, body)) = crate::session::background_jobs::split_delivery(content) {
				if open.contains(crate::session::background_jobs::DELIVERY_ERROR_ATTR) {
					label.push_str(" · failed");
				} else if let Some((_, seconds)) =
					open.strip_suffix("\">").and_then(|s| s.rsplit_once(" elapsed_secs=\""))
				{
					label.push_str(&format!(" · pending ({seconds}s)"));
				}
				return (label, body);
			}
			return (label, content);
		}
		InboxSource::Skill { .. } => ("<skill name=\"", "\n</skill>"),
		InboxSource::SkillValidator { .. } | InboxSource::GuardValidator { .. } => ("<validation ", "\n</validation>"),
		_ => return (label, content),
	};
	let body = content
		.strip_prefix(prefix)
		.and_then(|s| s.split_once("\">\n"))
		.and_then(|(_, rest)| rest.strip_suffix(close))
		.unwrap_or(content);
	(label, body)
}

/// Render the source separately so the first content line participates in Markdown layout.
pub fn display_injected_input(msg: &InboxMessage, config: &crate::config::Config) {
	use crate::session::chat::markdown::{is_markdown_content, render_markdown};
	use colored::Colorize;

	let icon = msg.source.display_icon();
	let (label, body) = injection_display(msg);
	println!("{} {}", icon, format!("[{label}]").bold());
	// An agent's report is markdown: render it the way an assistant reply is.
	if config.enable_markdown_rendering && is_markdown_content(body) {
		if let Some(text) = render_markdown(body, &config.markdown_theme) {
			print!("{}", text);
			return;
		}
	}
	for line in body.lines() {
		println!("{}", line);
	}
}

// ---------------------------------------------------------------------------
// Internal registry
// ---------------------------------------------------------------------------

/// Per-session inbox: a queue of pending messages plus a Notify for wakeup.
struct InboxQueue {
	messages: VecDeque<QueuedMessage>,
	/// Notified whenever a message is pushed.  The session loop awaits this
	/// to wake up from the `select!` arm without busy-polling.
	notify: Arc<Notify>,
}

struct QueuedMessage {
	message: InboxMessage,
	/// Set for a message its sender can withdraw: it is dropped once the receipt is gone.
	receipt: Option<Weak<()>>,
}

impl QueuedMessage {
	fn withdrawn(&self) -> bool {
		self.receipt.as_ref().is_some_and(|receipt| receipt.strong_count() == 0)
	}

	fn deliver(self) -> Option<InboxMessage> {
		(!self.withdrawn()).then_some(self.message)
	}
}

static INBOX: RwLock<Option<HashMap<SessionId, InboxQueue>>> = RwLock::new(None);

// ---------------------------------------------------------------------------
// Lifecycle
// ---------------------------------------------------------------------------

/// Create an inbox for a session, right after `with_session_id` establishes
/// the session context.
///
/// Idempotent: resuming a live session re-runs the init sequence, and a
/// schedule or monitor can have queued a message in between. Replacing the
/// queue there would destroy it — only `clear_inbox_for_session` drops one.
pub fn init_inbox_for_session() {
	let session_id = match crate::session::context::current_session_id() {
		Some(id) => id,
		None => return,
	};
	let mut guard = INBOX.write().unwrap();
	let registry = guard.get_or_insert_with(HashMap::new);
	registry.entry(session_id).or_insert_with(|| InboxQueue {
		messages: VecDeque::new(),
		notify: Arc::new(Notify::new()),
	});
}

/// Destroy the inbox for a session.  Called from `cleanup_session`.
pub fn clear_inbox_for_session(session_id: &SessionId) {
	if let Ok(mut guard) = INBOX.write() {
		if let Some(registry) = guard.as_mut() {
			registry.remove(session_id);
		}
	}
}

// ---------------------------------------------------------------------------
// Producer API
// ---------------------------------------------------------------------------

/// Push a message into the current session's inbox and wake the loop.
///
/// Resolves the session ID from the task-local context automatically.
/// Safe to call from any thread / async context.  If the session inbox does
/// not exist (session already cleaned up) the message is silently dropped.
pub fn push_inbox_message(msg: InboxMessage) {
	let session_id = match crate::session::context::current_session_id() {
		Some(id) => id,
		None => return,
	};
	push_inbox_message_for_session(&session_id, msg);
}

/// Push a message into a specific session's inbox by explicit session ID.
///
/// Use this when the caller is NOT running inside a session context
/// (e.g. a `tokio::spawn`-ed task that doesn't inherit the task-local).
pub fn push_inbox_message_for_session(session_id: &str, msg: InboxMessage) {
	enqueue_for_session(session_id, msg, None);
}

/// Push a status check of running jobs. It is withdrawn unread once `receipt` has no owner.
pub(crate) fn push_status_check_for_session(session_id: &str, msg: InboxMessage, receipt: Weak<()>) {
	enqueue_for_session(session_id, msg, Some(receipt));
}

/// Whether a status check of running jobs waits to be read.
pub(crate) fn status_check_pending(session_id: &str) -> bool {
	INBOX
		.read()
		.unwrap()
		.as_ref()
		.and_then(|registry| registry.get(session_id))
		.is_some_and(|queue| {
			queue.messages.iter().any(|queued| {
				matches!(queued.message.source, InboxSource::BackgroundJobStatus { .. }) && !queued.withdrawn()
			})
		})
}

fn enqueue_for_session(session_id: &str, message: InboxMessage, receipt: Option<Weak<()>>) {
	let mut guard = INBOX.write().unwrap();
	if let Some(registry) = guard.as_mut() {
		if let Some(q) = registry.get_mut(session_id) {
			q.messages.push_back(QueuedMessage { message, receipt });
			q.notify.notify_one();
		}
	}
}

/// Cut `<system-reminder>` blocks out of another agent's output before it is
/// handed back. Models mimic harness markup and close a reply with one they
/// invented; passed on verbatim it would reach the parent as if the runtime
/// had said it, and every client would show it. An unclosed block runs to
/// the end.
pub fn strip_invented_reminders(output: &str) -> String {
	const OPEN: &str = "<system-reminder>";
	const CLOSE: &str = "</system-reminder>";
	if !output.contains(OPEN) {
		return output.to_string();
	}
	let mut out = String::with_capacity(output.len());
	let mut rest = output;
	while let Some(at) = rest.find(OPEN) {
		out.push_str(&rest[..at]);
		rest = match rest[at..].find(CLOSE) {
			Some(end) => &rest[at + end + CLOSE.len()..],
			None => "",
		};
	}
	out.push_str(rest);
	out.trim_end().to_string()
}

/// Push a bounded monitor delivery, coalescing it with an already-pending
/// delivery from the same monitor. A slow AI turn therefore cannot build an
/// unbounded queue of periodic batches from a noisy script.
pub fn push_monitor_message_for_session(
	session_id: &str,
	id: &str,
	description: &str,
	content: String,
	max_batch_bytes: usize,
	terminal: Option<&str>,
) {
	let mut guard = INBOX.write().unwrap();
	let Some(queue) = guard.as_mut().and_then(|registry| registry.get_mut(session_id)) else {
		return;
	};
	let limit = max_batch_bytes.saturating_add(2048);
	let pending =
		if let Some(pending) =
			queue.messages.iter_mut().map(|queued| &mut queued.message).find(
				|message| matches!(&message.source, InboxSource::Monitor { id: pending_id, .. } if pending_id == id),
			) {
			append_monitor_content(&mut pending.content, &content, limit);
			pending
		} else {
			&mut queue
				.messages
				.push_back_mut(QueuedMessage {
					message: InboxMessage {
						source: InboxSource::Monitor {
							id: id.to_string(),
							description: description.to_string(),
						},
						content,
					},
					receipt: None,
				})
				.message
		};
	// A terminal notice must survive even when earlier output filled the delivery.
	if let Some(status) = terminal {
		let mut footer = format!("\nStatus: {status}");
		bound_monitor_content(&mut footer, max_batch_bytes);
		bound_monitor_content(&mut pending.content, limit - footer.len());
		pending.content.push_str(&footer);
	} else {
		bound_monitor_content(&mut pending.content, limit);
	}
	queue.notify.notify_one();
}

fn append_monitor_content(existing: &mut String, addition: &str, limit: usize) {
	const MARKER: &str = "\n[additional monitor output omitted while this delivery was pending]";
	if existing.ends_with(MARKER) {
		return;
	}
	let separator = "\n\n";
	if existing.len() + separator.len() + addition.len() <= limit {
		existing.push_str(separator);
		existing.push_str(addition);
		return;
	}

	let content_limit = limit.saturating_sub(MARKER.len());
	if existing.len() < content_limit {
		let separator = if content_limit.saturating_sub(existing.len()) >= separator.len() {
			separator
		} else {
			""
		};
		existing.push_str(separator);
		let remaining = content_limit.saturating_sub(existing.len());
		let mut end = remaining.min(addition.len());
		while end > 0 && !addition.is_char_boundary(end) {
			end -= 1;
		}
		existing.push_str(&addition[..end]);
	} else {
		let mut end = content_limit.min(existing.len());
		while end > 0 && !existing.is_char_boundary(end) {
			end -= 1;
		}
		existing.truncate(end);
	}
	existing.push_str(MARKER);
}

fn bound_monitor_content(content: &mut String, limit: usize) {
	const MARKER: &str = "\n[monitor delivery truncated to its configured pending-message limit]";
	if content.len() <= limit {
		return;
	}
	let mut end = limit.saturating_sub(MARKER.len()).min(content.len());
	while end > 0 && !content.is_char_boundary(end) {
		end -= 1;
	}
	content.truncate(end);
	content.push_str(MARKER);
}

// ---------------------------------------------------------------------------
// Consumer API
// ---------------------------------------------------------------------------

/// Drop queued injections and validator follow-ups for a revoked skill, not user input.
pub(crate) fn remove_skill_messages(session_id: &str, skill: &str) {
	let mut guard = INBOX.write().unwrap();
	if let Some(queue) = guard.as_mut().and_then(|registry| registry.get_mut(session_id)) {
		queue.messages.retain(|message| {
			!matches!(&message.message.source, InboxSource::Skill { name } | InboxSource::SkillValidator { name } if name == skill)
		});
	}
}

/// Pop the next pending message for the current session, or `None` if empty.
pub fn try_pop_inbox_message() -> Option<InboxMessage> {
	let session_id = crate::session::context::current_session_id()?;
	let mut guard = INBOX.write().unwrap();
	let registry = guard.as_mut()?;
	let queue = registry.get_mut(&session_id)?;
	while let Some(queued) = queue.messages.pop_front() {
		if let Some(msg) = queued.deliver() {
			return Some(msg);
		}
	}
	None
}

/// Whether a message shaped as the user's own words is queued for the session:
/// one ends a `wait` the model is holding, and must not be held past.
pub(crate) fn user_message_pending(session_id: &str) -> bool {
	INBOX
		.read()
		.unwrap()
		.as_ref()
		.and_then(|registry| registry.get(session_id))
		.is_some_and(|queue| {
			queue
				.messages
				.iter()
				.any(|message| !message.message.source.is_system_managed())
		})
}

/// Pop the next pending *system-managed* message for the current session — a
/// result the running turn may be waiting on (a finished background job, a
/// monitor batch, a tap reply). Human-shaped injections are left queued: they
/// carry a new task and must start their own turn at the loop boundary.
pub fn try_pop_system_managed_message() -> Option<InboxMessage> {
	let session_id = crate::session::context::current_session_id()?;
	let mut guard = INBOX.write().unwrap();
	let registry = guard.as_mut()?;
	let queue = registry.get_mut(&session_id)?;
	while let Some(idx) = queue
		.messages
		.iter()
		.position(|msg| msg.message.source.is_system_managed())
	{
		if let Some(msg) = queue.messages.remove(idx).and_then(QueuedMessage::deliver) {
			return Some(msg);
		}
	}
	None
}

/// Take every message the session can answer in ONE turn: the head plus the run
/// of system-managed messages behind it. A human-shaped message ends the batch —
/// it carries its own task and owns its own turn — so it either heads a batch
/// alone or waits for the next drain. Order is preserved.
pub fn drain_inbox_batch() -> Vec<InboxMessage> {
	drain_inbox_batch_with_monitors(true)
}

/// Drain a pre-user batch without letting periodic monitor output delay the user.
/// Monitor messages stay queued in their original order for the idle inbox loop.
pub fn drain_inbox_batch_before_user() -> Vec<InboxMessage> {
	drain_inbox_batch_with_monitors(false)
}

fn drain_inbox_batch_with_monitors(include_monitors: bool) -> Vec<InboxMessage> {
	let Some(session_id) = crate::session::context::current_session_id() else {
		return Vec::new();
	};
	let mut guard = INBOX.write().unwrap();
	let Some(queue) = guard.as_mut().and_then(|registry| registry.get_mut(&session_id)) else {
		return Vec::new();
	};
	let eligible = |msg: &QueuedMessage| include_monitors || !matches!(msg.message.source, InboxSource::Monitor { .. });
	let mut batch = Vec::new();
	while let Some(index) = queue.messages.iter().position(eligible) {
		if !batch.is_empty() && !queue.messages[index].message.source.is_system_managed() {
			break;
		}
		let Some(msg) = queue
			.messages
			.remove(index)
			.expect("eligible inbox message exists")
			.deliver()
		else {
			continue;
		};
		let system_managed = msg.source.is_system_managed();
		batch.push(msg);
		if !system_managed {
			break;
		}
	}
	batch
}

/// Returns `true` if there is at least one message waiting for the current session.
pub fn has_inbox_messages() -> bool {
	let session_id = match crate::session::context::current_session_id() {
		Some(id) => id,
		None => return false,
	};
	let guard = INBOX.read().unwrap();
	guard
		.as_ref()
		.and_then(|r| r.get(&session_id))
		.map(|q| !q.messages.is_empty())
		.unwrap_or(false)
}

/// Peek at the first inbox message for a specific session without consuming it.
/// Returns a short preview (source + truncated content) suitable for display.
/// Takes an explicit session_id so it works from any thread.
pub fn peek_inbox_preview(session_id: &str) -> Option<String> {
	let guard = INBOX.read().unwrap();
	let msg = &guard
		.as_ref()
		.and_then(|r| r.get(session_id))?
		.messages
		.front()?
		.message;
	let source = match &msg.source {
		InboxSource::Schedule { .. } => "scheduled message",
		InboxSource::Monitor { id, description } => {
			return Some(format!("monitor {id} ({description})"));
		}
		InboxSource::BackgroundJob { id } | InboxSource::BackgroundJobStatus { id } => {
			return Some(format!("background job {id}"));
		}
		InboxSource::TapRun { id, role } => {
			return Some(format!("tap-run {id} ({role})"));
		}
		InboxSource::Skill { name } => {
			return Some(format!("skill '{name}'"));
		}
		InboxSource::SkillValidator { name } => {
			return Some(format!("skill validator '{name}' failed"));
		}
		InboxSource::Inject => "external inject",
		InboxSource::Webhook { hook } => {
			return Some(format!("webhook '{hook}'"));
		}
		InboxSource::GuardrailHook { script } => {
			return Some(format!("guardrail hook '{script}'"));
		}
		InboxSource::GuardValidator { name } => {
			return Some(format!("validator '{name}' failed"));
		}
	};
	// Truncate content preview to first line, max 80 chars
	let preview: String = msg.content.lines().next().unwrap_or("").chars().take(80).collect();
	let ellipsis = if preview.len() < msg.content.len() { "…" } else { "" };
	Some(format!("{source}: {preview}{ellipsis}"))
}

/// Returns the `Arc<Notify>` for the current session's inbox, or `None`.
///
/// The session loop holds this across `select!` iterations so it can
/// `.await` the notify and be woken the moment a producer pushes a message.
pub fn get_inbox_notify() -> Option<Arc<Notify>> {
	let session_id = crate::session::context::current_session_id()?;
	notify_for_session(&session_id)
}

/// The same wake-up by explicit session id, for code that holds a `wait` call
/// and names the session rather than running inside its task-local scope.
pub(crate) fn notify_for_session(session_id: &str) -> Option<Arc<Notify>> {
	let guard = INBOX.read().unwrap();
	guard
		.as_ref()
		.and_then(|r| r.get(session_id))
		.map(|q| Arc::clone(&q.notify))
}

#[cfg(test)]
#[path = "inbox_inline_tests.rs"]
mod inline_tests;

#[cfg(test)]
#[path = "inbox_tests.rs"]
mod queue_tests;
